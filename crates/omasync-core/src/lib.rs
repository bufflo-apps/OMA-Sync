//! OMA-Sync core: compare two folders and sync them, preview first.
//!
//! FreeFileSync-style core only, for local folders (an NFS-mounted folder
//! is just a folder here — plain file copies, no database on the share).
//!
//! Safety rules baked in here (the UI cannot bypass them):
//! - Nothing is written by comparing/planning. `plan_sync` only reads
//!   metadata. Sync runs exactly the previewed plan, after the UI shows
//!   the copy list (and, separately, the delete list) and the user
//!   confirms. Automatic runs happen only for pairs the user explicitly marked watch/schedule/auto-sync.
//! - Deletions never happen by default. They are planned only when the
//!   caller explicitly turns delete propagation on, and even then they
//!   are listed separately in the plan for their own confirmation.
//! - Conflicts are skipped by default, never overwritten. A conflict is
//!   "both sides changed since the last sync" (estimated against the
//!   stored baseline of the last successful sync), a destination that
//!   changed since the last sync in one-way mode, a file/folder type
//!   mismatch, or — with no baseline in two-way mode — different sizes
//!   with near-identical modified times, where "newest wins" cannot
//!   tell which side is newer.
//! - Overwriting copies to a temp file in the destination folder first
//!   and renames over the old file at the end, so cancelling or failing
//!   mid-copy leaves the original destination file untouched.
//! - Syncing a folder with itself, or with a folder inside itself, is
//!   refused. Symlinks are skipped and counted, never followed.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, FileTimes};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const THEMES: [&str; 10] = [
    "caramel",
    "beige-pink",
    "lavender",
    "clean-white",
    "light-gray",
    "slate",
    "dark-green",
    "navy",
    "dark-gray",
    "black",
];

/// Hard cap so a huge tree cannot blow up memory in the preview list.
pub const MAX_ENTRIES: usize = 500_000;
/// Modified times within this window count as the same moment
/// (filesystem / NFS timestamp granularity).
pub const MTIME_WINDOW_MS: i64 = 2_000;
const CHUNK: usize = 4 * 1024 * 1024;

// ------------------------------------------------------------------ options

fn default_true() -> bool {
    true
}
fn default_concurrency() -> usize {
    4
}
fn default_tolerance() -> i64 {
    MTIME_WINDOW_MS
}
fn default_delete_mode() -> String {
    "trash".into()
}
fn default_backup_keep() -> usize {
    5
}
fn default_skip() -> String {
    "skip".into()
}
fn default_standard() -> String {
    "standard".into()
}
fn default_symlink_mode() -> String {
    "skip".into()
}

/// Every non-remote sync option. Stored per pair and as UI defaults;
/// old state.json files load with these defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncOptions {
    #[serde(default)]
    pub exclude_patterns: Vec<String>,
    #[serde(default)]
    pub include_patterns: Vec<String>,
    #[serde(default)]
    pub exclude_dirs: Vec<String>,
    #[serde(default)]
    pub min_size_bytes: u64,
    #[serde(default)]
    pub max_size_bytes: u64,
    #[serde(default)]
    pub recent_days: u32,
    #[serde(default = "default_true")]
    pub include_hidden: bool,
    #[serde(default)]
    pub hash_compare: bool,
    #[serde(default = "default_true")]
    pub hash_cache: bool,
    #[serde(default = "default_true")]
    pub hash_verify: bool,
    #[serde(default)]
    pub compare_permissions: bool,
    #[serde(default = "default_tolerance")]
    pub time_tolerance_ms: i64,
    /// skip | follow | copy_link
    #[serde(default = "default_symlink_mode")]
    pub symlink_mode: String,
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
    #[serde(default)]
    pub speed_limit_kbps: u64,
    /// trash | permanent | version
    #[serde(default = "default_delete_mode")]
    pub delete_mode: String,
    #[serde(default = "default_true")]
    pub backup_versions: bool,
    #[serde(default = "default_backup_keep")]
    pub backup_keep: usize,
    /// skip | left | right | newest | largest | keep_both
    #[serde(default = "default_skip")]
    pub conflict_rule: String,
    /// standard | mirror | update | move | custom
    #[serde(default = "default_standard")]
    pub sync_mode: String,
    #[serde(default)]
    pub custom_left_only: String,
    #[serde(default)]
    pub custom_right_only: String,
    #[serde(default)]
    pub custom_different: String,
    #[serde(default)]
    pub custom_conflict: String,
    #[serde(default = "default_true")]
    pub verify_after: bool,
    #[serde(default = "default_true")]
    pub retry_failed: bool,
    #[serde(default = "default_true")]
    pub resume: bool,
    #[serde(default)]
    pub use_hardlink: bool,
    #[serde(default)]
    pub delete_threshold_count: usize,
    #[serde(default)]
    pub delete_threshold_bytes: u64,
    #[serde(default)]
    pub threshold_confirmed: bool,
}

impl Default for SyncOptions {
    fn default() -> Self {
        SyncOptions {
            exclude_patterns: vec![],
            include_patterns: vec![],
            exclude_dirs: vec![],
            min_size_bytes: 0,
            max_size_bytes: 0,
            recent_days: 0,
            include_hidden: true,
            hash_compare: false,
            hash_cache: true,
            hash_verify: true,
            compare_permissions: false,
            time_tolerance_ms: MTIME_WINDOW_MS,
            symlink_mode: default_symlink_mode(),
            concurrency: default_concurrency(),
            speed_limit_kbps: 0,
            delete_mode: default_delete_mode(),
            backup_versions: true,
            backup_keep: default_backup_keep(),
            conflict_rule: default_skip(),
            sync_mode: default_standard(),
            custom_left_only: String::new(),
            custom_right_only: String::new(),
            custom_different: String::new(),
            custom_conflict: String::new(),
            verify_after: true,
            retry_failed: true,
            resume: true,
            use_hardlink: false,
            delete_threshold_count: 0,
            delete_threshold_bytes: 0,
            threshold_confirmed: false,
        }
    }
}

impl SyncOptions {
    pub fn normalize(&mut self) {
        self.concurrency = self.concurrency.clamp(1, 16);
        self.backup_keep = self.backup_keep.clamp(1, 100);
        self.time_tolerance_ms = self.time_tolerance_ms.clamp(0, 86_400_000);
        if !matches!(self.delete_mode.as_str(), "trash" | "permanent" | "version") {
            self.delete_mode = default_delete_mode();
        }
        if !matches!(
            self.conflict_rule.as_str(),
            "skip" | "left" | "right" | "newest" | "largest" | "keep_both"
        ) {
            self.conflict_rule = default_skip();
        }
        if !matches!(
            self.sync_mode.as_str(),
            "standard" | "mirror" | "update" | "move" | "custom"
        ) {
            self.sync_mode = default_standard();
        }
        if !matches!(self.symlink_mode.as_str(), "skip" | "follow" | "copy_link") {
            self.symlink_mode = default_symlink_mode();
        }
        for v in [
            &mut self.exclude_patterns,
            &mut self.include_patterns,
            &mut self.exclude_dirs,
        ] {
            v.retain(|x| !x.trim().is_empty());
            for x in v.iter_mut() {
                *x = x.trim().to_string();
            }
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_language")]
    pub language: String,
    /// "lr" (left -> right), "rl" (right -> left) or "both"
    /// (two-way, newest wins). Last direction the user picked.
    #[serde(default = "default_direction")]
    pub direction: String,
    /// Delete propagation. Default OFF; only the user's own switch
    /// turns it on, and deletions still need their own confirmation.
    #[serde(default)]
    pub propagate_deletes: bool,
    #[serde(default)]
    pub last_left: String,
    #[serde(default)]
    pub last_right: String,
    #[serde(default)]
    pub options: SyncOptions,
    #[serde(default)]
    pub recent_folders: Vec<String>,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub notify: bool,
}

fn default_theme() -> String {
    "caramel".into()
}
fn default_language() -> String {
    "en".into()
}
fn default_direction() -> String {
    "both".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: default_theme(),
            language: default_language(),
            direction: default_direction(),
            propagate_deletes: false,
            last_left: String::new(),
            last_right: String::new(),
            options: SyncOptions::default(),
            recent_folders: Vec::new(),
            autostart: false,
            notify: true,
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = default_theme();
        }
        if self.language != "ko" {
            self.language = "en".into();
        }
        if !matches!(self.direction.as_str(), "lr" | "rl" | "both") {
            self.direction = default_direction();
        }
        self.options.normalize();
        self.recent_folders.truncate(12);
    }
}

/// A saved sync pair (bookmark): two folders + how to sync them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pair {
    pub name: String,
    pub left: String,
    pub right: String,
    #[serde(default = "default_direction")]
    pub direction: String,
    #[serde(default)]
    pub propagate_deletes: bool,
    #[serde(default)]
    pub options: SyncOptions,
    #[serde(default)]
    pub watch: bool,
    #[serde(default)]
    pub auto_sync: bool,
    /// Run every N minutes while the app is open (0 = off).
    #[serde(default)]
    pub schedule_minutes: u32,
    /// Daily "HH:MM" run while the app is open (empty = off).
    #[serde(default)]
    pub schedule_time: String,
    #[serde(default)]
    pub last_run_ms: i64,
    #[serde(default)]
    pub last_status: String,
}

/// One file as it was at the last successful sync of a folder pair.
/// Comparing both sides against this is how "both sides changed"
/// (conflict) and "deleted on one side" are estimated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseEntry {
    pub size: u64,
    pub mtime_ms: i64,
    #[serde(default)]
    pub hash: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Baseline {
    pub left: String,
    pub right: String,
    #[serde(default)]
    pub entries: BTreeMap<String, BaseEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub pairs: Vec<Pair>,
    /// Last-sync baselines, keyed by `baseline_key(left, right)`.
    #[serde(default)]
    pub baselines: BTreeMap<String, Baseline>,
    #[serde(default)]
    pub history: Vec<HistoryRecord>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: String,
    pub ts_ms: i64,
    #[serde(default)]
    pub pair_name: String,
    pub left: String,
    pub right: String,
    pub direction: String,
    pub status: String,
    pub copied: usize,
    pub created: usize,
    pub deleted: usize,
    pub trashed: usize,
    pub failed: usize,
    pub skipped_conflicts: usize,
    pub bytes_copied: u64,
    pub elapsed_ms: u64,
    #[serde(default)]
    pub results: Vec<FileResult>,
}

pub fn baseline_key(left: &str, right: &str) -> String {
    format!(
        "{}\n{}",
        absolutize(Path::new(left.trim())).display(),
        absolutize(Path::new(right.trim())).display()
    )
}

