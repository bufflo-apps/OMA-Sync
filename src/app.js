"use strict";
const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;
const DEMO = !invoke;

const THEMES = ["caramel","beige-pink","lavender","clean-white","light-gray","slate",
  "dark-green","navy","dark-gray","black"];
const THEME_LABELS = {
  "caramel":"Cafe Caramel","beige-pink":"Beige Pink","lavender":"Lavender",
  "clean-white":"Clean White","light-gray":"Light Gray","slate":"Slate Blue",
  "dark-green":"Dark Green","navy":"Navy","dark-gray":"Dark Gray","black":"Black",
};

const I18N = {
  en: {
    menuFile:"File", menuEdit:"Edit", menuTools:"Tools", menuHelp:"Help",
    pickLeft:"Choose left folder…", pickRight:"Choose right folder…",
    savePair:"Save sync pair", deletePair:"Delete pair", quit:"Quit",
    swap:"Swap left / right", clearCompare:"Clear compare result",
    openLeft:"Open left folder", openRight:"Open right folder",
    settings:"Settings", about:"About",
    pair:"Sync pair", pairNamePh:"Pair name (e.g. Documents)",
    pairHint:"Saved pairs fill in both folders and options. Nothing syncs by itself.",
    leftFolder:"Left folder", rightFolder:"Right folder",
    browse:"Browse…", open:"Open",
    leftPh:"Left folder path (type or browse — a mounted NFS folder works too)",
    rightPh:"Right folder path (type or browse)",
    dirLr:"Left → Right", dirRl:"Right → Left", dirBoth:"Both ways",
    propagateDeletes:"Propagate deletions",
    compare:"Compare", sync:"Sync…",
    hintLr:"Left → Right: new/changed files on the left are copied to the right. Extra files on the right are kept unless delete propagation is on.",
    hintRl:"Right → Left: new/changed files on the right are copied to the left. Extra files on the left are kept unless delete propagation is on.",
    hintBoth:"Both ways: the newest version wins on both sides. Files changed on both sides since the last sync are conflicts and are skipped.",
    hintDeleteOn:" Delete propagation is ON: extras/deleted files will be listed separately in the preview and need their own confirmation.",
    catSame:"Same", catLeftOnly:"Left only", catRightOnly:"Right only",
    catDifferent:"Different", catConflict:"Conflict",
    filterActions:"Planned actions", filterAll:"All",
    searchPh:"Filter list…",
    emptyNote:"Pick a left and a right folder, then press Compare.\nComparing only reads — nothing is copied or deleted until you preview and confirm Sync.",
    planSummary:(p)=>`Planned: copy <b>${p.copy_files}</b> file(s) (${p.copyBytes})` +
      (p.mkdir_count?` · create <b>${p.mkdir_count}</b> folder(s)`:"") +
      (p.delete_files?` · <b class="danger-text">delete ${p.delete_files} item(s) (${p.deleteBytes})</b>`:" · no deletions") +
      (p.conflicts?` · skip <b>${p.conflicts}</b> conflict(s)`:"") +
      (p.skipped_links?` · ${p.skipped_links} link(s) skipped`:"") +
      (p.baseline_used?" · last-sync record used":" · first sync of this pair (no last-sync record yet)"),
    stale:"Folders or options changed — press Compare again before Sync.",
    needFolders:"Choose both folders first.",
    comparing:"Comparing folders…",
    compareDone:(n)=>`Compare done: ${n} item(s)`,
    nothingToDo:"Nothing to sync — both folders already match for this direction.",
    actCopyLr:"copy → right", actCopyRl:"copy → left",
    actMkdirRight:"create folder → right", actMkdirLeft:"create folder → left",
    actDeleteLeft:"DELETE on left", actDeleteRight:"DELETE on right",
    actSkipConflict:"conflict — skipped", actKeep:"kept", actNone:"same",
    reasonBothChanged:"changed on both sides since last sync",
    reasonDestChanged:"destination changed since last sync",
    reasonSameTime:"same time, different size — cannot tell which is newer",
    reasonTypeMismatch:"file on one side, folder on the other",
    reasonDeletedRightKept:"deleted on right — kept here (delete propagation off)",
    reasonDeletedLeftKept:"deleted on left — kept here (delete propagation off)",
    reasonNewerLeft:"left is newer", reasonNewerRight:"right is newer",
    moreRows:(n)=>`… and ${n} more item(s) (all included when you sync)`,
    confirmTitle:"Sync preview — nothing written yet",
    confirmSummary:(p)=>`Copy ${p.copy_files} file(s) (${p.copyBytes})` +
      (p.mkdir_count?`, create ${p.mkdir_count} folder(s)`:"") +
      (p.conflicts?`. ${p.conflicts} conflict(s) will be skipped, not overwritten.`:""),
    confirmCopyTitle:(n)=>`Copies (${n})`,
    confirmDeleteTitle:(n,bytes)=>`Deletions (${n} · ${bytes}) — separate check`,
    deleteWarn:"These files will be permanently deleted (no trash). Check this list separately.",
    deleteCheckedLabel:"I checked the delete list above",
    cancel:"Cancel", syncNow:"Sync now",
    syncDeleteNow:(n)=>`Delete ${n} and sync`,
    syncing:"Syncing…", cancelling:"Cancelling…",
    overall:"Overall", currentFile:"Current file",
    statFiles:"Files", statBytes:"Copied", statSpeed:"Speed",
    statEta:"Remaining", statElapsed:"Elapsed", cancelJob:"Cancel",
    resultDone:"Sync done", resultCancelled:"Sync cancelled", resultFailed:"Sync finished with failures",
    resultSummary:(o)=>`Copied ${o.copied} · Created ${o.created} folders · Deleted ${o.deleted} · Conflicts skipped ${o.skipped_conflicts} · Kept ${o.kept} · Failed ${o.failed} · ${o.bytes} in ${o.time}. Press Compare again to verify.`,
    close:"Close", theme:"Theme", language:"Language", saveClose:"Save & Close",
    aboutText:"Folder compare and sync for Linux, in the spirit of FreeFileSync. Pick a left and a right folder (a mounted NFS folder works too), press Compare, check the planned copies, then Sync. Both-ways mode copies the newest version; files changed on both sides since the last sync are conflicts and are skipped, never overwritten. Deletions are off by default — turning on delete propagation still shows the delete list separately for its own confirmation. Nothing runs automatically and there is no scheduling.",
    statusReady:"Ready", statusRunning:"Working…",
    pairSaved:(n)=>`Sync pair saved: ${n}`,
    pairDeleted:(n)=>`Sync pair deleted: ${n}`,
    needPairName:"Type a name for this sync pair first.",
    deletePairTitle:"Delete this sync pair?",
    deletePairSummary:(n)=>`Only the saved pair "${n}" is removed. No files or folders are touched.`,
    noPairs:"(no saved pairs)",
    failed:"Failed",
    demoNote:"Demo preview (not running in the app) — buttons show sample data only.",
  },
  ko: {
    menuFile:"파일", menuEdit:"편집", menuTools:"도구", menuHelp:"도움말",
    pickLeft:"왼쪽 폴더 선택…", pickRight:"오른쪽 폴더 선택…",
    savePair:"동기화 쌍 저장", deletePair:"쌍 삭제", quit:"종료",
    swap:"왼쪽/오른쪽 바꾸기", clearCompare:"비교 결과 지우기",
    openLeft:"왼쪽 폴더 열기", openRight:"오른쪽 폴더 열기",
    settings:"설정", about:"정보",
    pair:"동기화 쌍", pairNamePh:"쌍 이름 (예: 문서)",
    pairHint:"저장한 쌍을 고르면 두 폴더와 옵션이 채워집니다. 저절로 동기화되지는 않습니다.",
    leftFolder:"왼쪽 폴더", rightFolder:"오른쪽 폴더",
    browse:"찾아보기…", open:"열기",
    leftPh:"왼쪽 폴더 경로 (직접 입력하거나 찾아보기 — NFS 마운트 폴더도 됩니다)",
    rightPh:"오른쪽 폴더 경로 (직접 입력하거나 찾아보기)",
    dirLr:"왼쪽 → 오른쪽", dirRl:"오른쪽 → 왼쪽", dirBoth:"양방향",
    propagateDeletes:"삭제 전파",
    compare:"비교", sync:"동기화…",
    hintLr:"왼쪽 → 오른쪽: 왼쪽의 새 파일·바뀐 파일을 오른쪽으로 복사합니다. 오른쪽에만 있는 파일은 삭제 전파를 켜지 않으면 그대로 둡니다.",
    hintRl:"오른쪽 → 왼쪽: 오른쪽의 새 파일·바뀐 파일을 왼쪽으로 복사합니다. 왼쪽에만 있는 파일은 삭제 전파를 켜지 않으면 그대로 둡니다.",
    hintBoth:"양방향: 양쪽 모두 최신 버전으로 맞춥니다. 마지막 동기화 뒤 양쪽 다 바뀐 파일은 충돌로 표시하고 건너뜁니다.",
    hintDeleteOn:" 삭제 전파가 켜져 있습니다: 지울 파일은 미리보기에서 따로 목록으로 보여주고 별도 확인을 받습니다.",
    catSame:"같음", catLeftOnly:"왼쪽만", catRightOnly:"오른쪽만",
    catDifferent:"다름", catConflict:"충돌",
    filterActions:"예정 작업", filterAll:"전체",
    searchPh:"목록에서 찾기…",
    emptyNote:"왼쪽 폴더와 오른쪽 폴더를 고른 뒤 비교를 누르세요.\n비교는 읽기만 합니다 — 미리보기에서 확인하고 동기화를 누르기 전에는 아무것도 복사·삭제되지 않습니다.",
    planSummary:(p)=>`예정: 파일 <b>${p.copy_files}개</b> 복사 (${p.copyBytes})` +
      (p.mkdir_count?` · 폴더 <b>${p.mkdir_count}개</b> 생성`:"") +
      (p.delete_files?` · <b class="danger-text">${p.delete_files}개 삭제 (${p.deleteBytes})</b>`:" · 삭제 없음") +
      (p.conflicts?` · 충돌 <b>${p.conflicts}개</b> 건너뜀`:"") +
      (p.skipped_links?` · 링크 ${p.skipped_links}개 건너뜀`:"") +
      (p.baseline_used?" · 마지막 동기화 기록 사용":" · 이 쌍의 첫 동기화(마지막 동기화 기록 없음)"),
    stale:"폴더나 옵션이 바뀌었습니다 — 동기화 전에 비교를 다시 누르세요.",
    needFolders:"먼저 두 폴더를 모두 선택하세요.",
    comparing:"폴더 비교 중…",
    compareDone:(n)=>`비교 완료: ${n}개`,
    nothingToDo:"동기화할 것이 없습니다 — 이 방향으로는 두 폴더가 이미 같습니다.",
    actCopyLr:"오른쪽으로 복사 →", actCopyRl:"← 왼쪽으로 복사",
    actMkdirRight:"오른쪽에 폴더 생성 →", actMkdirLeft:"← 왼쪽에 폴더 생성",
    actDeleteLeft:"왼쪽에서 삭제", actDeleteRight:"오른쪽에서 삭제",
    actSkipConflict:"충돌 — 건너뜀", actKeep:"그대로 둠", actNone:"같음",
    reasonBothChanged:"마지막 동기화 뒤 양쪽 다 바뀜",
    reasonDestChanged:"도착 쪽이 마지막 동기화 뒤 바뀜",
    reasonSameTime:"시간은 같고 크기만 달라 어느 쪽이 최신인지 알 수 없음",
    reasonTypeMismatch:"한쪽은 파일, 다른 쪽은 폴더",
    reasonDeletedRightKept:"오른쪽에서 지워짐 — 여기서는 유지(삭제 전파 꺼짐)",
    reasonDeletedLeftKept:"왼쪽에서 지워짐 — 여기서는 유지(삭제 전파 꺼짐)",
    reasonNewerLeft:"왼쪽이 최신", reasonNewerRight:"오른쪽이 최신",
    moreRows:(n)=>`… 외 ${n}개 (동기화하면 전부 포함됩니다)`,
    confirmTitle:"동기화 미리보기 — 아직 아무것도 쓰지 않았습니다",
    confirmSummary:(p)=>`파일 ${p.copy_files}개 복사 (${p.copyBytes})` +
      (p.mkdir_count?`, 폴더 ${p.mkdir_count}개 생성`:"") +
      (p.conflicts?`. 충돌 ${p.conflicts}개는 덮어쓰지 않고 건너뜁니다.`:""),
    confirmCopyTitle:(n)=>`복사 (${n}개)`,
    confirmDeleteTitle:(n,bytes)=>`삭제 (${n}개 · ${bytes}) — 따로 확인`,
    deleteWarn:"아래 파일은 휴지통 없이 완전히 삭제됩니다. 이 목록을 따로 확인하세요.",
    deleteCheckedLabel:"위 삭제 목록을 확인했습니다",
    cancel:"취소", syncNow:"지금 동기화",
    syncDeleteNow:(n)=>`${n}개 삭제하고 동기화`,
    syncing:"동기화 중…", cancelling:"취소 중…",
    overall:"전체", currentFile:"현재 파일",
    statFiles:"파일", statBytes:"복사됨", statSpeed:"속도",
    statEta:"남은 시간", statElapsed:"걸린 시간", cancelJob:"취소",
    resultDone:"동기화 완료", resultCancelled:"동기화 취소됨", resultFailed:"실패가 있는 채로 동기화 종료",
    resultSummary:(o)=>`복사 ${o.copied} · 폴더 생성 ${o.created} · 삭제 ${o.deleted} · 충돌 건너뜀 ${o.skipped_conflicts} · 유지 ${o.kept} · 실패 ${o.failed} · ${o.bytes}, ${o.time}. 확인하려면 비교를 다시 누르세요.`,
    close:"닫기", theme:"테마", language:"언어", saveClose:"저장하고 닫기",
    aboutText:"FreeFileSync 방식의 리눅스 폴더 비교·동기화 프로그램입니다. 왼쪽·오른쪽 폴더를 고르고(NFS 마운트 폴더도 됩니다) 비교를 눌러 예정 복사를 확인한 뒤 동기화하세요. 양방향에서는 최신 버전을 복사하고, 마지막 동기화 뒤 양쪽 다 바뀐 파일은 충돌로 건너뛰며 덮어쓰지 않습니다. 삭제는 기본으로 꺼져 있고, 삭제 전파를 켜도 삭제 목록을 따로 보여줘 별도 확인을 받습니다. 자동 실행과 예약 동기화는 없습니다.",
    statusReady:"준비됨", statusRunning:"작업 중…",
    pairSaved:(n)=>`동기화 쌍 저장됨: ${n}`,
    pairDeleted:(n)=>`동기화 쌍 삭제됨: ${n}`,
    needPairName:"먼저 이 동기화 쌍의 이름을 입력하세요.",
    deletePairTitle:"이 동기화 쌍을 삭제할까요?",
    deletePairSummary:(n)=>`저장된 쌍 "${n}"만 지워집니다. 파일과 폴더는 건드리지 않습니다.`,
    noPairs:"(저장된 쌍 없음)",
    failed:"실패했어요",
    demoNote:"데모 미리보기(앱 밖) — 버튼은 샘플 데이터만 보여줍니다.",
  },
};

