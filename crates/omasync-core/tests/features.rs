use omasync_core::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "omasync-feat-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn write(path: &Path, content: &[u8], mtime_secs: u64) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(path, content).unwrap();
    let f = File::options().write(true).open(path).unwrap();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_secs);
    f.set_times(FileTimes::new().set_modified(t)).unwrap();
}
fn dirs(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = tmpdir(tag);
    let (l, r) = (base.join("left"), base.join("right"));
    fs::create_dir_all(&l).unwrap();
    fs::create_dir_all(&r).unwrap();
    (base, l, r)
}
fn plan_opt(l: &Path, r: &Path, dir: &str, del: bool, opt: &SyncOptions) -> Plan {
    plan_sync_with_options(
        l.to_str().unwrap(),
        r.to_str().unwrap(),
        dir,
        del,
        None,
        opt,
    )
    .unwrap()
}
fn entry<'a>(p: &'a Plan, rel: &str) -> &'a PlanEntry {
    p.entries.iter().find(|e| e.rel == rel).unwrap_or_else(|| {
        panic!(
            "no {rel} in {:?}",
            p.entries.iter().map(|e| &e.rel).collect::<Vec<_>>()
        )
    })
}
fn run(p: &Plan) -> Outcome {
    let cancel = Arc::new(AtomicBool::new(false));
    execute_with_options(p, &p.options, &cancel, &|_| {})
}

#[test]
fn sha256_known_vectors_and_glob() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    assert!(glob_match("*.tmp", "a/b/c.tmp"));
    assert!(glob_match("node_modules", "x/node_modules/pkg/index.js"));
    assert!(glob_match("build/*", "build/out.bin"));
    assert!(!glob_match("*.tmp", "a/b.txt"));
}

