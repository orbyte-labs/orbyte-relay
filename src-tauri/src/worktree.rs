//! A user-initiated Git operation, never exposed as an agent tool.
use anyhow::{ensure, Context, Result};
use std::{path::Path, process::Stdio};
use tokio::{
    process::Command,
    time::{timeout, Duration},
};

fn git(root: &Path) -> Result<Command> {
    let mut cmd = Command::new(crate::terminal::executable("git")?);
    cmd.env_clear()
        .current_dir(root)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    for key in ["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "submodule.recurse=false",
            "-c",
            "core.symlinks=false",
            "-c",
            "gc.auto=0",
        ]);
    Ok(cmd)
}
pub async fn create(root: &Path, base: &Path) -> Result<String> {
    let meta = std::fs::symlink_metadata(root.join(".git"))
        .context("Open the main folder of a Git repository")?;
    ensure!(
        meta.is_dir() && !crate::project::link(&meta) && root.canonicalize()? == root,
        "Open the original Git checkout"
    );
    // Avoid running checkout filters from the project. Use a detached commit
    // so no existing branch or uncommitted work is changed.
    let config = timeout(
        Duration::from_secs(10),
        git(root)?
            .args([
                "config",
                "--local",
                "--includes",
                "--get-regexp",
                r"^(filter\.|core\.worktree$|extensions\.partialclone$|remote\..*\.promisor$)",
            ])
            .stdout(Stdio::null())
            .status(),
    )
    .await??;
    ensure!(
        config.code() == Some(1),
        "Unsupported Git filters, partial clone or worktree configuration"
    );
    std::fs::create_dir_all(base)?;
    let base = base.canonicalize()?;
    ensure!(
        !base.starts_with(root),
        "Worktree directory must be outside the project"
    );
    let target = base.join(format!("relay-{}", uuid::Uuid::new_v4()));
    let name = target.to_str().context("Invalid worktree path")?;
    let name = name.strip_prefix(r"\\?\").unwrap_or(name);
    let status = timeout(
        Duration::from_secs(90),
        git(root)?
            .args(["worktree", "add", "--detach", "--quiet", "--", name, "HEAD"])
            .stdout(Stdio::null())
            .status(),
    )
    .await??;
    ensure!(
        status.success(),
        "Git worktree creation failed. Check that HEAD exists and the checkout is trusted."
    );
    Ok(target.canonicalize()?.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn separate_checkouts() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        let repo = root.join("repo");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("file.txt"), "committed").unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["add", "file.txt"],
            vec![
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "sample",
            ],
        ] {
            assert!(git(&repo)
                .unwrap()
                .args(args)
                .status()
                .await
                .unwrap()
                .success());
        }
        std::fs::write(repo.join("file.txt"), "uncommitted").unwrap();
        let parent = root.join("trees");
        let a = create(&repo, &parent).await.unwrap();
        let b = create(&repo, &parent).await.unwrap();
        std::fs::write(Path::new(&a).join("file.txt"), "edited").unwrap();
        assert_eq!(
            std::fs::read_to_string(Path::new(&b).join("file.txt")).unwrap(),
            "committed"
        );
        assert_eq!(
            std::fs::read_to_string(repo.join("file.txt")).unwrap(),
            "uncommitted"
        );
        assert!(git(&repo)
            .unwrap()
            .args(["config", "filter.test.smudge", "invalid"])
            .status()
            .await
            .unwrap()
            .success());
        assert!(create(&repo, &parent).await.is_err());
    }
}
