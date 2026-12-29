# OMA-Sync

Folder compare and sync for Linux — in the spirit of FreeFileSync.
Part of OneMoreApp (OMA). Syncs **local folders with each other**,
including a mounted NFS folder (plain file copies only — no database
is opened on the share). Remote (SSH/FTP/rclone) sync is intentionally
not included; use OMA-Commander for that.

## What's in v3

Everything from the improvement list except remote sync:

- **Filters** (per pair): exclude/include patterns (`*.tmp`),
  exclude folders (`.git`, `node_modules`), min/max size,
  recent-days only, hidden on/off. Compare shows how many items the
  filter excluded and their size.
- **Compare accuracy**: size + modified time with configurable
  tolerance, optional **SHA-256 hash compare** with a hash cache
  (`~/.config/omasync/hash-cache.json`), permission compare,
  symlinks skip / follow / copy-link-itself, case-only name clash
  detection, both sides scanned in parallel.
- **Per-file selection**: checkbox per planned action, Shift range,
  select all / none / invert, sort by name/size/date/status, tree
  indent, virtual list for huge results, right-click open / reveal /
  copy path / add to exclude filter, recent folders.
- **Sync modes**: standard, mirror (exact, deletes extras),
  update (never overwrite newer), move (copy then remove source),
  custom action per category. Directions: Left → Right,
  Right → Left, Both ways (newest wins). Preview first; changing
  anything marks the preview stale.
- **Conflicts**: rule skip / left / right / newest / largest /
  keep-both, plus per-file choice on each conflict row and a
  side-by-side preview (text + SHA-256). Keep-both writes dated
  `*.oma-conflict-*` copies on both sides; originals stay.
- **Safe deletion**: deletions off by default, separate delete-list
  confirmation. Deletion goes to **trash** (default), a **version
  folder**, or permanent. A delete count/bytes threshold stops the
  run until confirmed. Overwritten files are backed up to
  `.omasync-versions/` (keep N versions) before copying.
- **Concurrent copies 1/2/4/8/16**: every active file gets its own
  row with graph, %, speed, ETA and elapsed, plus overall progress.
  Speed limit, resume of interrupted copies, hardlink option,
  hash verification after copy, re-compare verify-after, automatic
  retry of failed items once plus a Retry button.
- **Automatic runs** (only for pairs you mark): folder watch
  polling, schedule every N minutes or daily HH:MM, auto-sync
  switch per pair, sync all saved pairs, autostart at login,
  desktop notification when done. Automatic runs never permanently
  delete (downgraded to trash).
- **Command line**: `omasync --list-pairs`,
  `omasync --pair NAME --sync`, `omasync --left DIR --right DIR
  --direction lr --compare|--sync --delete --hash --concurrency 8`.
  Compare is the default and writes nothing.
- **Records**: sync history with per-file results, `sync.log`,
  export compare/history as CSV / JSON / HTML to Downloads.
- Saved pairs store folders, direction, all options, watch/schedule
  and last run status. Old `state.json` loads with defaults.
- 10 themes (Cafe Caramel default), English default / Korean saved,
  `omasync-v3 · v0.3.0` in the bottom corner, studio json included.

## Notes

- Settings, pairs, last-sync baselines and history live in
  `~/.config/omasync/state.json`. The baseline is what makes
  "changed on both sides" conflict detection possible.
- Syncing a folder with itself, or with a folder inside itself, is
  refused. Very large trees stop at 500,000 items with a message.
- Copies go to a temp file first and rename into place; permissions
  and modified times are preserved. A cancelled copy can resume
  from the partial temp file next time.

## Build

```sh
./build-appimage.sh --install-deps --install
```

Environment baseline: Xubuntu 24.04 KDE X11 first, Arch in KVM next.

## Checks

1. Compare two folders: counts, filter excluded count, selection
   checkboxes and conflict rows look right.
2. Uncheck one planned copy, Sync: only the checked files copy.
3. Edit the same file on both sides, Compare: pick Left / Right /
   Keep both on the conflict row (or Preview), Sync.
4. Delete propagation ON: delete list is separate; files land in
   the trash, overwritten versions in `.omasync-versions/`.
5. Copy many files with concurrency 4: four rows with graphs,
   speed and ETA move at once.
6. Mark a pair Watch + Auto-sync, enable folder watch in
   Auto/records, change a file: it syncs by itself.
7. `omasync --pair NAME --compare` prints the plan and writes
   nothing; `--sync` runs it.
8. History shows the runs; CSV/JSON/HTML export lands in Downloads.
