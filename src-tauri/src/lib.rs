use omasync_core::{
    append_history, append_log, autostart_desktop, baseline_key, data_dir, downloads_dir,
    execute_with_options, export_history, export_plan, folder_fingerprint, hash_file, load_store,
    make_history, now_ms, pair_due, parse_cli, plan_sync_with_options, recount_plan,
    resolve_conflicts, save_store, set_selection, update_baseline, write_export, HistoryRecord,
    Outcome, Pair, Plan, Progress, Settings, Store, SyncOptions, CLI_HELP,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

struct AppState {
    store: Mutex<Store>,
    dir: PathBuf,
    plan: Mutex<Option<Plan>>,
    last_plan: Mutex<Option<Plan>>,
    last_outcome: Mutex<Option<Outcome>>,
    cancel: Arc<AtomicBool>,
    running: AtomicBool,
    watch_enabled: AtomicBool,
    fingerprints: Mutex<HashMap<String, String>>,
}

#[derive(Serialize, Clone)]
struct StateView {
    settings: Settings,
    pairs: Vec<Pair>,
    data_path: String,
    history_count: usize,
}

fn which(bin: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {bin}")])
        .stdout(Stdio::null()).stderr(Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false)
}
fn is_arch() -> bool { which("pacman") && !which("apt") }

fn run_cmd(argv: &[String]) -> Result<String, String> {
    if argv.is_empty() { return Err("empty command".into()); }
    match Command::new(&argv[0]).args(&argv[1..]).output() {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).to_string()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() { format!("{} exited with {}", argv[0], out.status) }
                else { format!("{}: {}", argv[0], err) })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
            Err(format!("{} is not installed", argv[0])),
        Err(e) => Err(format!("{}: {e}", argv[0])),
    }
}

fn persist(state: &AppState, store: &Store) { let _ = save_store(&state.dir, store); }

fn view(state: &AppState) -> StateView {
    let store = state.store.lock().unwrap();
    StateView {
        settings: store.settings.clone(),
        pairs: store.pairs.clone(),
        data_path: state.dir.join("state.json").display().to_string(),
        history_count: store.history.len(),
    }
}