let lang = "en";
const t = (key, ...args) => {
  const v = I18N[lang][key] ?? I18N.en[key] ?? key;
  return typeof v === "function" ? v(...args) : v;
};

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g,
  (c) => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));

function fmtBytes(n) {
  if (n == null) return "–";
  const units = ["B","KB","MB","GB","TB"];
  let v = Number(n), i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return (i === 0 ? String(Math.round(v)) : v.toFixed(v >= 100 ? 0 : 1)) + " " + units[i];
}
function fmtDur(ms) {
  if (!isFinite(ms) || ms < 0) return "–";
  const s = Math.round(ms / 1000);
  if (s < 60) return s + "s";
  const m = Math.floor(s / 60);
  if (m < 60) return m + "m " + (s % 60) + "s";
  return Math.floor(m / 60) + "h " + (m % 60) + "m";
}

const state = {
  settings: { theme:"caramel", language:"en", direction:"both",
    propagate_deletes:false, last_left:"", last_right:"" },
  pairs: [],
  dataPath: "",
  plan: null,
  planStale: false,
  filter: "actions",
  running: false,
  progressStart: 0,
};

let toastTimer = null;
function toast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 4200);
}
function warn(msg) {
  const el = $("warnBar");
  if (!msg) { el.classList.add("hidden"); el.textContent = ""; return; }
  el.textContent = msg;
  el.classList.remove("hidden");
}
function resultNote(msg) {
  const el = $("resultBar");
  if (!msg) { el.classList.add("hidden"); el.textContent = ""; return; }
  el.textContent = msg;
  el.classList.remove("hidden");
}
function setStatus(msg) { $("status").textContent = msg; }