pub fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("omasync");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("omasync")
}

pub fn load_store(dir: &Path) -> Store {
    let path = dir.join("state.json");
    let mut store: Store = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    store.settings.normalize();
    for pair in &mut store.pairs {
        pair.options.normalize();
    }
    if store.history.len() > 200 {
        let drop = store.history.len() - 200;
        store.history.drain(..drop);
    }
    store
}

pub fn save_store(dir: &Path, store: &Store) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join("state.json.tmp");
    fs::write(
        &tmp,
        serde_json::to_string_pretty(store).unwrap_or_default(),
    )?;
    fs::rename(&tmp, dir.join("state.json"))
}

// ------------------------------------------------------------------- paths

fn absolutize(p: &Path) -> PathBuf {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    };
    // Lexical normalization (no symlink resolution) so ".." cannot hide
    // one folder inside the other.
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Canonical form when the path exists, else canonical nearest ancestor
/// plus the remaining tail. Used for inside-itself checks.
fn canonical_like(p: &Path) -> PathBuf {
    let abs = absolutize(p);
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur: &Path = &abs;
    loop {
        if let Ok(canon) = fs::canonicalize(cur) {
            let mut out = canon;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (cur.parent(), cur.file_name()) {
            (Some(parent), Some(name)) => {
                tail.push(name.to_os_string());
                cur = parent;
            }
            _ => return abs,
        }
    }
}

fn is_inside(child: &Path, parent: &Path) -> bool {
    child != parent && child.starts_with(parent)
}

fn mtime_ms(meta: &fs::Metadata) -> i64 {
    match meta.modified() {
        Ok(t) => match t.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        },
        Err(_) => 0,
    }
}

// -------------------------------------------------------------------- scan

#[derive(Debug, Clone)]
struct SideEntry {
    is_dir: bool,
    size: u64,
    mtime_ms: i64,
    mode: Option<u32>,
    hash: Option<String>,
    link_target: Option<String>,
    is_link: bool,
}

struct Scan {
    entries: BTreeMap<String, SideEntry>,
    skipped_links: usize,
    errors: Vec<String>,
    excluded: BTreeSet<String>,
    excluded_bytes: u64,
}

/// Simple glob: `*` any run (including `/`), `?` one char.
/// A pattern without `/` also matches the file name alone, so
/// `*.tmp` and `node_modules` work at any depth.
pub fn glob_match(pattern: &str, rel: &str) -> bool {
    fn inner(pat: &[u8], text: &[u8]) -> bool {
        if pat.is_empty() {
            return text.is_empty();
        }
        match pat[0] {
            b'*' => {
                let rest = &pat[1..];
                if rest.is_empty() {
                    return true;
                }
                (0..=text.len()).any(|i| inner(rest, &text[i..]))
            }
            b'?' => !text.is_empty() && inner(&pat[1..], &text[1..]),
            c => !text.is_empty() && text[0] == c && inner(&pat[1..], &text[1..]),
        }
    }
    let pat = pattern.trim().trim_matches('/');
    if pat.is_empty() {
        return false;
    }
    if inner(pat.as_bytes(), rel.as_bytes()) {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if !pat.contains('/') && inner(pat.as_bytes(), name.as_bytes()) {
        return true;
    }
    // "dir" or "dir/*" style patterns match everything under dir.
    if let Some(prefix) = pat.strip_suffix("/*") {
        if rel == prefix || rel.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    rel.split('/')
        .any(|seg| !pat.contains('/') && inner(pat.as_bytes(), seg.as_bytes()))
}

fn is_hidden_rel(rel: &str) -> bool {
    rel.split('/')
        .any(|seg| seg.starts_with('.') && seg.len() > 1)
}

fn entry_excluded(rel: &str, is_dir: bool, size: u64, mtime: i64, opt: &SyncOptions) -> bool {
    if rel == ".omasync-versions" || rel.starts_with(".omasync-versions/") {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if name.starts_with(".omasync-part-") {
        return true;
    }
    if !opt.include_hidden && is_hidden_rel(rel) {
        return true;
    }
    if opt.exclude_patterns.iter().any(|p| glob_match(p, rel)) {
        return true;
    }
    if is_dir && opt.exclude_dirs.iter().any(|p| glob_match(p, rel)) {
        return true;
    }
    if !is_dir {
        if !opt.include_patterns.is_empty()
            && !opt.include_patterns.iter().any(|p| glob_match(p, rel))
        {
            return true;
        }
        if opt.min_size_bytes > 0 && size < opt.min_size_bytes {
            return true;
        }
        if opt.max_size_bytes > 0 && size > opt.max_size_bytes {
            return true;
        }
        if opt.recent_days > 0 {
            let cutoff = now_ms() - (opt.recent_days as i64) * 86_400_000;
            if mtime < cutoff {
                return true;
            }
        }
    }
    false
}

#[cfg(unix)]
fn mode_of(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.mode() & 0o7777)
}
#[cfg(not(unix))]
fn mode_of(_meta: &fs::Metadata) -> Option<u32> {
    None
}

/// Recursive metadata scan of one folder, honoring filters/symlink mode.
fn scan_with(root: &Path, opt: &SyncOptions) -> Scan {
    let mut out = Scan {
        entries: BTreeMap::new(),
        skipped_links: 0,
        errors: Vec::new(),
        excluded: BTreeSet::new(),
        excluded_bytes: 0,
    };
    let mut visited_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    visited_dirs.insert(canonical_like(root));
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let read = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                out.errors
                    .push(format!("cannot read folder {}: {e}", dir.display()));
                continue;
            }
        };
        let mut items: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
        items.sort();
        for item in items {
            if out.entries.len() >= MAX_ENTRIES {
                out.errors.push(format!(
                    "stopped at {MAX_ENTRIES} items — split the job into smaller parts"
                ));
                return out;
            }
            let rel = match item.strip_prefix(root) {
                Ok(r) => r
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .collect::<Vec<_>>()
                    .join("/"),
                Err(_) => continue,
            };
            let lmeta = match fs::symlink_metadata(&item) {
                Ok(m) => m,
                Err(e) => {
                    out.errors
                        .push(format!("cannot stat {}: {e}", item.display()));
                    continue;
                }
            };
            let is_link = lmeta.file_type().is_symlink();
            if is_link && opt.symlink_mode == "skip" {
                out.skipped_links += 1;
                continue;
            }
            if is_link && opt.symlink_mode == "copy_link" {
                let target = fs::read_link(&item).map(|t| t.display().to_string()).ok();
                if entry_excluded(&rel, false, 0, mtime_ms(&lmeta), opt) {
                    out.excluded.insert(rel);
                    continue;
                }
                out.entries.insert(
                    rel,
                    SideEntry {
                        is_dir: false,
                        size: 0,
                        mtime_ms: mtime_ms(&lmeta),
                        mode: mode_of(&lmeta),
                        hash: None,
                        link_target: target,
                        is_link: true,
                    },
                );
                continue;
            }
            let meta = if is_link {
                match fs::metadata(&item) {
                    Ok(m) => m,
                    Err(e) => {
                        out.errors
                            .push(format!("broken link {}: {e}", item.display()));
                        out.skipped_links += 1;
                        continue;
                    }
                }
            } else {
                lmeta
            };
            if meta.is_dir() {
                if entry_excluded(&rel, true, 0, mtime_ms(&meta), opt) {
                    out.excluded.insert(rel);
                    continue;
                }
                // Cycle guard for followed links / bind mounts.
                let canon = canonical_like(&item);
                if is_link && !visited_dirs.insert(canon) {
                    out.skipped_links += 1;
                    continue;
                }
                out.entries.insert(
                    rel,
                    SideEntry {
                        is_dir: true,
                        size: 0,
                        mtime_ms: mtime_ms(&meta),
                        mode: mode_of(&meta),
                        hash: None,
                        link_target: None,
                        is_link,
                    },
                );
                stack.push(item);
            } else if meta.is_file() {
                if entry_excluded(&rel, false, meta.len(), mtime_ms(&meta), opt) {
                    out.excluded.insert(rel);
                    out.excluded_bytes += meta.len();
                    continue;
                }
                out.entries.insert(
                    rel,
                    SideEntry {
                        is_dir: false,
                        size: meta.len(),
                        mtime_ms: mtime_ms(&meta),
                        mode: mode_of(&meta),
                        hash: None,
                        link_target: None,
                        is_link,
                    },
                );
            } else {
                out.errors.push(format!(
                    "skipped special file {} (not a regular file/folder/link)",
                    item.display()
                ));
            }
        }
    }
    out
}

fn scan(root: &Path) -> Scan {
    scan_with(root, &SyncOptions::default())
}

