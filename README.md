# OMA-Sync

Folder compare and sync for Linux — core only, in the spirit of
FreeFileSync. Part of OneMoreApp (OMA). Separate from Commander
Rclone (remote compare): this one syncs **local folders with each
other**, including a mounted NFS folder (plain file copies only —
no database is opened on the share).

## What's in v1

- **Left / right folder** pickers (type, browse with kdialog/zenity,
  open, swap ⇄). **Saved sync pairs** (bookmarks): name + both
  folders + direction + delete-propagation switch; picking a pair
  fills everything in. Nothing syncs by itself.
- **Compare** (button only): recursive compare by relative path +
  size + modified time (within 2 s counts as same). Summary cards
  and lists for **same / left only / right only / different /
  conflict** with counts and sizes, filter tabs and search. Hidden
  files included; symlinks skipped and counted; empty folders are
  compared and created. Comparing writes nothing.
- **Direction**: Left → Right, Right → Left, or **Both ways**
  (newest wins). Changing folders/options after a compare marks the
  preview stale — Sync stays disabled until you Compare again.
- **Preview before sync**: the Sync button opens a preview of the
  exact planned copies. Sync runs only that previewed plan.
- **Conflicts are skipped by default, never overwritten**: a file
  changed on **both sides since the last sync** (estimated against
  the stored last-sync record of that folder pair), a destination
  edited since the last sync in one-way mode, a file-vs-folder type
  mismatch, or — on a first two-way sync with no record yet —
  different sizes with near-identical times, where newest-wins
  cannot tell. Conflicts are shown in the list and in the result.
- **Deletions are off by default.** The *Propagate deletions*
  switch (default off) is the only way deletions are even planned:
  extra files on the destination side (one-way) or files deleted on
  one side since the last sync (both ways). Even then, the preview
  shows the **delete list separately** and Sync stays disabled
  until you tick "I checked the delete list above". Deletions are
  permanent (no trash) and say so.
- **Progress status window**: overall % + bar, current-file % + bar,
  files done/total, copied/total size, speed, remaining time,
  elapsed, and **Cancel** (a cancelled copy never leaves a
  half-written file — copies go to a temp file first and rename
  into place; permissions and modified times are preserved).
  Completion/failure is reported in a result window and toast;
  it never ends silently. After a sync, press Compare again to
  verify — there is no automatic re-compare, no scheduling, and
  no automatic sync of any kind.
- Pastel caramel two-folder ⇄ icon (no face-like elements), Cafe
  Caramel theme default + 10 themes (Black, Dark Green, Navy,
  Dark Gray, Cafe Caramel, Light Gray, Slate Blue, Beige Pink,
  Lavender, Clean White), English default / Korean saved, name in
  the title bar only, File/Edit/Tools/Help menu, `omasync-v2 ·
  v0.2.0` in the bottom corner, studio json included.

## Notes

- The last-sync record (baseline) is kept per folder pair in
  `~/.config/omasync/state.json`, together with settings and saved
  pairs. It is what makes "changed on both sides" and "deleted on
  one side" detection possible from the second sync on.
- Syncing a folder with itself, or with a folder inside itself,
  is refused. Very large trees stop at 500,000 items with a
  message instead of eating memory.

## Build

```sh
./build-appimage.sh --install-deps --install
```

Environment baseline: Xubuntu 24.04 KDE X11 first, Arch in KVM next.

## Checks for Bufflo

1. Pick two test folders with a few files each; Compare shows
   same / left only / right only / different counts that look right.
2. Both ways → Sync preview → Sync: newest versions end up on both
   sides; a second Compare shows same.
3. Edit the same file on both sides, Compare: it shows as a
   conflict and Sync skips it (neither side overwritten).
4. Delete propagation OFF (default): extra files stay. Turn it ON,
   Compare, Sync: the delete list is shown separately and Sync is
   disabled until you tick the checkbox.
5. Save a sync pair, restart the app, pick the pair: both folders
   and options are filled in; nothing runs by itself.
6. Sync a big file: overall and current-file bars move; Cancel
   stops it and the destination keeps its old file.