async function call(cmd, args) {
  if (DEMO) return demoCall(cmd, args);
  return invoke(cmd, args);
}

// ------------------------------------------------------------- demo data
function demoPlan() {
  const e = (rel, kind, category, action, reason, ls, rs) => ({
    rel, kind, category, action, reason,
    left_size: ls, right_size: rs,
    left_mtime_ms: ls == null ? null : 1700000000000,
    right_mtime_ms: rs == null ? null : 1700000000000,
  });
  const entries = [
    e("notes/todo.txt","file","same","none","",120,120),
    e("photos/new.jpg","file","left_only","copy_lr","",2400000,null),
    e("backup/old.zip","file","right_only","keep","",null,98000000),
    e("doc/report.odt","file","different","copy_lr","newer_left",54000,51000),
    e("doc/shared.txt","file","conflict","skip_conflict","both_changed",800,760),
  ];
  return {
    left: $("leftPath").value || "/home/user/Documents",
    right: $("rightPath").value || "/mnt/nfs/Documents",
    direction: state.settings.direction,
    propagate_deletes: $("propagateDeletes").checked,
    baseline_used: true, entries,
    counts: { same:1, left_only:1, right_only:1, different:1, conflict:1,
      same_bytes:120, left_only_bytes:2400000, right_only_bytes:98000000,
      different_bytes:54000, conflict_bytes:800 },
    copy_files:2, copy_bytes:2454000, mkdir_count:0,
    delete_files:0, delete_bytes:0, skipped_links:0, errors:[],
  };
}
async function demoCall(cmd, args) {
  if (cmd === "get_state") return { settings: state.settings, pairs: state.pairs, data_path: "(demo)" };
  if (cmd === "save_settings") { state.settings = args.settings; return demoCall("get_state"); }
  if (cmd === "save_pair") {
    state.pairs = state.pairs.filter((p) => p.name !== args.pair.name);
    state.pairs.push(args.pair);
    return demoCall("get_state");
  }
  if (cmd === "delete_pair") {
    state.pairs = state.pairs.filter((p) => p.name !== args.name);
    return demoCall("get_state");
  }
  if (cmd === "pick_folder_cmd") return "/home/user/Documents";
  if (cmd === "compare_cmd") return demoPlan();
  if (cmd === "start_cmd") {
    return { direction: state.settings.direction, cancelled:false,
      results: demoPlan().entries.map((x) => ({ rel:x.rel, action:x.action,
        status: x.action.startsWith("copy") ? "copied"
          : x.action === "skip_conflict" ? "skipped_conflict" : "kept",
        bytes: x.left_size || 0, message: x.reason })),
      copied:2, created:0, deleted:0, skipped_conflicts:1, kept:1, failed:0,
      bytes_copied:2454000, elapsed_ms:900 };
  }
  return null;
}

