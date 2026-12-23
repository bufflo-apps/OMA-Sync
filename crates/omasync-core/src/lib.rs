//! OMA-Sync core: compare two folders and sync them, preview first.
//!
//! FreeFileSync-style core only, for local folders (an NFS-mounted folder
//! is just a folder here — plain file copies, no database on the share).
//!
//! Safety rules baked in here (the UI cannot bypass them):
//! - Nothing is written by comparing/planning. `plan_sync` only reads
//!   metadata. Sync runs exactly the previewed plan, after the UI shows
//!   the copy list (and, separately, the delete list) and the user
//!   confirms. Nothing runs automatically; there is no scheduling.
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
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, UNIX_EPOCH};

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
    }
}

/// A saved sync pair (bookmark): two folders + how to sync them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pair {
    pub name: String,
    pub left: String,
    pub right: String,
    #[serde(default = "default_direction")]
    pub direction: String,
    #[serde(default)]
    pub propagate_deletes: bool,
}

/// One file as it was at the last successful sync of a folder pair.
/// Comparing both sides against this is how "both sides changed"
/// (conflict) and "deleted on one side" are estimated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseEntry {
    pub size: u64,
    pub mtime_ms: i64,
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
}

struct Scan {
    entries: BTreeMap<String, SideEntry>,
    skipped_links: usize,
    errors: Vec<String>,
}

