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
    pairHint:"Saved pairs fill in folders, options, watch and schedule.",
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
    aboutText:"Folder compare and sync for Linux, in the spirit of FreeFileSync. Pick a left and a right folder (a mounted NFS folder works too), press Compare, check the planned copies, then Sync. Both-ways mode copies the newest version; files changed on both sides since the last sync are conflicts and are skipped, never overwritten. Deletions are off by default — turning on delete propagation still shows the delete list separately for its own confirmation. Filters, per-file selection, trash/version backup, hash compare, concurrent copies, conflict resolution, watch/schedule/CLI and history/export are in the option tabs. Automatic runs happen only for pairs you mark watch/schedule/auto-sync.",
    statusReady:"Ready", statusRunning:"Working…",
    pairSaved:(n)=>`Sync pair saved: ${n}`,
    pairDeleted:(n)=>`Sync pair deleted: ${n}`,
    needPairName:"Type a name for this sync pair first.",
    deletePairTitle:"Delete this sync pair?",
    deletePairSummary:(n)=>`Only the saved pair "${n}" is removed. No files or folders are touched.`,
    noPairs:"(no saved pairs)",
    failed:"Failed",
    history:"History / records", exportCsv:"Export compare CSV",
    exportJson:"Export compare JSON", exportHtml:"Export compare HTML",
    syncAll:"Sync all saved pairs", retryFailed:"Retry failed items",
    watchToggle:"Folder watch on/off", autostartToggle:"Autostart on/off",
    watch:"Watch", autoSync:"Auto-sync", scheduleMin:"Every (min)", scheduleTime:"Daily",
    optFilter:"Filter", optCompare:"Compare", optCopy:"Copy",
    optDelete:"Delete / backup", optConflict:"Conflicts", optAuto:"Auto / records",
    excludePatterns:"Exclude patterns", includePatterns:"Include only",
    excludeDirs:"Exclude folders", minSize:"Min size (bytes)",
    maxSize:"Max size (bytes, 0=none)", recentDays:"Recent days only (0=all)",
    includeHidden:"Include hidden",
    hashCompare:"Hash (SHA-256) compare", hashCache:"Hash cache",
    comparePerms:"Compare permissions", timeTolerance:"Time tolerance (sec)",
    symlinkMode:"Symlinks", linkSkip:"Skip", linkFollow:"Follow", linkCopy:"Copy link itself",
    syncMode:"Sync mode", modeStandard:"Standard", modeMirror:"Mirror (exact)",
    modeUpdate:"Update (newer only)", modeMove:"Move", modeCustom:"Custom per category",
    customLeftOnly:"Left only", customRightOnly:"Right only",
    customDifferent:"Different", customConflict:"Conflict",
    concurrency:"Concurrent copies", speedLimit:"Speed limit KB/s (0=none)",
    hashVerify:"Verify hash after copy", verifyAfter:"Re-compare after sync",
    resumeCopy:"Resume interrupted copies", useHardlink:"Hardlink when possible",
    deleteMode:"Deletion goes to", deleteTrash:"Trash",
    deleteVersion:"Version folder", deletePermanent:"Permanent",
    backupVersions:"Back up overwritten versions", backupKeep:"Versions to keep",
    thresholdCount:"Stop if deletions over (count, 0=off)",
    thresholdBytes:"Stop if deletions over (bytes, 0=off)",
    conflictRule:"Conflict rule", ruleSkip:"Skip (ask per file below)",
    ruleLeft:"Left wins", ruleRight:"Right wins", ruleNewest:"Newest wins",
    ruleLargest:"Largest wins", ruleKeepBoth:"Keep both",
    conflictHint:"Or pick left / right / keep both on each conflict row and preview the contents.",
    notifyDone:"Desktop notification when done", autostart:"Start at login",
    cliHint:"Command line: omasync --pair NAME --sync · --left DIR --right DIR --compare",
    selectAll:"Select all", selectNone:"Select none", selectInvert:"Invert",
    sortBy:"Sort", sortName:"Name", sortSize:"Size", sortDate:"Date", sortStatus:"Status",
    treeView:"Tree", historyClear:"Clear history",
    ctxOpen:"Open", ctxReveal:"Open containing folder", ctxCopyPath:"Copy path",
    ctxExclude:"Add to exclude filter",
    selectedCount:(n,total)=>`${n} / ${total} selected`,
    excludedNote:(n,bytes)=>`${n} excluded by filter (${bytes})`,
    deleteWarnTrash:"These files will be moved to the trash. Check this list separately.",
    deleteWarnVersion:"These files will be kept as dated versions, then removed. Check this list separately.",
    deleteWarnPermanent:"These files will be permanently deleted (no trash). Check this list separately.",
    thresholdWarn:"Delete threshold exceeded — tick the checkbox to proceed anyway.",
    preview:"Preview", conflictChoice:"choice",
    historyEmpty:"No sync history yet.",
    historySummary:(n)=>`${n} record(s). Export or clear below.`,
    exportedTo:(path)=>`Exported: ${path}`,
    watchOn:"Folder watch ON (pairs marked Watch)", watchOff:"Folder watch OFF",
    reasonPermissions:"permissions differ", reasonDestNewer:"destination is newer — kept",
    reasonCaseOnly:"names differ only by case", reasonConflictLeft:"conflict: left chosen",
    reasonConflictRight:"conflict: right chosen", reasonConflictNewest:"conflict: newest chosen",
    reasonConflictLargest:"conflict: largest chosen", reasonConflictKeepBoth:"conflict: keep both",
    actKeepBoth:"keep both", actChmodRight:"permissions → right", actChmodLeft:"permissions → left",
    resultExtra:(o)=>` · Trash ${o.trashed||0} · Verified ${o.verified||0}` +
      (o.remaining_actions?` · Still to do ${o.remaining_actions}`:" · Verify clean"),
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
    pairHint:"저장한 쌍을 고르면 폴더·옵션·감시·예약이 채워집니다.",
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
    aboutText:"FreeFileSync 방식의 리눅스 폴더 비교·동기화 프로그램입니다. 왼쪽·오른쪽 폴더를 고르고(NFS 마운트 폴더도 됩니다) 비교를 눌러 예정 복사를 확인한 뒤 동기화하세요. 양방향에서는 최신 버전을 복사하고, 마지막 동기화 뒤 양쪽 다 바뀐 파일은 충돌로 건너뛰며 덮어쓰지 않습니다. 삭제는 기본으로 꺼져 있고, 삭제 전파를 켜도 삭제 목록을 따로 보여줘 별도 확인을 받습니다. 필터·파일별 선택·휴지통/버전 백업·해시 비교·동시 복사·충돌 해결·감시/예약/명령줄·기록/내보내기는 옵션 탭에 있습니다. 자동 실행은 감시/예약/자동 동기화를 표시한 쌍만 됩니다.",
    statusReady:"준비됨", statusRunning:"작업 중…",
    pairSaved:(n)=>`동기화 쌍 저장됨: ${n}`,
    pairDeleted:(n)=>`동기화 쌍 삭제됨: ${n}`,
    needPairName:"먼저 이 동기화 쌍의 이름을 입력하세요.",
    deletePairTitle:"이 동기화 쌍을 삭제할까요?",
    deletePairSummary:(n)=>`저장된 쌍 "${n}"만 지워집니다. 파일과 폴더는 건드리지 않습니다.`,
    noPairs:"(저장된 쌍 없음)",
    failed:"실패했어요",
    history:"기록", exportCsv:"비교 CSV 내보내기",
    exportJson:"비교 JSON 내보내기", exportHtml:"비교 HTML 내보내기",
    syncAll:"저장 쌍 전부 동기화", retryFailed:"실패 항목 다시",
    watchToggle:"폴더 감시 켜기/끄기", autostartToggle:"자동 시작 켜기/끄기",
    watch:"감시", autoSync:"자동 동기화", scheduleMin:"간격(분)", scheduleTime:"매일",
    optFilter:"필터", optCompare:"비교", optCopy:"복사",
    optDelete:"삭제/백업", optConflict:"충돌", optAuto:"자동/기록",
    excludePatterns:"제외 패턴", includePatterns:"포함만",
    excludeDirs:"제외 폴더", minSize:"최소 크기(바이트)",
    maxSize:"최대 크기(바이트, 0=없음)", recentDays:"최근 며칠만(0=전부)",
    includeHidden:"숨김 포함",
    hashCompare:"해시(SHA-256) 비교", hashCache:"해시 캐시",
    comparePerms:"권한 비교", timeTolerance:"시간 허용(초)",
    symlinkMode:"심링크", linkSkip:"건너뜀", linkFollow:"따라감", linkCopy:"링크 자체 복사",
    syncMode:"동기화 방식", modeStandard:"표준", modeMirror:"미러(완전히 같게)",
    modeUpdate:"업데이트(최신만)", modeMove:"이동", modeCustom:"분류별 지정",
    customLeftOnly:"왼쪽만", customRightOnly:"오른쪽만",
    customDifferent:"다름", customConflict:"충돌",
    concurrency:"동시 복사", speedLimit:"속도 제한 KB/s(0=없음)",
    hashVerify:"복사 후 해시 검증", verifyAfter:"동기화 후 다시 비교",
    resumeCopy:"중단된 복사 이어받기", useHardlink:"가능하면 하드링크",
    deleteMode:"삭제 위치", deleteTrash:"휴지통",
    deleteVersion:"버전 폴더", deletePermanent:"영구 삭제",
    backupVersions:"덮어쓰기 전 버전 백업", backupKeep:"보관 버전 수",
    thresholdCount:"삭제 개수 초과 시 중단(0=끔)",
    thresholdBytes:"삭제 용량 초과 시 중단(바이트, 0=끔)",
    conflictRule:"충돌 규칙", ruleSkip:"건너뜀(아래에서 파일별 선택)",
    ruleLeft:"왼쪽 선택", ruleRight:"오른쪽 선택", ruleNewest:"최신 선택",
    ruleLargest:"큰 파일 선택", ruleKeepBoth:"둘 다 보관",
    conflictHint:"또는 충돌 행마다 왼쪽/오른쪽/둘 다 보관을 고르고 내용을 미리 볼 수 있습니다.",
    notifyDone:"완료 시 데스크톱 알림", autostart:"로그인 시 자동 시작",
    cliHint:"명령줄: omasync --pair 이름 --sync · --left 폴더 --right 폴더 --compare",
    selectAll:"전체 선택", selectNone:"선택 해제", selectInvert:"반전",
    sortBy:"정렬", sortName:"이름", sortSize:"크기", sortDate:"날짜", sortStatus:"상태",
    treeView:"트리", historyClear:"기록 지우기",
    ctxOpen:"열기", ctxReveal:"포함 폴더 열기", ctxCopyPath:"경로 복사",
    ctxExclude:"제외 필터에 추가",
    selectedCount:(n,total)=>`${total}개 중 ${n}개 선택`,
    excludedNote:(n,bytes)=>`필터로 ${n}개 제외 (${bytes})`,
    deleteWarnTrash:"아래 파일은 휴지통으로 이동합니다. 이 목록을 따로 확인하세요.",
    deleteWarnVersion:"아래 파일은 날짜 버전으로 보관한 뒤 제거됩니다. 이 목록을 따로 확인하세요.",
    deleteWarnPermanent:"아래 파일은 휴지통 없이 완전히 삭제됩니다. 이 목록을 따로 확인하세요.",
    thresholdWarn:"삭제 기준을 초과했습니다 — 진행하려면 체크하세요.",
    preview:"미리보기", conflictChoice:"선택",
    historyEmpty:"아직 동기화 기록이 없습니다.",
    historySummary:(n)=>`기록 ${n}개. 아래에서 내보내거나 지울 수 있습니다.`,
    exportedTo:(path)=>`내보냄: ${path}`,
    watchOn:"폴더 감시 켜짐(감시 표시된 쌍)", watchOff:"폴더 감시 꺼짐",
    reasonPermissions:"권한 다름", reasonDestNewer:"도착 쪽이 최신 — 유지",
    reasonCaseOnly:"이름 대소문자만 다름", reasonConflictLeft:"충돌: 왼쪽 선택",
    reasonConflictRight:"충돌: 오른쪽 선택", reasonConflictNewest:"충돌: 최신 선택",
    reasonConflictLargest:"충돌: 큰 파일 선택", reasonConflictKeepBoth:"충돌: 둘 다 보관",
    actKeepBoth:"둘 다 보관", actChmodRight:"권한 → 오른쪽", actChmodLeft:"권한 → 왼쪽",
    resultExtra:(o)=>` · 휴지통 ${o.trashed||0} · 검증 ${o.verified||0}` +
      (o.remaining_actions?` · 남은 작업 ${o.remaining_actions}`:" · 검증 깨끗함"),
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

