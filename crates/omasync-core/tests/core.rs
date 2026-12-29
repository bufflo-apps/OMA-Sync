use omasync_core::*;
use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "omasync-test-{}-{}-{}",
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

fn write(path: &Path, content: &str, mtime_secs: u64) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
    let f = File::options().write(true).open(path).unwrap();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_secs);
    f.set_times(FileTimes::new().set_modified(t)).unwrap();
}

fn pair_dirs(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = tmpdir(tag);
    let left = base.join("left");
    let right = base.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    (base, left, right)
}

fn plan(l: &Path, r: &Path, dir: &str, del: bool, base: Option<&Baseline>) -> Plan {
    plan_sync(l.to_str().unwrap(), r.to_str().unwrap(), dir, del, base).unwrap()
}

fn entry<'a>(p: &'a Plan, rel: &str) -> &'a PlanEntry {
    p.entries.iter().find(|e| e.rel == rel).unwrap()
}

#[test]
fn compare_categories_counts_and_sizes() {
    let (base, l, r) = pair_dirs("compare");
    write(&l.join("same.txt"), "hello", 1_700_000_000);
    write(&r.join("same.txt"), "hello", 1_700_000_001); // within 2 s
    write(&l.join("only-left.txt"), "abc", 1_700_000_000);
    write(&r.join("sub/only-right.txt"), "abcdef", 1_700_000_000);
    write(&l.join("diff.txt"), "newer-left-content", 1_700_100_000);
    write(&r.join("diff.txt"), "old", 1_700_000_000);

    let p = plan(&l, &r, "both", false, None);
    assert_eq!(entry(&p, "same.txt").category, "same");
    assert_eq!(entry(&p, "only-left.txt").category, "left_only");
    assert_eq!(entry(&p, "sub/only-right.txt").category, "right_only");
    assert_eq!(entry(&p, "diff.txt").category, "different");
    assert_eq!(entry(&p, "diff.txt").action, "copy_lr"); // left newer
    assert_eq!(p.counts.same, 1);
    assert_eq!(p.counts.left_only, 1);
    assert_eq!(p.counts.right_only, 2); // sub/ dir + the file
    assert_eq!(p.counts.different, 1);
    assert_eq!(p.counts.left_only_bytes, 3);
    assert_eq!(p.counts.right_only_bytes, 6);
    // Planning writes nothing.
    assert!(!r.join("only-left.txt").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn one_way_sync_copies_and_keeps_extras_by_default() {
    let (base, l, r) = pair_dirs("oneway");
    write(&l.join("a.txt"), "aaa", 1_700_000_000);
    write(&l.join("dir/b.txt"), "bbb", 1_700_000_000);
    write(&r.join("extra.txt"), "keep me", 1_700_000_000);
    write(&r.join("a.txt"), "old", 1_600_000_000);

    let p = plan(&l, &r, "lr", false, None);
    assert_eq!(p.delete_files, 0);
    assert_eq!(entry(&p, "extra.txt").action, "keep");

    let cancel = AtomicBool::new(false);
    let mut events = 0;
    let out = execute(&p, &cancel, &mut |_| events += 1);
    assert!(events > 0);
    assert_eq!(out.copied, 2);
    assert_eq!(out.failed, 0);
    assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "aaa");
    assert_eq!(fs::read_to_string(r.join("dir/b.txt")).unwrap(), "bbb");
    assert_eq!(fs::read_to_string(r.join("extra.txt")).unwrap(), "keep me");

    // Second compare: copied files are now same (mtime preserved).
    let p2 = plan(&l, &r, "lr", false, None);
    assert_eq!(entry(&p2, "a.txt").category, "same");
    assert_eq!(entry(&p2, "dir/b.txt").category, "same");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn delete_propagation_only_when_switched_on() {
    let (base, l, r) = pair_dirs("delete");
    write(&l.join("a.txt"), "aaa", 1_700_000_000);
    write(&r.join("extra.txt"), "gone", 1_700_000_000);
    write(&r.join("old-dir/x.txt"), "gone too", 1_700_000_000);

    let p = plan(&l, &r, "lr", true, None);
    assert_eq!(entry(&p, "extra.txt").action, "delete_right");
    assert_eq!(p.delete_files, 3); // extra.txt, old-dir/x.txt, old-dir
    assert_eq!(p.delete_bytes, 4 + 8);

    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    assert_eq!(out.deleted, 3);
    assert!(!r.join("extra.txt").exists());
    assert!(!r.join("old-dir").exists());
    assert!(r.join("a.txt").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn two_way_newest_wins_both_directions() {
    let (base, l, r) = pair_dirs("twoway");
    write(&l.join("left-newer.txt"), "L", 1_700_100_000);
    write(&r.join("left-newer.txt"), "old-right", 1_700_000_000);
    write(&l.join("right-newer.txt"), "old-left", 1_700_000_000);
    write(&r.join("right-newer.txt"), "R", 1_700_100_000);
    write(&l.join("only-left.txt"), "ol", 1_700_000_000);
    write(&r.join("only-right.txt"), "or", 1_700_000_000);

    let p = plan(&l, &r, "both", false, None);
    assert_eq!(entry(&p, "left-newer.txt").action, "copy_lr");
    assert_eq!(entry(&p, "right-newer.txt").action, "copy_rl");
    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    assert_eq!(out.failed, 0);
    assert_eq!(fs::read_to_string(r.join("left-newer.txt")).unwrap(), "L");
    assert_eq!(fs::read_to_string(l.join("right-newer.txt")).unwrap(), "R");
    assert!(r.join("only-left.txt").exists());
    assert!(l.join("only-right.txt").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn both_changed_since_last_sync_is_conflict_and_skipped() {
    let (base, l, r) = pair_dirs("conflict");
    write(&l.join("doc.txt"), "v1", 1_700_000_000);
    write(&r.join("doc.txt"), "v1", 1_700_000_000);
    // First sync establishes the baseline.
    let p = plan(&l, &r, "both", false, None);
    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    let baseline = update_baseline(None, &p, &out);
    assert!(baseline.entries.contains_key("doc.txt"));

    // Both sides edit afterwards.
    write(&l.join("doc.txt"), "left edit longer", 1_700_100_000);
    write(&r.join("doc.txt"), "right edit", 1_700_200_000);
    let p2 = plan(&l, &r, "both", false, Some(&baseline));
    assert_eq!(entry(&p2, "doc.txt").category, "conflict");
    assert_eq!(entry(&p2, "doc.txt").action, "skip_conflict");
    assert_eq!(entry(&p2, "doc.txt").reason, "both_changed");
    assert_eq!(p2.copy_files, 0);

    let out2 = execute(&p2, &cancel, &mut |_| {});
    assert_eq!(out2.skipped_conflicts, 1);
    assert_eq!(out2.copied, 0);
    // Neither side was overwritten.
    assert_eq!(
        fs::read_to_string(l.join("doc.txt")).unwrap(),
        "left edit longer"
    );
    assert_eq!(fs::read_to_string(r.join("doc.txt")).unwrap(), "right edit");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn one_side_changed_since_last_sync_copies_that_side() {
    let (base, l, r) = pair_dirs("onechanged");
    write(&l.join("doc.txt"), "v1", 1_700_000_000);
    write(&r.join("doc.txt"), "v1", 1_700_000_000);
    let p = plan(&l, &r, "both", false, None);
    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    let baseline = update_baseline(None, &p, &out);

    // Only the right side edits (even with an older-looking mtime,
    // the baseline says the right side is the one that changed).
    write(&r.join("doc.txt"), "v2 right", 1_699_000_000);
    let p2 = plan(&l, &r, "both", false, Some(&baseline));
    assert_eq!(entry(&p2, "doc.txt").action, "copy_rl");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn deletion_on_one_side_kept_unless_propagation_on() {
    let (base, l, r) = pair_dirs("deleted");
    write(&l.join("doc.txt"), "v1", 1_700_000_000);
    write(&r.join("doc.txt"), "v1", 1_700_000_000);
    let p = plan(&l, &r, "both", false, None);
    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    let baseline = update_baseline(None, &p, &out);

    fs::remove_file(r.join("doc.txt")).unwrap();
    // Propagation off: kept on the left, not resurrected on the right.
    let p2 = plan(&l, &r, "both", false, Some(&baseline));
    assert_eq!(entry(&p2, "doc.txt").action, "keep");
    assert_eq!(entry(&p2, "doc.txt").reason, "deleted_right_kept");
    // Propagation on: planned as a deletion of the left copy.
    let p3 = plan(&l, &r, "both", true, Some(&baseline));
    assert_eq!(entry(&p3, "doc.txt").action, "delete_left");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn same_time_different_size_without_baseline_is_conflict() {
    let (base, l, r) = pair_dirs("sametime");
    write(&l.join("x.bin"), "12345", 1_700_000_000);
    write(&r.join("x.bin"), "123456789", 1_700_000_000);
    let p = plan(&l, &r, "both", false, None);
    assert_eq!(entry(&p, "x.bin").category, "conflict");
    assert_eq!(entry(&p, "x.bin").reason, "same_time_diff_size");
    // One-way mode has a clear source, so it copies.
    let p2 = plan(&l, &r, "lr", false, None);
    assert_eq!(entry(&p2, "x.bin").action, "copy_lr");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn type_mismatch_is_conflict() {
    let (base, l, r) = pair_dirs("mismatch");
    write(&l.join("thing"), "file", 1_700_000_000);
    fs::create_dir_all(r.join("thing")).unwrap();
    let p = plan(&l, &r, "both", true, None);
    assert_eq!(entry(&p, "thing").category, "conflict");
    assert_eq!(entry(&p, "thing").reason, "type_mismatch");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn empty_folder_syncs_and_cancel_stops_everything() {
    let (base, l, r) = pair_dirs("emptycancel");
    fs::create_dir_all(l.join("empty-dir")).unwrap();
    write(&l.join("a.txt"), "aaa", 1_700_000_000);
    let p = plan(&l, &r, "lr", false, None);
    assert_eq!(entry(&p, "empty-dir").action, "mkdir_right");

    // Cancel already set: nothing is copied or created.
    let cancel = AtomicBool::new(true);
    let out = execute(&p, &cancel, &mut |_| {});
    assert!(out.cancelled);
    assert_eq!(out.copied, 0);
    assert!(!r.join("a.txt").exists());
    assert!(!r.join("empty-dir").exists());

    let cancel = AtomicBool::new(false);
    let out = execute(&p, &cancel, &mut |_| {});
    assert_eq!(out.failed, 0);
    assert!(r.join("empty-dir").is_dir());
    assert!(r.join("a.txt").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn same_folder_and_inside_itself_refused() {
    let (base, l, _r) = pair_dirs("refuse");
    assert!(plan_sync(
        l.to_str().unwrap(),
        l.to_str().unwrap(),
        "both",
        false,
        None
    )
    .is_err());
    let inner = l.join("inner");
    fs::create_dir_all(&inner).unwrap();
    assert!(plan_sync(
        l.to_str().unwrap(),
        inner.to_str().unwrap(),
        "lr",
        false,
        None
    )
    .is_err());
    assert!(plan_sync(
        l.to_str().unwrap(),
        base.join("missing").to_str().unwrap(),
        "lr",
        false,
        None
    )
    .is_err());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn settings_defaults_and_store_roundtrip() {
    let mut s = Settings::default();
    assert_eq!(s.theme, "caramel");
    assert_eq!(s.language, "en");
    assert!(!s.propagate_deletes);
    s.direction = "bogus".into();
    s.normalize();
    assert_eq!(s.direction, "both");

    let dir = tmpdir("store");
    let mut store = Store::default();
    store.pairs.push(Pair {
        name: "docs".into(),
        left: "/a".into(),
        right: "/b".into(),
        direction: "lr".into(),
        propagate_deletes: false,
        ..Default::default()
    });
    save_store(&dir, &store).unwrap();
    let loaded = load_store(&dir);
    assert_eq!(loaded.pairs.len(), 1);
    assert_eq!(loaded.pairs[0].name, "docs");
    fs::remove_dir_all(dir).unwrap();
}