/// Recursive metadata scan of one folder. Hidden files included,
/// symlinks skipped (counted), special files reported and skipped.
fn scan(root: &Path) -> Scan {
    let mut out = Scan {
        entries: BTreeMap::new(),
        skipped_links: 0,
        errors: Vec::new(),
    };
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
            let meta = match fs::symlink_metadata(&item) {
                Ok(m) => m,
                Err(e) => {
                    out.errors
                        .push(format!("cannot stat {}: {e}", item.display()));
                    continue;
                }
            };
            if meta.file_type().is_symlink() {
                out.skipped_links += 1;
            } else if meta.is_dir() {
                out.entries.insert(
                    rel,
                    SideEntry {
                        is_dir: true,
                        size: 0,
                        mtime_ms: mtime_ms(&meta),
                    },
                );
                stack.push(item);
            } else if meta.is_file() {
                out.entries.insert(
                    rel,
                    SideEntry {
                        is_dir: false,
                        size: meta.len(),
                        mtime_ms: mtime_ms(&meta),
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
}

fn matches_baseline(side: &SideEntry, base: &BaseEntry) -> bool {
    side.size == base.size && (side.mtime_ms - base.mtime_ms).abs() <= MTIME_WINDOW_MS
}

fn same_file(l: &SideEntry, r: &SideEntry) -> bool {
    l.size == r.size && (l.mtime_ms - r.mtime_ms).abs() <= MTIME_WINDOW_MS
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

    let lscan = scan(&left_abs);
    let rscan = scan(&right_abs);
    let mut errors = lscan.errors;
    errors.extend(rscan.errors);

    let rels: BTreeSet<&String> = lscan.entries.keys().chain(rscan.entries.keys()).collect();

    let mut entries: Vec<PlanEntry> = Vec::new();
    let mut counts = Counts::default();
    let (mut copy_files, mut copy_bytes) = (0usize, 0u64);
    let (mut mkdir_count, mut delete_files, mut delete_bytes) = (0usize, 0usize, 0u64);

    for rel in rels {
        let l = lscan.entries.get(rel);
        let r = rscan.entries.get(rel);
        let base = baseline.and_then(|b| b.entries.get(rel));
        let kind = match (l, r) {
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
                if same_file(a, b) {
                    ("same", "none", "")
                } else {
                    let l_changed = base.map(|bb| !matches_baseline(a, bb));
                    let r_changed = base.map(|bb| !matches_baseline(b, bb));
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
                                } else if (a.mtime_ms - b.mtime_ms).abs() <= MTIME_WINDOW_MS {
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
        match action {
            "copy_lr" => {
                copy_files += 1;
                copy_bytes += lsize.unwrap_or(0);
            }
            "copy_rl" => {
                copy_files += 1;
                copy_bytes += rsize.unwrap_or(0);
            }
            "mkdir_left" | "mkdir_right" => mkdir_count += 1,
            "delete_left" => {
                delete_files += 1;
                delete_bytes += lsize.unwrap_or(0);
            }
            "delete_right" => {
                delete_files += 1;
                delete_bytes += rsize.unwrap_or(0);
            }
            _ => {}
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
        });
    }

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
    })
}

// ----------------------------------------------------------------- execute

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub index: usize,
    pub files_done: usize,
    pub files_total: usize,
    pub file_bytes_done: u64,
    pub file_size: u64,
    pub total_bytes_done: u64,
    pub total_bytes: u64,
    pub rel: String,
    /// copy_lr | copy_rl | mkdir_left | mkdir_right | delete_left | delete_right
    pub action: String,
    /// "working" | "done"
    pub phase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileResult {
    pub rel: String,
    pub action: String,
    /// copied | created | deleted | skipped_conflict | kept | failed
    /// | cancelled | not_started
    pub status: String,
    pub bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub direction: String,
    pub cancelled: bool,
    pub results: Vec<FileResult>,
    pub copied: usize,
    pub created: usize,
    pub deleted: usize,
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
    Done,
    Cancelled,
    Failed(String),
}

fn copy_one_file(
    src: &Path,
    final_dest: &Path,
    index: usize,
    cancel: &AtomicBool,
    on_chunk: &mut dyn FnMut(u64),
) -> CopyOne {
    let parent = match final_dest.parent() {
        Some(p) => p.to_path_buf(),
        None => return CopyOne::Failed("destination has no parent folder".into()),
    };
    if let Err(e) = fs::create_dir_all(&parent) {
        return CopyOne::Failed(format!("cannot create {}: {e}", parent.display()));
    }
    if final_dest.is_dir() {
        return CopyOne::Failed("a folder already exists where this file goes".into());
    }
    let tmp = parent.join(format!(".omasync-part-{}-{}", std::process::id(), index));
    let _ = fs::remove_file(&tmp);

    let mut input = match File::open(src) {
        Ok(f) => f,
        Err(e) => return CopyOne::Failed(format!("cannot open source: {e}")),
    };
    let mut output = match File::create(&tmp) {
        Ok(f) => f,
        Err(e) => return CopyOne::Failed(format!("cannot create temp file: {e}")),
    };
    let mut buf = vec![0u8; CHUNK];
    let mut done: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(output);
            let _ = fs::remove_file(&tmp);
            return CopyOne::Cancelled;
        }
        match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = output.write_all(&buf[..n]) {
                    drop(output);
                    let _ = fs::remove_file(&tmp);
                    return CopyOne::Failed(format!("write failed (disk full?): {e}"));
                }
                done += n as u64;
                on_chunk(done);
            }
            Err(e) => {
                drop(output);
                let _ = fs::remove_file(&tmp);
                return CopyOne::Failed(format!("read failed: {e}"));
            }
        }
    }
    stamp_from_src(src, &output);
    if let Err(e) = output.sync_data() {
        drop(output);
        let _ = fs::remove_file(&tmp);
        return CopyOne::Failed(format!("flush failed: {e}"));
    }
    drop(output);
    // Rename over the destination in one step: an existing destination
    // file is replaced only now that the new copy is complete.
    if let Err(e) = fs::rename(&tmp, final_dest) {
        let _ = fs::remove_file(&tmp);
        return CopyOne::Failed(format!("cannot move copy into place: {e}"));
    }
    CopyOne::Done
}

fn depth(rel: &str) -> usize {
    rel.matches('/').count()
}

