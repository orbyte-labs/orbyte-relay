use crate::{
    agent::{self, Gate, Request},
    model,
    project::{self, Project},
    schedule,
    storage::{self, Item, Session},
};
use anyhow::{ensure, Result};
use rusqlite::Connection;
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};
use std::{path::Path, sync::Mutex};
use tauri::{ipc::Channel, Manager, State};
use tokio_util::sync::CancellationToken;
struct Active {
    gate: Gate,
    token: CancellationToken,
    root: String,
}
struct Host {
    db: Mutex<Connection>,
    active: Mutex<HashMap<String, Arc<Active>>>,
}
type Reply<T> = Result<T, String>;
fn err(e: anyhow::Error) -> String {
    agent::redact(&e.to_string())
}

#[tauri::command]
async fn open(h: State<'_, Host>) -> Reply<Option<Session>> {
    let Some(dir) = rfd::AsyncFileDialog::new().pick_folder().await else {
        return Ok(None);
    };
    let root = dir.path().canonicalize().map_err(|e| e.to_string())?;
    if root.parent().is_none() || root.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err("Choose a local project directory".into());
    }
    start(&h, root.to_string_lossy().into_owned())
        .map(Some)
        .map_err(err)
}
fn start(h: &Host, root: String) -> Result<Session> {
    let s = Session {
        id: uuid::Uuid::new_v4().to_string(),
        root,
        title: "New thread".into(),
        status: "Ready".into(),
        events: vec![],
        provider: "Ollama".into(),
        model: "qwen2.5-coder:7b".into(),
        local: true,
    };
    storage::save(&h.db.lock().unwrap(), &s)?;
    Ok(s)
}
#[tauri::command]
fn new_session(id: String, h: State<Host>) -> Reply<Session> {
    let old = storage::load(&h.db.lock().unwrap(), &id).map_err(err)?;
    let mut s = start(&h, old.root).map_err(err)?;
    s.provider = old.provider;
    s.model = old.model;
    s.local = old.local;
    storage::save(&h.db.lock().unwrap(), &s).map_err(err)?;
    Ok(s)
}
#[tauri::command]
fn fork(id: String, through: Option<usize>, h: State<Host>) -> Reply<Session> {
    let mut s = storage::load(&h.db.lock().unwrap(), &id).map_err(err)?;
    s.id = uuid::Uuid::new_v4().to_string();
    if let Some(index) = through {
        if index >= s.events.len() {
            return Err("Unknown checkpoint".into());
        }
        s.events.truncate(index + 1);
    }
    s.title = format!("Fork · {}", s.title);
    s.status = "Ready".into();
    storage::save(&h.db.lock().unwrap(), &s).map_err(err)?;
    Ok(s)
}
#[tauri::command]
fn history(h: State<Host>) -> Reply<Vec<Item>> {
    storage::list(&h.db.lock().unwrap()).map_err(err)
}
#[tauri::command]
fn session(id: String, h: State<Host>) -> Reply<Session> {
    storage::load(&h.db.lock().unwrap(), &id).map_err(err)
}
#[tauri::command]
fn remove(id: String, h: State<Host>) -> Reply<()> {
    let active = h.active.lock().unwrap();
    if !active.is_empty() {
        return Err("A task is active".into());
    }
    let db = h.db.lock().unwrap();
    if !schedule::list(&db, &id).map_err(err)?.is_empty() {
        return Err("Remove this thread’s schedules before deleting it.".into());
    }
    db.execute("DELETE FROM sessions WHERE id=?", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
async fn inspect(id: String, h: State<'_, Host>) -> Reply<Project> {
    let s = session(id, h)?;
    tauri::async_runtime::spawn_blocking(move || project::inspect(Path::new(&s.root)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}
#[tauri::command]
async fn preview(id: String, path: String, h: State<'_, Host>) -> Reply<Option<String>> {
    let s = session(id, h)?;
    project::read(Path::new(&s.root), &path).map_err(err)
}
#[tauri::command]
async fn credential(provider: String, value: Option<String>) -> Reply<bool> {
    if let Some(v) = value {
        let e = model::entry(&provider).map_err(err)?;
        if v.is_empty() {
            e.delete_credential()
        } else {
            e.set_password(&v)
        }
        .map_err(|_| "OS credential store unavailable or no saved key")?;
    }
    model::connected(&provider).map_err(err)
}
#[tauri::command]
async fn new_worktree(id: String, app: tauri::AppHandle, h: State<'_, Host>) -> Reply<String> {
    let source = storage::load(&h.db.lock().unwrap(), &id).map_err(err)?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("worktrees");
    let root = crate::worktree::create(Path::new(&source.root), &dir)
        .await
        .map_err(err)?;
    let mut s = start(&h, root).map_err(err)?;
    s.title = format!("Worktree · {}", &s.id[..8]);
    if source.local {
        s.provider = source.provider;
        s.model = source.model;
    }
    storage::save(&h.db.lock().unwrap(), &s).map_err(err)?;
    open_window(s.id, app, h).await
}
#[tauri::command]
async fn open_window(id: String, app: tauri::AppHandle, h: State<'_, Host>) -> Reply<String> {
    let s = storage::load(&h.db.lock().unwrap(), &id).map_err(err)?;
    let mut config = app.config().app.windows[0].clone();
    config.label = format!("tree-{}", s.id);
    if let Some(existing) = app.get_webview_window(&config.label) {
        existing.set_focus().map_err(|e| e.to_string())?;
    } else {
        tauri::WebviewWindowBuilder::from_config(&app, &config)
            .map_err(|e| e.to_string())?
            .build()
            .map_err(|e| e.to_string())?;
    }
    Ok(s.root)
}
fn running(h: &Host, label: &str) -> Reply<Arc<Active>> {
    h.active
        .lock()
        .unwrap()
        .get(label)
        .cloned()
        .ok_or_else(|| "No running task".into())
}
#[tauri::command]
fn decide(id: String, allow: bool, window: tauri::Window, h: State<Host>) -> Reply<()> {
    running(&h, window.label())?
        .gate
        .decide(&id, allow)
        .map_err(err)
}
#[tauri::command]
fn pause(paused: bool, window: tauri::Window, h: State<Host>) -> Reply<()> {
    running(&h, window.label())?.gate.pause.set(paused);
    Ok(())
}
#[tauri::command]
fn cancel(window: tauri::Window, h: State<Host>) {
    if let Ok(active) = running(&h, window.label()) {
        active.token.cancel()
    }
}
struct Lease<'a>(&'a Host, String);
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.active.lock().unwrap().remove(&self.1);
    }
}
fn acquire<'a>(h: &'a Host, label: String, root: &str) -> Result<(Arc<Active>, Lease<'a>)> {
    let mut map = h.active.lock().unwrap();
    ensure!(
        map.len() < 4 && !map.contains_key(&label),
        "Window busy or parallel task limit reached"
    );
    ensure!(
        !map.values().any(|job| job.root.eq_ignore_ascii_case(root)),
        "Another agent is active in this folder"
    );
    let active = Arc::new(Active {
        root: root.into(),
        gate: Gate::default(),
        token: CancellationToken::new(),
    });
    map.insert(label.clone(), active.clone());
    Ok((active, Lease(h, label)))
}
async fn task(
    h: &Host,
    label: String,
    id: String,
    mut r: Request,
    channel: Channel<Value>,
) -> Result<Session> {
    r.preview = true;
    ensure!(
        !r.task.trim().is_empty() && r.task.len() <= 16000,
        "Enter a task up to 16 KB"
    );
    if crate::cli::IDS.contains(&r.provider.as_str()) {
        ensure!(!r.local, "CLI requires remote mode")
    } else {
        model::provider(&r.provider, r.local)?;
    }
    let mut s = storage::load(&h.db.lock().unwrap(), &id)?;
    let (active, _lease) = acquire(h, label, &s.root)?;
    let token = active.token.clone();
    if s.events.is_empty() {
        s.title = agent::redact(&r.task)
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take(65)
            .collect()
    }
    s.model = r.model.clone();
    s.local = r.local;
    s.provider = r.provider.clone();
    s.status = "Running".into();
    agent::event(&mut s, "user", &r.task, None);
    if !r.attachments.is_empty() {
        agent::event(
            &mut s,
            "attachments",
            &r.attachments
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            None,
        );
    }
    let save = |s: &Session| storage::save(&h.db.lock().unwrap(), s);
    save(&s)?;
    let result = agent::drive(
        &mut s,
        &r,
        &active.gate,
        &token,
        |v| {
            if channel.send(v).is_err() {
                token.cancel()
            }
        },
        save,
    )
    .await;
    s.status = match result {
        Ok(()) => "Finished",
        Err(e) => {
            agent::event(&mut s, "error", &err(e), None);
            if token.is_cancelled() {
                "Cancelled"
            } else {
                "Stopped"
            }
        }
    }
    .into();
    save(&s)?;
    Ok(s)
}
#[tauri::command]
async fn run(
    window: tauri::Window,
    id: String,
    request: Request,
    channel: Channel<Value>,
    h: State<'_, Host>,
) -> Reply<Session> {
    task(&h, window.label().into(), id, request, channel)
        .await
        .map_err(err)
}
#[tauri::command]
async fn inventory() -> Reply<Vec<(&'static str, &'static str, bool)>> {
    crate::terminal::inventory().await.map_err(err)
}
#[tauri::command]
async fn install_runtime(tool: String) -> Reply<()> {
    crate::terminal::install(&tool).await.map_err(err)
}
#[tauri::command]
async fn probe(provider: String, model: String, local: bool) -> Reply<String> {
    let task = r#"{"current_task":"Reply with RELAY_OK. Do not call tools.","mode":"Plan"}"#;
    let response = model::generate(&provider, local, &model, task, &[], |_| {})
        .await
        .map_err(err)?;
    if !response.text.contains("RELAY_OK") {
        return Err("Model replied but failed the connection check".into());
    }
    Ok(format!("{provider} responded"))
}

