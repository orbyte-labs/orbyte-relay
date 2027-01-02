use crate::vault;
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
    let mut db = Connection::open(file)?;
    db.busy_timeout(std::time::Duration::from_secs(4))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    ensure!(version <= 2, "Session store requires a newer Relay version");
    db.execute_batch(
        "PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;",
    )?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS sessions(id TEXT PRIMARY KEY,root BLOB NOT NULL,title BLOB NOT NULL,status TEXT NOT NULL,data BLOB NOT NULL);")?;
    if version == 1 {
        let ids = tx
            .prepare("SELECT id FROM sessions ORDER BY rowid")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for id in ids {
            let text: String =
                tx.query_row("SELECT data FROM sessions WHERE id=?", [&id], |r| r.get(0))?;
            let old: Session = serde_json::from_str(&text)?;
            ensure!(old.id == id, "Session ID mismatch");
            save(&tx, &old)?;
        }
    }
    tx.execute_batch(
        "UPDATE sessions SET status='Interrupted' WHERE status='Running'; PRAGMA user_version=2;",
    )?;
    tx.commit()?;
    Ok(db)
}
pub fn list(db: &Connection) -> Result<Vec<Item>> {
    let mut q = db.prepare("SELECT id,root,title,status FROM sessions ORDER BY rowid DESC")?;
    let mut rows = q.query([])?;
    let mut items = vec![];
    while let Some(row) = rows.next()? {
        items.push(Item {
            id: row.get(0)?,
            root: vault::open(&row.get::<_, Vec<u8>>(1)?)?,
            title: vault::open(&row.get::<_, Vec<u8>>(2)?)?,
            status: row.get(3)?,
        })
    }
    Ok(items)
}
pub fn load(db: &Connection, id: &str) -> Result<Session> {
    let (data, status): (Vec<u8>, String) =
        db.query_row("SELECT data,status FROM sessions WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut s: Session = serde_json::from_str(&vault::open(&data)?)?;
    ensure!(s.id == id, "Session ID mismatch");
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
        params![
            s.id,
            vault::seal(&s.root)?,
            vault::seal(&s.title)?,
            s.status,
            vault::seal(&data)?
        ],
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
        {
            let db = Connection::open(&file).unwrap();
            db.execute_batch("CREATE TABLE sessions(id TEXT PRIMARY KEY,root TEXT,title TEXT,status TEXT,data TEXT);PRAGMA user_version=1;").unwrap();
            db.execute(
                "INSERT INTO sessions VALUES(?,?,?,?,?)",
                params![
                    s.id,
                    s.root,
                    s.title,
                    s.status,
                    serde_json::to_string(&s).unwrap()
                ],
            )
            .unwrap();
        }
        let db = init(&file).unwrap();
        assert_eq!(list(&db).unwrap()[0].title, "Hello");
        #[cfg(windows)]
        assert!(!std::fs::read(&file)
            .unwrap()
            .windows(5)
            .any(|w| w == b"Hello"));
        assert_eq!(load(&db, "id").unwrap().status, "Interrupted");
    }
}
