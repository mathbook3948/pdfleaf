use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::corpus::Source;

#[cfg(windows)]
const NULL_CONFIG: &str = "NUL";
#[cfg(not(windows))]
const NULL_CONFIG: &str = "/dev/null";

fn git_in(dir: &Path) -> Command {
    let mut command = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command.env("GIT_CONFIG_GLOBAL", NULL_CONFIG);
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    command.arg("-C").arg(dir);
    command
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = git_in(dir).args(args).output()?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed in {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn is_intact(source: &Source, dir: &Path) -> bool {
    dir.join(".git").is_dir()
        && dir.join(&source.path).is_dir()
        && git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"])
            .is_ok_and(|head| head == source.commit)
        && git(dir, &["status", "--porcelain"]).is_ok_and(|status| status.is_empty())
}

fn fetch_fresh(source: &Source, dir: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    git(dir, &["init", "--quiet"])?;
    git(dir, &["remote", "add", "origin", &source.url])?;
    git(dir, &["sparse-checkout", "set", "--cone", &source.path])?;
    git(
        dir,
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "--filter=blob:none",
            "origin",
            &source.commit,
        ],
    )?;
    git(
        dir,
        &["checkout", "--quiet", "--force", "--detach", &source.commit],
    )?;
    if is_intact(source, dir) {
        Ok(())
    } else {
        Err(format!("{} is not intact after its fetch", dir.display()).into())
    }
}

/// Brings `dir` to the pinned commit of `source` with a shallow, blobless, sparse checkout of
/// its path. A `dir` that is not exactly that commit with a clean work tree is removed and
/// fetched from scratch, and a failed fetch leaves no `dir` behind.
pub fn fetch(source: &Source, dir: &Path) -> Result<(), Box<dyn Error>> {
    if is_intact(source, dir) {
        eprintln!("corpus: {} is at {}", source.name, source.commit);
        return Ok(());
    }
    eprintln!("corpus: fetching {} at {}", source.name, source.commit);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    let fetched = fetch_fresh(source, dir);
    if fetched.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    fetched
}

#[cfg(test)]
#[path = "corpus_fetch.test.rs"]
mod tests;
