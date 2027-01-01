use crate::{
    model, project,
    storage::{Event, Session},
    terminal,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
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
    Read {
        path: String,
    },
    Search {
        query: String,
    },
    Edit {
        path: String,
        find: String,
        replacement: String,
    },
    Write {
        path: String,
        content: String,
    },
    Run {
        args: Vec<String>,
    },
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
#[derive(Default)]
struct Workspace {
    seen: HashMap<String, String>,
    staged: terminal::Overlay,
    original: std::collections::BTreeMap<String, Option<String>>,
    proof: Option<String>,
    preview: bool,
}
impl Workspace {
    async fn apply(&self, s: &mut Session, gate: &Gate, send: &impl Fn(Value)) -> Result<()> {
        if self.staged.is_empty() {
            return Ok(());
        }
        let root = std::path::PathBuf::from(&s.root);
        for (path, content) in &self.staged {
            let action = Action::Write {
                path: path.clone(),
                content: content.clone(),
            };
            gate.ask(&action, self.original[path].as_deref(), send)
                .await?;
        }
        if let Some(digest) = &self.proof {
            ensure!(
                terminal::snapshot(&root, &self.staged, false)?.digest == *digest,
                "Project changed since the sandbox run. Test again."
            );
        }
        for (path, old) in &self.original {
            ensure!(
                &project::read(&root, path)? == old,
                "File changed during review. No staged files applied."
            )
        }
        for (path, content) in &self.staged {
            let old = self.original[path].as_deref();
            project::replace(&root, path, old, content)?;
            record_write(s, path, old, content);
        }
        Ok(())
    }
}
fn record_write(s: &mut Session, path: &str, old: Option<&str>, content: &str) {
    event(s,"write",path,Some(json!({"existing":old.is_some(),"before":redact(old.unwrap_or_default()),"after":redact(content)}).to_string()));
}
async fn execute(
    s: &mut Session,
    a: Action,
    gate: &Gate,
    send: &impl Fn(Value),
    commands: bool,
    space: &mut Workspace,
    manual: bool,
) -> Result<()> {
    let root = std::path::PathBuf::from(&s.root);
    let a = match a {
        Action::Edit {
            path,
            find,
            replacement,
        } => {
            let text = space
                .seen
                .get(&path)
                .context("Read the file before editing")?;
            ensure!(
                !find.is_empty() && text.match_indices(&find).count() == 1,
                "Edit requires a unique match"
            );
            let content = text.replacen(&find, &replacement, 1);
            Action::Write { path, content }
        }
        other => other,
    };
    match &a {
        Action::Edit { .. } => bail!("Unexpected edit"),
        Action::Search { query } => {
            ensure!(
                !query.trim().is_empty() && query.len() <= 200,
                "Provide a search string up to 200 bytes"
            );
            let mut hits = vec![];
            let mut files = project::inspect(&root)?.files;
            files.extend(space.staged.keys().cloned());
            files.sort();
            files.dedup();
            let mut scanned = 0;
            'files: for name in files {
                let Some(data) = space
                    .staged
                    .get(&name)
                    .cloned()
                    .or_else(|| project::read(&root, &name).ok().flatten())
                else {
                    continue;
                };
                scanned += data.len();
                if scanned > 24 * 1024 * 1024 {
                    hits.push("[scan limit]".into());
                    break;
                }
                for (index, line) in data.lines().enumerate() {
                    if line.contains(query) {
                        hits.push(format!("{}:{} {}", name, index + 1, clip(line, 240)));
                        if hits.len() >= 50 {
                            break 'files;
                        }
                    }
                }
            }
            let result = if hits.is_empty() {
                "No matches in indexed text files.".into()
            } else {
                hits.join(
                    "
",
                )
            };
            if !manual {
                gate.ask(&a, Some(&result), send).await?;
            }
            event(s, "search", query, Some(result))
        }
        Action::Read { path } => {
            let data = space
                .staged
                .get(path)
                .cloned()
                .or(project::read(&root, path)?)
                .ok_or(anyhow!("File not found"))?;
            if !manual {
                ensure!(
                    data.len() <= 40000,
                    "File too large for model context. Use the local preview."
                );
                gate.ask(&a, Some(&data), send).await?;
            }
            space.seen.insert(path.clone(), data.clone());
            event(s, "read", path, Some(data))
        }
        Action::Write { path, content } => {
            let old = space
                .staged
                .get(path)
                .cloned()
                .or(project::read(&root, path)?);
            ensure!(
                (old.is_none() && !space.seen.contains_key(path))
                    || (old.is_some() && space.seen.get(path) == old.as_ref()),
                "Read the current file before editing"
            );
            ensure!(old.as_deref() != Some(content), "No change proposed");
            ensure!(content.len() <= 131072, "Proposed file exceeds size limit");
            if space.preview && !manual {
                ensure!(
                    space
                        .staged
                        .keys()
                        .all(|p| p == path || !p.eq_ignore_ascii_case(path)),
                    "Conflicting paths"
                );
                space.original.entry(path.clone()).or_insert(old);
                space.staged.insert(path.clone(), content.clone());
                space.proof = None;
                event(s, "staged", path, Some(content.clone()));
            } else {
                gate.ask(&a, old.as_deref(), send).await?;
                project::replace(&root, path, old.as_deref(), content)?;
                record_write(s, path, old.as_deref(), content);
            }
            space.seen.insert(path.clone(), content.clone());
        }
        Action::Run { args } => {
            ensure!(
                commands,
                "Sandbox requests are disabled. Enable them in Settings."
            );
            let image = terminal::validate(args)?;
            let git = args[0] == "git" && args.get(1).is_some_and(|v| v != "--version");
            let snap = terminal::snapshot(&root, &space.staged, git)?;
            let summary = format!(
                "{} files · {} staged · {}\nSnapshot SHA-256 {}\n{}",
                snap.count,
                space.staged.len(),
                if git {
                    "Includes Git objects and index"
                } else {
                    "No Git metadata"
                },
                snap.digest,
                image
            );
            gate.ask(&a, Some(&summary), send).await?;
            send(json!({"type":"phase","text":"Running in isolated workspace"}));
            let digest = snap.digest.clone();
            let (ok, out) = terminal::run(snap, args).await?;
            if !git {
                space.proof = ok.then_some(digest);
            }
            let out = format!("{summary}\n{out}");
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
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub attachments: Vec<crate::attachments::Attachment>,
    #[serde(default)]
    pub verify: String,
}
pub async fn drive(
    s: &mut Session,
    r: &Request,
    gate: &Gate,
    cancel: &CancellationToken,
    send: impl Fn(Value),
    save: impl Fn(&Session) -> Result<()>,
) -> Result<()> {
    crate::attachments::validate(&r.attachments, &r.provider)?;
    let mut space = Workspace {
        preview: r.preview,
        ..Default::default()
    };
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
        space.seen.insert(e.text.clone(), new.into());
        let action = Action::Write {
            path: e.text.clone(),
            content: old.into(),
        };
        return tokio::select! {biased;_=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,action,gate,&send,false,&mut space,true)=>result};
    }
    let manual = if let Some(query) = task.strip_prefix("/search ") {
        Some(Action::Search {
            query: query.to_owned(),
        })
    } else if let Some(path) = task.strip_prefix("/read ") {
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
        return tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,a,gate,&send,r.commands,&mut space,true)=>result};
    }
    let root = Path::new(&s.root);
    let project = project::inspect(root)?;
    let instructions = project::read(root, "AGENTS.md")
        .ok()
        .flatten()
        .unwrap_or_default();
    let header = json!({"attachments":crate::attachments::text(&r.attachments),"files":project.files.iter().take(600).collect::<Vec<_>>(),"AGENTS.md":clip(&redact(&instructions),8000)});
    let mut failed = false;
    let available: Vec<_> = crate::catalog::available(r.plan, r.commands)
        .map(|t| t.name)
        .collect();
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
            json!({"available_actions":available,"project":header,"history":history,"current_task":redact(task),"staging":r.preview,"sandbox_enabled":r.commands,"mode":if r.plan {"Plan only. Read files as needed. Return a plan. No commands or writes."} else {"Code"}}).to_string();
        let generation = tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=model::generate(&r.provider,r.local,&r.model,&context,&r.attachments,|t|send(json!({"type":"delta","text":t})))=>result?};
        let text = generation.text;
        if let Some(tokens) = generation.usage {
            event(
                s,
                "usage",
                &format!("{} · {}", r.provider, r.model),
                Some(tokens.to_string()),
            );
        }
        send(json!({"type":"clear"}));
        let Some(action) = parse(&text)? else {
            ensure!(
                !failed,
                "Last command failed. Review the output. Staged edits discarded."
            );
            if !space.staged.is_empty() {
                if !r.verify.trim().is_empty() {
                    let args: Vec<String> =
                        r.verify.split_whitespace().map(str::to_owned).collect();
                    ensure!(
                        !args.is_empty() && args[0] != "git",
                        "Choose a test command for verification"
                    );
                    let check = Action::Run { args };
                    tokio::select! {biased;_=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,check,gate,&send,r.commands,&mut space,true)=>result?}
                    ensure!(space.proof.is_some(), "Sandbox verification required");
                    save(s)?;
                    send(json!({"type":"event","event":s.events.last()}));
                }
                send(
                    json!({"type":"phase","text":if space.proof.is_some(){"Review staged edits after sandbox run"}else{"Review untested staged edits"}}),
                );
                tokio::select! {biased;_=cancel.cancelled()=>bail!("Cancelled"), result=space.apply(s,gate,&send)=>result?}
            }
            event(s, if r.plan { "plan" } else { "agent" }, &text, None);
            return Ok(());
        };
        ensure!(
            !r.plan || matches!(action, Action::Read { .. } | Action::Search { .. }),
            "Plan mode allows only reads"
        );
        let label = match &action {
            Action::Edit { path, .. } => format!("Edit {path}"),
            Action::Search { query } => format!("Search {query}"),
            Action::Read { path } => format!("Read {path}"),
            Action::Write { path, .. } => format!("Write {path}"),
            Action::Run { args } => serde_json::to_string(args)?,
        };
        send(json!({"type":"phase","text":label.clone()}));
        let result = tokio::select! {biased; _=cancel.cancelled()=>bail!("Cancelled"),result=execute(s,action,gate,&send,r.commands,&mut space,false)=>result};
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