const DEFAULT_OPTIONS = {
  exclude_patterns:[], include_patterns:[], exclude_dirs:[],
  min_size_bytes:0, max_size_bytes:0, recent_days:0, include_hidden:true,
  hash_compare:false, hash_cache:true, hash_verify:true, compare_permissions:false,
  time_tolerance_ms:2000, symlink_mode:"skip", concurrency:4, speed_limit_kbps:0,
  delete_mode:"trash", backup_versions:true, backup_keep:5, conflict_rule:"skip",
  sync_mode:"standard", custom_left_only:"", custom_right_only:"",
  custom_different:"", custom_conflict:"", verify_after:true, retry_failed:true,
  resume:true, use_hardlink:false, delete_threshold_count:0,
  delete_threshold_bytes:0, threshold_confirmed:false,
};
const state = {
  settings: { theme:"caramel", language:"en", direction:"both",
    propagate_deletes:false, last_left:"", last_right:"",
    options:{...DEFAULT_OPTIONS}, recent_folders:[], autostart:false, notify:true },
  pairs: [],
  dataPath: "",
  plan: null,
  planStale: false,
  filter: "actions",
  running: false,
  progressStart: 0,
  selected: new Set(),
  conflictChoices: {},
  sort: "name",
  tree: false,
  watchOn: false,
  lastOutcome: null,
  fileRows: new Map(),
  lastClickedRel: null,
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
    right_mtime_ms: rs == null ? null : 1699000000000,
    selected: true, left_hash: ls ? "a".repeat(64) : null,
    right_hash: rs ? "b".repeat(64) : null,
    left_mode: 0o644, right_mode: 0o644, link_target: null,
  });
  const entries = [
    e("notes/todo.txt","file","same","none","",120,120),
    e("photos/new.jpg","file","left_only","copy_lr","",2400000,null),
    e("photos/family-2026.jpg","file","left_only","copy_lr","",3100000,null),
    e("music/live.flac","file","left_only","copy_lr","",28000000,null),
    e("backup/old.zip","file","right_only","delete_right","",null,98000000),
    e("doc/report.odt","file","different","copy_lr","newer_left",54000,51000),
    e("doc/shared.txt","file","conflict","skip_conflict","both_changed",800,760),
    e("doc/budget.ods","file","conflict","skip_conflict","both_changed",42000,41000),
    e("new-folder","dir","left_only","mkdir_right","",null,null),
  ];
  const copies = entries.filter((x) => x.action.startsWith("copy"));
  return {
    left: $("leftPath").value || "/home/user/Documents",
    right: $("rightPath").value || "/mnt/nfs/Documents",
    direction: state.settings.direction,
    propagate_deletes: $("propagateDeletes").checked,
    baseline_used: true, entries,
    counts: { same:1, left_only:4, right_only:1, different:1, conflict:2,
      same_bytes:120, left_only_bytes:33500000, right_only_bytes:98000000,
      different_bytes:54000, conflict_bytes:42800 },
    copy_files: copies.length,
    copy_bytes: copies.reduce((a,x)=>a+(x.left_size||0),0),
    mkdir_count:1, delete_files:1, delete_bytes:98000000,
    skipped_links:1, errors:[],
    options: collectOptions(), excluded_count: 7, excluded_bytes: 123456,
    threshold_exceeded: false,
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
  if (cmd === "set_selection_cmd") {
    const plan = state.plan || demoPlan();
    plan.entries.forEach((e) => { e.selected = args.selected.includes(e.rel); });
    return plan;
  }
  if (cmd === "resolve_conflicts_cmd") {
    const plan = state.plan || demoPlan();
    plan.entries.forEach((e) => {
      const c = args.choices[e.rel];
      if (e.category === "conflict" && c === "left") { e.category="different"; e.action="copy_lr"; }
      if (e.category === "conflict" && c === "right") { e.category="different"; e.action="copy_rl"; }
      if (e.category === "conflict" && c === "keep_both") { e.action="keep_both"; }
    });
    return plan;
  }
  if (cmd === "history_cmd") return [
    { id:"1", ts_ms: Date.now()-3600000, pair_name:"Documents",
      left:"/home/user/Documents", right:"/mnt/nfs/Documents", direction:"both",
      status:"done", copied:12, created:1, deleted:2, trashed:2, failed:0,
      skipped_conflicts:1, bytes_copied:33500000, elapsed_ms:4200, results:[] },
    { id:"2", ts_ms: Date.now()-86400000, pair_name:"Photos",
      left:"/home/user/Pictures", right:"/mnt/backup/Pictures", direction:"lr",
      status:"failed", copied:40, created:0, deleted:0, trashed:0, failed:1,
      skipped_conflicts:0, bytes_copied:120000000, elapsed_ms:9100, results:[] },
  ];
  if (cmd === "export_cmd") return "/home/user/Downloads/omasync-" + args.kind + "." + args.format;
  if (cmd === "conflict_preview_cmd") return {
    rel: args.rel, left_path:"/home/user/Documents/"+args.rel,
    right_path:"/mnt/nfs/Documents/"+args.rel, left_size:800, right_size:760,
    left_text:"left version\nline two changed on the left\ncommon end\n",
    right_text:"right version\nline two changed on the right\ncommon end\n",
    left_binary:false, right_binary:false,
    left_hash:"a".repeat(64), right_hash:"b".repeat(64) };
  if (cmd === "set_watch_cmd") return args.enabled;
  if (cmd === "autostart_cmd" || cmd === "clear_history_cmd") return demoCall("get_state");
  if (cmd === "retry_failed_cmd" || cmd === "sync_pair_cmd") return demoCall("start_cmd");
  if (cmd === "sync_all_pairs_cmd") return [await demoCall("start_cmd")];
  if (cmd === "start_cmd") {
    return { direction: state.settings.direction, cancelled:false,
      results: demoPlan().entries.map((x) => ({ rel:x.rel, action:x.action,
        status: x.action.startsWith("copy") ? "copied"
          : x.action === "skip_conflict" ? "skipped_conflict" : "kept",
        bytes: x.left_size || 0, message: x.reason })),
      copied:4, created:1, deleted:1, trashed:1, versioned:0, backed_up:4,
      verified:4, verify_failed:0, moved:0, skipped_selected:0,
      remaining_actions:0, skipped_conflicts:2, kept:0, failed:0,
      bytes_copied:33554000, elapsed_ms:2400 };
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
    keep_both: t("actKeepBoth"), chmod_right: t("actChmodRight"),
    chmod_left: t("actChmodLeft"),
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
    permissions: t("reasonPermissions"), dest_newer: t("reasonDestNewer"),
    case_only: t("reasonCaseOnly"), conflict_left: t("reasonConflictLeft"),
    conflict_right: t("reasonConflictRight"), conflict_newest: t("reasonConflictNewest"),
    conflict_largest: t("reasonConflictLargest"),
    conflict_keep_both: t("reasonConflictKeepBoth"),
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
    (p.excluded_count ? ` · ${esc(t("excludedNote", p.excluded_count, fmtBytes(p.excluded_bytes)))}` : "") +
    (state.planStale ? ` <b class="danger-text">${esc(t("stale"))}</b>` : "");
  $("countBadge").textContent = t("compareDone", p.entries.length);
}

const ACTIONABLE = ["copy_lr","copy_rl","mkdir_left","mkdir_right",
  "delete_left","delete_right","keep_both","chmod_left","chmod_right"];
function entryRow(e, top) {
  const icon = e.kind === "dir" ? "📁" : e.kind === "link" ? "🔗"
    : e.kind === "mismatch" ? "⚠️" : "📄";
  const isDelete = e.action.startsWith("delete");
  const isCopy = e.action.startsWith("copy") || e.action.startsWith("mkdir")
    || e.action === "keep_both";
  const tagCls = e.category === "conflict" || isDelete ? "status-tag bad"
    : isCopy ? "status-tag act" : "status-tag";
  const sizes = `${fmtBytes(e.left_size)} | ${fmtBytes(e.right_size)}`;
  const reason = reasonLabel(e.reason);
  const depth = state.tree ? (e.rel.split("/").length - 1) : 0;
  const check = ACTIONABLE.includes(e.action)
    ? `<input type="checkbox" class="pick" data-rel="${esc(e.rel)}"
        ${state.selected.has(e.rel) ? "checked" : ""}>` : "";
  const conflictCtl = e.category === "conflict"
    ? `<select class="conflict-choice" data-rel="${esc(e.rel)}" title="${esc(t("conflictChoice"))}">
         <option value="" ${!state.conflictChoices[e.rel] ? "selected" : ""}>${esc(t("ruleSkip"))}</option>
         <option value="left" ${state.conflictChoices[e.rel]==="left" ? "selected" : ""}>${esc(t("ruleLeft"))}</option>
         <option value="right" ${state.conflictChoices[e.rel]==="right" ? "selected" : ""}>${esc(t("ruleRight"))}</option>
         <option value="keep_both" ${state.conflictChoices[e.rel]==="keep_both" ? "selected" : ""}>${esc(t("ruleKeepBoth"))}</option>
       </select>
       <button class="mini-btn conflict-preview" data-rel="${esc(e.rel)}">${esc(t("preview"))}</button>`
    : "";
  const style = (top != null ? `top:${top}px;` : "") +
    (depth ? `padding-left:${8 + depth * 18}px;` : "");
  return `<div class="entry-row ${e.category === "conflict" ? "conflict" : ""} ${isDelete ? "delete-row" : ""}"
      data-rel="${esc(e.rel)}" style="${style}">
    ${check}<span class="icon">${icon}</span>
    <span class="rel" title="${esc(e.rel)}">${esc(e.rel)}</span>
    ${reason ? `<span class="reason">${esc(reason)}</span>` : ""}
    ${conflictCtl}
    <span class="sizes">${sizes}</span>
    <span class="${tagCls}">${esc(actionLabel(e.action))}</span>
  </div>`;
}
function updateSelBadge() {
  const total = state.plan
    ? state.plan.entries.filter((e) => ACTIONABLE.includes(e.action)).length : 0;
  $("selBadge").textContent = total ? t("selectedCount", state.selected.size, total) : "";
}
function visibleRows() {
  const p = state.plan;
  if (!p) return [];
  const q = $("search").value.trim().toLowerCase();
  let rows = p.entries.filter((e) => {
    if (state.filter === "actions") {
      if (e.action === "none") return false;
    } else if (state.filter !== "all" && e.category !== state.filter) {
      return false;
    }
    return !q || e.rel.toLowerCase().includes(q);
  });
  const size = (e) => Math.max(e.left_size || 0, e.right_size || 0);
  const date = (e) => Math.max(e.left_mtime_ms || 0, e.right_mtime_ms || 0);
  rows.sort((a, b) => {
    if (state.sort === "size") return size(b) - size(a);
    if (state.sort === "date") return date(b) - date(a);
    if (state.sort === "status") return a.category.localeCompare(b.category)
      || a.rel.localeCompare(b.rel);
    return a.rel.localeCompare(b.rel);
  });
  return rows;
}
const ROW_H = 34;
function renderList() {
  const list = $("entryList");
  const p = state.plan;
  updateSelBadge();
  if (!p) {
    list.innerHTML = `<div class="list-note">${esc(t("emptyNote"))}</div>`;
    return;
  }
  const rows = visibleRows();
  if (!rows.length) {
    list.innerHTML = `<div class="list-note">${esc(t("nothingToDo"))}</div>`;
    return;
  }
  if (rows.length <= 300) {
    list.innerHTML = rows.map((e) => entryRow(e)).join("");
    return;
  }
  // Virtual list: only the visible window is in the DOM.
  const scrollTop = list.scrollTop;
  const start = Math.max(0, Math.floor(scrollTop / ROW_H) - 10);
  const count = Math.ceil(list.clientHeight / ROW_H) + 20;
  const slice = rows.slice(start, start + count);
  list.innerHTML = `<div class="virtual-spacer" style="height:${rows.length * ROW_H}px">` +
    slice.map((e, i) => entryRow(e, (start + i) * ROW_H)).join("") + "</div>";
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
  const actionable = p && p.entries.some((e) =>
    ACTIONABLE.includes(e.action) && state.selected.has(e.rel));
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
  state.settings.options = collectOptions();
  state.settings.notify = $("optNotify").checked;
  state.settings.autostart = $("optAutostart").checked;
  try {
    const view = await call("save_settings", { settings: state.settings });
    if (view) { state.settings = view.settings; state.pairs = view.pairs; }
  } catch (e) { /* keep working; next save retries */ }
}

// ---------------------------------------------------------------- options
const splitList = (v) => v.split(",").map((x) => x.trim()).filter(Boolean);
const joinList = (v) => (v || []).join(", ");
function collectOptions() {
  return {
    exclude_patterns: splitList($("optExclude").value),
    include_patterns: splitList($("optInclude").value),
    exclude_dirs: splitList($("optExcludeDirs").value),
    min_size_bytes: Number($("optMinSize").value) || 0,
    max_size_bytes: Number($("optMaxSize").value) || 0,
    recent_days: Number($("optRecentDays").value) || 0,
    include_hidden: $("optHidden").checked,
    hash_compare: $("optHashCompare").checked,
    hash_cache: $("optHashCache").checked,
    hash_verify: $("optHashVerify").checked,
    compare_permissions: $("optComparePerms").checked,
    time_tolerance_ms: (Number($("optTolerance").value) || 0) * 1000,
    symlink_mode: $("optSymlink").value,
    concurrency: Number($("optConcurrency").value) || 4,
    speed_limit_kbps: Number($("optSpeedLimit").value) || 0,
    delete_mode: $("optDeleteMode").value,
    backup_versions: $("optBackupVersions").checked,
    backup_keep: Number($("optBackupKeep").value) || 5,
    conflict_rule: $("optConflictRule").value,
    sync_mode: $("optSyncMode").value,
    custom_left_only: $("optCustomLeft").value,
    custom_right_only: $("optCustomRight").value,
    custom_different: $("optCustomDiff").value,
    custom_conflict: $("optCustomConflict").value,
    verify_after: $("optVerifyAfter").checked,
    retry_failed: $("optRetry").checked,
    resume: $("optResume").checked,
    use_hardlink: $("optHardlink").checked,
    delete_threshold_count: Number($("optThresholdCount").value) || 0,
    delete_threshold_bytes: Number($("optThresholdBytes").value) || 0,
    threshold_confirmed: false,
  };
}
function applyOptions(o) {
  o = { ...DEFAULT_OPTIONS, ...(o || {}) };
  $("optExclude").value = joinList(o.exclude_patterns);
  $("optInclude").value = joinList(o.include_patterns);
  $("optExcludeDirs").value = joinList(o.exclude_dirs);
  $("optMinSize").value = o.min_size_bytes;
  $("optMaxSize").value = o.max_size_bytes;
  $("optRecentDays").value = o.recent_days;
  $("optHidden").checked = !!o.include_hidden;
  $("optHashCompare").checked = !!o.hash_compare;
  $("optHashCache").checked = !!o.hash_cache;
  $("optHashVerify").checked = !!o.hash_verify;
  $("optComparePerms").checked = !!o.compare_permissions;
  $("optTolerance").value = Math.round((o.time_tolerance_ms ?? 2000) / 1000);
  $("optSymlink").value = o.symlink_mode;
  $("optConcurrency").value = String(o.concurrency);
  $("optSpeedLimit").value = o.speed_limit_kbps;
  $("optDeleteMode").value = o.delete_mode;
  $("optBackupVersions").checked = !!o.backup_versions;
  $("optBackupKeep").value = o.backup_keep;
  $("optConflictRule").value = o.conflict_rule;
  $("optSyncMode").value = o.sync_mode;
  $("optCustomLeft").value = o.custom_left_only || "";
  $("optCustomRight").value = o.custom_right_only || "";
  $("optCustomDiff").value = o.custom_different || "";
  $("optCustomConflict").value = o.custom_conflict || "";
  $("optVerifyAfter").checked = !!o.verify_after;
  $("optRetry").checked = !!o.retry_failed;
  $("optResume").checked = !!o.resume;
  $("optHardlink").checked = !!o.use_hardlink;
  $("optThresholdCount").value = o.delete_threshold_count;
  $("optThresholdBytes").value = o.delete_threshold_bytes;
  $("customRow").classList.toggle("hidden", o.sync_mode !== "custom");
  state.settings.options = o;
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
  applyOptions(p.options);
  $("pairWatch").checked = !!p.watch;
  $("pairAutoSync").checked = !!p.auto_sync;
  $("pairScheduleMin").value = p.schedule_minutes || 0;
  $("pairScheduleTime").value = p.schedule_time || "";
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
      options: collectOptions(),
      watch: $("pairWatch").checked,
      auto_sync: $("pairAutoSync").checked,
      schedule_minutes: Number($("pairScheduleMin").value) || 0,
      schedule_time: $("pairScheduleTime").value.trim(),
      last_run_ms: 0, last_status: "",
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
      options: collectOptions(),
    });
    state.plan = plan;
    state.planStale = false;
    state.selected = new Set(plan.entries
      .filter((e) => ACTIONABLE.includes(e.action)).map((e) => e.rel));
    state.conflictChoices = {};
    $("filterPreview").textContent = plan.excluded_count
      ? t("excludedNote", plan.excluded_count, fmtBytes(plan.excluded_bytes)) : "";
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
  const copies = p.entries.filter((e) => state.selected.has(e.rel) &&
    (e.action.startsWith("copy") || e.action.startsWith("mkdir") || e.action === "keep_both"));
  const deletes = p.entries.filter((e) =>
    state.selected.has(e.rel) && e.action.startsWith("delete"));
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
    $("deleteWarnText").textContent =
      (p.options?.delete_mode === "permanent" ? t("deleteWarnPermanent")
        : p.options?.delete_mode === "version" ? t("deleteWarnVersion")
        : t("deleteWarnTrash")) +
      (p.threshold_exceeded ? " " + t("thresholdWarn") : "");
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
  try {
    if (Object.keys(state.conflictChoices).length) {
      const resolved = await call("resolve_conflicts_cmd",
        { choices: state.conflictChoices });
      if (resolved) {
        state.plan = resolved;
        resolved.entries.filter((e) => ACTIONABLE.includes(e.action))
          .forEach((e) => state.selected.add(e.rel));
      }
    }
    const selectedPlan = await call("set_selection_cmd",
      { selected: [...state.selected] });
    if (selectedPlan) state.plan = selectedPlan;
  } catch (e) { warn(String(e)); return; }
  state.fileRows = new Map();
  $("fileRows").innerHTML = "";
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
    const outcome = await call("start_cmd", {
      pairName: $("pairSelect").value || $("pairName").value.trim() || null,
      thresholdConfirmed: $("deleteChecked").checked,
    });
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
  if (p.rel) updateFileRow(p);
}
function updateFileRow(p) {
  let row = state.fileRows.get(p.rel);
  if (!row) {
    if (state.fileRows.size >= 32) {
      // Drop oldest finished row to bound DOM.
      for (const [rel, r] of state.fileRows) {
        if (r.done) { r.el.remove(); state.fileRows.delete(rel); break; }
      }
    }
    const el = document.createElement("div");
    el.className = "file-row";
    el.innerHTML = `<div class="fr-head"><span class="fr-name"></span>
      <span class="fr-stats"></span></div>
      <div class="progress-wrap"><div class="progress-bar"></div></div>`;
    $("fileRows").prepend(el);
    row = { el, done: false, started: Date.now() };
    state.fileRows.set(p.rel, row);
  }
  const pct = p.file_size > 0
    ? Math.min(100, (p.file_bytes_done / p.file_size) * 100)
    : (p.phase === "done" ? 100 : 0);
  row.el.querySelector(".fr-name").textContent =
    `${actionLabel(p.action)} · ${p.rel}`;
  const speed = p.speed_bps ? fmtBytes(p.speed_bps) + "/s" : "–";
  const eta = p.eta_ms ? fmtDur(p.eta_ms) : "–";
  row.el.querySelector(".fr-stats").textContent =
    `${pct.toFixed(1)}% · ${fmtBytes(p.file_bytes_done)} / ${fmtBytes(p.file_size)}` +
    ` · ${speed} · ETA ${eta} · ${fmtDur(Date.now() - row.started)}` +
    (p.active ? ` · ×${p.active}/${p.concurrency || ""}` : "");
  row.el.querySelector(".progress-bar").style.width = pct.toFixed(1) + "%";
  if (p.phase !== "working") row.done = true;
}