// -------------------------------------------------------------------- plan

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanEntry {
    pub rel: String,
    /// "file" | "dir" | "mismatch"
    pub kind: String,
    /// "same" | "left_only" | "right_only" | "different" | "conflict"
    pub category: String,
    /// "none" | "copy_lr" | "copy_rl" | "mkdir_right" | "mkdir_left"
    /// | "delete_left" | "delete_right" | "skip_conflict" | "keep"
    pub action: String,
    /// Machine-readable reason code for the UI to localize:
    /// "" | "both_changed" | "dest_changed" | "same_time_diff_size"
    /// | "type_mismatch" | "deleted_left_kept" | "deleted_right_kept"
    /// | "newer_left" | "newer_right"
    pub reason: String,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
    pub left_mtime_ms: Option<i64>,
    pub right_mtime_ms: Option<i64>,
    #[serde(default = "default_true")]
    pub selected: bool,
    #[serde(default)]
    pub left_hash: Option<String>,
    #[serde(default)]
    pub right_hash: Option<String>,
    #[serde(default)]
    pub left_mode: Option<u32>,
    #[serde(default)]
    pub right_mode: Option<u32>,
    #[serde(default)]
    pub link_target: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Counts {
    pub same: usize,
    pub left_only: usize,
    pub right_only: usize,
    pub different: usize,
    pub conflict: usize,
    pub same_bytes: u64,
    pub left_only_bytes: u64,
    pub right_only_bytes: u64,
    /// Larger side of each different/conflict pair.
    pub different_bytes: u64,
    pub conflict_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub left: String,
    pub right: String,
    /// "lr" | "rl" | "both"
    pub direction: String,
    pub propagate_deletes: bool,
    /// True when a last-sync baseline existed and was used for
    /// conflict / deletion detection.
    pub baseline_used: bool,
    pub entries: Vec<PlanEntry>,
    pub counts: Counts,
    pub copy_files: usize,
    pub copy_bytes: u64,
    pub mkdir_count: usize,
    pub delete_files: usize,
    pub delete_bytes: u64,
    pub skipped_links: usize,
    pub errors: Vec<String>,
    #[serde(default)]
    pub options: SyncOptions,
    #[serde(default)]
    pub excluded_count: usize,
    #[serde(default)]
    pub excluded_bytes: u64,
    #[serde(default)]
    pub threshold_exceeded: bool,
}

fn matches_baseline_tol(side: &SideEntry, base: &BaseEntry, tol: i64) -> bool {
    if let (Some(h), Some(bh)) = (&side.hash, &base.hash) {
        return h == bh && side.size == base.size;
    }
    side.size == base.size && (side.mtime_ms - base.mtime_ms).abs() <= tol
}

fn same_file_tol(l: &SideEntry, r: &SideEntry, tol: i64) -> bool {
    if l.is_link || r.is_link {
        return l.is_link && r.is_link && l.link_target == r.link_target;
    }
    if let (Some(a), Some(b)) = (&l.hash, &r.hash) {
        return a == b && l.size == r.size;
    }
    l.size == r.size && (l.mtime_ms - r.mtime_ms).abs() <= tol
}

/// Compare the two folders and build the sync plan for the chosen
/// direction. Reads metadata only — writes nothing.
pub fn plan_sync(
    left: &str,
    right: &str,
    direction: &str,
    propagate_deletes: bool,
    baseline: Option<&Baseline>,
) -> Result<Plan, String> {
    plan_sync_with_options(
        left,
        right,
        direction,
        propagate_deletes,
        baseline,
        &SyncOptions::default(),
    )
}

pub fn plan_sync_with_options(
    left: &str,
    right: &str,
    direction: &str,
    propagate_deletes: bool,
    baseline: Option<&Baseline>,
    options_in: &SyncOptions,
) -> Result<Plan, String> {
    let mut options = options_in.clone();
    options.normalize();
    let propagate_deletes = propagate_deletes || options.sync_mode == "mirror";
    let direction_owned;
    let direction = if options.sync_mode == "move" && direction == "both" {
        direction_owned = "lr".to_string();
        direction_owned.as_str()
    } else {
        direction
    };
    if left.trim().is_empty() || right.trim().is_empty() {
        return Err("choose both folders first".into());
    }
    let direction = match direction {
        "lr" | "rl" => direction,
        _ => "both",
    };
    let left_abs = absolutize(Path::new(left.trim()));
    let right_abs = absolutize(Path::new(right.trim()));
    for (label, p) in [("left", &left_abs), ("right", &right_abs)] {
        if !p.exists() {
            return Err(format!("{label} folder does not exist: {}", p.display()));
        }
        if !p.is_dir() {
            return Err(format!("{label} path is not a folder: {}", p.display()));
        }
    }
    let left_canon = canonical_like(&left_abs);
    let right_canon = canonical_like(&right_abs);
    if left_canon == right_canon {
        return Err("left and right are the same folder — nothing to sync".into());
    }
    if is_inside(&left_canon, &right_canon) || is_inside(&right_canon, &left_canon) {
        return Err(
            "one folder is inside the other — syncing a folder into itself is refused".into(),
        );
    }

    // Both sides scanned in parallel.
    let (mut lscan, mut rscan) = std::thread::scope(|scope| {
        let lh = scope.spawn(|| scan_with(&left_abs, &options));
        let rh = scope.spawn(|| scan_with(&right_abs, &options));
        (
            lh.join().unwrap_or_else(|_| scan_with(&left_abs, &options)),
            rh.join()
                .unwrap_or_else(|_| scan_with(&right_abs, &options)),
        )
    });
    if options.hash_compare {
        fill_hashes(&left_abs, &mut lscan, &options);
        fill_hashes(&right_abs, &mut rscan, &options);
    }
    let excluded_rels: BTreeSet<String> = lscan.excluded.union(&rscan.excluded).cloned().collect();
    let excluded_count = excluded_rels.len();
    let excluded_bytes = lscan.excluded_bytes + rscan.excluded_bytes;
    // A rel excluded on either side is never planned (filter preview).
    for rel in &excluded_rels {
        lscan.entries.remove(rel);
        rscan.entries.remove(rel);
    }
    let mut errors = std::mem::take(&mut lscan.errors);
    errors.extend(std::mem::take(&mut rscan.errors));

    let rels: BTreeSet<&String> = lscan.entries.keys().chain(rscan.entries.keys()).collect();

    let mut entries: Vec<PlanEntry> = Vec::new();
    let mut counts = Counts::default();
    let (mut copy_files, mut copy_bytes, mut mkdir_count, mut delete_files, mut delete_bytes);

    for rel in rels {
        let l = lscan.entries.get(rel);
        let r = rscan.entries.get(rel);
        let base = baseline.and_then(|b| b.entries.get(rel));
        let kind = match (l, r) {
            (Some(a), _) if a.is_link => "link",
            (_, Some(b)) if b.is_link => "link",
            (Some(a), Some(b)) if a.is_dir != b.is_dir => "mismatch",
            (Some(a), _) if a.is_dir => "dir",
            (_, Some(b)) if b.is_dir => "dir",
            _ => "file",
        }
        .to_string();

        // One-side-only decision, shared by files and folders.
        // `only_left` true = present on the left, missing on the right.
        let one_side =
            |only_left: bool, is_dir: bool| -> (&'static str, &'static str, &'static str) {
                let category = if only_left { "left_only" } else { "right_only" };
                let copy = if is_dir {
                    if only_left {
                        "mkdir_right"
                    } else {
                        "mkdir_left"
                    }
                } else if only_left {
                    "copy_lr"
                } else {
                    "copy_rl"
                };
                let delete = if only_left {
                    "delete_left"
                } else {
                    "delete_right"
                };
                // In one-way mode the source side copies across; an extra on
                // the destination side is kept, or deleted only when delete
                // propagation is explicitly on.
                let one_way_source =
                    (direction == "lr" && only_left) || (direction == "rl" && !only_left);
                if direction != "both" {
                    if one_way_source {
                        (category, copy, "")
                    } else if propagate_deletes {
                        (category, delete, "")
                    } else {
                        (category, "keep", "")
                    }
                } else if base.is_some() {
                    // Was synced before, now missing on the other side:
                    // deleted there. Propagate only if switched on;
                    // otherwise keep it here and say so (no resurrection).
                    if propagate_deletes {
                        (category, delete, "")
                    } else if only_left {
                        (category, "keep", "deleted_right_kept")
                    } else {
                        (category, "keep", "deleted_left_kept")
                    }
                } else {
                    // New on this side: copy across.
                    (category, copy, "")
                }
            };

        let (category, action, reason): (&str, &str, &str) = match (l, r) {
            (Some(a), Some(b)) if a.is_dir && b.is_dir => ("same", "none", ""),
            (Some(_), Some(_)) if kind == "mismatch" => {
                ("conflict", "skip_conflict", "type_mismatch")
            }
            (Some(a), Some(b)) => {
                if same_file_tol(a, b, options.time_tolerance_ms) {
                    if options.compare_permissions && a.mode != b.mode && !a.is_link {
                        match direction {
                            "lr" => ("different", "chmod_right", "permissions"),
                            "rl" => ("different", "chmod_left", "permissions"),
                            _ => {
                                if a.mtime_ms >= b.mtime_ms {
                                    ("different", "chmod_right", "permissions")
                                } else {
                                    ("different", "chmod_left", "permissions")
                                }
                            }
                        }
                    } else {
                        ("same", "none", "")
                    }
                } else {
                    let l_changed =
                        base.map(|bb| !matches_baseline_tol(a, bb, options.time_tolerance_ms));
                    let r_changed =
                        base.map(|bb| !matches_baseline_tol(b, bb, options.time_tolerance_ms));
                    match (l_changed, r_changed) {
                        (Some(true), Some(true)) => ("conflict", "skip_conflict", "both_changed"),
                        // One-way: destination edited since last sync
                        // while the source stayed as synced. Overwriting
                        // would silently lose the destination edit.
                        (Some(false), Some(true)) if direction == "lr" => {
                            ("conflict", "skip_conflict", "dest_changed")
                        }
                        (Some(true), Some(false)) if direction == "rl" => {
                            ("conflict", "skip_conflict", "dest_changed")
                        }
                        _ => match direction {
                            "lr" => ("different", "copy_lr", ""),
                            "rl" => ("different", "copy_rl", ""),
                            _ => {
                                // Two-way, newest wins. With a baseline,
                                // the side that changed since the last
                                // sync wins even if times are close.
                                if l_changed == Some(true) && r_changed == Some(false) {
                                    ("different", "copy_lr", "newer_left")
                                } else if r_changed == Some(true) && l_changed == Some(false) {
                                    ("different", "copy_rl", "newer_right")
                                } else if (a.mtime_ms - b.mtime_ms).abs()
                                    <= options.time_tolerance_ms
                                {
                                    // Different size, same moment: cannot
                                    // tell which is newer. Skip, don't guess.
                                    ("conflict", "skip_conflict", "same_time_diff_size")
                                } else if a.mtime_ms > b.mtime_ms {
                                    ("different", "copy_lr", "newer_left")
                                } else {
                                    ("different", "copy_rl", "newer_right")
                                }
                            }
                        },
                    }
                }
            }
            (Some(a), None) => one_side(true, a.is_dir),
            (None, Some(b)) => one_side(false, b.is_dir),
            (None, None) => unreachable!(),
        };

        // ---- sync-mode / conflict-rule overrides ----
        let (category, action, reason): (&str, &str, &str) = {
            let mut cat = category;
            let mut act = action;
            let mut rsn = reason;
            if options.sync_mode == "update" && cat == "different" {
                // Update: never overwrite a newer destination, never delete.
                let dest_newer = match direction {
                    "lr" => r.map(|e| e.mtime_ms).unwrap_or(0) > l.map(|e| e.mtime_ms).unwrap_or(0),
                    "rl" => l.map(|e| e.mtime_ms).unwrap_or(0) > r.map(|e| e.mtime_ms).unwrap_or(0),
                    _ => false,
                };
                if dest_newer {
                    act = "keep";
                    rsn = "dest_newer";
                }
            }
            if options.sync_mode == "update" && act.starts_with("delete") {
                act = "keep";
                rsn = "dest_newer";
            }
            if cat == "conflict"
                && act == "skip_conflict"
                && rsn != "type_mismatch"
                && rsn != "case_only"
            {
                match options.conflict_rule.as_str() {
                    "left" => {
                        cat = "different";
                        act = "copy_lr";
                        rsn = "conflict_left";
                    }
                    "right" => {
                        cat = "different";
                        act = "copy_rl";
                        rsn = "conflict_right";
                    }
                    "newest" => {
                        cat = "different";
                        rsn = "conflict_newest";
                        act = if l.map(|e| e.mtime_ms).unwrap_or(0)
                            >= r.map(|e| e.mtime_ms).unwrap_or(0)
                        {
                            "copy_lr"
                        } else {
                            "copy_rl"
                        };
                    }
                    "largest" => {
                        cat = "different";
                        rsn = "conflict_largest";
                        act = if l.map(|e| e.size).unwrap_or(0) >= r.map(|e| e.size).unwrap_or(0) {
                            "copy_lr"
                        } else {
                            "copy_rl"
                        };
                    }
                    "keep_both" => {
                        act = "keep_both";
                        rsn = "conflict_keep_both";
                    }
                    _ => {}
                }
            }
            if options.sync_mode == "custom" {
                let want = match cat {
                    "left_only" => options.custom_left_only.as_str(),
                    "right_only" => options.custom_right_only.as_str(),
                    "different" => options.custom_different.as_str(),
                    "conflict" => options.custom_conflict.as_str(),
                    _ => "",
                };
                match want {
                    "keep" | "skip" => {
                        if act != "none" {
                            act = "keep";
                        }
                    }
                    "delete" => {
                        if cat == "left_only" {
                            act = "delete_left";
                        } else if cat == "right_only" {
                            act = "delete_right";
                        }
                    }
                    "copy" => {
                        if cat == "left_only" {
                            act = if kind == "dir" {
                                "mkdir_right"
                            } else {
                                "copy_lr"
                            };
                        } else if cat == "right_only" {
                            act = if kind == "dir" {
                                "mkdir_left"
                            } else {
                                "copy_rl"
                            };
                        }
                    }
                    "left" if cat == "conflict" || cat == "different" => {
                        act = "copy_lr";
                    }
                    "right" if cat == "conflict" || cat == "different" => {
                        act = "copy_rl";
                    }
                    "keep_both" if cat == "conflict" => {
                        act = "keep_both";
                    }
                    _ => {}
                }
            }
            (cat, act, rsn)
        };

        let lsize = l.filter(|e| !e.is_dir).map(|e| e.size);
        let rsize = r.filter(|e| !e.is_dir).map(|e| e.size);
        match category {
            "same" => {
                counts.same += 1;
                counts.same_bytes += lsize.unwrap_or(0);
            }
            "left_only" => {
                counts.left_only += 1;
                counts.left_only_bytes += lsize.unwrap_or(0);
            }
            "right_only" => {
                counts.right_only += 1;
                counts.right_only_bytes += rsize.unwrap_or(0);
            }
            "different" => {
                counts.different += 1;
                counts.different_bytes += lsize.unwrap_or(0).max(rsize.unwrap_or(0));
            }
            _ => {
                counts.conflict += 1;
                counts.conflict_bytes += lsize.unwrap_or(0).max(rsize.unwrap_or(0));
            }
        }
        entries.push(PlanEntry {
            rel: rel.clone(),
            kind,
            category: category.into(),
            action: action.into(),
            reason: reason.into(),
            left_size: lsize,
            right_size: rsize,
            left_mtime_ms: l.map(|e| e.mtime_ms),
            right_mtime_ms: r.map(|e| e.mtime_ms),
            selected: true,
            left_hash: l.and_then(|e| e.hash.clone()),
            right_hash: r.and_then(|e| e.hash.clone()),
            left_mode: l.and_then(|e| e.mode),
            right_mode: r.and_then(|e| e.mode),
            link_target: l
                .and_then(|e| e.link_target.clone())
                .or_else(|| r.and_then(|e| e.link_target.clone())),
        });
    }

    // Case-only name clash: left has Foo.txt, right has foo.txt.
    {
        let mut by_lower: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, e) in entries.iter().enumerate() {
            by_lower.entry(e.rel.to_lowercase()).or_default().push(i);
        }
        for idxs in by_lower.values() {
            let distinct: BTreeSet<&str> = idxs.iter().map(|&i| entries[i].rel.as_str()).collect();
            if distinct.len() > 1 {
                for &i in idxs {
                    if entries[i].category == "left_only" || entries[i].category == "right_only" {
                        entries[i].category = "conflict".into();
                        entries[i].action = "skip_conflict".into();
                        entries[i].reason = "case_only".into();
                    }
                }
            }
        }
        // Recompute copy/delete totals after case/conflict adjustments.
        copy_files = 0;
        copy_bytes = 0;
        mkdir_count = 0;
        delete_files = 0;
        delete_bytes = 0;
        for e in &entries {
            match e.action.as_str() {
                "copy_lr" => {
                    copy_files += 1;
                    copy_bytes += e.left_size.unwrap_or(0);
                }
                "copy_rl" => {
                    copy_files += 1;
                    copy_bytes += e.right_size.unwrap_or(0);
                }
                "keep_both" => {
                    copy_files += 1;
                    copy_bytes += e.left_size.unwrap_or(0) + e.right_size.unwrap_or(0);
                }
                "mkdir_left" | "mkdir_right" => mkdir_count += 1,
                "delete_left" => {
                    delete_files += 1;
                    delete_bytes += e.left_size.unwrap_or(0);
                }
                "delete_right" => {
                    delete_files += 1;
                    delete_bytes += e.right_size.unwrap_or(0);
                }
                _ => {}
            }
        }
        counts.conflict = entries.iter().filter(|e| e.category == "conflict").count();
        counts.left_only = entries.iter().filter(|e| e.category == "left_only").count();
        counts.right_only = entries
            .iter()
            .filter(|e| e.category == "right_only")
            .count();
    }
    let threshold_exceeded = !options.threshold_confirmed
        && ((options.delete_threshold_count > 0 && delete_files > options.delete_threshold_count)
            || (options.delete_threshold_bytes > 0
                && delete_bytes > options.delete_threshold_bytes));

    Ok(Plan {
        left: left_abs.display().to_string(),
        right: right_abs.display().to_string(),
        direction: direction.into(),
        propagate_deletes,
        baseline_used: baseline.is_some(),
        entries,
        counts,
        copy_files,
        copy_bytes,
        mkdir_count,
        delete_files,
        delete_bytes,
        skipped_links: lscan.skipped_links + rscan.skipped_links,
        errors,
        options,
        excluded_count,
        excluded_bytes,
        threshold_exceeded,
    })
}