#[tauri::command]
fn schedules(id: String, h: State<Host>) -> Reply<Vec<schedule::Job>> {
    schedule::list(&h.db.lock().unwrap(), &id).map_err(err)
}
#[tauri::command]
fn add_schedule(
    id: String,
    task: schedule::Task,
    interval: i64,
    due: i64,
    h: State<Host>,
) -> Reply<()> {
    schedule::add(&h.db.lock().unwrap(), id, task, interval, due).map_err(err)
}
#[tauri::command]
fn manage_schedule(id: String, action: String, h: State<Host>) -> Reply<()> {
    schedule::change(&h.db.lock().unwrap(), &id, &action).map_err(err)?;
    if action == "pause" || action == "delete" {
        if let Ok(job) = running(&h, &format!("job-{id}")) {
            job.token.cancel()
        }
    }
    Ok(())
}
async fn tick(h: &Host) -> Result<()> {
    let claim = schedule::claim(&mut h.db.lock().unwrap(), schedule::now())?;
    let Some((job, root, nonce)) = claim else {
        return Ok(());
    };
    let outcome=async{
    let (active,_lease)=acquire(h,format!("job-{}",job.id),&root)?;
    tokio::select!{
       biased;
       _=active.token.cancelled()=>anyhow::bail!("Cancelled"),
       result=tokio::time::timeout(std::time::Duration::from_secs(180),schedule::execute(Path::new(&root),&job.task))=>result?
    }
 }.await;
    schedule::finish(&h.db.lock().unwrap(), job, &nonce, outcome)
}
const ENABLED: &str = "background.enabled";
fn lock_file(dir: &Path, name: &str) -> Result<std::fs::File> {
    Ok(std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(name))?)
}
fn spawn_worker(dir: &Path) -> Result<()> {
    if !dir.join(ENABLED).is_file() {
        return Ok(());
    }
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000200);
    }
    use std::process::Stdio;
    let mut child = cmd
        .arg("--schedule-worker")
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
#[tauri::command]
fn background_status(app: tauri::AppHandle) -> Reply<bool> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(ENABLED).is_file())
}
#[tauri::command]
fn set_background(app: tauri::AppHandle, enabled: bool) -> Reply<()> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let marker = dir.join(ENABLED);
    if enabled {
        std::fs::File::create(&marker).map_err(|e| e.to_string())?;
        if let Err(e) = spawn_worker(&dir) {
            let _ = std::fs::remove_file(marker);
            return Err(err(e));
        }
    } else if marker.exists() {
        std::fs::remove_file(marker).map_err(|e| e.to_string())?
    }
    Ok(())
}
pub fn background() -> Result<()> {
    #[cfg(windows)]
    let dir = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("Missing local data"))?,
    )
    .join("labs.orbyte.relay");
    #[cfg(target_os = "macos")]
    let dir = std::path::PathBuf::from(
        std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("Missing home"))?,
    )
    .join("Library/Application Support/labs.orbyte.relay");
    #[cfg(not(any(windows, target_os = "macos")))]
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|v| std::path::PathBuf::from(v).join(".local/share"))
        })
        .ok_or_else(|| anyhow::anyhow!("Missing local data"))?
        .join("labs.orbyte.relay");
    ensure!(
        dir.file_name().is_some_and(|s| s == "labs.orbyte.relay"),
        "Invalid worker directory"
    );
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(worker(&dir))
}
async fn worker(dir: &Path) -> Result<()> {
    let enabled = dir.join(ENABLED);
    if !enabled.is_file() {
        return Ok(());
    }
    let lock = lock_file(dir, "worker.lock")?;
    if let Err(e) = lock.try_lock() {
        match e {
            std::fs::TryLockError::WouldBlock => return Ok(()),
            _ => return Err(e.into()),
        }
    }
    let desktop = lock_file(dir, "desktop.lock")?;
    let db = Connection::open_with_flags(
        dir.join("relay.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )?;
    db.execute_batch(
        "PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;",
    )?;
    let h = Host {
        db: Mutex::new(db),
        active: Mutex::new(HashMap::new()),
    };
    while enabled.is_file() {
        if desktop.try_lock().is_ok() {
            desktop.unlock()?;
            if !enabled.is_file() {
                break;
            }
            let _ = tick(&h).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(if cfg!(test) {
            50
        } else {
            5000
        }))
        .await;
    }
    Ok(())
}

pub fn launch() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = storage::init(&dir.join("relay.sqlite"))?;
            schedule::init(&db)?;
            app.manage(crate::computer::Screens::default());
            app.manage(Host {
                db: Mutex::new(db),
                active: Mutex::new(HashMap::new()),
            });
            let desktop = lock_file(&dir, "desktop.lock")?;
            desktop.lock_shared()?;
            app.manage(desktop);
            if spawn_worker(&dir).is_err() {
                eprintln!("Could not start the schedule worker.")
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    if tick(&handle.state::<Host>()).await.is_err() {
                        eprintln!("Schedule processing failed. Check the local database.")
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window
                    .state::<crate::computer::Screens>()
                    .stop(window.label());
                if let Ok(active) = running(&window.state::<Host>(), window.label()) {
                    active.token.cancel()
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            crate::windows_app::windows_calculator,
            crate::computer::desktop,
            crate::remote::mcp_key,
            background_status,
            set_background,
            schedules,
            add_schedule,
            manage_schedule,
            new_worktree,
            open_window,
            probe,
            inventory,
            install_runtime,
            open,
            new_session,
            fork,
            history,
            session,
            inspect,
            preview,
            decide,
            pause,
            cancel,
            credential,
            run,
            remove
        ])
        .run(tauri::generate_context!())
        .expect("Relay could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn leases_are_root_and_window_scoped() {
        let db = Connection::open_in_memory().unwrap();
        let h = Host {
            db: Mutex::new(db),
            active: Mutex::new(HashMap::new()),
        };
        let (a, lease) = acquire(&h, "a".into(), "one").unwrap();
        let (b, _lease) = acquire(&h, "b".into(), "two").unwrap();
        assert!(acquire(&h, "c".into(), "one").is_err());
        assert!(acquire(&h, "b".into(), "three").is_err());
        a.token.cancel();
        assert!(!b.token.is_cancelled());
        drop(lease);
        assert!(acquire(&h, "c".into(), "one").is_ok());
    }
    #[tokio::test]
    #[ignore = "requires pinned Docker images"]
    async fn run_scheduled_check() {
        let d = tempfile::tempdir().unwrap();
        let db = storage::init(&d.path().join("test.db")).unwrap();
        schedule::init(&db).unwrap();
        let h = Host {
            db: Mutex::new(db),
            active: Mutex::new(HashMap::new()),
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/automation")
            .canonicalize()
            .unwrap();
        let s = start(&h, root.display().to_string()).unwrap();
        schedule::add(
            &h.db.lock().unwrap(),
            s.id.clone(),
            schedule::Task::Check {
                args: vec!["node".into(), "--version".into()],
            },
            0,
            schedule::now(),
        )
        .unwrap();
        tick(&h).await.unwrap();
        let jobs = schedule::list(&h.db.lock().unwrap(), &s.id).unwrap();
        assert_eq!(jobs[0].status, "Passed", "{}", jobs[0].result);
        assert!(jobs[0].result.contains("v24."));
    }
    #[tokio::test]
    #[ignore = "requires pinned Docker images"]
    async fn closed_desktop() {
        let d = tempfile::tempdir().unwrap();
        let db = storage::init(&d.path().join("relay.sqlite")).unwrap();
        schedule::init(&db).unwrap();
        let h = Host {
            db: Mutex::new(db),
            active: Mutex::new(HashMap::new()),
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/automation")
            .canonicalize()
            .unwrap();
        let s = start(&h, root.display().to_string()).unwrap();
        schedule::add(
            &h.db.lock().unwrap(),
            s.id.clone(),
            schedule::Task::Check {
                args: vec!["node".into(), "--version".into()],
            },
            0,
            schedule::now(),
        )
        .unwrap();
        use std::time::Duration;
        let dir = d.path();
        let desktop = lock_file(dir, "desktop.lock").unwrap();
        desktop.lock_shared().unwrap();
        let get = || {
            schedule::list(&h.db.lock().unwrap(), &s.id)
                .unwrap()
                .remove(0)
        };
        worker(dir).await.unwrap();
        std::fs::File::create(dir.join(ENABLED)).unwrap();
        let path = dir.to_owned();
        let handle = tokio::spawn(async move { worker(&path).await });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(get().last.is_none());
        assert!(!handle.is_finished());
        drop(desktop);
        tokio::time::timeout(Duration::from_secs(60), async {
            while get().status != "Passed" {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap();
        std::fs::remove_file(dir.join(ENABLED)).unwrap();
        tokio::time::timeout(Duration::from_secs(2), handle)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let jobs = schedule::list(&h.db.lock().unwrap(), &s.id).unwrap();
        assert_eq!(jobs[0].status, "Passed", "{}", jobs[0].result);
        assert!(jobs[0].result.contains("v24."));
    }
}