function showResult(o) {
  $("resultTitle").textContent = o.cancelled ? t("resultCancelled")
    : o.failed > 0 ? t("resultFailed") : t("resultDone");
  state.lastOutcome = o;
  $("resultSummary").textContent = t("resultSummary", { ...o,
    bytes: fmtBytes(o.bytes_copied), time: fmtDur(o.elapsed_ms) }) + t("resultExtra", o);
  $("resultRetry").classList.toggle("hidden", !(o.failed > 0));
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
    bytes: fmtBytes(o.bytes_copied), time: fmtDur(o.elapsed_ms) }) + t("resultExtra", o));
}

// ------------------------------------------------------- history/export
async function exportData(kind, format) {
  try {
    const path = await call("export_cmd", { kind, format });
    toast(t("exportedTo", path));
  } catch (e) { warn(String(e)); }
}
async function openHistory() {
  try {
    const history = await call("history_cmd") || [];
    $("historySummary").textContent = t("historySummary", history.length);
    $("historyList").innerHTML = history.length ? history.map((h) =>
      `<div class="history-row">
         <span>${new Date(h.ts_ms).toLocaleString()}</span>
         <span class="rel" title="${esc(h.left)} ⇄ ${esc(h.right)}">
           ${esc(h.pair_name || "")} ${esc(h.left)} ⇄ ${esc(h.right)}</span>
         <span>${esc(h.status)}</span>
         <span>⬆${h.copied} 🗑${h.deleted} ❌${h.failed} · ${fmtBytes(h.bytes_copied)}</span>
       </div>`).join("")
      : `<div class="list-note">${esc(t("historyEmpty"))}</div>`;
    $("historyPanel").classList.remove("hidden");
  } catch (e) { warn(String(e)); }
}
let conflictRel = null;
async function openConflictPreview(rel) {
  conflictRel = rel;
  try {
    const c = await call("conflict_preview_cmd", { rel });
    $("conflictTitle").textContent = rel;
    $("conflictLeftTitle").textContent =
      `⬅ ${c.left_path} (${fmtBytes(c.left_size)})`;
    $("conflictRightTitle").textContent =
      `➡ ${c.right_path} (${fmtBytes(c.right_size)})`;
    $("conflictLeftText").textContent = c.left_binary
      ? `(binary · sha256 ${c.left_hash})` : c.left_text;
    $("conflictRightText").textContent = c.right_binary
      ? `(binary · sha256 ${c.right_hash})` : c.right_text;
    $("conflictPanel").classList.remove("hidden");
  } catch (e) { warn(String(e)); }
}
async function retryFailed() {
  $("resultPanel").classList.add("hidden");
  state.running = true; updateSyncBtn();
  state.progressStart = Date.now();
  state.fileRows = new Map(); $("fileRows").innerHTML = "";
  $("progressPanel").classList.remove("hidden");
  try {
    const outcome = await call("retry_failed_cmd");
    $("progressPanel").classList.add("hidden");
    showResult(outcome);
  } catch (e) {
    $("progressPanel").classList.add("hidden");
    warn(String(e));
  } finally { state.running = false; updateSyncBtn(); }
}
async function syncAllPairs() {
  state.running = true; updateSyncBtn();
  state.progressStart = Date.now();
  state.fileRows = new Map(); $("fileRows").innerHTML = "";
  $("progressPanel").classList.remove("hidden");
  try {
    const outcomes = await call("sync_all_pairs_cmd") || [];
    $("progressPanel").classList.add("hidden");
    if (outcomes.length) showResult(outcomes[outcomes.length - 1]);
    toast(t("syncAll") + ": " + outcomes.length);
  } catch (e) {
    $("progressPanel").classList.add("hidden");
    warn(String(e));
  } finally { state.running = false; updateSyncBtn(); }
}
async function toggleWatch() {
  state.watchOn = !state.watchOn;
  try { await call("set_watch_cmd", { enabled: state.watchOn }); } catch (e) { warn(String(e)); }
  toast(state.watchOn ? t("watchOn") : t("watchOff"));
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

  // v3 menus / options / selection / history
  $("mHistory").onclick = openHistory;
  $("historyBtn").onclick = openHistory;
  $("historyClose").onclick = () => $("historyPanel").classList.add("hidden");
  $("historyExportCsv").onclick = () => exportData("history", "csv");
  $("historyExportJson").onclick = () => exportData("history", "json");
  $("historyExportHtml").onclick = () => exportData("history", "html");
  $("historyClear").onclick = async () => {
    try { await call("clear_history_cmd"); } catch (e) { warn(String(e)); }
    openHistory();
  };
  $("mExportCsv").onclick = () => exportData("plan", "csv");
  $("mExportJson").onclick = () => exportData("plan", "json");
  $("mExportHtml").onclick = () => exportData("plan", "html");
  $("exportPlanBtn").onclick = () => exportData("plan", "csv");
  $("mSyncAll").onclick = syncAllPairs;
  $("syncAllBtn").onclick = syncAllPairs;
  $("mRetry").onclick = retryFailed;
  $("resultRetry").onclick = retryFailed;
  $("mWatch").onclick = toggleWatch;
  $("watchBtn").onclick = toggleWatch;
  $("mAutostart").onclick = async () => {
    $("optAutostart").checked = !$("optAutostart").checked;
    try { await call("autostart_cmd", { enabled: $("optAutostart").checked }); }
    catch (e) { warn(String(e)); }
    saveSettings();
  };
  $("optAutostart").onchange = async () => {
    try { await call("autostart_cmd", { enabled: $("optAutostart").checked }); }
    catch (e) { warn(String(e)); }
    saveSettings();
  };
  document.querySelectorAll("#optTabs .seg").forEach((b) => {
    b.onclick = () => {
      document.querySelectorAll("#optTabs .seg").forEach((x) =>
        x.classList.toggle("active", x === b));
      document.querySelectorAll(".opt-panel").forEach((panel) =>
        panel.classList.toggle("hidden", panel.id !== "opt-" + b.dataset.opttab));
    };
  });
  document.querySelectorAll(".options-box input, .options-box select").forEach((el) => {
    el.addEventListener("change", () => {
      $("customRow").classList.toggle("hidden", $("optSyncMode").value !== "custom");
      markStale(); saveSettings();
    });
  });
  for (const id of ["pairWatch", "pairAutoSync", "pairScheduleMin", "pairScheduleTime"]) {
    $(id).addEventListener("change", markStale);
  }
  const visibleActionable = () => visibleRows()
    .filter((e) => ACTIONABLE.includes(e.action)).map((e) => e.rel);
  $("selAllBtn").onclick = () => {
    visibleActionable().forEach((rel) => state.selected.add(rel));
    renderList(); updateSyncBtn();
  };
  $("selNoneBtn").onclick = () => {
    visibleActionable().forEach((rel) => state.selected.delete(rel));
    renderList(); updateSyncBtn();
  };
  $("selInvertBtn").onclick = () => {
    visibleActionable().forEach((rel) =>
      state.selected.has(rel) ? state.selected.delete(rel) : state.selected.add(rel));
    renderList(); updateSyncBtn();
  };
  $("sortSel").onchange = () => { state.sort = $("sortSel").value; renderList(); };
  $("treeToggle").onchange = () => { state.tree = $("treeToggle").checked; renderList(); };
  $("entryList").addEventListener("scroll", () => {
    if (state.plan && visibleRows().length > 300) renderList();
  });
  $("entryList").addEventListener("change", (ev) => {
    const el = ev.target;
    if (el.classList.contains("pick")) {
      const rel = el.dataset.rel;
      if (ev.shiftKey && state.lastClickedRel) {
        const rels = visibleActionable();
        const a = rels.indexOf(state.lastClickedRel), b = rels.indexOf(rel);
        if (a >= 0 && b >= 0) {
          rels.slice(Math.min(a, b), Math.max(a, b) + 1).forEach((r) =>
            el.checked ? state.selected.add(r) : state.selected.delete(r));
        }
      } else if (el.checked) state.selected.add(rel);
      else state.selected.delete(rel);
      state.lastClickedRel = rel;
      renderList(); updateSyncBtn();
    }
    if (el.classList.contains("conflict-choice")) {
      if (el.value) state.conflictChoices[el.dataset.rel] = el.value;
      else delete state.conflictChoices[el.dataset.rel];
      // A resolved conflict becomes syncable.
      if (el.value) state.selected.add(el.dataset.rel);
      updateSyncBtn();
    }
  });
  $("entryList").addEventListener("click", (ev) => {
    const btn = ev.target.closest(".conflict-preview");
    if (btn) openConflictPreview(btn.dataset.rel);
  });
  // Right-click menu on rows
  let ctxRel = null;
  $("entryList").addEventListener("contextmenu", (ev) => {
    const row = ev.target.closest(".entry-row");
    if (!row) return;
    ev.preventDefault();
    ctxRel = row.dataset.rel;
    const menu = $("contextMenu");
    menu.style.left = ev.clientX + "px";
    menu.style.top = ev.clientY + "px";
    menu.classList.remove("hidden");
  });
  document.addEventListener("click", () => $("contextMenu").classList.add("hidden"));
  const ctxPath = () => {
    const p = state.plan;
    if (!p || !ctxRel) return "";
    const e = p.entries.find((x) => x.rel === ctxRel);
    const root = e && e.left_size == null && e.action !== "copy_lr" ? p.right : p.left;
    return root.replace(/\/$/, "") + "/" + ctxRel;
  };
  $("ctxOpen").onclick = async () => {
    try { await call("open_path", { path: ctxPath() }); } catch (e) { warn(String(e)); }
  };
  $("ctxReveal").onclick = async () => {
    const path = ctxPath();
    try { await call("open_path", { path: path.slice(0, path.lastIndexOf("/")) }); }
    catch (e) { warn(String(e)); }
  };
  $("ctxCopyPath").onclick = async () => {
    try { await navigator.clipboard.writeText(ctxPath()); toast(ctxPath()); }
    catch (e) { toast(ctxPath()); }
  };
  $("ctxExclude").onclick = () => {
    if (!ctxRel) return;
    const cur = $("optExclude").value.trim();
    $("optExclude").value = cur ? cur + ", " + ctxRel : ctxRel;
    markStale(); saveSettings();
    toast(ctxRel);
  };
  $("conflictClose").onclick = () => $("conflictPanel").classList.add("hidden");
  const chooseConflict = (choice) => {
    if (conflictRel) {
      state.conflictChoices[conflictRel] = choice;
      state.selected.add(conflictRel);
    }
    $("conflictPanel").classList.add("hidden");
    renderList(); updateSyncBtn();
  };
  $("conflictUseLeft").onclick = () => chooseConflict("left");
  $("conflictUseRight").onclick = () => chooseConflict("right");
  $("conflictKeepBoth").onclick = () => chooseConflict("keep_both");

  if (listen) {
    listen("sync-progress", (ev) => setProgress(ev.payload));
    listen("watch-changed", (ev) => toast(t("watch") + ": " + ev.payload));
    listen("auto-sync", (ev) => toast(t("autoSync") + ": " + ev.payload));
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
  applyOptions(state.settings.options);
  $("optNotify").checked = state.settings.notify !== false;
  $("optAutostart").checked = !!state.settings.autostart;
  $("recentFolders").innerHTML = (state.settings.recent_folders || [])
    .map((f) => `<option value="${esc(f)}">`).join("");
  setDirection(state.settings.direction || "both", false);
  applyLang();
  if (DEMO) {
    toast(t("demoNote"));
    const shot = new URLSearchParams(location.search).get("shot");
    if (shot) {
      $("leftPath").value = "/home/user/Documents";
      $("rightPath").value = "/mnt/nfs/Documents";
      $("propagateDeletes").checked = true;
      await compare();
      if (shot === "history") await openHistory();
      if (shot === "conflict") await openConflictPreview("doc/shared.txt");
      if (shot === "progress") {
        state.progressStart = Date.now() - 3000;
        $("progressPanel").classList.remove("hidden");
        const demoRows = [
          ["photos/new.jpg", 1800000, 2400000], ["photos/family-2026.jpg", 900000, 3100000],
          ["music/live.flac", 14000000, 28000000], ["doc/report.odt", 54000, 54000],
        ];
        demoRows.forEach(([rel, done, size], i) => setProgress({
          index: i, files_done: i, files_total: 6, file_bytes_done: done,
          file_size: size, total_bytes_done: 16754000, total_bytes: 33554000,
          rel, action: "copy_lr", phase: done >= size ? "done" : "working",
          speed_bps: 5200000, eta_ms: 2200, elapsed_ms: 3000,
          active: 4, concurrency: 4 }));
      }
    }
  }
}

init();