// ------------------------------------------------------------- SHA-256
// Small self-contained SHA-256 (no extra dependency).
const SHA_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buflen: usize,
    total: u64,
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            buflen: 0,
            total: 0,
        }
    }
    fn block(&mut self, b: &[u8]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b2, mut c, mut d, mut e, mut f, mut g, mut h) = (
            self.h[0], self.h[1], self.h[2], self.h[3], self.h[4], self.h[5], self.h[6], self.h[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b2) ^ (a & c) ^ (b2 & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b2;
            b2 = a;
            a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b2, c, d, e, f, g, h].iter().enumerate() {
            self.h[i] = self.h[i].wrapping_add(*v);
        }
    }
    pub fn update(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(data.len() as u64);
        if self.buflen > 0 {
            let take = (64 - self.buflen).min(data.len());
            self.buf[self.buflen..self.buflen + take].copy_from_slice(&data[..take]);
            self.buflen += take;
            data = &data[take..];
            if self.buflen == 64 {
                let block = self.buf;
                self.block(&block);
                self.buflen = 0;
            }
        }
        while data.len() >= 64 {
            self.block(&data[..64]);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buflen = data.len();
        }
    }
    pub fn finish_hex(mut self) -> String {
        let bitlen = self.total.wrapping_mul(8);
        self.update(&[0x80]);
        while self.buflen != 56 {
            self.update(&[0]);
        }
        // Append length without counting it in total again: feed manually.
        let len_bytes = bitlen.to_be_bytes();
        for &byte in &len_bytes {
            self.buf[self.buflen] = byte;
            self.buflen += 1;
            if self.buflen == 64 {
                let block = self.buf;
                self.block(&block);
                self.buflen = 0;
            }
        }
        self.h.iter().map(|v| format!("{v:08x}")).collect()
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finish_hex()
}

pub fn hash_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finish_hex())
}

fn hash_cache_path() -> PathBuf {
    if let Ok(p) = std::env::var("OMASYNC_HASH_CACHE") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    data_dir().join("hash-cache.json")
}

#[derive(Serialize, Deserialize, Clone)]
struct HashCacheEntry {
    size: u64,
    mtime_ms: i64,
    hash: String,
}

fn fill_hashes(root: &Path, scan: &mut Scan, opt: &SyncOptions) {
    let cache_path = hash_cache_path();
    let mut cache: BTreeMap<String, HashCacheEntry> = if opt.hash_cache {
        fs::read_to_string(&cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    let jobs: Vec<(String, PathBuf, u64, i64)> = scan
        .entries
        .iter()
        .filter(|(_, e)| !e.is_dir && !e.is_link)
        .map(|(rel, e)| (rel.clone(), root.join(rel), e.size, e.mtime_ms))
        .collect();
    // Parallel hashing, bounded by the configured concurrency.
    let workers = opt.concurrency.clamp(1, 16).min(jobs.len().max(1));
    let results: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let cache_arc = Arc::new(Mutex::new(cache.clone()));
    let next = Arc::new(AtomicUsize::new(0));
    let jobs = Arc::new(jobs);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let (jobs, next, results, cache_arc) = (
            jobs.clone(),
            next.clone(),
            results.clone(),
            cache_arc.clone(),
        );
        let use_cache = opt.hash_cache;
        handles.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= jobs.len() {
                break;
            }
            let (rel, path, size, mtime) = &jobs[i];
            let key = path.display().to_string();
            if use_cache {
                if let Some(c) = cache_arc.lock().unwrap().get(&key) {
                    if c.size == *size && c.mtime_ms == *mtime {
                        results.lock().unwrap().push((rel.clone(), c.hash.clone()));
                        continue;
                    }
                }
            }
            if let Ok(hash) = hash_file(path) {
                if use_cache {
                    cache_arc.lock().unwrap().insert(
                        key,
                        HashCacheEntry {
                            size: *size,
                            mtime_ms: *mtime,
                            hash: hash.clone(),
                        },
                    );
                }
                results.lock().unwrap().push((rel.clone(), hash));
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    for (rel, hash) in results.lock().unwrap().iter() {
        if let Some(e) = scan.entries.get_mut(rel) {
            e.hash = Some(hash.clone());
        }
    }
    if opt.hash_cache {
        cache = cache_arc.lock().unwrap().clone();
        if cache.len() > 200_000 {
            let excess = cache.len() - 200_000;
            let keys: Vec<String> = cache.keys().take(excess).cloned().collect();
            for k in keys {
                cache.remove(&k);
            }
        }
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = cache_path.with_extension("json.tmp");
        if fs::write(&tmp, serde_json::to_string(&cache).unwrap_or_default()).is_ok() {
            let _ = fs::rename(&tmp, &cache_path);
        }
    }
}

// ------------------------------------------------- trash / version backup

pub fn trash_dir() -> PathBuf {
    if let Ok(p) = std::env::var("OMASYNC_TRASH_DIR") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("Trash");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/Trash")
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut candidate = dir.join(name);
    let mut n = 1;
    while candidate.exists() || fs::symlink_metadata(&candidate).is_ok() {
        candidate = dir.join(format!("{name}.{n}"));
        n += 1;
    }
    candidate
}

fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Cross-device: copy then remove.
    if src.is_dir() && !src.is_symlink() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            move_path(&entry.path(), &dst.join(entry.file_name()))?;
        }
        fs::remove_dir(src)
    } else if src.is_symlink() {
        let target = fs::read_link(src)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst)?;
        fs::remove_file(src)
    } else {
        fs::copy(src, dst)?;
        if let Ok(meta) = fs::metadata(src) {
            let _ = fs::set_permissions(dst, meta.permissions());
        }
        fs::remove_file(src)
    }
}

