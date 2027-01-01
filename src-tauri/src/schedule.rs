//! Persisted, explicitly authorized jobs. Never dispatch model output as a tool.
use crate::{agent, model, project, storage, terminal, vault};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize, Serialize, Debug)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Task {
    Check {
        args: Vec<String>,
    },
    Review {
        provider: String,
        model: String,
        path: String,
        prompt: String,
    },
}
#[derive(Deserialize, Serialize, Debug)]
pub struct Job {
    pub id: String,
    pub session: String,
    pub task: Task,
    pub interval: i64,
    pub due: i64,
    pub enabled: bool,
    pub status: String,
    pub result: String,
    pub last: Option<i64>,
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS jobs(id TEXT PRIMARY KEY,session TEXT NOT NULL,due INTEGER NOT NULL,enabled INTEGER NOT NULL,data BLOB NOT NULL,claim TEXT,expires INTEGER NOT NULL DEFAULT 0);")?;
    Ok(())
}
fn validate(task: &Task) -> Result<()> {
    match task {
        Task::Check { args } => {
            terminal::validate(args)?;
            ensure!(args[0] != "git", "Scheduled checks exclude Git history");
        }
        Task::Review {
            provider,
            model,
            path,
            prompt,
        } => {
            ensure!(
                matches!(provider.as_str(), "Ollama" | "LM Studio" | "llama.cpp"),
                "Choose a local model for scheduled reviews"
            );
            ensure!(
                !model.trim().is_empty()
                    && model.len() < 160
                    && !path.is_empty()
                    && !prompt.trim().is_empty()
                    && prompt.len() <= 4000,
                "Check your review settings"
            );
        }
    }
    Ok(())
}
fn seal(job: &Job) -> Result<Vec<u8>> {
    vault::seal(&serde_json::to_string(job)?)
}
fn read(bytes: Vec<u8>) -> Result<Job> {
    Ok(serde_json::from_str(&vault::open(&bytes)?)?)
}
pub fn list(db: &Connection, session: &str) -> Result<Vec<Job>> {
    let mut q = db.prepare("SELECT data FROM jobs WHERE session=? ORDER BY rowid DESC")?;
    let items = q
        .query_map([session], |row| row.get(0))?
        .map(|v| read(v?))
        .collect::<Result<Vec<_>>>()?;
    Ok(items)
}
pub fn add(db: &Connection, session: String, task: Task, interval: i64, due: i64) -> Result<()> {
    let s = storage::load(db, &session)?;
    validate(&task)?;
    if let Task::Review { path, .. } = &task {
        ensure!(
            project::read(Path::new(&s.root), path)?.is_some(),
            "Choose an existing file"
        )
    }
    ensure!(
        [0, 900, 3600, 86400, 604800].contains(&interval)
            && due >= now() - 60
            && due <= now() + 366 * 86400,
        "Invalid schedule"
    );
    ensure!(
        db.query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get::<_, u32>(0))? < 100,
        "Remove an old schedule first"
    );
    let job = Job {
        id: uuid::Uuid::new_v4().to_string(),
        session,
        task,
        interval,
        due,
        enabled: true,
        status: "Scheduled".into(),
        result: String::new(),
        last: None,
    };
    db.execute(
        "INSERT INTO jobs(id,session,due,enabled,data) VALUES(?,?,?,1,?)",
        params![job.id, job.session, due, seal(&job)?],
    )?;
    Ok(())
}
pub fn change(db: &Connection, id: &str, action: &str) -> Result<()> {
    let mut job = read(db.query_row("SELECT data FROM jobs WHERE id=?", [id], |r| r.get(0))?)?;
    if action == "delete" {
        db.execute("DELETE FROM jobs WHERE id=?", [id])?;
        return Ok(());
    }
    job.enabled = match action {
        "pause" => false,
        "resume" => {
            ensure!(job.interval > 0, "Run one-off jobs manually");
            job.due = now() + job.interval;
            true
        }
        "run" => {
            job.due = now();
            true
        }
        _ => anyhow::bail!("Unknown schedule action"),
    };
    job.status = if job.enabled { "Scheduled" } else { "Paused" }.into();
    db.execute(
        "UPDATE jobs SET enabled=?,due=?,data=?,claim=NULL,expires=0 WHERE id=?",
        params![job.enabled, job.due, seal(&job)?, id],
    )?;
    Ok(())
}
pub fn claim(db: &mut Connection, at: i64) -> Result<Option<(Job, String, String)>> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // A crashed one-shot must never be dispatched a second time. Mark the
    // abandoned report after its lease, even when recurrence was disabled.
    let expired: Option<Vec<u8>> = tx
        .query_row(
            "SELECT data FROM jobs WHERE claim IS NOT NULL AND expires<=? LIMIT 1",
            [at],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(payload) = expired {
        let mut job = read(payload)?;
        job.status = "Interrupted".into();
        tx.execute(
            "UPDATE jobs SET data=?,claim=NULL,expires=0 WHERE id=?",
            params![seal(&job)?, job.id],
        )?;
    }
    let item:Option<Vec<u8>>=tx.query_row("SELECT data FROM jobs WHERE enabled=1 AND due<=? AND expires<=? ORDER BY due,rowid LIMIT 1",[at,at],|r|r.get(0)).optional()?;
    let Some(data) = item else {
        tx.commit()?;
        return Ok(None);
    };
    let mut job = read(data)?;
    let root = storage::load(&tx, &job.session)?.root;
    let nonce = uuid::Uuid::new_v4().to_string();
    job.status = "Running".into();
    job.last = Some(at);
    job.enabled = job.interval > 0;
    job.due = at + job.interval;
    tx.execute(
        "UPDATE jobs SET due=?,enabled=?,data=?,claim=?,expires=? WHERE id=?",
        params![job.due, job.enabled, seal(&job)?, nonce, at + 300, job.id],
    )?;
    tx.commit()?;
    Ok(Some((job, root, nonce)))
}
pub fn finish(db: &Connection, mut job: Job, nonce: &str, outcome: Result<String>) -> Result<()> {
    job.status = if outcome.is_ok() { "Passed" } else { "Failed" }.into();
    job.result = agent::redact(&outcome.unwrap_or_else(|e| e.to_string()))
        .chars()
        .take(32000)
        .collect();
    db.execute(
        "UPDATE jobs SET data=?,claim=NULL,expires=0 WHERE id=? AND claim=?",
        params![seal(&job)?, job.id, nonce],
    )?;
    Ok(())
}
pub async fn execute(root: &Path, task: &Task) -> Result<String> {
    validate(task)?;
    match task {
        Task::Check { args } => {
            let snap = terminal::snapshot(root, &Default::default(), false)?;
            let (ok, msg) = terminal::run(snap, args).await?;
            ensure!(ok, "{msg}");
            Ok(msg)
        }
        Task::Review {
            provider,
            model,
            path,
            prompt,
        } => {
            let data = project::read(root, path)?.context("Review file missing")?;
            let input=serde_json::json!({"current_task":prompt,"mode":"Plan only. Return a report without tools.","available_actions":[],"path":path,"file":agent::redact(&data)}).to_string();
            let reply = model::generate(provider, true, model, &input, &[], |_| {}).await?;
            ensure!(
                !serde_json::from_str::<serde_json::Value>(&reply.text)
                    .is_ok_and(|v| v.get("tool").is_some()),
                "Scheduled reviews cannot execute tools"
            );
            Ok(reply.text)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistent_jobs() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("test.db");
        let db = storage::init(&file).unwrap();
        init(&db).unwrap();
        let s = storage::Session {
            id: "thread".into(),
            root: d.path().display().to_string(),
            events: vec![],
            title: "demo".into(),
            provider: "Ollama".into(),
            model: "m".into(),
            local: true,
            status: "Ready".into(),
        };
        storage::save(&db, &s).unwrap();
        let task = || Task::Check {
            args: vec!["node".into(), "check.js".into()],
        };
        let at = now() + 120;
        assert!(add(&db, s.id.clone(), task(), 1, at).is_err());
        add(&db, s.id.clone(), task(), 900, at).unwrap();
        drop(db);
        let mut db = storage::init(&file).unwrap();
        assert!(claim(&mut db, at - 1).unwrap().is_none());
        let (job, _, nonce) = claim(&mut db, at).unwrap().unwrap();
        let id = job.id.clone();
        assert!(claim(&mut db, at).unwrap().is_none());
        change(&db, &id, "pause").unwrap();
        finish(&db, job, &nonce, Ok("late".into())).unwrap();
        assert_eq!(list(&db, &s.id).unwrap()[0].status, "Paused");
        assert!(claim(&mut db, at + 1500).unwrap().is_none());
        change(&db, &id, "resume").unwrap();
        let (job, _, nonce) = claim(&mut db, at + 1500).unwrap().unwrap();
        finish(&db, job, &nonce, Ok("password=hidden".into())).unwrap();
        assert!(!list(&db, &s.id).unwrap()[0].result.contains("hidden"));
        change(&db, &id, "delete").unwrap();
        add(&db, s.id, task(), 0, at).unwrap();
        assert!(claim(&mut db, at).unwrap().is_some());
        assert!(claim(&mut db, at + 999).unwrap().is_none());
        assert_eq!(list(&db, "thread").unwrap()[0].status, "Interrupted");
    }
    #[test]
    fn restrict_schedules() {
        for provider in ["OpenAI", "Codex CLI", "Anthropic"] {
            assert!(validate(&Task::Review {
                provider: provider.into(),
                model: "m".into(),
                path: "a".into(),
                prompt: "review".into()
            })
            .is_err())
        }
        assert!(validate(&Task::Check {
            args: vec!["git".into(), "log".into()]
        })
        .is_err());
    }
}
