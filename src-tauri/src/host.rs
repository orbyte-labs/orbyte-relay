use crate::{
    agent::{self, Gate, Request},
    model,
    project::{self, Project},
    storage::{self, Item, Session},
};
use anyhow::{ensure, Result};
use rusqlite::Connection;
use serde_json::Value;
use std::{path::Path, sync::Mutex};
use tauri::{ipc::Channel, Manager, State};
use tokio_util::sync::CancellationToken;
struct Host {
    db: Mutex<Connection>,
    gate: Gate,
    active: Mutex<Option<CancellationToken>>,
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
    if active.is_some() {
        return Err("A task is active".into());
    }
    h.db.lock()
        .unwrap()
        .execute("DELETE FROM sessions WHERE id=?", [id])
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
fn decide(id: String, allow: bool, h: State<Host>) -> Reply<()> {
    h.gate.decide(&id, allow).map_err(err)
}
#[tauri::command]
fn pause(paused: bool, h: State<Host>) -> Reply<()> {
    let active = h.active.lock().unwrap();
    if active.is_none() {
        return Err("No task running".into());
    }
    h.gate.pause.set(paused);
    Ok(())
}
#[tauri::command]
fn cancel(h: State<Host>) {
    if let Some(token) = h.active.lock().unwrap().as_ref() {
        token.cancel()
    }
}
struct Lease<'a>(&'a Host);
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.gate.pending.lock().unwrap().take();
        let mut active = self.0.active.lock().unwrap();
        self.0.gate.pause.set(false);
        active.take();
    }
}
async fn task(h: &Host, id: String, mut r: Request, channel: Channel<Value>) -> Result<Session> {
    r.preview = true;
    let token = CancellationToken::new();
    {
        let mut active = h.active.lock().unwrap();
        ensure!(active.is_none(), "Another task is active");
        *active = Some(token.clone());
    }
    let _lease = Lease(h);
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
        &h.gate,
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
    id: String,
    request: Request,
    channel: Channel<Value>,
    h: State<'_, Host>,
) -> Reply<Session> {
    task(&h, id, request, channel).await.map_err(err)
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
pub fn launch() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = storage::init(&dir.join("relay.sqlite"))?;
            app.manage(Host {
                db: Mutex::new(db),
                gate: Gate::default(),
                active: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
