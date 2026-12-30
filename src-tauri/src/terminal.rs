use anyhow::{anyhow, ensure, Result};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

pub fn validate(args: &[String]) -> Result<()> {
    ensure!(
        !args.is_empty()
            && args.len() <= 64
            && matches!(
                args[0].as_str(),
                "git" | "cargo" | "node" | "python" | "go" | "pytest"
            ),
        "Allowed programs: git, cargo, node, python, go and pytest"
    );
    ensure!(
        args.iter()
            .all(|a| a.len() <= 2048 && !a.chars().any(|c| c.is_control() || !c.is_ascii())),
        "Only printable ASCII command arguments are supported"
    );
    Ok(())
}
pub fn executable(name: &str) -> Result<PathBuf> {
    let file = format!("{}{}", name, std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&file))
        .find(|p| p.is_file())
        .ok_or(anyhow!("{name} is not on PATH"))
}
async fn capture(pipe: impl tokio::io::AsyncRead + Unpin) -> std::io::Result<String> {
    let mut bytes = vec![];
    pipe.take(65537).read_to_end(&mut bytes).await?;
    let mut out = String::from_utf8_lossy(&bytes).into_owned();
    if bytes.len() > 65536 {
        out.push_str("\n[output limit reached]")
    }
    Ok(out)
}
pub async fn run(root: &Path, args: &[String]) -> Result<(bool, String)> {
    validate(args)?;
    let mut cmd = Command::new(executable(&args[0])?);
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
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(&args[1..])
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("CI", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = capture(child.stdout.take().unwrap());
    let stderr = capture(child.stderr.take().unwrap());
    let (status, out, err) = timeout(Duration::from_secs(90), async {
        tokio::try_join!(child.wait(), stdout, stderr)
    })
    .await
    .map_err(|_| anyhow!("Command timed out after 90 seconds"))??;
    Ok((status.success(), format!("{status}\n{out}\n{err}")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_shell() {
        for v in ["cmd", "sh", "..\\git", "node\n"] {
            assert!(validate(&[v.into()]).is_err())
        }
    }
    #[tokio::test]
    async fn command() {
        let d = tempfile::tempdir().unwrap();
        let (ok, out) = run(d.path(), &["git".into(), "--version".into()])
            .await
            .unwrap();
        assert!(ok && out.contains("git version"));
    }
}
