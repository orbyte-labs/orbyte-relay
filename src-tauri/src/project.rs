use anyhow::{ensure, Result};
use serde::Serialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize)]
pub struct Project {
    pub root: String,
    pub name: String,
    pub branch: Option<String>,
    pub files: Vec<String>,
    pub truncated: bool,
}
fn permitted(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !n.is_empty()
        && !n.starts_with('.')
        && !n.ends_with([' ', '.'])
        && !n.contains([':', '\\', '*', '?', '"', '<', '>', '|', '~'])
        && !n
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        && !matches!(
            n.as_str(),
            "node_modules"
                | "target"
                | "dist"
                | "build"
                | "vendor"
                | "__pycache__"
                | "coverage"
                | "id_rsa"
                | "id_ed25519"
                | "desktop.ini"
        )
        && !matches!(
            n.split('.').next().unwrap().trim_end(),
            "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
        )
        && !["com", "lpt"].iter().any(|s| {
            n.starts_with(s) && n.split('.').next().unwrap().trim_end().chars().count() == 4
        })
        && !["secret", "credential", "password", "private_key"]
            .iter()
            .any(|s| n.contains(s))
        && ![
            ".key", ".pem", ".pfx", ".p12", ".db", ".sqlite", ".kdbx", ".exe", ".dll", ".lnk",
        ]
        .iter()
        .any(|s| n.ends_with(s))
}
pub fn link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}
pub fn resolve(root: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        name.len() <= 512 && name.split('/').all(permitted),
        "Excluded or invalid project path"
    );
    ensure!(root.canonicalize()? == root, "Project root changed");
    let mut p = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) => {
                ensure!(
                    !link(&m) && p.canonicalize()?.starts_with(root),
                    "Links outside policy"
                );
                ensure!(
                    if parts.peek().is_some() {
                        m.is_dir()
                    } else {
                        m.is_file()
                    },
                    "Expected regular file or directory"
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && parts.peek().is_none() => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(p)
}
pub fn inspect(root: &Path) -> Result<Project> {
    ensure!(
        root.is_dir() && root.parent().is_some(),
        "Select an existing project folder"
    );
    ensure!(root.canonicalize()? == root, "Project root changed");
    let mut files = Vec::new();
    let walker = ignore::WalkBuilder::new(root)
        .max_depth(Some(22))
        .parents(false)
        .require_git(false)
        .git_global(false)
        .git_exclude(false)
        .follow_links(false)
        .filter_entry(|e| {
            e.depth() == 0
                || (permitted(&e.file_name().to_string_lossy())
                    && fs::symlink_metadata(e.path()).is_ok_and(|m| !link(&m)))
        })
        .build();
    for e in walker.flatten().take(30000) {
        if e.file_type().is_some_and(|f| f.is_file()) {
            files.push(
                e.path()
                    .strip_prefix(root)?
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
            if files.len() >= 5000 {
                break;
            }
        }
    }
    files.sort();
    let branch = if fs::symlink_metadata(root.join(".git")).is_ok_and(|m| m.is_dir() && !link(&m))
        && fs::symlink_metadata(root.join(".git/HEAD"))
            .is_ok_and(|m| m.is_file() && !link(&m) && m.len() < 1024)
    {
        fs::read_to_string(root.join(".git/HEAD"))
            .ok()
            .map(|s| s.trim().trim_start_matches("ref: refs/heads/").to_owned())
    } else {
        None
    };
    Ok(Project {
        root: root.display().to_string(),
        name: root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        branch,
        truncated: files.len() == 5000,
        files,
    })
}
pub fn read(root: &Path, name: &str) -> Result<Option<String>> {
    let path = resolve(root, name)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let mut s = String::new();
    fs::File::open(path)?.take(131073).read_to_string(&mut s)?;
    ensure!(
        s.len() <= 131072 && !s.contains('\0'),
        "Only UTF-8 text up to 128 KiB is supported"
    );
    Ok(Some(s))
}
pub fn replace(root: &Path, name: &str, old: Option<&str>, next: &str) -> Result<()> {
    ensure!(
        next.len() <= 131072 && !next.contains('\0'),
        "Invalid text or size"
    );
    let path = resolve(root, name)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(next.as_bytes())?;
    if old.is_some() {
        let perms = path.metadata()?.permissions();
        ensure!(!perms.readonly(), "Read-only file");
        tmp.as_file().set_permissions(perms)?;
    }
    tmp.as_file().sync_all()?;
    ensure!(
        read(root, name)?.as_deref() == old,
        "File changed. Review again."
    );
    if old.is_none() {
        tmp.persist_noclobber(path)?;
    } else {
        tmp.persist(path)?;
    }
    Ok(())
}
pub fn reverse(root: &Path, name: &str, written: &str, original: Option<&str>) -> Result<()> {
    if let Some(old) = original {
        return replace(root, name, Some(written), old);
    }
    let path = resolve(root, name)?;
    ensure!(
        read(root, name)?.as_deref() == Some(written),
        "Rollback conflict"
    );
    fs::remove_file(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn containment() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        for p in [
            "../a",
            "a//b",
            "/foo",
            "C:/a",
            "b\\a",
            "file:ads",
            ".env",
            "a/.git/config",
            "nul.txt",
            "secret.txt",
            "COM1",
            "id_rsa",
            "node_modules/x",
            "a.",
        ] {
            assert!(resolve(&root, p).is_err(), "{p}");
        }
    }
    #[test]
    fn conflicts() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        replace(&root, "code", None, "one").unwrap();
        assert!(replace(&root, "code", Some("old"), "two").is_err());
        replace(&root, "code", Some("one"), "two").unwrap();
        assert_eq!(read(&root, "code").unwrap().unwrap(), "two");
    }
}