/// Move a file/folder to the desktop trash (with .trashinfo).
pub fn trash_path(path: &Path) -> io::Result<PathBuf> {
    let trash = trash_dir();
    let files = trash.join("files");
    let info = trash.join("info");
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "item".into());
    let dst = unique_path(&files, &name);
    let dst_name = dst.file_name().unwrap().to_string_lossy().to_string();
    let abs = absolutize(path);
    let _ = fs::write(
        info.join(format!("{dst_name}.trashinfo")),
        format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            abs.display(),
            now_ms()
        ),
    );
    move_path(path, &dst)?;
    Ok(dst)
}

/// Save the current destination file as a dated version under
/// `<root>/.omasync-versions/<rel>/<timestamp>` and prune to `keep`.
pub fn backup_version(root: &Path, rel: &str, keep: usize) -> io::Result<Option<PathBuf>> {
    let src = root.join(rel);
    if !src.is_file() {
        return Ok(None);
    }
    let dir = root.join(".omasync-versions").join(rel);
    fs::create_dir_all(&dir)?;
    let stamp = format!("{}", now_ms());
    let dst = unique_path(&dir, &stamp);
    fs::copy(&src, &dst)?;
    if let Ok(meta) = fs::metadata(&src) {
        let _ = fs::set_permissions(&dst, meta.permissions());
    }
    // Prune oldest beyond keep.
    let mut versions: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    versions.sort();
    while versions.len() > keep.max(1) {
        let old = versions.remove(0);
        let _ = fs::remove_file(old);
    }
    Ok(Some(dst))
}

/// Delete one path according to delete_mode. Returns status word.
fn delete_path(
    root: &Path,
    rel: &str,
    is_dir: bool,
    opt: &SyncOptions,
) -> Result<&'static str, String> {
    let target = root.join(rel);
    if !target.starts_with(root) {
        return Err("refused: path escapes the sync folder".into());
    }
    match opt.delete_mode.as_str() {
        "permanent" => {
            let r = if is_dir {
                fs::remove_dir(&target)
            } else {
                fs::remove_file(&target)
            };
            r.map(|()| "deleted")
                .map_err(|e| format!("cannot delete: {e}"))
        }
        "version" => {
            if is_dir {
                // Empty folders have nothing to version; remove the shell.
                fs::remove_dir(&target)
                    .map(|()| "deleted")
                    .map_err(|e| format!("folder kept (not empty or busy): {e}"))
            } else {
                backup_version(root, rel, opt.backup_keep)
                    .map_err(|e| format!("version backup failed: {e}"))?;
                fs::remove_file(&target)
                    .map(|()| "versioned")
                    .map_err(|e| format!("cannot delete: {e}"))
            }
        }
        _ => {
            if fs::symlink_metadata(&target).is_err() {
                return Ok("deleted");
            }
            trash_path(&target)
                .map(|_| "trashed")
                .map_err(|e| format!("cannot move to trash: {e}"))
        }
    }
}

// ------------------------------------------------------- conflict resolve

/// Apply per-file conflict choices ("left"|"right"|"keep_both"|"skip")
/// to a compared plan. Returns how many conflicts were resolved.
pub fn resolve_conflicts(plan: &mut Plan, choices: &BTreeMap<String, String>) -> usize {
    let mut resolved = 0;
    for e in &mut plan.entries {
        if e.category != "conflict" {
            continue;
        }
        match choices.get(&e.rel).map(|s| s.as_str()) {
            Some("left") => {
                e.category = "different".into();
                e.action = "copy_lr".into();
                e.reason = "conflict_left".into();
                resolved += 1;
            }
            Some("right") => {
                e.category = "different".into();
                e.action = "copy_rl".into();
                e.reason = "conflict_right".into();
                resolved += 1;
            }
            Some("keep_both") => {
                e.action = "keep_both".into();
                e.reason = "conflict_keep_both".into();
                resolved += 1;
            }
            _ => {}
        }
    }
    recount_plan(plan);
    resolved
}

pub fn recount_plan(plan: &mut Plan) {
    plan.copy_files = 0;
    plan.copy_bytes = 0;
    plan.mkdir_count = 0;
    plan.delete_files = 0;
    plan.delete_bytes = 0;
    for e in &plan.entries {
        if !e.selected {
            continue;
        }
        match e.action.as_str() {
            "copy_lr" => {
                plan.copy_files += 1;
                plan.copy_bytes += e.left_size.unwrap_or(0);
            }
            "copy_rl" => {
                plan.copy_files += 1;
                plan.copy_bytes += e.right_size.unwrap_or(0);
            }
            "keep_both" => {
                plan.copy_files += 1;
                plan.copy_bytes += e.left_size.unwrap_or(0) + e.right_size.unwrap_or(0);
            }
            "mkdir_left" | "mkdir_right" => plan.mkdir_count += 1,
            "delete_left" => {
                plan.delete_files += 1;
                plan.delete_bytes += e.left_size.unwrap_or(0);
            }
            "delete_right" => {
                plan.delete_files += 1;
                plan.delete_bytes += e.right_size.unwrap_or(0);
            }
            _ => {}
        }
    }
    plan.counts.conflict = plan
        .entries
        .iter()
        .filter(|e| e.category == "conflict")
        .count();
    plan.threshold_exceeded = !plan.options.threshold_confirmed
        && ((plan.options.delete_threshold_count > 0
            && plan.delete_files > plan.options.delete_threshold_count)
            || (plan.options.delete_threshold_bytes > 0
                && plan.delete_bytes > plan.options.delete_threshold_bytes));
}

/// Set selection: only `selected` rels stay selected (actionable rows).
pub fn set_selection(plan: &mut Plan, selected: &BTreeSet<String>) {
    for e in &mut plan.entries {
        e.selected = selected.contains(&e.rel);
    }
    recount_plan(plan);
}

// ------------------------------------------------------------- export

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn export_plan(plan: &Plan, format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(plan).unwrap_or_default(),
        "html" => {
            let mut out = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>OMA-Sync compare</title></head><body>");
            out.push_str(&format!("<h1>OMA-Sync compare</h1><p>{} ⇄ {} ({})</p><table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><tr><th>Path</th><th>Category</th><th>Action</th><th>Left bytes</th><th>Right bytes</th><th>Reason</th></tr>",
                html_escape(&plan.left), html_escape(&plan.right), html_escape(&plan.direction)));
            for e in &plan.entries {
                out.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    html_escape(&e.rel),
                    html_escape(&e.category),
                    html_escape(&e.action),
                    e.left_size.map(|v| v.to_string()).unwrap_or_default(),
                    e.right_size.map(|v| v.to_string()).unwrap_or_default(),
                    html_escape(&e.reason)
                ));
            }
            out.push_str("</table></body></html>");
            out
        }
        _ => {
            let mut out =
                String::from("path,kind,category,action,reason,left_bytes,right_bytes,selected\n");
            for e in &plan.entries {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    csv_escape(&e.rel),
                    e.kind,
                    e.category,
                    e.action,
                    csv_escape(&e.reason),
                    e.left_size.map(|v| v.to_string()).unwrap_or_default(),
                    e.right_size.map(|v| v.to_string()).unwrap_or_default(),
                    e.selected
                ));
            }
            out
        }
    }
}

pub fn export_history(history: &[HistoryRecord], format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(history).unwrap_or_default(),
        "html" => {
            let mut out = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>OMA-Sync history</title></head><body><h1>OMA-Sync history</h1><table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><tr><th>When (ms)</th><th>Pair</th><th>Left</th><th>Right</th><th>Status</th><th>Copied</th><th>Deleted</th><th>Failed</th><th>Bytes</th></tr>");
            for h in history {
                out.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    h.ts_ms, html_escape(&h.pair_name), html_escape(&h.left), html_escape(&h.right),
                    html_escape(&h.status), h.copied, h.deleted, h.failed, h.bytes_copied));
            }
            out.push_str("</table></body></html>");
            out
        }
        _ => {
            let mut out = String::from("ts_ms,pair,left,right,direction,status,copied,created,deleted,trashed,failed,conflicts,bytes,elapsed_ms\n");
            for h in history {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    h.ts_ms,
                    csv_escape(&h.pair_name),
                    csv_escape(&h.left),
                    csv_escape(&h.right),
                    h.direction,
                    h.status,
                    h.copied,
                    h.created,
                    h.deleted,
                    h.trashed,
                    h.failed,
                    h.skipped_conflicts,
                    h.bytes_copied,
                    h.elapsed_ms
                ));
            }
            out
        }
    }
}

pub fn write_export(dir: &Path, stem: &str, format: &str, content: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let ext = match format {
        "json" => "json",
        "html" => "html",
        _ => "csv",
    };
    let path = unique_path(dir, &format!("{stem}.{ext}"));
    fs::write(&path, content)?;
    Ok(path)
}

pub fn downloads_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DOWNLOAD_DIR") {
        if !x.is_empty() {
            return PathBuf::from(x);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Downloads")
}

// ------------------------------------------------------------- history

