use crate::{
    agent::{drive, Gate, Request},
    storage::Session,
};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

// Model responses are scripted. The network, policy, files and command are real.
fn fixture(replies: Vec<&'static str>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut size = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length: ") {
                    size = n.trim().parse().unwrap()
                }
            }
            let mut body = vec![0; size];
            reader.read_exact(&mut body).unwrap();
            assert!(String::from_utf8(body).unwrap().contains("current_task"));
            let chunk = json!({"choices":[{"delta":{"content":reply}}]});
            let data = format!("data: {chunk}\n\ndata: [DONE]\n\n");
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",data.len(),data).unwrap();
        }
    });
    url
}
fn setup(dir: &tempfile::TempDir, provider: String) -> (Session, Request) {
    let s = Session {
        id: "test".into(),
        root: dir.path().canonicalize().unwrap().display().to_string(),
        title: "test".into(),
        events: vec![],
        provider: provider.clone(),
        model: "mock".into(),
        local: true,
        status: "Running".into(),
    };
    let r = Request {
        edit: None,
        limits: Default::default(),
        provider,
        model: "mock".into(),
        local: true,
        commands: true,
        task: "Repair and verify".into(),
        plan: false,
        preview: false,
        attachments: vec![],
        verify: String::new(),
    };
    (s, r)
}
#[tokio::test]
#[ignore = "requires pinned Docker images"]
async fn repair_two_files_and_test() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("sum.js"), "module.exports=(a,b)=>a-b").unwrap();
    let (mut s, r) = setup(
        &d,
        fixture(vec![
            r#"{"tool":"read","path":"sum.js"}"#,
            r#"{"tool":"write","path":"sum.js","content":"module.exports=(a,b)=>a+b"}"#,
            r#"{"tool":"write","path":"test.js","content":"require('assert').strictEqual(require('./sum.js')(2,3),5);console.log('passed')"}"#,
            r#"{"tool":"run","args":["node","test.js"]}"#,
            "Repaired and tested.",
        ]),
    );
    let gate = Gate::default();
    drive(
        &mut s,
        &r,
        &gate,
        &CancellationToken::new(),
        |v| {
            if v["type"] == "approval" {
                gate.decide(v["id"].as_str().unwrap(), true).unwrap()
            }
        },
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(s.events.len(), 5);
    assert_eq!(s.events[3].kind, "command");
    assert!(s.events[3].detail.as_ref().unwrap().contains("passed"));
    assert_eq!(
        fs::read_to_string(d.path().join("sum.js")).unwrap(),
        "module.exports=(a,b)=>a+b"
    );
}
#[tokio::test]
async fn plan_cannot_mutate() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(
        &d,
        fixture(vec![r#"{"tool":"write","path":"x","content":"test"}"#]),
    );
    r.plan = true;
    let error = drive(
        &mut s,
        &r,
        &Gate::default(),
        &CancellationToken::new(),
        |v| assert_ne!(v["type"], "approval"),
        |_| Ok(()),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("Plan mode"));
    assert!(!d.path().join("x").exists());
}
#[tokio::test]
async fn deny_or_cancel_command() {
    for cancel in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let (mut s, mut r) = setup(&d, "Ollama".into());
        r.task = r#"/run ["node","-e","require('fs').writeFileSync('unexpected','x')"]"#.into();
        let gate = Gate::default();
        let token = CancellationToken::new();
        let error = drive(
            &mut s,
            &r,
            &gate,
            &token,
            |v| {
                if v["type"] == "approval" {
                    if cancel {
                        token.cancel()
                    } else {
                        gate.decide(v["id"].as_str().unwrap(), false).unwrap()
                    }
                }
            },
            |_| Ok(()),
        )
        .await
        .unwrap_err();
        assert!(error
            .to_string()
            .contains(if cancel { "Cancelled" } else { "denied" }));
        assert!(!d.path().join("unexpected").exists());
    }
}
#[tokio::test]
async fn undo_checks_the_exact_reviewed_content() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(&d, "Ollama".into());
    s.events.push(crate::storage::Event {
        kind: "write".into(),
        text: "note".into(),
        detail: Some(json!({"existing":true,"before":"original","after":"changed"}).to_string()),
    });
    r.task = "/restore 0".into();
    let path = d.path().join("note");
    let gate = Gate::default();
    fs::write(&path, "user edit").unwrap();
    assert!(drive(
        &mut s,
        &r,
        &gate,
        &CancellationToken::new(),
        |_| panic!("must fail before approval"),
        |_| Ok(())
    )
    .await
    .is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "user edit");
    fs::write(&path, "changed").unwrap();
    drive(
        &mut s,
        &r,
        &gate,
        &CancellationToken::new(),
        |v| gate.decide(v["id"].as_str().unwrap(), true).unwrap(),
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "original");
}