/// Execute a previewed plan exactly as planned. Conflicts and kept
/// extras are reported, never touched. Deletions in the plan are
/// permanent (no trash) — the UI confirms that list separately.
pub fn execute(plan: &Plan, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Outcome {
    let started = Instant::now();
    let left = PathBuf::from(&plan.left);
    let right = PathBuf::from(&plan.right);

    let actionable: Vec<&PlanEntry> = plan
        .entries
        .iter()
        .filter(|e| {
            matches!(
                e.action.as_str(),
                "copy_lr"
                    | "copy_rl"
                    | "mkdir_left"
                    | "mkdir_right"
                    | "delete_left"
                    | "delete_right"
            )
        })
        .collect();
    let files_total = actionable.len();
    let total_bytes = plan.copy_bytes;

    let mut outcome = Outcome {
        direction: plan.direction.clone(),
        cancelled: false,
        results: Vec::new(),
        copied: 0,
        created: 0,
        deleted: 0,
        skipped_conflicts: 0,
        kept: 0,
        failed: 0,
        bytes_copied: 0,
        elapsed_ms: 0,
    };

    // Conflicts / kept extras first in the report; they are not touched.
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
            _ => {}
        }
    }

    // Order: create folders (shallow first), copy files, delete files,
    // delete folders (deepest first, only when empty).
    let mut mkdirs: Vec<&PlanEntry> = actionable
        .iter()
        .filter(|e| e.action.starts_with("mkdir"))
        .copied()
        .collect();
    mkdirs.sort_by_key(|e| depth(&e.rel));
    let copies: Vec<&PlanEntry> = actionable
        .iter()
        .filter(|e| e.action.starts_with("copy"))
        .copied()
        .collect();
    let mut del_files: Vec<&PlanEntry> = actionable
        .iter()
        .filter(|e| e.action.starts_with("delete") && e.kind == "file")
        .copied()
        .collect();
    del_files.sort_by(|a, b| depth(&b.rel).cmp(&depth(&a.rel)));
    let mut del_dirs: Vec<&PlanEntry> = actionable
        .iter()
        .filter(|e| e.action.starts_with("delete") && e.kind == "dir")
        .copied()
        .collect();
    del_dirs.sort_by(|a, b| depth(&b.rel).cmp(&depth(&a.rel)));
    let ordered: Vec<&PlanEntry> = mkdirs
        .into_iter()
        .chain(copies)
        .chain(del_files)
        .chain(del_dirs)
        .collect();

    let mut files_done = 0usize;
    let mut bytes_done_total: u64 = 0;

    for (index, e) in ordered.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            for rest in &ordered[index..] {
                outcome.results.push(FileResult {
                    rel: rest.rel.clone(),
                    action: rest.action.clone(),
                    status: "not_started".into(),
                    bytes: 0,
                    message: String::new(),
                });
            }
            break;
        }

        let file_size = match e.action.as_str() {
            "copy_lr" => e.left_size.unwrap_or(0),
            "copy_rl" => e.right_size.unwrap_or(0),
            _ => 0,
        };
        progress(Progress {
            index,
            files_done,
            files_total,
            file_bytes_done: 0,
            file_size,
            total_bytes_done: bytes_done_total,
            total_bytes,
            rel: e.rel.clone(),
            action: e.action.clone(),
            phase: "working".into(),
        });

        let (status, bytes, message): (&str, u64, String) = match e.action.as_str() {
            "mkdir_right" | "mkdir_left" => {
                let root = if e.action == "mkdir_right" {
                    &right
                } else {
                    &left
                };
                match fs::create_dir_all(root.join(&e.rel)) {
                    Ok(()) => ("created", 0, String::new()),
                    Err(err) => ("failed", 0, format!("cannot create folder: {err}")),
                }
            }
            "copy_lr" | "copy_rl" => {
                let (src_root, dst_root) = if e.action == "copy_lr" {
                    (&left, &right)
                } else {
                    (&right, &left)
                };
                let src = src_root.join(&e.rel);
                let dst = dst_root.join(&e.rel);
                let base = bytes_done_total;
                let result = copy_one_file(&src, &dst, index, cancel, &mut |done| {
                    progress(Progress {
                        index,
                        files_done,
                        files_total,
                        file_bytes_done: done,
                        file_size,
                        total_bytes_done: base + done,
                        total_bytes,
                        rel: e.rel.clone(),
                        action: e.action.clone(),
                        phase: "working".into(),
                    });
                });
                match result {
                    CopyOne::Done => {
                        bytes_done_total += file_size;
                        ("copied", file_size, String::new())
                    }
                    CopyOne::Cancelled => {
                        outcome.cancelled = true;
                        ("cancelled", 0, String::new())
                    }
                    CopyOne::Failed(msg) => ("failed", 0, msg),
                }
            }
            "delete_left" | "delete_right" => {
                let root = if e.action == "delete_left" {
                    &left
                } else {
                    &right
                };
                let target = root.join(&e.rel);
                // The rel path came from our own scan; still refuse
                // anything that would escape the sync root.
                if !target.starts_with(root) {
                    ("failed", 0, "refused: path escapes the sync folder".into())
                } else if e.kind == "dir" {
                    match fs::remove_dir(&target) {
                        Ok(()) => ("deleted", 0, String::new()),
                        Err(err) => (
                            "failed",
                            0,
                            format!("folder kept (not empty or busy): {err}"),
                        ),
                    }
                } else {
                    match fs::remove_file(&target) {
                        Ok(()) => (
                            "deleted",
                            if e.action == "delete_left" {
                                e.left_size.unwrap_or(0)
                            } else {
                                e.right_size.unwrap_or(0)
                            },
                            String::new(),
                        ),
                        Err(err) => ("failed", 0, format!("cannot delete: {err}")),
                    }
                }
            }
            _ => ("failed", 0, "unknown action".into()),
        };

        match status {
            "copied" => {
                outcome.copied += 1;
                outcome.bytes_copied += bytes;
            }
            "created" => outcome.created += 1,
            "deleted" => outcome.deleted += 1,
            "failed" => outcome.failed += 1,
            _ => {}
        }
        outcome.results.push(FileResult {
            rel: e.rel.clone(),
            action: e.action.clone(),
            status: status.into(),
            bytes,
            message,
        });
        files_done += 1;
        progress(Progress {
            index,
            files_done,
            files_total,
            file_bytes_done: file_size,
            file_size,
            total_bytes_done: bytes_done_total,
            total_bytes,
            rel: e.rel.clone(),
            action: e.action.clone(),
            phase: "done".into(),
        });

        if outcome.cancelled {
            for rest in &ordered[index + 1..] {
                outcome.results.push(FileResult {
                    rel: rest.rel.clone(),
                    action: rest.action.clone(),
                    status: "not_started".into(),
                    bytes: 0,
                    message: String::new(),
                });
            }
            break;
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
                        },
                    );
                }
            }
            "copy_lr" if status.get(e.rel.as_str()) == Some(&"copied") => {
                if let (Some(size), Some(mtime)) = (e.left_size, e.left_mtime_ms) {
                    entries.insert(
                        e.rel.clone(),
                        BaseEntry {
                            size,
                            mtime_ms: mtime,
                        },
                    );
                }
            }
            "copy_rl" if status.get(e.rel.as_str()) == Some(&"copied") => {
                if let (Some(size), Some(mtime)) = (e.right_size, e.right_mtime_ms) {
                    entries.insert(
                        e.rel.clone(),
                        BaseEntry {
                            size,
                            mtime_ms: mtime,
                        },
                    );
                }
            }
            "delete_left" | "delete_right" if status.get(e.rel.as_str()) == Some(&"deleted") => {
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