#[test]
fn filters_exclude_and_preview_counts() {
    let (base, l, r) = dirs("filter");
    write(&l.join("keep.txt"), b"k", 1_700_000_000);
    write(&l.join("skip.tmp"), b"s", 1_700_000_000);
    write(&l.join("node_modules/pkg.js"), b"n", 1_700_000_000);
    write(&l.join(".hidden"), b"h", 1_700_000_000);
    write(&l.join("big.bin"), &vec![1u8; 5000], 1_700_000_000);
    let mut opt = SyncOptions::default();
    opt.exclude_patterns = vec!["*.tmp".into()];
    opt.exclude_dirs = vec!["node_modules".into()];
    opt.include_hidden = false;
    opt.max_size_bytes = 1000;
    let p = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p, "keep.txt").action, "copy_lr");
    assert!(p.entries.iter().all(|e| e.rel == "keep.txt"));
    assert!(p.excluded_count >= 4, "excluded {}", p.excluded_count);
    let out = run(&p);
    assert_eq!(out.copied, 1);
    assert!(r.join("keep.txt").exists() && !r.join("skip.tmp").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn hash_compare_content_wins_over_time() {
    let _g = ENV_LOCK.lock().unwrap();
    let (base, l, r) = dirs("hash");
    std::env::set_var("OMASYNC_HASH_CACHE", base.join("hash-cache.json"));
    // Same content, very different mtime -> same with hash.
    write(&l.join("same.txt"), b"identical", 1_700_000_000);
    write(&r.join("same.txt"), b"identical", 1_600_000_000);
    // Same size+mtime, different content -> different with hash.
    write(&l.join("diff.txt"), b"AAAA", 1_700_000_000);
    write(&r.join("diff.txt"), b"BBBB", 1_700_000_000);
    let mut opt = SyncOptions::default();
    opt.hash_compare = true;
    let p = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p, "same.txt").category, "same");
    assert_eq!(entry(&p, "diff.txt").category, "different");
    assert!(entry(&p, "diff.txt").left_hash.is_some());
    assert!(base.join("hash-cache.json").exists(), "hash cache written");
    // Second plan uses cache and agrees.
    let p2 = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p2, "same.txt").category, "same");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn selection_only_selected_sync() {
    let (base, l, r) = dirs("select");
    write(&l.join("a.txt"), b"a", 1_700_000_000);
    write(&l.join("b.txt"), b"b", 1_700_000_000);
    write(&l.join("c.txt"), b"c", 1_700_000_000);
    let mut p = plan_opt(&l, &r, "lr", false, &SyncOptions::default());
    set_selection(
        &mut p,
        &BTreeSet::from(["a.txt".to_string(), "c.txt".to_string()]),
    );
    assert_eq!(p.copy_files, 2);
    let out = run(&p);
    assert_eq!(out.copied, 2);
    assert_eq!(out.skipped_selected, 1);
    assert!(r.join("a.txt").exists() && !r.join("b.txt").exists() && r.join("c.txt").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn trash_delete_and_version_backup_on_overwrite() {
    let _g = ENV_LOCK.lock().unwrap();
    let (base, l, r) = dirs("trash");
    let trash = base.join("Trash");
    std::env::set_var("OMASYNC_TRASH_DIR", &trash);
    write(&l.join("doc.txt"), b"new version", 1_700_100_000);
    write(&r.join("doc.txt"), b"old version", 1_700_000_000);
    write(&r.join("extra.txt"), b"extra", 1_700_000_000);
    let mut opt = SyncOptions::default();
    opt.delete_mode = "trash".into();
    opt.backup_versions = true;
    let p = plan_opt(&l, &r, "lr", true, &opt);
    let out = run(&p);
    assert_eq!(out.failed, 0, "{:?}", out.results);
    assert_eq!(out.trashed, 1);
    assert!(!r.join("extra.txt").exists());
    assert!(trash.join("files/extra.txt").exists(), "in trash");
    assert!(trash.join("info/extra.txt.trashinfo").exists());
    // Overwritten old version kept under .omasync-versions
    let versions = r.join(".omasync-versions/doc.txt");
    let saved: Vec<_> = fs::read_dir(&versions).unwrap().collect();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        fs::read_to_string(r.join("doc.txt")).unwrap(),
        "new version"
    );
    // Versions folder is excluded from the next compare.
    let p2 = plan_opt(&l, &r, "lr", true, &opt);
    assert!(p2
        .entries
        .iter()
        .all(|e| !e.rel.starts_with(".omasync-versions")));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn conflict_resolve_keep_both_and_rule() {
    let (base, l, r) = dirs("conflict2");
    write(&l.join("x.txt"), b"left-content", 1_700_000_000);
    write(&r.join("x.txt"), b"right-content-longer", 1_700_000_000);
    let mut p = plan_opt(&l, &r, "both", false, &SyncOptions::default());
    assert_eq!(entry(&p, "x.txt").category, "conflict");
    let choices = BTreeMap::from([("x.txt".to_string(), "keep_both".to_string())]);
    assert_eq!(resolve_conflicts(&mut p, &choices), 1);
    assert_eq!(entry(&p, "x.txt").action, "keep_both");
    let out = run(&p);
    assert_eq!(out.failed, 0, "{:?}", out.results);
    // Originals untouched, dated copies on both sides.
    assert_eq!(fs::read_to_string(l.join("x.txt")).unwrap(), "left-content");
    assert_eq!(
        fs::read_to_string(r.join("x.txt")).unwrap(),
        "right-content-longer"
    );
    let left_names: Vec<String> = fs::read_dir(&l)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        left_names.iter().any(|n| n.contains("oma-conflict-right")),
        "{left_names:?}"
    );
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn concurrency_actually_parallel_with_per_file_progress() {
    let (base, l, r) = dirs("parallel");
    for i in 0..8 {
        write(
            &l.join(format!("f{i}.bin")),
            &vec![i as u8; 2_000_000],
            1_700_000_000,
        );
    }
    let mut opt = SyncOptions::default();
    opt.concurrency = 4;
    opt.hash_verify = false;
    opt.backup_versions = false;
    let p = plan_opt(&l, &r, "lr", false, &opt);
    let max_active = Arc::new(AtomicUsize::new(0));
    let rows = Arc::new(Mutex::new(BTreeSet::new()));
    let cancel = Arc::new(AtomicBool::new(false));
    let (ma, rw) = (max_active.clone(), rows.clone());
    let out = execute_with_options(&p, &p.options, &cancel, &move |prog: Progress| {
        ma.fetch_max(prog.active, Ordering::Relaxed);
        assert!(prog.concurrency == 4);
        rw.lock().unwrap().insert(prog.rel.clone());
    });
    assert_eq!(out.copied, 8);
    assert_eq!(out.failed, 0);
    let max = max_active.load(Ordering::Relaxed);
    assert!(max >= 2 && max <= 4, "max active {max}");
    assert_eq!(rows.lock().unwrap().len(), 8, "per-file progress rows");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn mirror_update_move_custom_modes() {
    let _g = ENV_LOCK.lock().unwrap();
    let (base, l, r) = dirs("modes");
    std::env::set_var("OMASYNC_TRASH_DIR", base.join("Trash"));
    write(&l.join("a.txt"), b"a", 1_700_000_000);
    write(&r.join("extra.txt"), b"e", 1_700_000_000);
    // Mirror deletes extras even without propagate switch.
    let mut opt = SyncOptions::default();
    opt.sync_mode = "mirror".into();
    let p = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p, "extra.txt").action, "delete_right");
    // Update never overwrites newer destination.
    write(&l.join("doc.txt"), b"old-left", 1_600_000_000);
    write(&r.join("doc.txt"), b"new-right", 1_700_000_000);
    opt.sync_mode = "update".into();
    let p = plan_opt(&l, &r, "lr", true, &opt);
    assert_eq!(entry(&p, "doc.txt").action, "keep");
    assert_eq!(entry(&p, "extra.txt").action, "keep");
    // Move copies then removes source.
    opt.sync_mode = "move".into();
    let p = plan_opt(&l, &r, "lr", false, &opt);
    let out = run(&p);
    assert!(out.moved >= 1, "{:?}", out.results);
    assert!(!l.join("a.txt").exists() && r.join("a.txt").exists());
    // Custom: left-only = keep.
    write(&l.join("only.txt"), b"o", 1_700_000_000);
    opt.sync_mode = "custom".into();
    opt.custom_left_only = "keep".into();
    let p = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p, "only.txt").action, "keep");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn delete_threshold_blocks_until_confirmed() {
    let _g = ENV_LOCK.lock().unwrap();
    let (base, l, r) = dirs("threshold");
    std::env::set_var("OMASYNC_TRASH_DIR", base.join("Trash"));
    for i in 0..3 {
        write(&r.join(format!("x{i}.txt")), b"x", 1_700_000_000);
    }
    write(&l.join("keep.txt"), b"k", 1_700_000_000);
    let mut opt = SyncOptions::default();
    opt.delete_threshold_count = 2;
    let p = plan_opt(&l, &r, "lr", true, &opt);
    assert!(p.threshold_exceeded);
    let out = run(&p);
    assert_eq!(out.deleted, 0);
    assert!(r.join("x0.txt").exists());
    // Confirmed: deletions proceed (to trash).
    opt.threshold_confirmed = true;
    let p = plan_opt(&l, &r, "lr", true, &opt);
    assert!(!p.threshold_exceeded);
    let out = run(&p);
    assert_eq!(out.trashed, 3);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn export_history_cli_schedule() {
    let (base, l, r) = dirs("export");
    write(&l.join("a,b.txt"), b"a", 1_700_000_000);
    let p = plan_opt(&l, &r, "lr", false, &SyncOptions::default());
    let csv = export_plan(&p, "csv");
    assert!(csv.contains("\"a,b.txt\""), "{csv}");
    assert!(export_plan(&p, "json").contains("\"copy_files\""));
    assert!(export_plan(&p, "html").contains("<table"));
    let out = run(&p);
    let mut store = Store::default();
    append_history(&mut store, make_history("docs", &p, &out));
    assert_eq!(store.history.len(), 1);
    assert!(export_history(&store.history, "csv").contains("docs"));
    let path = write_export(
        &base.join("dl"),
        "omasync-history",
        "csv",
        &export_history(&store.history, "csv"),
    )
    .unwrap();
    assert!(path.exists());
    // CLI parsing
    let cmd = parse_cli(&[
        "--pair".into(),
        "docs".into(),
        "--sync".into(),
        "--concurrency".into(),
        "8".into(),
    ])
    .unwrap()
    .unwrap();
    assert!(cmd.sync && cmd.pair == "docs" && cmd.concurrency == 8);
    assert!(parse_cli(&["--bogus".into()]).is_none());
    assert!(parse_cli(&["--left".into(), "/a".into()]).unwrap().is_err());
    // Schedule due
    let mut pair = Pair {
        name: "x".into(),
        schedule_minutes: 60,
        ..Default::default()
    };
    assert!(pair_due(&pair, 10_000_000));
    pair.last_run_ms = 10_000_000;
    assert!(!pair_due(&pair, 10_000_000 + 30 * 60_000));
    assert!(pair_due(&pair, 10_000_000 + 61 * 60_000));
    fs::remove_dir_all(base).unwrap();
}

#[cfg(unix)]
#[test]
fn symlink_copy_link_and_case_only_conflict() {
    let (base, l, r) = dirs("links");
    write(&l.join("real.txt"), b"real", 1_700_000_000);
    std::os::unix::fs::symlink("real.txt", l.join("link.txt")).unwrap();
    let mut opt = SyncOptions::default();
    opt.symlink_mode = "copy_link".into();
    let p = plan_opt(&l, &r, "lr", false, &opt);
    assert_eq!(entry(&p, "link.txt").kind, "link");
    let out = run(&p);
    assert_eq!(out.failed, 0, "{:?}", out.results);
    assert_eq!(
        fs::read_link(r.join("link.txt")).unwrap().to_string_lossy(),
        "real.txt"
    );
    // Case-only clash
    write(&l.join("Foo.txt"), b"1", 1_700_000_000);
    write(&r.join("foo.txt"), b"2", 1_700_000_000);
    let p = plan_opt(&l, &r, "both", false, &SyncOptions::default());
    assert_eq!(entry(&p, "Foo.txt").reason, "case_only");
    assert_eq!(entry(&p, "foo.txt").category, "conflict");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn resume_from_partial_temp_and_verify_after() {
    let (base, l, r) = dirs("resume");
    let data = vec![7u8; 300_000];
    write(&l.join("big.bin"), &data, 1_700_000_000);
    // Simulate an interrupted copy: partial temp in destination.
    let tag = &sha256_hex("big.bin".as_bytes())[..16];
    fs::write(r.join(format!(".omasync-part-{tag}")), &data[..100_000]).unwrap();
    let p = plan_opt(&l, &r, "lr", false, &SyncOptions::default());
    assert!(p
        .entries
        .iter()
        .all(|e| !e.rel.starts_with(".omasync-part")));
    let out = run(&p);
    assert_eq!(out.copied, 1);
    assert_eq!(fs::read(r.join("big.bin")).unwrap(), data);
    assert_eq!(out.remaining_actions, 0, "verify-after clean");
    assert!(out.verified >= 1);
    fs::remove_dir_all(base).unwrap();
}
