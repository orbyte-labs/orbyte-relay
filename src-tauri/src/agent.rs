use crate::{
    model, project,
    storage::{Event, Session},
    terminal,
};
use anyhow::{anyhow, bail, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::Path,
    sync::{LazyLock, Mutex},
};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "tool", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    Read { path: String },
    Write { path: String, content: String },
    Run { args: Vec<String> },
}
type Pending = Option<(String, oneshot::Sender<bool>)>;
#[derive(Default)]
pub struct Gate {
    pub pending: Mutex<Pending>,
}
impl Gate {
    pub fn decide(&self, id: &str, yes: bool) -> Result<()> {
        let mut pending = self.pending.lock().unwrap();
        ensure!(
            pending.as_ref().is_some_and(|(key, _)| key == id),
            "Expired request"
        );
        pending
            .take()
            .unwrap()
            .1
            .send(yes)
            .map_err(|_| anyhow!("Request cancelled"))
    }
    async fn ask(
        &self,
        action: &Action,
        before: Option<&str>,
        send: &impl Fn(Value),
    ) -> Result<()> {
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        *self.pending.lock().unwrap() = Some((id.clone(), tx));
        send(json!({"type":"approval","id":id,"action":action,"before":before}));
        ensure!(
            rx.await.unwrap_or(false),
            "Action denied. No further actions scheduled."
        );
        Ok(())
    }
}
pub fn redact(s: &str) -> String {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)(?:sk-[a-z0-9_-]{10,}|gh[pousr]_[a-z0-9_]{10,}|github_pat_[a-z0-9_]+|AIza[\w-]{30,}|bearer\s+\S+|(?:password|api[_-]?key|token|secret)\s*[:=]\s*\S+)").unwrap()
    });
    RE.replace_all(s, "[redacted]").into_owned()
}
fn clip(text: &str, n: usize) -> String {
    if text.len() <= n {
        return text.to_string();
    }
    format!("{}… [truncated]", &text[..text.floor_char_boundary(n)])
}
fn parse(text: &str) -> Result<Option<Action>> {
    let t = text.trim();
    let t = t
        .strip_prefix("\u{60}\u{60}\u{60}json")
        .and_then(|s| s.strip_suffix("\u{60}\u{60}\u{60}"))
        .unwrap_or(t)
        .trim();
    if t.starts_with('{') && t.contains("\"tool\"") {
        return Ok(Some(serde_json::from_str(t).map_err(|_| {
            anyhow!("Invalid tool request. Nothing executed.")
        })?));
    }
    Ok(None)
}
pub fn event(s: &mut Session, kind: &str, text: &str, detail: Option<String>) {
    s.events.push(Event {
        kind: kind.into(),
        text: redact(text),
        detail: if kind == "write" {
            detail
        } else {
            detail.map(|d| redact(&d))
        },
    })
}
async fn execute(
    s: &mut Session,
    a: Action,
    gate: &Gate,
    send: &impl Fn(Value),
    commands: bool,
    seen: &mut HashMap<String, String>,
    manual: bool,
) -> Result<()> {
    let root = std::path::PathBuf::from(&s.root);
    match &a {
        Action::Read { path } => {
            let data = project::read(&root, path)?.ok_or(anyhow!("File not found"))?;
            if !manual {
                ensure!(
                    data.len() <= 40000,
                    "File too large for model context. Use the local preview."
                );
                gate.ask(&a, Some(&data), send).await?;
            }
            seen.insert(path.clone(), data.clone());
            event(s, "read", path, Some(data))
        }
        Action::Write { path, content } => {
            let old = project::read(&root, path)?;
            ensure!(
                (old.is_none() && !seen.contains_key(path))
                    || (old.is_some() && seen.get(path) == old.as_ref()),
                "Read the current file before editing"
            );
            ensure!(old.as_deref() != Some(content), "No change proposed");
            ensure!(content.len() <= 131072, "Proposed file exceeds size limit");
            gate.ask(&a, old.as_deref(), send).await?;
            project::replace(&root, path, old.as_deref(), content)?;
            seen.insert(path.clone(), content.clone());
            event(s,"write",path,Some(json!({"existing":old.is_some(),"before":redact(old.as_deref().unwrap_or_default()),"after":redact(content)}).to_string()));
        }
        Action::Run { args } => {
            ensure!(
                commands,
                "Host commands are disabled. Enable them for a trusted project."
            );
            terminal::validate(args)?;
            gate.ask(&a, None, send).await?;
            send(json!({"type":"phase","text":"Running command"}));
            let (ok, out) = terminal::run(&root, args).await?;
            event(
                s,
                if ok { "command" } else { "failed command" },
                &serde_json::to_string(args)?,
                Some(out),
            );
            if manual {
                ensure!(ok, "Nonzero exit status")
            }
        }
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Request {
    pub task: String,
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub commands: bool,
    pub plan: bool,
}
pub async fn drive(
    s: &mut Session,
    r: &Request,
    gate: &Gate,
    cancel: &CancellationToken,
    send: impl Fn(Value),
    save: impl Fn(&Session) -> Result<()>,
) -> Result<()> {
    let mut seen = HashMap::new();
    ensure!(
        !r.plan || !r.task.trim().starts_with("/run "),
        "Plan mode blocks commands"
    );
    let task = r.task.trim();
    if let Some(index) = task.strip_prefix("/restore ") {
        ensure!(!r.plan, "Plan mode blocks restores");
        let e = s
            .events
            .get(index.parse::<usize>()?)
            .ok_or(anyhow!("Unknown change"))?;
        ensure!(e.kind == "write", "Select a file edit");
        let patch: Value = serde_json::from_str(e.detail.as_deref().unwrap_or_default())?;
        let old = patch["before"].as_str().ok_or(anyhow!("No checkpoint"))?;
        let new = patch["after"].as_str().ok_or(anyhow!("No checkpoint"))?;
        ensure!(
            patch["existing"] == true && !old.contains("[redacted]") && !new.contains("[redacted]"),
            "Only existing, unredacted files can be restored"
        );
        seen.insert(e.text.clone(), new.into());
        let action = Action::Write {
            path: e.text.clone(),
            content: old.into(),
        };
        return tokio::select! {biased;_=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,action,gate,&send,false,&mut seen,true)=>result};
    }
    let manual = if let Some(path) = task.strip_prefix("/read ") {
        Some(Action::Read { path: path.into() })
    } else if let Some(cmd) = task.strip_prefix("/run ") {
        Some(Action::Run {
            args: if cmd.starts_with('[') {
                serde_json::from_str(cmd)?
            } else {
                cmd.split_whitespace().map(str::to_owned).collect()
            },
        })
    } else {
        None
    };
    if let Some(a) = manual {
        return tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,a,gate,&send,r.commands,&mut seen,true)=>result};
    }
    let root = Path::new(&s.root);
    let project = project::inspect(root)?;
    let instructions = project::read(root, "AGENTS.md")
        .ok()
        .flatten()
        .unwrap_or_default();
    let header = json!({"files":project.files.iter().take(600).collect::<Vec<_>>(),"AGENTS.md":clip(&redact(&instructions),8000)});
    let mut failed = false;
    for step in 1..=16 {
        send(json!({"type":"phase","text":format!("Thinking · {step}/16")}));
        let mut history = vec![];
        let mut bytes = 0;
        for e in s.events.iter().rev().take(40) {
            let item = json!({"role":e.kind,"text":clip(&e.text,16000),"result":e.detail.as_ref().map(|d|clip(d,40000))});
            bytes += item.to_string().len();
            if bytes > 100000 {
                break;
            }
            history.push(item);
        }
        history.reverse();
        let context =
            json!({"project":header,"history":history,"current_task":redact(task),"mode":if r.plan {"Plan only. Read files as needed. Return a plan. No commands or writes."} else {"Code"}}).to_string();
        let text = tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=model::generate(&r.provider,r.local,&r.model,&context,|t|send(json!({"type":"delta","text":t})))=>result?};
        send(json!({"type":"clear"}));
        let Some(action) = parse(&text)? else {
            event(s, "agent", &text, None);
            ensure!(!failed, "Last command failed. Review the output.");
            return Ok(());
        };
        ensure!(
            !r.plan || matches!(action, Action::Read { .. }),
            "Plan mode allows only reads"
        );
        let label = match &action {
            Action::Read { path } => format!("Read {path}"),
            Action::Write { path, .. } => format!("Write {path}"),
            Action::Run { args } => serde_json::to_string(args)?,
        };
        send(json!({"type":"phase","text":label.clone()}));
        let result = tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,action,gate,&send,r.commands,&mut seen,false)=>result};
        if let Err(e) = result {
            event(s, "blocked", &label, None);
            return Err(e);
        }
        match s.events.last().unwrap().kind.as_str() {
            "failed command" => failed = true,
            "command" => failed = false,
            _ => {}
        }
        save(s)?;
        send(json!({"type":"event","event":s.events.last()}));
    }
    bail!("Reached the 16-step limit. Continue in this session.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol() {
        assert!(parse(r#"{"tool":"run","args":["git"],"approved":true}"#).is_err());
        assert!(parse("Done").unwrap().is_none());
        assert!(!redact("secret=abc sk-123456789012").contains("abc"));
    }
    #[tokio::test]
    async fn deny_and_replay() {
        let gate = Gate::default();
        let a = Action::Run {
            args: vec!["git".into()],
        };
        assert!(gate
            .ask(&a, None, &|v| {
                let id = v["id"].as_str().unwrap();
                assert!(gate.decide("wrong", true).is_err());
                gate.decide(id, false).unwrap();
                assert!(gate.decide(id, true).is_err())
            })
            .await
            .is_err());
    }
}