fn notify(state: &AppState, title: &str, body: &str) {
    let enabled = state.store.lock().unwrap().settings.notify;
    if enabled && which("notify-send") {
        let _ = Command::new("notify-send").args([title, body])
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

#[tauri::command]
fn get_state(state: tauri::State<'_, Arc<AppState>>) -> StateView { view(&state) }

#[tauri::command]
fn save_settings(state: tauri::State<'_, Arc<AppState>>, mut settings: Settings)
    -> Result<StateView, String> {
    settings.normalize();
    {
        let mut store = state.store.lock().unwrap();
        // Keep recent folders accumulated by compare.
        if settings.recent_folders.is_empty() {
            settings.recent_folders = store.settings.recent_folders.clone();
        }
        store.settings = settings;
        persist(&state, &store);
    }
    Ok(view(&state))
}

#[tauri::command]
fn save_pair(state: tauri::State<'_, Arc<AppState>>, mut pair: Pair)
    -> Result<StateView, String> {
    if pair.name.trim().is_empty() { return Err("give the pair a name first".into()); }
    if pair.left.trim().is_empty() || pair.right.trim().is_empty() {
        return Err("choose both folders first".into());
    }
    pair.options.normalize();
    if !matches!(pair.direction.as_str(), "lr" | "rl" | "both") { pair.direction = "both".into(); }
    {
        let mut store = state.store.lock().unwrap();
        if let Some(existing) = store.pairs.iter_mut().find(|p| p.name == pair.name) {
            // Preserve run bookkeeping on update.
            pair.last_run_ms = existing.last_run_ms;
            pair.last_status = existing.last_status.clone();
            *existing = pair;
        } else {
            store.pairs.push(pair);
        }
        store.pairs.sort_by(|a, b| a.name.cmp(&b.name));
        persist(&state, &store);
    }
    Ok(view(&state))
}

#[tauri::command]
fn delete_pair(state: tauri::State<'_, Arc<AppState>>, name: String)
    -> Result<StateView, String> {
    {
        let mut store = state.store.lock().unwrap();
        store.pairs.retain(|p| p.name != name);
        persist(&state, &store);
    }
    Ok(view(&state))
}

fn picker_start(current: &str) -> String {
    if PathBuf::from(current).is_dir() { current.to_string() }
    else { std::env::var("HOME").unwrap_or_else(|_| ".".into()) }
}

#[tauri::command]
async fn pick_folder_cmd(current: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let start = picker_start(&current);
        if which("kdialog") {
            return match run_cmd(&["kdialog".into(), "--getexistingdirectory".into(), start]) {
                Ok(out) => { let p = out.trim().to_string();
                    Ok(if p.is_empty() { None } else { Some(p) }) }
                Err(_) => Ok(None),
            };
        }
        if which("zenity") {
            return match run_cmd(&["zenity".into(), "--file-selection".into(),
                "--directory".into(), format!("--filename={start}/")]) {
                Ok(out) => { let p = out.trim().to_string();
                    Ok(if p.is_empty() { None } else { Some(p) }) }
                Err(_) => Ok(None),
            };
        }
        Err(format!("No file picker found (kdialog/zenity). Type the folder path instead, or install: {}",
            if is_arch() { "sudo pacman -S kdialog" } else { "sudo apt install kdialog" }))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn compare_cmd(
    state: tauri::State<'_, Arc<AppState>>,
    left: String, right: String, direction: String,
    propagate_deletes: bool, options: Option<SyncOptions>,
) -> Result<Plan, String> {
    if state.running.load(Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let (baseline, default_options) = {
        let store = state.store.lock().unwrap();
        (store.baselines.get(&baseline_key(&left, &right)).cloned(),
         store.settings.options.clone())
    };
    let options = options.unwrap_or(default_options);
    let (l2, r2) = (left.clone(), right.clone());
    let plan = tauri::async_runtime::spawn_blocking(move || {
        plan_sync_with_options(&l2, &r2, &direction, propagate_deletes,
            baseline.as_ref(), &options)
    }).await.map_err(|e| e.to_string())??;
    {
        let mut store = state.store.lock().unwrap();
        for folder in [&left, &right] {
            store.settings.recent_folders.retain(|f| f != folder);
            store.settings.recent_folders.insert(0, folder.clone());
        }
        store.settings.recent_folders.truncate(12);
        persist(&state, &store);
    }
    *state.plan.lock().unwrap() = Some(plan.clone());
    Ok(plan)
}

#[tauri::command]
fn set_selection_cmd(state: tauri::State<'_, Arc<AppState>>, selected: Vec<String>)
    -> Result<Plan, String> {
    let mut guard = state.plan.lock().unwrap();
    let plan = guard.as_mut().ok_or("compare first")?;
    set_selection(plan, &selected.into_iter().collect::<BTreeSet<_>>());
    Ok(plan.clone())
}

#[tauri::command]
fn resolve_conflicts_cmd(state: tauri::State<'_, Arc<AppState>>,
    choices: BTreeMap<String, String>) -> Result<Plan, String> {
    let mut guard = state.plan.lock().unwrap();
    let plan = guard.as_mut().ok_or("compare first")?;
    resolve_conflicts(plan, &choices);
    Ok(plan.clone())
}

/// Run a plan end-to-end: progress events, baseline, history, log,
/// pair bookkeeping, desktop notification. Caller owns `running`.
fn run_plan(app: Option<&tauri::AppHandle>, state: &Arc<AppState>,
            plan: &Plan, pair_name: &str) -> Outcome {
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    let app_clone = app.cloned();
    let last_emit = Mutex::new(Instant::now() - Duration::from_millis(200));
    let outcome = execute_with_options(plan, &plan.options, &cancel, &|p: Progress| {
        if let Some(app) = &app_clone {
            let mut last = last_emit.lock().unwrap();
            if p.phase != "working" || last.elapsed() >= Duration::from_millis(60) {
                *last = Instant::now();
                let _ = app.emit("sync-progress", p);
            }
        }
    });
    {
        let mut store = state.store.lock().unwrap();
        let key = baseline_key(&plan.left, &plan.right);
        let old = store.baselines.get(&key).cloned();
        let baseline = update_baseline(old.as_ref(), plan, &outcome);
        store.baselines.insert(key, baseline);
        append_history(&mut store, make_history(pair_name, plan, &outcome));
        if let Some(pair) = store.pairs.iter_mut().find(|p| p.name == pair_name) {
            pair.last_run_ms = now_ms();
            pair.last_status = if outcome.cancelled { "cancelled".into() }
                else if outcome.failed > 0 { format!("failed {}", outcome.failed) }
                else { "done".into() };
        }
        persist(state, &store);
    }
    append_log(&state.dir, &format!(
        "pair={} {} -> {} copied={} deleted={} trashed={} failed={} bytes={} elapsed_ms={}",
        pair_name, plan.left, plan.right, outcome.copied, outcome.deleted,
        outcome.trashed, outcome.failed, outcome.bytes_copied, outcome.elapsed_ms));
    *state.last_plan.lock().unwrap() = Some(plan.clone());
    *state.last_outcome.lock().unwrap() = Some(outcome.clone());
    notify(state, "OMA-Sync",
        &format!("Copied {} · Deleted {} · Failed {}",
            outcome.copied, outcome.deleted, outcome.failed));
    outcome
}

#[tauri::command]
async fn start_cmd(app: tauri::AppHandle, state: tauri::State<'_, Arc<AppState>>,
    pair_name: Option<String>, threshold_confirmed: Option<bool>)
    -> Result<Outcome, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let mut plan = match state.plan.lock().unwrap().clone() {
        Some(p) => p,
        None => {
            state.running.store(false, Ordering::SeqCst);
            return Err("compare first — there is no plan to run".into());
        }
    };
    if threshold_confirmed == Some(true) {
        plan.options.threshold_confirmed = true;
        recount_plan(&mut plan);
    }
    let state2 = state.inner().clone();
    let pair_name = pair_name.unwrap_or_default();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        run_plan(Some(&app), &state2, &plan, &pair_name)
    }).await.map_err(|e| e.to_string())?;
    state.running.store(false, Ordering::SeqCst);
    *state.plan.lock().unwrap() = None;
    Ok(outcome)
}

/// Re-run only the failed items from the last sync.
#[tauri::command]
async fn retry_failed_cmd(app: tauri::AppHandle, state: tauri::State<'_, Arc<AppState>>)
    -> Result<Outcome, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let plan = {
        let last_plan = state.last_plan.lock().unwrap().clone();
        let last_outcome = state.last_outcome.lock().unwrap().clone();
        match (last_plan, last_outcome) {
            (Some(mut plan), Some(outcome)) => {
                let failed: BTreeSet<String> = outcome.results.iter()
                    .filter(|r| r.status == "failed").map(|r| r.rel.clone()).collect();
                if failed.is_empty() {
                    state.running.store(false, Ordering::SeqCst);
                    return Err("no failed items to retry".into());
                }
                for e in &mut plan.entries { e.selected = failed.contains(&e.rel); }
                plan.options.retry_failed = false;
                recount_plan(&mut plan);
                plan
            }
            _ => {
                state.running.store(false, Ordering::SeqCst);
                return Err("nothing has run yet".into());
            }
        }
    };
    let state2 = state.inner().clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        run_plan(Some(&app), &state2, &plan, "")
    }).await.map_err(|e| e.to_string())?;
    state.running.store(false, Ordering::SeqCst);
    Ok(outcome)
}

fn pair_plan(state: &Arc<AppState>, pair: &Pair, auto: bool) -> Result<Plan, String> {
    let baseline = {
        let store = state.store.lock().unwrap();
        store.baselines.get(&baseline_key(&pair.left, &pair.right)).cloned()
    };
    let mut options = pair.options.clone();
    // Automatic runs never permanently delete: downgrade to trash.
    if auto && options.delete_mode == "permanent" {
        options.delete_mode = "trash".into();
    }
    plan_sync_with_options(&pair.left, &pair.right, &pair.direction,
        pair.propagate_deletes, baseline.as_ref(), &options)
}

#[tauri::command]
async fn sync_pair_cmd(app: tauri::AppHandle, state: tauri::State<'_, Arc<AppState>>,
    name: String) -> Result<Outcome, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let pair = {
        let store = state.store.lock().unwrap();
        store.pairs.iter().find(|p| p.name == name).cloned()
    };
    let pair = match pair {
        Some(p) => p,
        None => { state.running.store(false, Ordering::SeqCst);
                  return Err(format!("no saved pair named {name}")); }
    };
    let state2 = state.inner().clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let plan = pair_plan(&state2, &pair, false)?;
        Ok::<Outcome, String>(run_plan(Some(&app), &state2, &plan, &pair.name))
    }).await.map_err(|e| e.to_string())?;
    state.running.store(false, Ordering::SeqCst);
    result
}

/// Sync every saved pair, one after another (one-to-many via pairs).
#[tauri::command]
async fn sync_all_pairs_cmd(app: tauri::AppHandle, state: tauri::State<'_, Arc<AppState>>)
    -> Result<Vec<Outcome>, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let pairs = state.store.lock().unwrap().pairs.clone();
    if pairs.is_empty() {
        state.running.store(false, Ordering::SeqCst);
        return Err("no saved pairs".into());
    }
    let state2 = state.inner().clone();
    let outcomes = tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        for pair in &pairs {
            if state2.cancel.load(Ordering::SeqCst) { break; }
            match pair_plan(&state2, pair, false) {
                Ok(plan) => out.push(run_plan(Some(&app), &state2, &plan, &pair.name)),
                Err(e) => append_log(&state2.dir, &format!("pair={} plan failed: {e}", pair.name)),
            }
        }
        out
    }).await.map_err(|e| e.to_string())?;
    state.running.store(false, Ordering::SeqCst);
    Ok(outcomes)
}