pub fn make_history(pair_name: &str, plan: &Plan, outcome: &Outcome) -> HistoryRecord {
    HistoryRecord {
        id: format!("{}-{}", now_ms(), std::process::id()),
        ts_ms: now_ms(),
        pair_name: pair_name.to_string(),
        left: plan.left.clone(),
        right: plan.right.clone(),
        direction: plan.direction.clone(),
        status: if outcome.cancelled {
            "cancelled".into()
        } else if outcome.failed > 0 {
            "failed".into()
        } else {
            "done".into()
        },
        copied: outcome.copied,
        created: outcome.created,
        deleted: outcome.deleted,
        trashed: outcome.trashed,
        failed: outcome.failed,
        skipped_conflicts: outcome.skipped_conflicts,
        bytes_copied: outcome.bytes_copied,
        elapsed_ms: outcome.elapsed_ms,
        results: outcome.results.iter().take(5000).cloned().collect(),
    }
}

pub fn append_history(store: &mut Store, record: HistoryRecord) {
    store.history.push(record);
    if store.history.len() > 200 {
        let drop = store.history.len() - 200;
        store.history.drain(..drop);
    }
}

/// Append one line to the sync log next to state.json.
pub fn append_log(dir: &Path, line: &str) {
    let _ = fs::create_dir_all(dir);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("sync.log"))
    {
        let _ = writeln!(f, "{} {}", now_ms(), line);
    }
}

// ------------------------------------------- watch / schedule / CLI

/// Cheap fingerprint of a folder tree (rel+size+mtime), for watch polling.
pub fn folder_fingerprint(root: &Path) -> String {
    let scan = scan(root);
    let mut h = Sha256::new();
    for (rel, e) in &scan.entries {
        h.update(format!("{rel}|{}|{}|{}\n", e.is_dir, e.size, e.mtime_ms).as_bytes());
    }
    h.finish_hex()
}

/// Is a scheduled pair due at `now` (ms), given its last run?
pub fn pair_due(pair: &Pair, now: i64) -> bool {
    if pair.schedule_minutes > 0 {
        let interval = pair.schedule_minutes as i64 * 60_000;
        if pair.last_run_ms == 0 || now - pair.last_run_ms >= interval {
            return true;
        }
    }
    if pair.schedule_time.len() == 5 {
        // Local time via TZ offset is overkill here; compare UTC HH:MM
        // only as a coarse trigger and rely on last_run to fire once.
        let mins = (now / 60_000) % (24 * 60);
        let (hh, mm) = (mins / 60, mins % 60);
        let want = format!("{hh:02}:{mm:02}");
        if want == pair.schedule_time && now - pair.last_run_ms > 60_000 {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, PartialEq)]
pub struct CliCommand {
    pub pair: String,
    pub left: String,
    pub right: String,
    pub direction: String,
    pub propagate_deletes: bool,
    pub sync: bool,
    pub concurrency: usize,
    pub hash_compare: bool,
}

pub fn parse_cli(args: &[String]) -> Option<Result<CliCommand, String>> {
    let has = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--pair"
                | "--left"
                | "--right"
                | "--compare"
                | "--sync"
                | "--help"
                | "-h"
                | "--list-pairs"
        )
    });
    if !has {
        return None;
    }
    let mut cmd = CliCommand {
        pair: String::new(),
        left: String::new(),
        right: String::new(),
        direction: "both".into(),
        propagate_deletes: false,
        sync: false,
        concurrency: 4,
        hash_compare: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let value = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a {
            "--help" | "-h" => {
                return Some(Ok(CliCommand {
                    pair: "__help__".into(),
                    ..cmd
                }))
            }
            "--list-pairs" => {
                return Some(Ok(CliCommand {
                    pair: "__list__".into(),
                    ..cmd
                }))
            }
            "--pair" => match value(&mut i) {
                Ok(v) => cmd.pair = v,
                Err(e) => return Some(Err(e)),
            },
            "--left" => match value(&mut i) {
                Ok(v) => cmd.left = v,
                Err(e) => return Some(Err(e)),
            },
            "--right" => match value(&mut i) {
                Ok(v) => cmd.right = v,
                Err(e) => return Some(Err(e)),
            },
            "--direction" => match value(&mut i) {
                Ok(v) => cmd.direction = v,
                Err(e) => return Some(Err(e)),
            },
            "--concurrency" => match value(&mut i) {
                Ok(v) => cmd.concurrency = v.parse().unwrap_or(4),
                Err(e) => return Some(Err(e)),
            },
            "--delete" => cmd.propagate_deletes = true,
            "--hash" => cmd.hash_compare = true,
            "--sync" => cmd.sync = true,
            "--compare" => cmd.sync = false,
            other => return Some(Err(format!("unknown option: {other}"))),
        }
        i += 1;
    }
    if cmd.pair.is_empty() && (cmd.left.is_empty() || cmd.right.is_empty()) {
        return Some(Err("use --pair NAME or --left DIR --right DIR".into()));
    }
    Some(Ok(cmd))
}

pub const CLI_HELP: &str = "OMA-Sync command line\n  omasync --list-pairs\n  omasync --pair NAME [--compare|--sync] [--delete] [--hash] [--concurrency N]\n  omasync --left DIR --right DIR [--direction lr|rl|both] [--compare|--sync] [--delete] [--hash]\nCompare is the default and writes nothing. --sync runs the previewed plan;\ndeletions go to trash unless the pair/options say permanent.\n";

pub fn autostart_desktop(exe: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName=OMA-Sync\nExec={exe}\nX-GNOME-Autostart-enabled=true\nTerminal=false\n")
}

// ----------------------------------------------------------------- execute

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub index: usize,
    pub files_done: usize,
    pub files_total: usize,
    pub file_bytes_done: u64,
    pub file_size: u64,
    pub total_bytes_done: u64,
    pub total_bytes: u64,
    pub rel: String,
    pub action: String,
    /// "working" | "done" | "failed"
    pub phase: String,
    #[serde(default)]
    pub speed_bps: u64,
    #[serde(default)]
    pub eta_ms: u64,
    #[serde(default)]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub concurrency: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileResult {
    pub rel: String,
    pub action: String,
    /// copied | created | deleted | trashed | versioned | kept_both
    /// | chmod | skipped_conflict | skipped_selected | kept | failed
    /// | cancelled | not_started | verified
    pub status: String,
    pub bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Outcome {
    pub direction: String,
    pub cancelled: bool,
    pub results: Vec<FileResult>,
    pub copied: usize,
    pub created: usize,
    pub deleted: usize,
    #[serde(default)]
    pub trashed: usize,
    #[serde(default)]
    pub versioned: usize,
    #[serde(default)]
    pub backed_up: usize,
    #[serde(default)]
    pub verified: usize,
    #[serde(default)]
    pub verify_failed: usize,
    #[serde(default)]
    pub moved: usize,
    #[serde(default)]
    pub skipped_selected: usize,
    #[serde(default)]
    pub remaining_actions: usize,
    pub skipped_conflicts: usize,
    pub kept: usize,
    pub failed: usize,
    pub bytes_copied: u64,
    pub elapsed_ms: u64,
}

fn stamp_from_src(src: &Path, dest_file: &File) {
    if let Ok(meta) = fs::metadata(src) {
        let _ = dest_file.set_permissions(meta.permissions());
        let mut times = FileTimes::new();
        if let Ok(m) = meta.modified() {
            times = times.set_modified(m);
        }
        if let Ok(a) = meta.accessed() {
            times = times.set_accessed(a);
        }
        let _ = dest_file.set_times(times);
    }
}

enum CopyOne {
    Done(u64),
    Cancelled,
    Failed(String),
}

struct CopyCtx {
    opt: SyncOptions,
    cancel: Arc<AtomicBool>,
    total_done: Arc<AtomicU64>,
    active: Arc<AtomicUsize>,
    started: Instant,
}

fn copy_one_file(
    src: &Path,
    dst_root: &Path,
    rel: &str,
    final_dest: &Path,
    ctx: &CopyCtx,
    on_chunk: &mut dyn FnMut(u64),
) -> CopyOne {
    let parent = match final_dest.parent() {
        Some(p) => p.to_path_buf(),
        None => return CopyOne::Failed("destination has no parent folder".into()),
    };
    if let Err(e) = fs::create_dir_all(&parent) {
        return CopyOne::Failed(format!("cannot create {}: {e}", parent.display()));
    }
    if final_dest.is_dir() && !final_dest.is_symlink() {
        return CopyOne::Failed("a folder already exists where this file goes".into());
    }
    let src_size = fs::metadata(src).map(|m| m.len()).unwrap_or(0);

    // Hardlink fast path (same filesystem, destination missing).
    if ctx.opt.use_hardlink && fs::symlink_metadata(final_dest).is_err() {
        if fs::hard_link(src, final_dest).is_ok() {
            on_chunk(src_size);
            return CopyOne::Done(src_size);
        }
    }

    // Version backup of the file being overwritten.
    if ctx.opt.backup_versions && final_dest.is_file() {
        let _ = backup_version(dst_root, rel, ctx.opt.backup_keep);
    }

    // Deterministic temp name so an interrupted copy can resume.
    let tag = &sha256_hex(rel.as_bytes())[..16];
    let tmp = parent.join(format!(".omasync-part-{tag}"));
    let mut resume_from: u64 = 0;
    if ctx.opt.resume {
        if let Ok(m) = fs::metadata(&tmp) {
            if m.len() > 0 && m.len() < src_size {
                resume_from = m.len();
            }
        }
    }
    if resume_from == 0 {
        let _ = fs::remove_file(&tmp);
    }

    let mut input = match File::open(src) {
        Ok(f) => f,
        Err(e) => return CopyOne::Failed(format!("cannot open source: {e}")),
    };
    if resume_from > 0 {
        use std::io::{Seek, SeekFrom};
        if input.seek(SeekFrom::Start(resume_from)).is_err() {
            resume_from = 0;
            let _ = fs::remove_file(&tmp);
            input = match File::open(src) {
                Ok(f) => f,
                Err(e) => return CopyOne::Failed(format!("cannot open source: {e}")),
            };
        }
    }
    let mut output = match fs::OpenOptions::new()
        .create(true)
        .append(resume_from > 0)
        .write(true)
        .truncate(resume_from == 0)
        .open(&tmp)
    {
        Ok(f) => f,
        Err(e) => return CopyOne::Failed(format!("cannot create temp file: {e}")),
    };
    let mut buf = vec![0u8; CHUNK];
    let mut done: u64 = resume_from;
    on_chunk(done);
    let copy_started = Instant::now();
    loop {
        if ctx.cancel.load(Ordering::Relaxed) {
            drop(output);
            if !ctx.opt.resume {
                let _ = fs::remove_file(&tmp);
            }
            return CopyOne::Cancelled;
        }
        match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = output.write_all(&buf[..n]) {
                    drop(output);
                    if !ctx.opt.resume {
                        let _ = fs::remove_file(&tmp);
                    }
                    return CopyOne::Failed(format!("write failed (disk full?): {e}"));
                }
                done += n as u64;
                on_chunk(done);
                // Global speed limit, shared across workers.
                if ctx.opt.speed_limit_kbps > 0 {
                    let limit = (ctx.opt.speed_limit_kbps * 1024) as f64;
                    let copied_this_run = (done - resume_from) as f64;
                    let expected = copied_this_run / limit * ctx.opt.concurrency as f64;
                    let elapsed = copy_started.elapsed().as_secs_f64();
                    if expected > elapsed {
                        std::thread::sleep(Duration::from_secs_f64((expected - elapsed).min(1.0)));
                    }
                }
            }
            Err(e) => {
                drop(output);
                if !ctx.opt.resume {
                    let _ = fs::remove_file(&tmp);
                }
                return CopyOne::Failed(format!("read failed: {e}"));
            }
        }
    }
    stamp_from_src(src, &output);
    if let Err(e) = output.sync_data() {
        drop(output);
        return CopyOne::Failed(format!("flush failed: {e}"));
    }
    drop(output);
    if let Err(e) = fs::rename(&tmp, final_dest) {
        // Destination may be an existing symlink etc: remove then rename.
        let _ = fs::remove_file(final_dest);
        if let Err(e2) = fs::rename(&tmp, final_dest) {
            return CopyOne::Failed(format!("cannot move copy into place: {e} / {e2}"));
        }
    }
    // Hash verification of what landed.
    if ctx.opt.hash_verify {
        match (hash_file(src), hash_file(final_dest)) {
            (Ok(a), Ok(b)) if a == b => {}
            (Ok(_), Ok(_)) => return CopyOne::Failed("hash verification failed after copy".into()),
            _ => {}
        }
    }
    CopyOne::Done(src_size)
}

