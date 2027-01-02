use crate::project;
use anyhow::{anyhow, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

pub const IMAGES: [(&str, &str); 8] = [
    ("playwright", "orbyte-relay-playwright:1"),
    ("desktop", "orbyte-relay-desktop:1"),
    ("browser", "orbyte-relay-browser:1"),
    (
        "node",
        "node@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f",
    ),
    (
        "python",
        "python@sha256:2dafa4c95926379dcc636436837cce19e084c7c42cf65f141e011529febca06e",
    ),
    (
        "git",
        "alpine/git@sha256:6b1d697616ee661cada7b2eb3e46202087ccb6aa14cdee2b316b3cf0f2930d06",
    ),
    (
        "cargo",
        "rust@sha256:8d4d01b8a90fa378730b35ca7a07c6dae02c95a3b4ca5e4905807206f26ae997",
    ),
    (
        "go",
        "golang@sha256:4d2cf55d41880773be5cf6ad35fbdd53d3555d44e476a7892594482eac973bbe",
    ),
];

pub fn executable(name: &str) -> Result<PathBuf> {
    let file = format!("{}{}", name, std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&file))
        .find(|p| p.is_file())
        .ok_or(anyhow!("{name} is not on PATH"))
}
pub(crate) fn validate_steps(raw: &str) -> Result<()> {
    let steps: Vec<Vec<String>> = serde_json::from_str(raw)?;
    ensure!(
        steps.len() <= 20
            && steps.iter().all(|v| match v.as_slice() {
                [op, value] if op == "press" => matches!(
                    value.as_str(),
                    "Tab" | "Enter" | "Escape" | "ArrowDown" | "ArrowUp" | "Backspace" | "Space"
                ),
                [op, value] if op == "scroll" => value
                    .parse::<i32>()
                    .is_ok_and(|n| (-3000..=3000).contains(&n)),
                [op, x, y] if op == "point" =>
                    x.parse::<u16>().is_ok_and(|x| x < 1280)
                        && y.parse::<u16>().is_ok_and(|y| y < 720),
                [op, value] =>
                    matches!(op.as_str(), "wait" | "click" | "type") && !value.is_empty(),
                [op, sel, value] =>
                    matches!(op.as_str(), "fill" | "expect")
                        && !sel.is_empty()
                        && (op != "expect" || !value.is_empty()),
                _ => false,
            }),
        "Invalid browser step. Check selectors, key names and screen coordinates."
    );
    Ok(())
}
pub fn validate(args: &[String]) -> Result<&'static str> {
    ensure!(
        !args.is_empty()
            && args.len() <= 64
            && args
                .iter()
                .all(|a| a.len() <= 2048 && a.chars().all(|c| c.is_ascii() && !c.is_control())),
        "Invalid argument vector"
    );
    if matches!(args[0].as_str(), "mcp" | "browser" | "playwright") {
        let path = args.get(1).context("Choose a project entry file")?;
        ensure!(
            path.split('/').all(|part| !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))),
            "Expected a relative project path"
        );
        if args[0] == "mcp" {
            ensure!(
                path.ends_with(".js") || path.ends_with(".cjs") || path.ends_with(".mjs"),
                "Expected a Node MCP entry"
            );
            ensure!(
                (args.len() == 3 && args[2] == "list")
                    || (args.len() == 5
                        && args[2] == "call"
                        && !args[3].is_empty()
                        && serde_json::from_str::<serde_json::Value>(&args[4])?.is_object()),
                "Provide list or call, tool and JSON object"
            );
        } else {
            ensure!(
                path.ends_with(".html") && args.len() == 3,
                "Choose a static HTML entry and JSON steps"
            );
            validate_steps(&args[2])?;
        }
    }
    if args[0] == "git" {
        ensure!(
            matches!(
                args.get(1).map(String::as_str),
                Some("status" | "diff" | "log" | "show" | "branch" | "--version")
            ),
            "Only snapshot Git inspection is available"
        );
    }
    ensure!(args[0] != "desktop", "Use Computer in Automations");
    let name = match args[0].as_str() {
        "mcp" | "npm" | "npx" => "node",
        "python3" => "python",
        v => v,
    };
    IMAGES
        .iter()
        .find(|x| x.0 == name)
        .map(|x| x.1)
        .context("Choose node, npm, python, git, cargo, go, mcp or browser")
}
pub(crate) fn docker() -> Result<Command> {
    let mut cmd =
        Command::new(executable("docker").context("Docker is required. No host command was run.")?);
    cmd.env_clear().current_dir(std::env::temp_dir());
    for key in [
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "PATH",
        "USERPROFILE",
        "HOME",
        "LOCALAPPDATA",
        "APPDATA",
    ] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(0x08000000);
        cmd.args(["--host", "npipe:////./pipe/dockerDesktopLinuxEngine"]);
    }
    #[cfg(not(windows))]
    cmd.args(["--host", "unix:///var/run/docker.sock"]);
    cmd.stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::null())
        .kill_on_drop(true);
    Ok(cmd)
}
pub async fn inventory() -> Result<Vec<(&'static str, &'static str, bool)>> {
    let mut list = vec![];
    for (name, img) in IMAGES {
        let ready = timeout(
            Duration::from_secs(4),
            docker()?.args(["image", "inspect", img]).status(),
        )
        .await
        .context("Docker inspection timed out")??
        .success();
        list.push((name, img, ready))
    }
    Ok(list)
}
pub async fn install(tool: &str) -> Result<()> {
    let img = IMAGES
        .iter()
        .find(|x| x.0 == tool)
        .context("Unknown runtime")?
        .1;
    if matches!(tool, "browser" | "desktop" | "playwright") {
        let mut child = docker()?
            .args(["build", "--no-cache", "-t", img, "-"])
            .stdin(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        input
            .write_all(if tool == "playwright" {
                include_bytes!("../runtime/Playwright.Dockerfile")
            } else if tool == "desktop" {
                include_bytes!("../runtime/Desktop.Dockerfile")
            } else {
                include_bytes!("../runtime/Browser.Dockerfile")
            })
            .await?;
        drop(input);
        ensure!(
            timeout(Duration::from_secs(2700), child.wait())
                .await??
                .success(),
            "Could not build the runtime. Check Docker, network and disk space."
        );
        return Ok(());
    }
    ensure!(
        timeout(
            Duration::from_secs(600),
            docker()?.args(["pull", img]).status()
        )
        .await??
        .success(),
        "Could not fetch the pinned image. Check Docker Desktop, registry access and disk space."
    );
    Ok(())
}
pub type Overlay = BTreeMap<String, String>;
pub struct Snapshot {
    pub bytes: Vec<u8>,
    pub digest: String,
    pub count: usize,
}
fn append(ar: &mut tar::Builder<Vec<u8>>, path: &str, data: &[u8]) -> Result<()> {
    ensure!(
        ar.get_ref().len() + data.len() < 48 * 1024 * 1024,
        "Project snapshot exceeds 48 MiB. Choose a smaller folder."
    );
    let mut h = tar::Header::new_gnu();
    h.set_mode(0o600);
    h.set_size(data.len() as u64);
    h.set_cksum();
    ar.append_data(&mut h, path, data)?;
    Ok(())
}
fn git_metadata(ar: &mut tar::Builder<Vec<u8>>, root: &Path) -> Result<()> {
    let dir = root.join(".git");
    if !dir.is_dir() {
        return Ok(());
    }
    ensure!(
        !project::link(&fs::symlink_metadata(&dir)?),
        "Git directory links are not supported"
    );
    let mut count = 0;
    for item in ignore::WalkBuilder::new(&dir)
        .standard_filters(false)
        .follow_links(false)
        .max_depth(Some(15))
        .filter_entry(|e| {
            e.depth() == 0 || fs::symlink_metadata(e.path()).is_ok_and(|m| !project::link(&m))
        })
        .build()
    {
        let e = item?;
        if !e.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = e
            .path()
            .strip_prefix(&dir)?
            .to_string_lossy()
            .replace('\\', "/");
        if !(matches!(path.as_str(), "HEAD" | "index" | "packed-refs")
            || path.starts_with("refs/heads/")
            || path.starts_with("objects/pack/")
            || path.starts_with("objects/")
                && path
                    .split('/')
                    .nth(1)
                    .is_some_and(|v| v.len() == 2 && v.bytes().all(|c| c.is_ascii_hexdigit())))
        {
            continue;
        }
        count += 1;
        ensure!(count <= 12000, "Too many Git objects");
        let mut data = Vec::new();
        fs::File::open(e.path())?
            .take(48 * 1024 * 1024)
            .read_to_end(&mut data)?;
        append(ar, &format!(".git/{path}"), &data)?;
    }
    Ok(())
}
pub fn snapshot(root: &Path, overlay: &Overlay, git: bool) -> Result<Snapshot> {
    let p = project::inspect(root)?;
    ensure!(
        !p.truncated,
        "Project index truncated. Choose a smaller folder."
    );
    let mut files = p.files;
    files.extend(overlay.keys().cloned());
    files.sort();
    files.dedup();
    let mut ar = tar::Builder::new(Vec::new());
    let mut count = 0;
    for path in files {
        let absolute = project::resolve(root, &path)?;
        let data = if let Some(s) = overlay.get(&path) {
            s.as_bytes().to_vec()
        } else {
            let mut bytes = vec![];
            fs::File::open(absolute)?
                .take(4 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() <= 4 * 1024 * 1024,
                "Snapshot file exceeds 4 MiB: {path}"
            );
            bytes
        };
        append(&mut ar, &path, &data)?;
        count += 1;
    }
    if git {
        git_metadata(&mut ar, root)?
    }
    let bytes = ar.into_inner()?;
    let digest = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Ok(Snapshot {
        bytes,
        digest,
        count,
    })
}

pub(crate) struct Cleanup(pub(crate) String);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let name = self.0.clone();
        tokio::spawn(async move {
            if let Ok(mut cmd) = docker() {
                let _ = timeout(
                    Duration::from_secs(10),
                    cmd.args(["rm", "-fv", &name]).status(),
                )
                .await;
            }
        });
    }
}
async fn capture(mut reader: impl tokio::io::AsyncRead + Unpin) -> std::io::Result<String> {
    let mut kept = vec![];
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let take = n.min(65536 - kept.len());
        truncated |= take < n;
        kept.extend_from_slice(&buf[..take]);
    }
    let mut text = String::from_utf8_lossy(&kept).into_owned();
    if truncated {
        text.push_str("\n[output truncated]")
    }
    Ok(text)
}
pub(crate) const FLAGS: &[&str] = &[
    "create",
    "--pull=never",
    "--network=none",
    "--read-only",
    "--user=65534:65534",
    "--cap-drop=ALL",
    "--security-opt=no-new-privileges",
    "--memory=512m",
    "--memory-swap=512m",
    "--cpus=1",
    "--ulimit=nofile=512:512",
    "--log-driver=none",
    "--tmpfs=/tmp:rw,nosuid,nodev,size=192m,mode=1777",
    "--env=HOME=/tmp",
    "--env=CI=1",
    "--env=GIT_CONFIG_NOSYSTEM=1",
    "--env=GIT_TERMINAL_PROMPT=0",
    "--init",
    "--rm",
    "--interactive",
    "--entrypoint=/bin/sh",
];
pub async fn run(snap: Snapshot, args: &[String]) -> Result<(bool, String)> {
    let image = validate(args)?;
    let helper = match args[0].as_str() {
        "mcp" => Some(include_str!("../runtime/mcp.cjs")),
        "playwright" => Some(concat!(
            include_str!("../runtime/page.cjs"),
            "\n",
            include_str!("../runtime/playwright.cjs")
        )),
        "browser" => Some(concat!(
            include_str!("../runtime/page.cjs"),
            "\n",
            include_str!("../runtime/browser.cjs")
        )),
        _ => None,
    };
    let cleanup = Cleanup(format!("relay-{}", uuid::Uuid::new_v4()));
    let mut create = docker()?;
    // Linux counts Chromium's renderer threads against the PID cgroup.
    let pids = if matches!(args[0].as_str(), "browser" | "playwright") {
        "--pids-limit=256"
    } else {
        "--pids-limit=96"
    };
    create.args(FLAGS).arg(pids).args([
        "--name",
        &cleanup.0,
        image,
        "-ec",
        "mkdir /tmp/project; cd /tmp/project; tar -xf -; exec \"$@\"",
        "relay",
    ]);
    if let Some(script) = helper {
        create.args(["node", "-e", script, "--"]).args(&args[1..]);
    } else {
        create.args(args);
    }
    ensure!(timeout(Duration::from_secs(20),create.status()).await??.success(),"Sandbox unavailable. Start Docker and install the pinned tool in Settings. No host fallback.");
    let mut child = docker()?
        .args(["start", "-ai", &cleanup.0])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    let input = async move {
        stdin.write_all(&snap.bytes).await?;
        stdin.shutdown().await
    };
    let stdout = capture(child.stdout.take().unwrap());
    let stderr = capture(child.stderr.take().unwrap());
    let (status, _, out, err) = timeout(Duration::from_secs(90), async {
        tokio::try_join!(child.wait(), input, stdout, stderr)
    })
    .await
    .context("Sandbox timed out after 90 seconds")??;
    Ok((status.success(), format!("{status}\n{out}\n{err}")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy() {
        for arg in ["sh", "cmd", "../node", "docker", "node\n"] {
            assert!(validate(&[arg.into()]).is_err())
        }
        assert!(validate(&["git".into(), "push".into()]).is_err());
        for flag in [
            "--network=none",
            "--read-only",
            "--cap-drop=ALL",
            "--pull=never",
            "--security-opt=no-new-privileges",
        ] {
            assert!(FLAGS.contains(&flag))
        }
    }
    #[test]
    fn isolated_snapshot() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        fs::write(root.join(".env"), "hidden").unwrap();
        fs::write(root.join("a"), "old").unwrap();
        let mut overlay = Overlay::new();
        overlay.insert("a".into(), "new".into());
        let snap = snapshot(&root, &overlay, false).unwrap();
        assert_eq!(snap.count, 1);
        assert_ne!(
            snap.digest,
            snapshot(&root, &Overlay::new(), false).unwrap().digest
        );
        assert_eq!(fs::read_to_string(root.join("a")).unwrap(), "old");
    }
    #[tokio::test]
    #[ignore = "requires pinned Docker images"]
    async fn containment() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        fs::write(root.join(".env"), "hidden").unwrap();
        fs::write(root.join("a"), "original").unwrap();
        let script = r#"const fs=require('fs'), assert=require('assert');assert.equal(process.getuid(),65534);assert(!fs.existsSync('/var/run/docker.sock'));assert(!fs.existsSync('.env'));assert(!process.env.OPENAI_API_KEY);assert.deepEqual(Object.keys(require('os').networkInterfaces()),['lo']);assert.throws(()=>fs.writeFileSync('/etc/relay','x'));fs.writeFileSync('a','test');console.log('isolated')"#;
        let (ok, out) = run(
            snapshot(&root, &Overlay::new(), false).unwrap(),
            &["node".into(), "-e".into(), script.into()],
        )
        .await
        .unwrap();
        assert!(ok && out.contains("isolated"), "{out}");
        assert_eq!(fs::read_to_string(root.join("a")).unwrap(), "original");
        let (ok, out) = run(
            snapshot(&root, &Overlay::new(), false).unwrap(),
            &["node", "-e", "console.error('rejected');process.exit(7)"].map(String::from),
        )
        .await
        .unwrap();
        assert!(!ok && out.contains("rejected"), "{out}");
        for cmd in [["python", "--version"], ["git", "--version"]] {
            let (ok, out) = run(
                snapshot(&root, &Overlay::new(), false).unwrap(),
                &cmd.map(String::from),
            )
            .await
            .unwrap();
            assert!(ok, "{out}")
        }
    }
}