// ------------------------------------------------------------------ view
function actionLabel(action) {
  return {
    copy_lr: t("actCopyLr"), copy_rl: t("actCopyRl"),
    mkdir_right: t("actMkdirRight"), mkdir_left: t("actMkdirLeft"),
    delete_left: t("actDeleteLeft"), delete_right: t("actDeleteRight"),
    skip_conflict: t("actSkipConflict"), keep: t("actKeep"), none: t("actNone"),
  }[action] || action;
}
function reasonLabel(reason) {
  return {
    both_changed: t("reasonBothChanged"),
    dest_changed: t("reasonDestChanged"),
    same_time_diff_size: t("reasonSameTime"),
    type_mismatch: t("reasonTypeMismatch"),
    deleted_right_kept: t("reasonDeletedRightKept"),
    deleted_left_kept: t("reasonDeletedLeftKept"),
    newer_left: t("reasonNewerLeft"),
    newer_right: t("reasonNewerRight"),
  }[reason] || "";
}
function catLabel(cat) {
  return { same:t("catSame"), left_only:t("catLeftOnly"),
    right_only:t("catRightOnly"), different:t("catDifferent"),
    conflict:t("catConflict") }[cat] || cat;
}

function planView(p) {
  return { ...p,
    copyBytes: fmtBytes(p.copy_bytes), deleteBytes: fmtBytes(p.delete_bytes),
    conflicts: p.counts.conflict };
}

