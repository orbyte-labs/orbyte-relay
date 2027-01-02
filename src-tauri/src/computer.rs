//! Isolated desktop sessions. The webview can request a small set of input
//! events. It never receives container names, process handles or host input.
use crate::terminal;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{collections::HashMap, process::Stdio, sync::Mutex, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout},
    sync::{mpsc, oneshot},
    time::timeout,
};
type Steps = Vec<Vec<String>>;
type Response = Result<Value, String>;
type Queue = mpsc::Sender<(Steps, oneshot::Sender<Response>)>;
#[derive(Default)]
pub struct Screens(Mutex<HashMap<String, Queue>>);
impl Screens {
    pub fn stop(&self, label: &str) {
        self.0.lock().unwrap().remove(label);
    }
}
struct Computer {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    _cleanup: terminal::Cleanup,
}
pub fn validate(raw: &str) -> Result<Steps> {
    ensure!(raw.len() <= 4096, "Desktop input limit exceeded");
    terminal::validate_steps(raw)?;
    let steps: Steps = serde_json::from_str(raw)?;
    for s in &steps {
        ensure!(
            match s[0].as_str() {
                "type" =>
                    s[1].len() <= 512 && s[1].bytes().all(|b| b.is_ascii_graphic() || b == b' '),
                "point" => s[1].parse::<u16>()? < 960 && s[2].parse::<u16>()? < 600,
                "press" | "scroll" => true,
                _ => false,
            },
            "Use printable ASCII, supported keys or a point on the 960 by 600 desktop"
        )
    }
    Ok(steps)
}
impl Computer {
    fn start() -> Result<Self> {
        let cleanup = terminal::Cleanup(format!("relay-{}", uuid::Uuid::new_v4()));
        let mut child = terminal::docker()?
            .arg("run")
            .args(&terminal::FLAGS[1..])
            .args([
                "--pids-limit=128",
                "--name",
                &cleanup.0,
                "orbyte-relay-desktop:1",
                "-ec",
                r#"exec "$@""#,
                "relay",
                "node",
                "-e",
                include_str!("../runtime/desktop.cjs"),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            _cleanup: cleanup,
        })
    }
    async fn interact(&mut self, steps: &Steps) -> Result<Value> {
        ensure!(self.child.try_wait()?.is_none(), "Session ended");
        let line = serde_json::to_string(steps)? + "\n";
        self.input.write_all(line.as_bytes()).await?;
        let mut buf = vec![];
        (&mut self.output)
            .take(2100001)
            .read_until(b'\n', &mut buf)
            .await?;
        ensure!(
            !buf.is_empty() && buf.len() <= 2100000,
            "Desktop stopped. Install the desktop runtime under Settings → Sandbox and restart."
        );
        let frame: Value = serde_json::from_slice(&buf)?;
        ensure!(
            frame["png"]
                .as_str()
                .is_some_and(|p| p.starts_with("iVBOR")),
            "Invalid frame"
        );
        Ok(frame)
    }
}
pub async fn batch(raw: &str) -> Result<String> {
    let steps = validate(raw)?;
    let mut computer = Computer::start()?;
    let mut frame = timeout(Duration::from_secs(40), computer.interact(&steps)).await??;
    frame.as_object_mut().unwrap().remove("png");
    Ok(frame.to_string())
}
fn queue() -> Queue {
    let (tx, mut rx) = mpsc::channel::<(Steps, oneshot::Sender<Response>)>(1);
    tokio::spawn(async move {
        let mut pc = Computer::start();
        while let Ok(Some((steps, reply))) = timeout(Duration::from_secs(300), rx.recv()).await {
            let result = match pc.as_mut() {
                Ok(c) => timeout(Duration::from_secs(40), c.interact(&steps))
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Desktop timeout")))
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let failed = result.is_err();
            if reply.send(result).is_err() || failed {
                break;
            }
        }
    });
    tx
}
#[tauri::command]
pub async fn desktop(
    window: tauri::Window,
    screens: tauri::State<'_, Screens>,
    action: String,
    steps: Steps,
) -> Response {
    let label = window.label();
    if action == "stop" {
        screens.stop(label);
        return Ok(Value::Null);
    }
    let steps = validate(&serde_json::to_string(&steps).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let tx = {
        let mut map = screens.0.lock().unwrap();
        if action == "start" {
            map.insert(label.to_owned(), queue());
        }
        map.get(label)
            .cloned()
            .context("Start a desktop first")
            .map_err(|e| e.to_string())?
    };
    let (send, receive) = oneshot::channel();
    tx.try_send((steps, send))
        .map_err(|_| "Desktop busy or expired. Restart the session.")?;
    receive.await.map_err(|_| "Session ended".to_owned())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_input() {
        for raw in [
            r#"[["point","960","1"]]"#,
            r#"[["type","a\nb"]]"#,
            r#"[["click","body"]]"#,
            r#"[["press","Ctrl+Alt+Delete"]]"#,
        ] {
            assert!(validate(raw).is_err())
        }
    }
    #[tokio::test]
    #[ignore = "requires desktop runtime"]
    async fn computer_session() {
        let mut pc = Computer::start().unwrap();
        let initial = pc.interact(&vec![]).await.unwrap();
        let steps = validate(
            r#"[["point","133","184"],["type","Relay"],["press","Enter"],["type","Notes"]]"#,
        )
        .unwrap();
        let frame = pc.interact(&steps).await.unwrap();
        assert_ne!(initial["png"], frame["png"]);
        assert_eq!(frame["note"], "Relay\nNotes");
    }
}