fn depth(rel: &str) -> usize {
    rel.matches('/').count()
}

fn is_actionable(action: &str) -> bool {
    matches!(
        action,
        "copy_lr"
            | "copy_rl"
            | "mkdir_left"
            | "mkdir_right"
            | "delete_left"
            | "delete_right"
            | "keep_both"
            | "chmod_left"
            | "chmod_right"
    )
}

/// Execute a previewed plan. Old signature kept for compatibility.
pub fn execute(
    plan: &Plan,
    cancel: &AtomicBool,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Outcome {
    let cancel_arc = Arc::new(AtomicBool::new(cancel.load(Ordering::Relaxed)));
    let cell = Mutex::new(progress);
    execute_with_options(plan, &plan.options, &cancel_arc, &|p: Progress| {
        let mut guard = cell.lock().unwrap();
        (**guard)(p);
    })
}

pub fn execute_with_options(
    plan: &Plan,
    options_in: &SyncOptions,
    cancel: &Arc<AtomicBool>,
    progress: &(dyn Fn(Progress) + Send + Sync),
) -> Outcome {
    let started = Instant::now();
    let mut opt = options_in.clone();
    opt.normalize();
    let left = PathBuf::from(&plan.left);
    let right = PathBuf::from(&plan.right);

    let mut outcome = Outcome {
        direction: plan.direction.clone(),
        ..Default::default()
    };

    for e in &plan.entries {
        match e.action.as_str() {
            "skip_conflict" => {
                outcome.skipped_conflicts += 1;
                outcome.results.push(FileResult {
                    rel: e.rel.clone(),
                    action: e.action.clone(),
                    status: "skipped_conflict".into(),
                    bytes: 0,
                    message: e.reason.clone(),
                });
            }
            "keep" => {
                outcome.kept += 1;
                outcome.results.push(FileResult {
                    rel: e.rel.clone(),
                    action: e.action.clone(),
                    status: "kept".into(),
                    bytes: 0,
                    message: e.reason.clone(),
                });
            }
            a if is_actionable(a) && !e.selected => {
                outcome.skipped_selected += 1;
                outcome.results.push(FileResult {
                    rel: e.rel.clone(),
                    action: e.action.clone(),
                    status: "skipped_selected".into(),
                    bytes: 0,
                    message: String::new(),
                });
            }
            _ => {}
        }
    }

    let selected: Vec<PlanEntry> = plan
        .entries
        .iter()
        .filter(|e| e.selected && is_actionable(&e.action))
        .cloned()
        .collect();
    let files_total = selected.len();
    let total_bytes: u64 = selected
        .iter()
        .map(|e| match e.action.as_str() {
            "copy_lr" => e.left_size.unwrap_or(0),
            "copy_rl" => e.right_size.unwrap_or(0),
            "keep_both" => e.left_size.unwrap_or(0) + e.right_size.unwrap_or(0),
            _ => 0,
        })
        .sum();

    let ctx = Arc::new(CopyCtx {
        opt: opt.clone(),
        cancel: cancel.clone(),
        total_done: Arc::new(AtomicU64::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        started,
    });
    let files_done = Arc::new(AtomicUsize::new(0));
    let results: Arc<Mutex<Vec<FileResult>>> = Arc::new(Mutex::new(Vec::new()));

    let emit = {
        let ctx = ctx.clone();
        let files_done = files_done.clone();
        move |index: usize,
              e: &PlanEntry,
              file_done: u64,
              file_size: u64,
              phase: &str,
              file_started: Instant| {
            let elapsed = file_started.elapsed().as_millis() as u64;
            let speed = if elapsed > 0 {
                file_done * 1000 / elapsed
            } else {
                0
            };
            let eta = if speed > 0 && file_size > file_done {
                (file_size - file_done) * 1000 / speed
            } else {
                0
            };
            progress(Progress {
                index,
                files_done: files_done.load(Ordering::Relaxed),
                files_total,
                file_bytes_done: file_done,
                file_size,
                total_bytes_done: ctx.total_done.load(Ordering::Relaxed).min(total_bytes),
                total_bytes,
                rel: e.rel.clone(),
                action: e.action.clone(),
                phase: phase.into(),
                speed_bps: speed,
                eta_ms: eta,
                elapsed_ms: ctx.started.elapsed().as_millis() as u64,
                active: ctx.active.load(Ordering::Relaxed),
                concurrency: ctx.opt.concurrency,
            });
        }
    };
    let emit = &emit;

    // 1) mkdirs shallow-first (sequential, cheap)
    let mut mkdirs: Vec<(usize, PlanEntry)> = selected
        .iter()
        .enumerate()
        .filter(|(_, e)| e.action.starts_with("mkdir"))
        .map(|(i, e)| (i, e.clone()))
        .collect();
    mkdirs.sort_by_key(|(_, e)| depth(&e.rel));
    for (index, e) in &mkdirs {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        let root = if e.action == "mkdir_right" {
            &right
        } else {
            &left
        };
        let (status, message) = match fs::create_dir_all(root.join(&e.rel)) {
            Ok(()) => ("created", String::new()),
            Err(err) => ("failed", format!("cannot create folder: {err}")),
        };
        files_done.fetch_add(1, Ordering::Relaxed);
        emit(
            *index,
            e,
            0,
            0,
            if status == "failed" { "failed" } else { "done" },
            Instant::now(),
        );
        results.lock().unwrap().push(FileResult {
            rel: e.rel.clone(),
            action: e.action.clone(),
            status: status.into(),
            bytes: 0,
            message,
        });
    }

    // 2) copies / keep_both / chmod in parallel (concurrency workers)
    let copies: Vec<(usize, PlanEntry)> = selected
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.action.starts_with("copy") || e.action == "keep_both" || e.action.starts_with("chmod")
        })
        .map(|(i, e)| (i, e.clone()))
        .collect();
    let run_copies = |copies: Vec<(usize, PlanEntry)>| -> Vec<(usize, PlanEntry)> {
        let next = Arc::new(AtomicUsize::new(0));
        let copies = Arc::new(copies);
        let failed: Arc<Mutex<Vec<(usize, PlanEntry)>>> = Arc::new(Mutex::new(Vec::new()));
        let workers = opt.concurrency.clamp(1, 16).min(copies.len().max(1));
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let (next, copies, failed, ctx, results, files_done) = (
                    next.clone(),
                    copies.clone(),
                    failed.clone(),
                    ctx.clone(),
                    results.clone(),
                    files_done.clone(),
                );
                let (left, right) = (left.clone(), right.clone());
                scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= copies.len() { break; }
                let (index, e) = &copies[i];
                let e = e.clone();
                let index = *index;
                if ctx.cancel.load(Ordering::Relaxed) {
                    results.lock().unwrap().push(FileResult { rel: e.rel.clone(),
                        action: e.action.clone(), status: "not_started".into(),
                        bytes: 0, message: String::new() });
                    files_done.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                ctx.active.fetch_add(1, Ordering::Relaxed);
                let file_started = Instant::now();
                let file_size = match e.action.as_str() {
                    "copy_lr" => e.left_size.unwrap_or(0),
                    "copy_rl" => e.right_size.unwrap_or(0),
                    "keep_both" => e.left_size.unwrap_or(0) + e.right_size.unwrap_or(0),
                    _ => 0,
                };
                emit(index, &e, 0, file_size, "working", file_started);
                let base_done = ctx.total_done.load(Ordering::Relaxed);
                let mut last_reported: u64 = 0;
                let mut report = |done: u64, ctx: &CopyCtx, emit: &dyn Fn(usize, &PlanEntry, u64, u64, &str, Instant)| {
                    if done > last_reported {
                        ctx.total_done.fetch_add(done - last_reported, Ordering::Relaxed);
                        last_reported = done;
                    }
                    let _ = base_done;
                    emit(index, &e, done.min(file_size.max(done)), file_size, "working", file_started);
                };
                let (status, bytes, message): (&str, u64, String) = match e.action.as_str() {
                    "chmod_right" | "chmod_left" => {
                        let (root, mode) = if e.action == "chmod_right" {
                            (&right, e.left_mode)
                        } else { (&left, e.right_mode) };
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            match mode {
                                Some(m) => match fs::set_permissions(root.join(&e.rel),
                                    fs::Permissions::from_mode(m)) {
                                    Ok(()) => ("chmod", 0, String::new()),
                                    Err(err) => ("failed", 0, format!("chmod failed: {err}")),
                                },
                                None => ("failed", 0, "no mode recorded".into()),
                            }
                        }
                        #[cfg(not(unix))]
                        { let _ = (root, mode); ("failed", 0, "chmod unsupported".into()) }
                    }
                    "keep_both" => {
                        // Preserve both: each side gets a dated copy of the other.
                        let stamp = now_ms();
                        let left_copy_name = format!("{}.oma-conflict-left-{stamp}", e.rel);
                        let right_copy_name = format!("{}.oma-conflict-right-{stamp}", e.rel);
                        let mut done_bytes = 0u64;
                        let mut err_msg = String::new();
                        let r1 = copy_one_file(&left.join(&e.rel), &right, &left_copy_name,
                            &right.join(&left_copy_name), &ctx,
                            &mut |d| report(d, &ctx, emit));
                        match r1 { CopyOne::Done(b) => done_bytes += b,
                            CopyOne::Cancelled => err_msg = "cancelled".into(),
                            CopyOne::Failed(m) => err_msg = m }
                        if err_msg.is_empty() {
                            let offset = e.left_size.unwrap_or(0);
                            let r2 = copy_one_file(&right.join(&e.rel), &left, &right_copy_name,
                                &left.join(&right_copy_name), &ctx,
                                &mut |d| report(offset + d, &ctx, emit));
                            match r2 { CopyOne::Done(b) => done_bytes += b,
                                CopyOne::Cancelled => err_msg = "cancelled".into(),
                                CopyOne::Failed(m) => err_msg = m }
                        }
                        if err_msg == "cancelled" { ("cancelled", 0, String::new()) }
                        else if err_msg.is_empty() { ("kept_both", done_bytes, format!("{left_copy_name} / {right_copy_name}")) }
                        else { ("failed", 0, err_msg) }
                    }
                    _ => {
                        let (src_root, dst_root) = if e.action == "copy_lr" {
                            (&left, &right)
                        } else { (&right, &left) };
                        if e.kind == "link" {
                            // Recreate the symlink itself.
                            let target = e.link_target.clone().unwrap_or_default();
                            let dst = dst_root.join(&e.rel);
                            if let Some(parent) = dst.parent() { let _ = fs::create_dir_all(parent); }
                            if fs::symlink_metadata(&dst).is_ok() {
                                let _ = delete_path(dst_root, &e.rel, false, &ctx.opt);
                            }
                            #[cfg(unix)]
                            let r = std::os::unix::fs::symlink(&target, &dst);
                            #[cfg(not(unix))]
                            let r: io::Result<()> = Err(io::Error::new(io::ErrorKind::Unsupported, "symlink"));
                            match r {
                                Ok(()) => ("copied", 0, String::new()),
                                Err(err) => ("failed", 0, format!("cannot create link: {err}")),
                            }
                        } else {
                            match copy_one_file(&src_root.join(&e.rel), dst_root, &e.rel,
                                &dst_root.join(&e.rel), &ctx,
                                &mut |d| report(d, &ctx, emit)) {
                                CopyOne::Done(b) => {
                                    if ctx.opt.sync_mode == "move" {
                                        // Move: source goes to trash/permanent per delete_mode.
                                        let _ = delete_path(src_root, &e.rel, false, &ctx.opt);
                                        ("moved", b, String::new())
                                    } else { ("copied", b, String::new()) }
                                }
                                CopyOne::Cancelled => ("cancelled", 0, String::new()),
                                CopyOne::Failed(m) => ("failed", 0, m),
                            }
                        }
                    }
                };
                ctx.active.fetch_sub(1, Ordering::Relaxed);
                files_done.fetch_add(1, Ordering::Relaxed);
                emit(index, &e, file_size, file_size,
                    if status == "failed" { "failed" } else { "done" }, file_started);
                if status == "failed" {
                    failed.lock().unwrap().push((index, e.clone()));
                }
                results.lock().unwrap().push(FileResult { rel: e.rel.clone(),
                    action: e.action.clone(), status: status.into(), bytes, message });
            });
            }
        });
        let out = failed.lock().unwrap().clone();
        out
    };

    let mut failed_copies = run_copies(copies);
    if opt.retry_failed && !failed_copies.is_empty() && !cancel.load(Ordering::Relaxed) {
        // Retry failed copies once; drop their first failed results.
        let failed_rels: BTreeSet<String> =
            failed_copies.iter().map(|(_, e)| e.rel.clone()).collect();
        results
            .lock()
            .unwrap()
            .retain(|r| !(r.status == "failed" && failed_rels.contains(&r.rel)));
        // files_done was counted for them; retry counts again in progress only.
        failed_copies = run_copies(failed_copies);
        let _ = failed_copies;
    }
    if cancel.load(Ordering::Relaxed) {
        outcome.cancelled = true;
    }

    // 3) deletions (files, then empty folders deepest-first)
    let mut deletes: Vec<(usize, PlanEntry)> = selected
        .iter()
        .enumerate()
        .filter(|(_, e)| e.action.starts_with("delete"))
        .map(|(i, e)| (i, e.clone()))
        .collect();
    deletes.sort_by(|a, b| {
        (a.1.kind == "dir")
            .cmp(&(b.1.kind == "dir"))
            .then(depth(&b.1.rel).cmp(&depth(&a.1.rel)))
    });
    let threshold_blocked = plan.threshold_exceeded && !opt.threshold_confirmed;
    for (index, e) in &deletes {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            results.lock().unwrap().push(FileResult {
                rel: e.rel.clone(),
                action: e.action.clone(),
                status: "not_started".into(),
                bytes: 0,
                message: String::new(),
            });
            continue;
        }
        let root = if e.action == "delete_left" {
            &left
        } else {
            &right
        };
        let bytes = if e.action == "delete_left" {
            e.left_size.unwrap_or(0)
        } else {
            e.right_size.unwrap_or(0)
        };
        let (status, message) = if threshold_blocked {
            (
                "failed",
                "delete threshold exceeded — confirm in preview to proceed".to_string(),
            )
        } else {
            match delete_path(root, &e.rel, e.kind == "dir", &opt) {
                Ok(word) => (word, String::new()),
                Err(m) => ("failed", m),
            }
        };
        files_done.fetch_add(1, Ordering::Relaxed);
        emit(
            *index,
            e,
            0,
            0,
            if status == "failed" { "failed" } else { "done" },
            Instant::now(),
        );
        results.lock().unwrap().push(FileResult {
            rel: e.rel.clone(),
            action: e.action.clone(),
            status: status.into(),
            bytes,
            message,
        });
    }

    let mut all_results = results.lock().unwrap().clone();
    // Stable order by rel for reporting.
    all_results.sort_by(|a, b| a.rel.cmp(&b.rel).then(a.action.cmp(&b.action)));
    for r in &all_results {
        match r.status.as_str() {
            "copied" => {
                outcome.copied += 1;
                outcome.bytes_copied += r.bytes;
                if opt.hash_verify {
                    outcome.verified += 1;
                }
            }
            "moved" => {
                outcome.copied += 1;
                outcome.moved += 1;
                outcome.bytes_copied += r.bytes;
            }
            "kept_both" => {
                outcome.copied += 1;
                outcome.bytes_copied += r.bytes;
            }
            "created" => outcome.created += 1,
            "deleted" => outcome.deleted += 1,
            "trashed" => {
                outcome.deleted += 1;
                outcome.trashed += 1;
            }
            "versioned" => {
                outcome.deleted += 1;
                outcome.versioned += 1;
            }
            "failed" => {
                outcome.failed += 1;
                if r.message.contains("hash verification") {
                    outcome.verify_failed += 1;
                }
            }
            "cancelled" => outcome.cancelled = true,
            _ => {}
        }
    }
    if opt.backup_versions {
        outcome.backed_up = outcome.copied;
    }
    outcome.results.extend(all_results);

    // Verify-after: fresh compare, count what would still be done.
    if opt.verify_after && !outcome.cancelled {
        if let Ok(check) = plan_sync_with_options(
            &plan.left,
            &plan.right,
            &plan.direction,
            plan.propagate_deletes,
            None,
            &opt,
        ) {
            outcome.remaining_actions = check
                .entries
                .iter()
                .filter(|e| is_actionable(&e.action))
                .count();
        }
    }
    outcome.elapsed_ms = started.elapsed().as_millis() as u64;
    outcome
}