#[tokio::test]
#[ignore = "live Codex account and Docker required"]
async fn live_coding() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("sum.js"), "module.exports=(a,b)=>a-b").unwrap();
    fs::write(
        d.path().join("verify.js"),
        "require('assert').strictEqual(require('./sum.js')(2,3),5);console.log('verified')",
    )
    .unwrap();
    let (mut s, mut r) = setup(&d, "Codex CLI".into());
    r.model = "default".into();
    r.local = false;
    r.preview = true;
    r.task="Read sum.js then fix addition by writing sum.js. Then run node verify.js before responding. Only modify sum.js. No other commands.".into();
    let gate = Gate::default();
    drive(
        &mut s,
        &r,
        &gate,
        &CancellationToken::new(),
        |v| {
            if v["type"] == "approval" {
                let a = &v["action"];
                let ok = match a["tool"].as_str() {
                    Some("read") => true,
                    Some("write") => a["path"] == "sum.js",
                    Some("run") => a["args"] == json!(["node", "verify.js"]),
                    _ => false,
                };
                assert_eq!(
                    fs::read_to_string(d.path().join("sum.js")).unwrap(),
                    "module.exports=(a,b)=>a-b"
                );
                gate.decide(v["id"].as_str().unwrap(), ok).unwrap()
            }
        },
        |_| Ok(()),
    )
    .await
    .unwrap();
    println!("{:?}", s.events.iter().map(|e| &e.kind).collect::<Vec<_>>());
    assert!(s
        .events
        .iter()
        .any(|e| e.kind == "command" && e.detail.as_ref().unwrap().contains("verified")));
    assert!(s.events.iter().any(|e| e.kind == "write"));
}

#[tokio::test]
#[ignore = "requires pinned Docker images"]
async fn failed_verification_discards_overlay() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("original.js"), "old").unwrap();
    fs::write(d.path().join("check.js"), "process.exit(1)").unwrap();
    let (mut s, mut r) = setup(
        &d,
        fixture(vec![
            r#"{"tool":"read","path":"original.js"}"#,
            r#"{"tool":"write","path":"original.js","content":"new"}"#,
            r#"{"tool":"write","path":"extra.js","content":"extra"}"#,
            "Done.",
        ]),
    );
    r.preview = true;
    r.verify = "node check.js".into();
    let gate = Gate::default();
    let result = drive(
        &mut s,
        &r,
        &gate,
        &CancellationToken::new(),
        |v| {
            if v["type"] == "approval" {
                gate.decide(v["id"].as_str().unwrap(), true).unwrap()
            }
        },
        |_| Ok(()),
    )
    .await;
    assert!(result.is_err());
    assert_eq!(s.events.last().unwrap().kind, "failed command");
    assert_eq!(
        fs::read_to_string(d.path().join("original.js")).unwrap(),
        "old"
    );
    assert!(!d.path().join("extra.js").exists());
}