function renderSummary() {
  const box = $("summaryCards");
  const p = state.plan;
  if (!p) { box.innerHTML = ""; $("planSummary").innerHTML = ""; return; }
  const c = p.counts;
  const cards = [
    ["same", t("catSame"), c.same, c.same_bytes, ""],
    ["left_only", t("catLeftOnly"), c.left_only, c.left_only_bytes, ""],
    ["right_only", t("catRightOnly"), c.right_only, c.right_only_bytes, ""],
    ["different", t("catDifferent"), c.different, c.different_bytes, ""],
    ["conflict", t("catConflict"), c.conflict, c.conflict_bytes, "conflict-card"],
  ];
  box.innerHTML = cards.map(([cat, title, n, bytes, cls]) =>
    `<div class="summary-card ${cls}" data-cat="${cat}" title="${esc(title)}">
       <div class="card-title">${esc(title)}</div>
       <div class="card-count">${n}</div>
       <div class="card-size">${fmtBytes(bytes)}</div>
     </div>`).join("");
  box.querySelectorAll(".summary-card").forEach((el) => {
    el.onclick = () => setFilter(el.dataset.cat);
  });
  $("planSummary").innerHTML = t("planSummary", planView(p)) +
    (state.planStale ? ` <b class="danger-text">${esc(t("stale"))}</b>` : "");
  $("countBadge").textContent = t("compareDone", p.entries.length);
}

function entryRow(e) {
  const icon = e.kind === "dir" ? "📁" : e.kind === "mismatch" ? "⚠️" : "📄";
  const isDelete = e.action.startsWith("delete");
  const isCopy = e.action.startsWith("copy") || e.action.startsWith("mkdir");
  const tagCls = e.category === "conflict" || isDelete ? "status-tag bad"
    : isCopy ? "status-tag act" : "status-tag";
  const sizes = `${fmtBytes(e.left_size)} | ${fmtBytes(e.right_size)}`;
  const reason = reasonLabel(e.reason);
  return `<div class="entry-row ${e.category === "conflict" ? "conflict" : ""} ${isDelete ? "delete-row" : ""}">
    <span class="icon">${icon}</span>
    <span class="rel" title="${esc(e.rel)}">${esc(e.rel)}</span>
    ${reason ? `<span class="reason">${esc(reason)}</span>` : ""}
    <span class="sizes">${sizes}</span>
    <span class="${tagCls}">${esc(actionLabel(e.action))}</span>
  </div>`;
}

const MAX_ROWS = 500;
function renderList() {
  const list = $("entryList");
  const p = state.plan;
  if (!p) {
    list.innerHTML = `<div class="list-note">${esc(t("emptyNote"))}</div>`;
    return;
  }
  const q = $("search").value.trim().toLowerCase();
  let rows = p.entries.filter((e) => {
    if (state.filter === "actions") {
      if (e.action === "none") return false;
    } else if (state.filter !== "all" && e.category !== state.filter) {
      return false;
    }
    return !q || e.rel.toLowerCase().includes(q);
  });
  const total = rows.length;
  rows = rows.slice(0, MAX_ROWS);
  list.innerHTML = rows.map(entryRow).join("") +
    (total > MAX_ROWS
      ? `<div class="list-note">${esc(t("moreRows", total - MAX_ROWS))}</div>` : "") ||
    `<div class="list-note">${esc(t("nothingToDo"))}</div>`;
  if (!rows.length) {
    list.innerHTML = `<div class="list-note">${esc(t("nothingToDo"))}</div>`;
  }
}

function setFilter(f) {
  state.filter = f;
  document.querySelectorAll("#filterSeg .seg").forEach((b) =>
    b.classList.toggle("active", b.dataset.filter === f));
  renderList();
}

function renderAll() { renderSummary(); renderList(); updateSyncBtn(); }

function updateSyncBtn() {
  const p = state.plan;
  const actionable = p && (p.copy_files + p.mkdir_count + p.delete_files) > 0;
  $("syncBtn").disabled = state.running || !p || state.planStale || !actionable;
  $("compareBtn").disabled = state.running;
}

function markStale() {
  if (state.plan && !state.planStale) {
    state.planStale = true;
    renderSummary();
  }
  updateSyncBtn();
}

function modeHint() {
  const d = state.settings.direction;
  let s = d === "lr" ? t("hintLr") : d === "rl" ? t("hintRl") : t("hintBoth");
  if ($("propagateDeletes").checked) s += t("hintDeleteOn");
  $("modeHint").textContent = s;
}

function setDirection(d, save = true) {
  state.settings.direction = d;
  $("dirLr").classList.toggle("active", d === "lr");
  $("dirRl").classList.toggle("active", d === "rl");
  $("dirBoth").classList.toggle("active", d === "both");
  modeHint();
  markStale();
  if (save) saveSettings();
}

