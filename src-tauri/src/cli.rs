//! External CLIs are explicit remote providers. Never run these in a project.
use anyhow::{bail, ensure, Result};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

pub const IDS: [&str; 2] = ["Codex CLI", "Claude Code CLI"];
fn args(id: &str, model: &str) -> Result<(&'static str, Vec<String>)> {
    ensure!(
        !model.starts_with('-')
            && model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c)),
        "Invalid CLI model name"
    );
    let (name, flags) = match id {
        "Codex CLI" => (
            "codex",
            vec![
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--skip-git-repo-check",
                "--sandbox",
                "read-only",
                "--disable",
                "shell_tool",
                "--disable",
                "plugins",
                "-c",
                "web_search=\"disabled\"",
            ],
        ),
        "Claude Code CLI" => (
            "claude",
            vec![
                "-p",
                "--bare",
                "--no-session-persistence",
                "--strict-mcp-config",
                "--tools",
                "",
                "--output-format",
                "text",
            ],
        ),
        _ => bail!("Unsupported CLI"),
    };
    let mut args = flags.into_iter().map(String::from).collect::<Vec<_>>();
    if model != "default" {
        args.extend(["--model".into(), model.into()])
    }
    if name == "codex" {
        args.push("-".into())
    }
    Ok((name, args))
}
pub async fn complete(
    id: &str,
    model: &str,
    prompt: &str,
    files: &[crate::attachments::Attachment],
) -> Result<String> {
    let (name, mut args) = args(id, model)?;
    let dir = tempfile::tempdir()?;
    for (index, file) in files.iter().filter(|a| a.mime != "text/plain").enumerate() {
        ensure!(
            name == "codex" && file.mime.starts_with("image/"),
            "CLI does not support this attachment"
        );
        let filename = format!(
            "context-{index}.{}",
            if file.mime == "image/png" {
                "png"
            } else {
                "jpg"
            }
        );
        std::fs::write(dir.path().join(&filename), file.bytes()?)?;
        args.splice(1..1, ["--image".into(), filename]);
    }
    let mut cmd = Command::new(crate::terminal::executable(name)?);
    cmd.env_clear();
    for var in [
        "PATH",
        "SystemRoot",
        "USERPROFILE",
        "HOME",
        "TEMP",
        "TMP",
        "WINDIR",
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramFiles",
        "LANG",
    ] {
        if let Some(v) = std::env::var_os(var) {
            cmd.env(var, v);
        }
    }
    for key in if name == "codex" {
        vec!["CODEX_HOME", "OPENAI_API_KEY"]
    } else {
        vec!["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"]
    } {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(args)
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    timeout(Duration::from_secs(180), async {
        let mut input = child.stdin.take().unwrap();
        input.write_all(prompt.as_bytes()).await?;
        drop(input);
        let mut output = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .take(160001)
            .read_to_string(&mut output)
            .await?;
        ensure!(output.len() <= 160000, "CLI output exceeded the limit");
        ensure!(
            child.wait().await?.success() && !output.trim().is_empty(),
            "{id} failed. Check CLI version, authentication and model name."
        );
        Ok(output)
    })
    .await?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_flags() {
        let (_, c) = args("Codex CLI", "default").unwrap();
        assert!(c.contains(&"read-only".to_string()));
        assert_eq!(c.last().unwrap(), "-");
        let (_, a) = args("Claude Code CLI", "sonnet").unwrap();
        assert!(a.windows(2).any(|w| w == ["--tools", ""]));
        assert!(args("Codex CLI", "--help").is_err());
    }
}
