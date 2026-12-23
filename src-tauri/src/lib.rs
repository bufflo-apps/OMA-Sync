use omasync_core::{
    baseline_key, data_dir, execute, load_store, plan_sync, save_store, update_baseline, Outcome,
    Pair, Plan, Progress, Settings, Store,
};
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

struct AppState {
    store: Mutex<Store>,
    dir: PathBuf,
    /// The last compared plan. Sync runs exactly this plan.
    plan: Mutex<Option<Plan>>,
    cancel: Arc<AtomicBool>,
    running: AtomicBool,
}

#[derive(Serialize, Clone)]
struct StateView {
    settings: Settings,
    pairs: Vec<Pair>,
    data_path: String,
}

fn which(bin: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {bin}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn is_arch() -> bool {
    which("pacman") && !which("apt")
}

fn run_cmd(argv: &[String]) -> Result<String, String> {
    if argv.is_empty() {
        return Err("empty command".into());
    }
    match Command::new(&argv[0]).args(&argv[1..]).output() {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).to_string()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("{} exited with {}", argv[0], out.status)
            } else {
                format!("{}: {}", argv[0], err)
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(format!("{} is not installed", argv[0]))
        }
        Err(e) => Err(format!("{}: {e}", argv[0])),
    }
}

fn persist(state: &AppState, store: &Store) {
    let _ = save_store(&state.dir, store);
}

fn view(state: &AppState) -> StateView {
    let store = state.store.lock().unwrap();
    StateView {
        settings: store.settings.clone(),
        pairs: store.pairs.clone(),
        data_path: state.dir.join("state.json").display().to_string(),
    }
}

#[tauri::command]
fn get_state(state: tauri::State<'_, Arc<AppState>>) -> StateView {
    view(&state)
}

#[tauri::command]
fn save_settings(
    state: tauri::State<'_, Arc<AppState>>,
    mut settings: Settings,
) -> Result<StateView, String> {
    settings.normalize();
    {
        let mut store = state.store.lock().unwrap();
        store.settings = settings;
        persist(&state, &store);
    }
    Ok(view(&state))
}

/// Save (or update, by name) a sync pair bookmark.
#[tauri::command]
fn save_pair(state: tauri::State<'_, Arc<AppState>>, pair: Pair) -> Result<StateView, String> {
    if pair.name.trim().is_empty() {
        return Err("give the pair a name first".into());
    }
    if pair.left.trim().is_empty() || pair.right.trim().is_empty() {
        return Err("choose both folders first".into());
    }
    {
        let mut store = state.store.lock().unwrap();
        if let Some(existing) = store.pairs.iter_mut().find(|p| p.name == pair.name) {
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
fn delete_pair(state: tauri::State<'_, Arc<AppState>>, name: String) -> Result<StateView, String> {
    {
        let mut store = state.store.lock().unwrap();
        store.pairs.retain(|p| p.name != name);
        persist(&state, &store);
    }
    Ok(view(&state))
}

fn picker_start(current: &str) -> String {
    if PathBuf::from(current).is_dir() {
        current.to_string()
    } else {
        std::env::var("HOME").unwrap_or_else(|_| ".".into())
    }
}

/// Folder picker via kdialog (KDE) or zenity. None = user cancelled.
#[tauri::command]
async fn pick_folder_cmd(current: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let start = picker_start(&current);
        if which("kdialog") {
            return match run_cmd(&["kdialog".into(), "--getexistingdirectory".into(), start]) {
                Ok(out) => {
                    let p = out.trim().to_string();
                    Ok(if p.is_empty() { None } else { Some(p) })
                }
                Err(_) => Ok(None),
            };
        }
        if which("zenity") {
            return match run_cmd(&[
                "zenity".into(),
                "--file-selection".into(),
                "--directory".into(),
                format!("--filename={start}/"),
            ]) {
                Ok(out) => {
                    let p = out.trim().to_string();
                    Ok(if p.is_empty() { None } else { Some(p) })
                }
                Err(_) => Ok(None),
            };
        }
        Err(format!(
            "No file picker found (kdialog/zenity). Type the folder path instead, or install: {}",
            if is_arch() {
                "sudo pacman -S kdialog"
            } else {
                "sudo apt install kdialog"
            }
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Compare: build the plan (with the stored last-sync baseline, if any)
/// and keep it. Writes nothing to either folder.
#[tauri::command]
async fn compare_cmd(
    state: tauri::State<'_, Arc<AppState>>,
    left: String,
    right: String,
    direction: String,
    propagate_deletes: bool,
) -> Result<Plan, String> {
    if state.running.load(Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let baseline = {
        let store = state.store.lock().unwrap();
        store.baselines.get(&baseline_key(&left, &right)).cloned()
    };
    let plan = tauri::async_runtime::spawn_blocking(move || {
        plan_sync(
            &left,
            &right,
            &direction,
            propagate_deletes,
            baseline.as_ref(),
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    *state.plan.lock().unwrap() = Some(plan.clone());
    Ok(plan)
}

/// Run the compared plan. The UI calls this only after showing the
/// copy list — and, when deletions are planned, the separate delete
/// list with its own confirmation. Emits "sync-progress" (throttled).
/// Afterwards the last-sync baseline is updated and saved.
#[tauri::command]
async fn start_cmd(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Outcome, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a sync is already running".into());
    }
    let plan = match state.plan.lock().unwrap().clone() {
        Some(p) => p,
        None => {
            state.running.store(false, Ordering::SeqCst);
            return Err("compare first — there is no plan to run".into());
        }
    };
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    let plan_for_run = plan.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let mut last_emit = Instant::now() - Duration::from_millis(200);
        let mut last_index = usize::MAX;
        execute(&plan_for_run, &cancel, &mut |p: Progress| {
            let now = Instant::now();
            if p.index != last_index
                || p.phase != "working"
                || now.duration_since(last_emit) >= Duration::from_millis(80)
            {
                last_emit = now;
                last_index = p.index;
                let _ = app.emit("sync-progress", p);
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    state.running.store(false, Ordering::SeqCst);
    // One run per compare; the next sync needs a fresh compare.
    *state.plan.lock().unwrap() = None;
    {
        let mut store = state.store.lock().unwrap();
        let key = baseline_key(&plan.left, &plan.right);
        let old = store.baselines.get(&key).cloned();
        let baseline = update_baseline(old.as_ref(), &plan, &outcome);
        store.baselines.insert(key, baseline);
        persist(&state, &store);
    }
    Ok(outcome)
}

#[tauri::command]
fn cancel_cmd(state: tauri::State<'_, Arc<AppState>>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(&path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("xdg-open: {e}"))
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

pub fn run() {
    let dir = data_dir();
    let store = load_store(&dir);
    let state = Arc::new(AppState {
        store: Mutex::new(store),
        dir,
        plan: Mutex::new(None),
        cancel: Arc::new(AtomicBool::new(false)),
        running: AtomicBool::new(false),
    });
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_settings,
            save_pair,
            delete_pair,
            pick_folder_cmd,
            compare_cmd,
            start_cmd,
            cancel_cmd,
            open_path,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Sync");
}