async function saveSettings() {
  state.settings.last_left = $("leftPath").value.trim();
  state.settings.last_right = $("rightPath").value.trim();
  state.settings.propagate_deletes = $("propagateDeletes").checked;
  try {
    const view = await call("save_settings", { settings: state.settings });
    if (view) { state.settings = view.settings; state.pairs = view.pairs; }
  } catch (e) { /* keep working; next save retries */ }
}

// ------------------------------------------------------------------ pairs
function renderPairs(keepName) {
  const sel = $("pairSelect");
  const current = keepName ?? sel.value;
  sel.innerHTML = `<option value="">${esc(t("noPairs"))}</option>` +
    state.pairs.map((p) =>
      `<option value="${esc(p.name)}">${esc(p.name)}</option>`).join("");
  sel.value = state.pairs.some((p) => p.name === current) ? current : "";
}

function applyPair(name) {
  const p = state.pairs.find((x) => x.name === name);
  if (!p) return;
  $("pairName").value = p.name;
  $("leftPath").value = p.left;
  $("rightPath").value = p.right;
  $("propagateDeletes").checked = !!p.propagate_deletes;
  setDirection(p.direction || "both", false);
  modeHint();
  markStale();
  saveSettings();
}

async function savePair() {
  const name = $("pairName").value.trim() || $("pairSelect").value;
  if (!name) { toast(t("needPairName")); $("pairName").focus(); return; }
  const left = $("leftPath").value.trim();
  const right = $("rightPath").value.trim();
  if (!left || !right) { toast(t("needFolders")); return; }
  try {
    const view = await call("save_pair", { pair: {
      name, left, right,
      direction: state.settings.direction,
      propagate_deletes: $("propagateDeletes").checked,
    }});
    if (view) { state.pairs = view.pairs; }
    renderPairs(name);
    $("pairName").value = name;
    toast(t("pairSaved", name));
  } catch (e) { warn(String(e)); }
}

// --------------------------------------------------------------- compare
async function compare() {
  const left = $("leftPath").value.trim();
  const right = $("rightPath").value.trim();
  if (!left || !right) { toast(t("needFolders")); return; }
  warn(""); resultNote("");
  state.running = true; updateSyncBtn();
  setStatus(t("comparing"));
  try {
    const plan = await call("compare_cmd", {
      left, right,
      direction: state.settings.direction,
      propagateDeletes: $("propagateDeletes").checked,
    });
    state.plan = plan;
    state.planStale = false;
    setFilter("actions");
    renderAll();
    if (plan.errors && plan.errors.length) warn(plan.errors.join("\n"));
    setStatus(t("compareDone", plan.entries.length));
    if (!plan.copy_files && !plan.mkdir_count && !plan.delete_files) {
      resultNote(t("nothingToDo"));
    }
    saveSettings();
  } catch (e) {
    warn(String(e));
    setStatus(t("failed"));
  } finally {
    state.running = false; updateSyncBtn();
  }
}

// ------------------------------------------------------------------ sync
function openConfirm() {
  const p = state.plan;
  if (!p || state.planStale) return;
  const copies = p.entries.filter((e) =>
    e.action.startsWith("copy") || e.action.startsWith("mkdir"));
  const deletes = p.entries.filter((e) => e.action.startsWith("delete"));
  $("confirmSummary").textContent = t("confirmSummary", planView(p));
  $("confirmCopyTitle").textContent = t("confirmCopyTitle", copies.length);
  $("confirmCopyList").innerHTML =
    copies.slice(0, 200).map(entryRow).join("") +
    (copies.length > 200
      ? `<div class="list-note">${esc(t("moreRows", copies.length - 200))}</div>` : "");
  const delBox = $("confirmDeleteBox");
  if (deletes.length) {
    delBox.classList.remove("hidden");
    $("confirmDeleteTitle").textContent =
      t("confirmDeleteTitle", deletes.length, fmtBytes(p.delete_bytes));
    $("confirmDeleteList").innerHTML =
      deletes.slice(0, 200).map(entryRow).join("") +
      (deletes.length > 200
        ? `<div class="list-note">${esc(t("moreRows", deletes.length - 200))}</div>` : "");
    $("deleteChecked").checked = false;
    $("confirmStart").textContent = t("syncDeleteNow", deletes.length);
    $("confirmStart").className = "danger";
    $("confirmStart").disabled = true;
  } else {
    delBox.classList.add("hidden");
    $("confirmStart").textContent = t("syncNow");
    $("confirmStart").className = "primary";
    $("confirmStart").disabled = false;
  }
  $("confirmPanel").classList.remove("hidden");
}

async function startSync() {
  $("confirmPanel").classList.add("hidden");
  state.running = true; updateSyncBtn();
  setStatus(t("statusRunning"));
  state.progressStart = Date.now();
  $("progressTitle").textContent = t("syncing");
  $("cancelBtn").disabled = false;
  $("cancelBtn").textContent = t("cancelJob");
  setProgress({ files_done:0, files_total:0, file_bytes_done:0, file_size:0,
    total_bytes_done:0, total_bytes: state.plan ? state.plan.copy_bytes : 0,
    rel:"", action:"" });
  $("progressPanel").classList.remove("hidden");
  try {
    const outcome = await call("start_cmd");
    $("progressPanel").classList.add("hidden");
    showResult(outcome);
    // The plan was consumed; a fresh Compare is required next time.
    state.plan = null;
    state.planStale = false;
    renderAll();
    $("countBadge").textContent = "";
  } catch (e) {
    $("progressPanel").classList.add("hidden");
    warn(String(e));
    toast(t("failed"));
    setStatus(t("failed"));
  } finally {
    state.running = false; updateSyncBtn();
  }
}

