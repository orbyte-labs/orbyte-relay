use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub kind: String,
    pub text: String,
    pub detail: Option<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    pub id: String,
    pub root: String,
    pub title: String,
    pub events: Vec<Event>,
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub status: String,
}
#[derive(Serialize)]
pub struct Item {
    pub id: String,
    pub root: String,
    pub title: String,
    pub status: String,
}
pub fn init(file: &Path) -> Result<Connection> {
    let db = Connection::open(file)?;
    db.execute_batch("PRAGMA secure_delete=ON;
 CREATE TABLE IF NOT EXISTS sessions(id TEXT PRIMARY KEY,root TEXT NOT NULL,title TEXT NOT NULL,status TEXT NOT NULL,data TEXT NOT NULL);
 UPDATE sessions SET status='Interrupted' WHERE status='Running';
 PRAGMA user_version=1;")?;
    Ok(db)
}
pub fn list(db: &Connection) -> Result<Vec<Item>> {
    let mut q = db.prepare("SELECT id,root,title,status FROM sessions ORDER BY rowid DESC")?;
    let rows = q.query_map([], |r| {
        Ok(Item {
            id: r.get(0)?,
            root: r.get(1)?,
            title: r.get(2)?,
            status: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
pub fn load(db: &Connection, id: &str) -> Result<Session> {
    let (data, status): (String, String) =
        db.query_row("SELECT data,status FROM sessions WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut s: Session = serde_json::from_str(&data)?;
    s.status = status;
    Ok(s)
}
pub fn save(db: &Connection, s: &Session) -> Result<()> {
    let data = serde_json::to_string(s)?;
    ensure!(
        data.len() <= 32 * 1024 * 1024,
        "Session limit reached. Start a new session."
    );
    db.execute(
        "INSERT OR REPLACE INTO sessions VALUES(?,?,?,?,?)",
        params![s.id, s.root, s.title, s.status, data],
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("test.db");
        let s = Session {
            id: "id".into(),
            root: "root".into(),
            title: "Hello".into(),
            events: vec![],
            provider: "OpenAI".into(),
            model: "m".into(),
            local: false,
            status: "Running".into(),
        };
        save(&init(&file).unwrap(), &s).unwrap();
        let db = init(&file).unwrap();
        assert_eq!(list(&db).unwrap().len(), 1);
        assert_eq!(load(&db, "id").unwrap().status, "Interrupted");
    }
}