async fn approved(s: &mut Session, r: &Request) -> anyhow::Result<()> {
    let gate = Gate::default();
    drive(
        s,
        r,
        &gate,
        &CancellationToken::new(),
        |v| {
            if v["type"] == "approval" {
                gate.decide(v["id"].as_str().unwrap(), true).unwrap()
            }
        },
        |_| Ok(()),
    )
    .await
}
#[tokio::test]
async fn rewind_turn_checks_every_file() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(&d, "Ollama".into());
    crate::agent::event(&mut s, "user", "Edit two files", None);
    for path in ["a", "b"] {
        fs::write(d.path().join(path), "after").unwrap();
        crate::agent::event(
            &mut s,
            "write",
            path,
            Some(json!({"existing":true,"before":"original","after":"after"}).to_string()),
        );
    }
    r.task = "/rewind".into();
    crate::agent::event(&mut s, "user", &r.task, None);
    fs::write(d.path().join("b"), "changed").unwrap();
    assert!(approved(&mut s, &r).await.is_err());
    assert_eq!(fs::read_to_string(d.path().join("a")).unwrap(), "after");
    fs::write(d.path().join("b"), "after").unwrap();
    approved(&mut s, &r).await.unwrap();
    for path in ["a", "b"] {
        assert_eq!(fs::read_to_string(d.path().join(path)).unwrap(), "original");
    }
}
#[tokio::test]
async fn editor_refuses_stale_and_plan() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(&d, "Ollama".into());
    let file = d.path().join("file.txt");
    r.task = "/edit".into();
    r.edit = Some(crate::agent::ManualEdit {
        path: "file.txt".into(),
        before: "old".into(),
        after: "new".into(),
    });
    fs::write(&file, "stale").unwrap();
    assert!(approved(&mut s, &r).await.is_err());
    fs::write(&file, "old").unwrap();
    r.plan = true;
    assert!(approved(&mut s, &r).await.is_err());
    r.plan = false;
    approved(&mut s, &r).await.unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "new");
}
#[tokio::test]
async fn multi_hunk_approval_and_step_limit() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("price.js");
    fs::write(&file, "one two three").unwrap();
    for cap in [2, 3] {
        let(mut s,mut r)=setup(&d,fixture(vec![
 r#"{"tool":"read","path":"price.js"}"#,
 r#"{"tool":"patch","path":"price.js","hunks":[{"find":"three","replacement":"3"},{"find":"one","replacement":"1"}]}"#,
 "Done"] .into_iter().take(cap).collect()));
        r.limits.steps = Some(cap as u32);
        r.preview = true;
        assert_eq!(approved(&mut s, &r).await.is_ok(), cap == 3);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            if cap == 3 { "1 two 3" } else { "one two three" }
        );
    }
}
#[tokio::test]
async fn mid_batch_error_preserves_originals() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(
        &d,
        fixture(vec![
            r#"{"tool":"write","path":"a","content":"new"}"#,
            r#"{"tool":"read","path":"b"}"#,
            r#"{"tool":"write","path":"b","content":"new"}"#,
            "Done",
        ]),
    );
    r.preview = true;
    let file = d.path().join("b");
    fs::write(&file, "original").unwrap();
    let perms = file.metadata().unwrap().permissions();
    let mut locked = perms.clone();
    locked.set_readonly(true);
    fs::set_permissions(&file, locked).unwrap();
    let result = approved(&mut s, &r).await;
    fs::set_permissions(&file, perms).unwrap();
    assert!(result.unwrap_err().to_string().contains("rolled back"));
    assert!(!d.path().join("a").exists());
    assert_eq!(fs::read_to_string(file).unwrap(), "original");
}

#[tokio::test]
#[ignore = "requires pinned Docker images"]
async fn manual_edits_honor_verification() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut r) = setup(&d, "Ollama".into());
    let path = d.path().join("check.js");
    fs::write(&path, "// old").unwrap();
    r.task = "/edit".into();
    r.verify = "node check.js".into();
    r.edit = Some(crate::agent::ManualEdit {
        path: "check.js".into(),
        before: "// old".into(),
        after: "process.exit(4)".into(),
    });
    assert!(approved(&mut s, &r).await.is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "// old");
    r.edit.as_mut().unwrap().after = "process.exit(0)".into();
    approved(&mut s, &r).await.unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "process.exit(0)");
}

#[tokio::test]
async fn remote_requires_interactive_consent() {
    for args in [
        ["live-browser", "https://example.org/", "[]"],
        ["remote-mcp", "https://example.org/mcp", "list"],
    ] {
        assert!(crate::terminal::validate(&args.map(String::from)).is_err());
        for (local, plan, commands, reason) in [
            (true, false, true, "Local only"),
            (false, true, true, "Plan mode"),
            (false, false, false, "disabled"),
            (false, false, true, "denied"),
        ] {
            let d = tempfile::tempdir().unwrap();
            let (mut s, mut r) = setup(&d, "Ollama".into());
            r.task = format!("/run {}", json!(args));
            r.local = local;
            r.plan = plan;
            r.commands = commands;
            let gate = Gate::default();
            let e = drive(
                &mut s,
                &r,
                &gate,
                &CancellationToken::new(),
                |v| {
                    if v["type"] == "approval" {
                        assert_eq!(reason, "denied");
                        assert_eq!(v["action"]["args"], json!(args));
                        gate.decide(v["id"].as_str().unwrap(), false).unwrap()
                    }
                },
                |_| Ok(()),
            )
            .await
            .unwrap_err();
            assert!(e.to_string().contains(reason), "{e}");
        }
    }
}