function setProgress(p) {
  const overall = p.total_bytes > 0
    ? Math.min(100, (p.total_bytes_done / p.total_bytes) * 100)
    : p.files_total > 0 ? (p.files_done / p.files_total) * 100 : 0;
  const filePct = p.file_size > 0
    ? Math.min(100, (p.file_bytes_done / p.file_size) * 100) : 0;
  $("overallBar").style.width = overall.toFixed(1) + "%";
  $("overallPct").textContent = overall.toFixed(1) + "%";
  $("fileBar").style.width = filePct.toFixed(1) + "%";
  $("filePct").textContent = p.file_size > 0 ? filePct.toFixed(1) + "%" : "";
  $("currentPath").textContent = p.rel
    ? `${actionLabel(p.action)} · ${p.rel}` : "";
  $("statFiles").textContent = `${p.files_done} / ${p.files_total}`;
  $("statBytes").textContent =
    `${fmtBytes(p.total_bytes_done)} / ${fmtBytes(p.total_bytes)}`;
  const elapsed = Date.now() - state.progressStart;
  const speed = elapsed > 0 ? (p.total_bytes_done / elapsed) * 1000 : 0;
  $("statSpeed").textContent = speed > 0 ? fmtBytes(speed) + "/s" : "–";
  const remain = p.total_bytes - p.total_bytes_done;
  $("statEta").textContent = speed > 0 && remain > 0
    ? fmtDur((remain / speed) * 1000) : "–";
  $("statElapsed").textContent = fmtDur(elapsed);
}

function showResult(o) {
  $("resultTitle").textContent = o.cancelled ? t("resultCancelled")
    : o.failed > 0 ? t("resultFailed") : t("resultDone");
  $("resultSummary").textContent = t("resultSummary", { ...o,
    bytes: fmtBytes(o.bytes_copied), time: fmtDur(o.elapsed_ms) });
  const interesting = o.results.filter((r) =>
    ["failed","skipped_conflict","cancelled","not_started"].includes(r.status));
  $("resultList").innerHTML = interesting.length
    ? interesting.slice(0, 200).map((r) =>
        `<div class="entry-row ${r.status === "failed" ? "conflict" : ""}">
           <span class="icon">${r.status === "failed" ? "❌" : "⏭️"}</span>
           <span class="rel" title="${esc(r.rel)}">${esc(r.rel)}</span>
           <span class="reason">${esc(reasonLabel(r.message) || r.message || "")}</span>
           <span class="status-tag ${r.status === "failed" ? "bad" : ""}">${esc(r.status)}</span>
         </div>`).join("")
    : `<div class="list-note">${esc(t("resultDone"))}</div>`;
  $("resultPanel").classList.remove("hidden");
  toast(o.cancelled ? t("resultCancelled")
    : o.failed > 0 ? t("resultFailed") : t("resultDone"));
  setStatus(o.cancelled ? t("resultCancelled") : t("resultDone"));
  resultNote(t("resultSummary", { ...o,
    bytes: fmtBytes(o.bytes_copied), time: fmtDur(o.elapsed_ms) }));
}

// ------------------------------------------------------------------ init
function applyLang() {
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  $("leftPath").placeholder = t("leftPh");
  $("rightPath").placeholder = t("rightPh");
  $("pairName").placeholder = t("pairNamePh");
  $("pairHint").textContent = t("pairHint");
  $("search").placeholder = t("searchPh");
  modeHint();
  renderPairs();
  renderAll();
  setStatus(state.running ? t("statusRunning") : t("statusReady"));
}

function applyTheme(name) {
  document.documentElement.dataset.theme = THEMES.includes(name) ? name : "caramel";
}

async function pickFolder(inputId) {
  try {
    const picked = await call("pick_folder_cmd", { current: $(inputId).value });
    if (picked) {
      $(inputId).value = picked;
      markStale();
      saveSettings();
    }
  } catch (e) { warn(String(e)); }
}

async function openFolder(inputId) {
  const path = $(inputId).value.trim();
  if (!path) { toast(t("needFolders")); return; }
  try { await call("open_path", { path }); } catch (e) { warn(String(e)); }
}

function swapFolders() {
  const l = $("leftPath").value;
  $("leftPath").value = $("rightPath").value;
  $("rightPath").value = l;
  if (state.settings.direction === "lr") setDirection("rl", false);
  else if (state.settings.direction === "rl") setDirection("lr", false);
  markStale();
  saveSettings();
}