/// Fold a finished sync into the baseline: files that are now the same
/// on both sides (already same, or copied successfully) are recorded,
/// successfully deleted files are forgotten, and conflicts / kept /
/// failed files keep their previous baseline entry (if any) so the
/// next compare still sees them as changed.
pub fn update_baseline(old: Option<&Baseline>, plan: &Plan, outcome: &Outcome) -> Baseline {
    let mut entries: BTreeMap<String, BaseEntry> =
        old.map(|b| b.entries.clone()).unwrap_or_default();
    let status: BTreeMap<&str, &str> = outcome
        .results
        .iter()
        .map(|r| (r.rel.as_str(), r.status.as_str()))
        .collect();

    for e in &plan.entries {
        if e.kind != "file" {
            continue;
        }
        match e.action.as_str() {
            "none" if e.category == "same" => {
                if let (Some(size), Some(mtime)) = (e.left_size, e.left_mtime_ms) {
                    entries.insert(
                        e.rel.clone(),
                        BaseEntry {
                            size,
                            mtime_ms: mtime,
                            hash: e.left_hash.clone(),
                        },
                    );
                }
            }
            "copy_lr" if matches!(status.get(e.rel.as_str()), Some(&"copied") | Some(&"moved")) => {
                if let (Some(size), Some(mtime)) = (e.left_size, e.left_mtime_ms) {
                    entries.insert(
                        e.rel.clone(),
                        BaseEntry {
                            size,
                            mtime_ms: mtime,
                            hash: e.left_hash.clone(),
                        },
                    );
                }
            }
            "copy_rl" if matches!(status.get(e.rel.as_str()), Some(&"copied") | Some(&"moved")) => {
                if let (Some(size), Some(mtime)) = (e.right_size, e.right_mtime_ms) {
                    entries.insert(
                        e.rel.clone(),
                        BaseEntry {
                            size,
                            mtime_ms: mtime,
                            hash: e.right_hash.clone(),
                        },
                    );
                }
            }
            "delete_left" | "delete_right"
                if matches!(
                    status.get(e.rel.as_str()),
                    Some(&"deleted") | Some(&"trashed") | Some(&"versioned")
                ) =>
            {
                entries.remove(&e.rel);
            }
            _ => {}
        }
    }

    Baseline {
        left: plan.left.clone(),
        right: plan.right.clone(),
        entries,
    }
}