#[tauri::command]
fn cancel_cmd(state: tauri::State<'_, Arc<AppState>>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn history_cmd(state: tauri::State<'_, Arc<AppState>>) -> Vec<HistoryRecord> {
    let mut history = state.store.lock().unwrap().history.clone();
    history.reverse();
    history
}

#[tauri::command]
fn clear_history_cmd(state: tauri::State<'_, Arc<AppState>>) -> StateView {
    {
        let mut store = state.store.lock().unwrap();
        store.history.clear();
        persist(&state, &store);
    }
    view(&state)
}

/// Export compare plan or history as csv/json/html into Downloads.
#[tauri::command]
fn export_cmd(state: tauri::State<'_, Arc<AppState>>, kind: String, format: String)
    -> Result<String, String> {
    let (stem, content) = if kind == "history" {
        let history = state.store.lock().unwrap().history.clone();
        ("omasync-history", export_history(&history, &format))
    } else {
        let plan = state.plan.lock().unwrap().clone()
            .or_else(|| state.last_plan.lock().unwrap().clone())
            .ok_or("compare first — nothing to export")?;
        ("omasync-compare", export_plan(&plan, &format))
    };
    let path = write_export(&downloads_dir(), stem, &format, &content)
        .map_err(|e| format!("export failed: {e}"))?;
    Ok(path.display().to_string())
}

#[derive(Serialize)]
struct ConflictPreview {
    rel: String,
    left_path: String, right_path: String,
    left_size: Option<u64>, right_size: Option<u64>,
    left_text: String, right_text: String,
    left_binary: bool, right_binary: bool,
    left_hash: String, right_hash: String,
}

fn text_preview(path: &PathBuf) -> (String, bool) {
    match std::fs::read(path) {
        Ok(bytes) => {
            let slice = &bytes[..bytes.len().min(64 * 1024)];
            if slice.contains(&0) { return (String::new(), true); }
            (String::from_utf8_lossy(slice).to_string(), false)
        }
        Err(_) => (String::new(), true),
    }
}

#[tauri::command]
fn conflict_preview_cmd(state: tauri::State<'_, Arc<AppState>>, rel: String)
    -> Result<ConflictPreview, String> {
    let plan = state.plan.lock().unwrap().clone()
        .or_else(|| state.last_plan.lock().unwrap().clone())
        .ok_or("compare first")?;
    let entry = plan.entries.iter().find(|e| e.rel == rel)
        .ok_or("not in compare result")?;
    let left_path = PathBuf::from(&plan.left).join(&rel);
    let right_path = PathBuf::from(&plan.right).join(&rel);
    let (left_text, left_binary) = text_preview(&left_path);
    let (right_text, right_binary) = text_preview(&right_path);
    Ok(ConflictPreview {
        rel, left_path: left_path.display().to_string(),
        right_path: right_path.display().to_string(),
        left_size: entry.left_size, right_size: entry.right_size,
        left_text, right_text, left_binary, right_binary,
        left_hash: hash_file(&left_path).unwrap_or_default(),
        right_hash: hash_file(&right_path).unwrap_or_default(),
    })
}

#[tauri::command]
fn set_watch_cmd(state: tauri::State<'_, Arc<AppState>>, enabled: bool) -> bool {
    state.watch_enabled.store(enabled, Ordering::SeqCst);
    if enabled { state.fingerprints.lock().unwrap().clear(); }
    enabled
}

#[tauri::command]
fn autostart_cmd(state: tauri::State<'_, Arc<AppState>>, enabled: bool)
    -> Result<StateView, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(home).join(".config/autostart");
    let file = dir.join("omasync.desktop");
    if enabled {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string()).unwrap_or_else(|_| "omasync".into());
        std::fs::write(&file, autostart_desktop(&exe)).map_err(|e| e.to_string())?;
    } else {
        let _ = std::fs::remove_file(&file);
    }
    {
        let mut store = state.store.lock().unwrap();
        store.settings.autostart = enabled;
        persist(&state, &store);
    }
    Ok(view(&state))
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    Command::new("xdg-open").arg(&path)
        .stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .map(|_| ()).map_err(|e| format!("xdg-open: {e}"))
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) { app.exit(0); }

/// Background watch + schedule loop. Watch: fingerprint both folders
/// of watch pairs; on change, emit and (only if the pair is marked
/// auto-sync) sync. Schedule: due pairs with auto-sync run.
fn spawn_background(app: tauri::AppHandle, state: Arc<AppState>) {
    std::thread::spawn(move || {
        let mut tick: u64 = 0;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            tick += 1;
            if state.running.load(Ordering::SeqCst) { continue; }
            let pairs = state.store.lock().unwrap().pairs.clone();
            // Schedule check every ~30 s.
            if tick % 15 == 0 {
                for pair in &pairs {
                    if pair.auto_sync && pair_due(pair, now_ms())
                        && !state.running.swap(true, Ordering::SeqCst) {
                        if let Ok(plan) = pair_plan(&state, pair, true) {
                            let _ = app.emit("auto-sync", &pair.name);
                            run_plan(Some(&app), &state, &plan, &pair.name);
                        }
                        state.running.store(false, Ordering::SeqCst);
                    }
                }
            }
            if !state.watch_enabled.load(Ordering::SeqCst) { continue; }
            for pair in &pairs {
                if !pair.watch { continue; }
                let fp = format!("{}|{}",
                    folder_fingerprint(&PathBuf::from(&pair.left)),
                    folder_fingerprint(&PathBuf::from(&pair.right)));
                let changed = {
                    let mut map = state.fingerprints.lock().unwrap();
                    match map.get(&pair.name) {
                        None => { map.insert(pair.name.clone(), fp); false }
                        Some(old) if *old != fp => { map.insert(pair.name.clone(), fp); true }
                        _ => false,
                    }
                };
                if changed {
                    let _ = app.emit("watch-changed", &pair.name);
                    if pair.auto_sync && !state.running.swap(true, Ordering::SeqCst) {
                        if let Ok(plan) = pair_plan(&state, pair, true) {
                            run_plan(Some(&app), &state, &plan, &pair.name);
                            // Refresh fingerprint after our own sync.
                            let fp2 = format!("{}|{}",
                                folder_fingerprint(&PathBuf::from(&pair.left)),
                                folder_fingerprint(&PathBuf::from(&pair.right)));
                            state.fingerprints.lock().unwrap()
                                .insert(pair.name.clone(), fp2);
                        }
                        state.running.store(false, Ordering::SeqCst);
                    }
                }
            }
        }
    });
}