function wire() {
  // Menus
  document.querySelectorAll(".menu-btn").forEach((btn) => {
    btn.onclick = (ev) => {
      ev.stopPropagation();
      const list = $("menu-" + btn.dataset.menu);
      const wasHidden = list.classList.contains("hidden");
      document.querySelectorAll(".menu-list").forEach((m) => m.classList.add("hidden"));
      if (wasHidden) list.classList.remove("hidden");
    };
  });
  document.addEventListener("click", () =>
    document.querySelectorAll(".menu-list").forEach((m) => m.classList.add("hidden")));

  $("mPickLeft").onclick = () => pickFolder("leftPath");
  $("mPickRight").onclick = () => pickFolder("rightPath");
  $("mSavePair").onclick = savePair;
  $("mQuit").onclick = () => call("quit_app");
  $("mSwap").onclick = swapFolders;
  $("mClear").onclick = () => {
    state.plan = null; state.planStale = false;
    warn(""); resultNote(""); $("countBadge").textContent = "";
    renderAll(); setStatus(t("statusReady"));
  };
  $("mOpenLeft").onclick = () => openFolder("leftPath");
  $("mOpenRight").onclick = () => openFolder("rightPath");
  $("mSettings").onclick = () => {
    $("setTheme").value = state.settings.theme;
    $("setLang").value = lang;
    $("dataPath").textContent = state.dataPath;
    $("settingsPanel").classList.remove("hidden");
  };
  $("mAbout").onclick = () => $("aboutPanel").classList.remove("hidden");
  $("aboutClose").onclick = () => $("aboutPanel").classList.add("hidden");

  $("pairSelect").onchange = () => applyPair($("pairSelect").value);
  $("savePairBtn").onclick = savePair;
  $("deletePairBtn").onclick = () => {
    const name = $("pairSelect").value || $("pairName").value.trim();
    if (!name || !state.pairs.some((p) => p.name === name)) {
      toast(t("needPairName")); return;
    }
    $("pairDeleteSummary").textContent = t("deletePairSummary", name);
    $("pairDeletePanel").dataset.name = name;
    $("pairDeletePanel").classList.remove("hidden");
  };
  $("pairDeleteCancel").onclick = () =>
    $("pairDeletePanel").classList.add("hidden");
  $("pairDeleteConfirm").onclick = async () => {
    const name = $("pairDeletePanel").dataset.name;
    $("pairDeletePanel").classList.add("hidden");
    try {
      const view = await call("delete_pair", { name });
      if (view) state.pairs = view.pairs;
      if ($("pairName").value.trim() === name) $("pairName").value = "";
      renderPairs("");
      toast(t("pairDeleted", name));
    } catch (e) { warn(String(e)); }
  };

  $("pickLeftBtn").onclick = () => pickFolder("leftPath");
  $("pickRightBtn").onclick = () => pickFolder("rightPath");
  $("openLeftBtn").onclick = () => openFolder("leftPath");
  $("openRightBtn").onclick = () => openFolder("rightPath");
  $("swapBtn").onclick = swapFolders;
  for (const id of ["leftPath", "rightPath"]) {
    $(id).addEventListener("input", markStale);
    $(id).addEventListener("change", saveSettings);
  }

  $("dirLr").onclick = () => setDirection("lr");
  $("dirRl").onclick = () => setDirection("rl");
  $("dirBoth").onclick = () => setDirection("both");
  $("propagateDeletes").onchange = () => { modeHint(); markStale(); saveSettings(); };

  $("compareBtn").onclick = compare;
  $("syncBtn").onclick = openConfirm;
  $("confirmCancel").onclick = () => $("confirmPanel").classList.add("hidden");
  $("confirmStart").onclick = startSync;
  $("deleteChecked").onchange = () => {
    $("confirmStart").disabled = !$("deleteChecked").checked;
  };
  $("cancelBtn").onclick = async () => {
    $("cancelBtn").disabled = true;
    $("cancelBtn").textContent = t("cancelling");
    $("progressTitle").textContent = t("cancelling");
    try { await call("cancel_cmd"); } catch (e) { /* already finishing */ }
  };
  $("resultClose").onclick = () => $("resultPanel").classList.add("hidden");

  document.querySelectorAll("#filterSeg .seg").forEach((b) => {
    b.onclick = () => setFilter(b.dataset.filter);
  });
  $("search").addEventListener("input", renderList);

  const themeSel = $("setTheme");
  themeSel.innerHTML = THEMES.map((name) =>
    `<option value="${name}">${THEME_LABELS[name]}</option>`).join("");
  $("settingsClose").onclick = async () => {
    state.settings.theme = themeSel.value;
    state.settings.language = $("setLang").value;
    lang = state.settings.language;
    applyTheme(state.settings.theme);
    $("settingsPanel").classList.add("hidden");
    await saveSettings();
    applyLang();
  };

  if (listen) {
    listen("sync-progress", (ev) => setProgress(ev.payload));
  }
}

async function init() {
  wire();
  try {
    const view = await call("get_state");
    if (view) {
      state.settings = { ...state.settings, ...view.settings };
      state.pairs = view.pairs || [];
      state.dataPath = view.data_path || "";
    }
  } catch (e) { /* defaults */ }
  lang = state.settings.language === "ko" ? "ko" : "en";
  applyTheme(state.settings.theme);
  $("leftPath").value = state.settings.last_left || "";
  $("rightPath").value = state.settings.last_right || "";
  $("propagateDeletes").checked = !!state.settings.propagate_deletes;
  setDirection(state.settings.direction || "both", false);
  applyLang();
  if (DEMO) toast(t("demoNote"));
}

init();