#[cfg(test)]
mod tools_tests {
    use super::*;
    #[test]
    fn tool_policy() {
        for bad in [
            r#"[["point","1280","0"]]"#,
            r#"[["press","Alt+F4"]]"#,
            r#"[["scroll","3001"]]"#,
        ] {
            assert!(validate_steps(bad).is_err());
        }
        for args in [
            vec!["browser", "../index.html", "[]"],
            vec!["browser", "site.html", r#"[["eval","x"]]"#],
            vec!["mcp", "-e", "list"],
            vec!["mcp", "a.js", "call", "x", "[]"],
            vec!["mcp", "/outside.js", "list"],
        ] {
            assert!(validate(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }
    #[tokio::test]
    #[ignore = "requires pinned Docker images"]
    async fn integrated_tools() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/automation")
            .canonicalize()
            .unwrap();
        for (cmd, expected, needle) in [
            (vec!["mcp", "server.cjs", "list"], true, "subtotal"),
            (
                vec![
                    "mcp",
                    "server.cjs",
                    "call",
                    "subtotal",
                    r#"{"price":12,"units":3}"#,
                ],
                true,
                "36",
            ),
            (
                vec!["mcp", "server.cjs", "call", "missing", "{}"],
                false,
                "not advertised",
            ),
            (
                vec![
                    "playwright",
                    "index.html",
                    r##"[["fill","#units","5"],["click","#calculate"],["expect","#total","60"]]"##,
                ],
                true,
                "Total: 60",
            ),
            (
                vec![
                    "playwright",
                    "index.html",
                    r##"[["expect","#total","wrong"]]"##,
                ],
                false,
                "Timeout",
            ),
            (
                vec![
                    "browser",
                    "index.html",
                    r##"[["point","900","500"],["scroll","180"],["press","Tab"],["press","Backspace"],["type","4"],["press","Tab"],["press","Enter"],["expect","#total","48"]]"##,
                ],
                true,
                "Total: 48",
            ),
            (
                vec![
                    "browser",
                    "index.html",
                    r##"[["fill","#units","3"],["click","#calculate"],["expect","#total","36"]]"##,
                ],
                true,
                "Total: 36",
            ),
            (
                vec![
                    "browser",
                    "index.html",
                    r##"[["expect","#total","wrong"]]"##,
                ],
                false,
                "Check failed",
            ),
        ] {
            let (ok, msg) = run(
                snapshot(&root, &Overlay::new(), false).unwrap(),
                &cmd.into_iter().map(String::from).collect::<Vec<_>>(),
            )
            .await
            .unwrap();
            assert!(
                ok == expected && msg.contains(needle),
                "Expected {needle}: {msg}"
            );
        }
    }
}