pub fn run() {
    let dir = data_dir();
    let store = load_store(&dir);
    let state = Arc::new(AppState {
        store: Mutex::new(store), dir,
        plan: Mutex::new(None), last_plan: Mutex::new(None),
        last_outcome: Mutex::new(None),
        cancel: Arc::new(AtomicBool::new(false)),
        running: AtomicBool::new(false),
        watch_enabled: AtomicBool::new(false),
        fingerprints: Mutex::new(HashMap::new()),
    });
    let bg_state = state.clone();
    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            spawn_background(app.handle().clone(), bg_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state, save_settings, save_pair, delete_pair, pick_folder_cmd,
            compare_cmd, set_selection_cmd, resolve_conflicts_cmd, start_cmd,
            retry_failed_cmd, sync_pair_cmd, sync_all_pairs_cmd, cancel_cmd,
            history_cmd, clear_history_cmd, export_cmd, conflict_preview_cmd,
            set_watch_cmd, autostart_cmd, open_path, quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Sync");
}

/// Headless CLI: returns Some(exit code) when CLI args were given.
pub fn cli_main(args: &[String]) -> Option<i32> {
    let parsed = parse_cli(args)?;
    let cmd = match parsed {
        Ok(c) => c,
        Err(e) => { eprintln!("{e}\n{CLI_HELP}"); return Some(2); }
    };
    if cmd.pair == "__help__" { print!("{CLI_HELP}"); return Some(0); }
    let dir = data_dir();
    let mut store = load_store(&dir);
    if cmd.pair == "__list__" {
        for pair in &store.pairs {
            println!("{}\t{} -> {}\t{}\tlast: {}", pair.name, pair.left, pair.right,
                pair.direction, pair.last_status);
        }
        if store.pairs.is_empty() { println!("(no saved pairs)"); }
        return Some(0);
    }
    let (left, right, direction, propagate, mut options, pair_name) =
        if !cmd.pair.is_empty() {
            match store.pairs.iter().find(|p| p.name == cmd.pair).cloned() {
                Some(pair) => (pair.left, pair.right, pair.direction,
                    pair.propagate_deletes || cmd.propagate_deletes,
                    pair.options, pair.name),
                None => { eprintln!("no saved pair named {}", cmd.pair); return Some(2); }
            }
        } else {
            (cmd.left.clone(), cmd.right.clone(), cmd.direction.clone(),
             cmd.propagate_deletes, store.settings.options.clone(), String::new())
        };
    options.concurrency = cmd.concurrency.clamp(1, 16);
    if cmd.hash_compare { options.hash_compare = true; }
    let baseline = store.baselines.get(&baseline_key(&left, &right)).cloned();
    let plan = match plan_sync_with_options(&left, &right, &direction, propagate,
        baseline.as_ref(), &options) {
        Ok(p) => p,
        Err(e) => { eprintln!("compare failed: {e}"); return Some(1); }
    };
    println!("{} ⇄ {} ({})", plan.left, plan.right, plan.direction);
    println!("same {} · left only {} · right only {} · different {} · conflict {} · excluded {}",
        plan.counts.same, plan.counts.left_only, plan.counts.right_only,
        plan.counts.different, plan.counts.conflict, plan.excluded_count);
    println!("planned: copy {} files ({} bytes), mkdir {}, delete {}",
        plan.copy_files, plan.copy_bytes, plan.mkdir_count, plan.delete_files);
    for e in &plan.entries {
        if e.action != "none" {
            println!("  {:<14} {}", e.action, e.rel);
        }
    }
    if !cmd.sync { return Some(0); }
    if plan.threshold_exceeded {
        eprintln!("delete threshold exceeded — refusing automatic deletion");
        return Some(1);
    }
    let state = Arc::new(AppState {
        store: Mutex::new(store), dir: dir.clone(),
        plan: Mutex::new(None), last_plan: Mutex::new(None),
        last_outcome: Mutex::new(None),
        cancel: Arc::new(AtomicBool::new(false)),
        running: AtomicBool::new(true),
        watch_enabled: AtomicBool::new(false),
        fingerprints: Mutex::new(HashMap::new()),
    });
    // Per-file progress lines on stderr, summary on stdout.
    let outcome = {
        let cancel = state.cancel.clone();
        execute_with_options(&plan, &plan.options, &cancel, &|p: Progress| {
            if p.phase != "working" {
                eprintln!("[{}/{}] {} {} ({} B/s)", p.files_done, p.files_total,
                    p.phase, p.rel, p.speed_bps);
            }
        })
    };
    store = state.store.lock().unwrap().clone();
    let key = baseline_key(&plan.left, &plan.right);
    let old = store.baselines.get(&key).cloned();
    store.baselines.insert(key, update_baseline(old.as_ref(), &plan, &outcome));
    append_history(&mut store, make_history(&pair_name, &plan, &outcome));
    if let Some(pair) = store.pairs.iter_mut().find(|p| p.name == pair_name) {
        pair.last_run_ms = now_ms();
        pair.last_status = if outcome.failed > 0 { "failed".into() } else { "done".into() };
    }
    let _ = save_store(&dir, &store);
    append_log(&dir, &format!("cli pair={} copied={} deleted={} failed={}",
        pair_name, outcome.copied, outcome.deleted, outcome.failed));
    println!("copied {} · created {} · deleted {} (trash {}) · conflicts skipped {} · failed {} · {} bytes in {} ms",
        outcome.copied, outcome.created, outcome.deleted, outcome.trashed,
        outcome.skipped_conflicts, outcome.failed, outcome.bytes_copied, outcome.elapsed_ms);
    for r in outcome.results.iter().filter(|r| r.status == "failed") {
        eprintln!("FAILED {}: {}", r.rel, r.message);
    }
    Some(if outcome.failed > 0 { 1 } else { 0 })
}
