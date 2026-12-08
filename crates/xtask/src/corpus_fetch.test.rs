use super::*;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("xtask-corpus-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn commit_file(origin: &Path, name: &str, body: &str) -> String {
    fs::create_dir_all(origin.join("pdfs")).unwrap();
    fs::write(origin.join("pdfs").join(name), body).unwrap();
    git(origin, &["add", "."]).unwrap();
    git(
        origin,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "--quiet",
            "-m",
            "add",
        ],
    )
    .unwrap();
    git(origin, &["rev-parse", "HEAD"]).unwrap()
}

#[test]
fn fetches_the_pinned_commit_and_moves_to_a_newer_one() {
    let root = scratch("fetch");
    let origin = root.join("origin");
    fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "--quiet"]).unwrap();
    git(
        &origin,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    )
    .unwrap();
    let first = commit_file(&origin, "a.pdf", "one");
    let second = commit_file(&origin, "b.pdf", "two");
    let source = |commit: &str| Source {
        name: "origin".into(),
        url: origin.display().to_string(),
        commit: commit.into(),
        path: "pdfs".into(),
        license: "MIT".into(),
        provenance: "test".into(),
    };
    let checkout = root.join("checkout");

    fetch(&source(&first), &checkout).unwrap();
    let after_first = (
        checkout.join("pdfs/a.pdf").exists(),
        checkout.join("pdfs/b.pdf").exists(),
    );
    fetch(&source(&first), &checkout).unwrap();
    fetch(&source(&second), &checkout).unwrap();
    let after_second = checkout.join("pdfs/b.pdf").exists();
    let head = git(&checkout, &["rev-parse", "HEAD"]).unwrap();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(after_first, (true, false));
    assert!(after_second);
    assert_eq!(head, second);
}

#[test]
fn git_runs_free_of_the_repository_a_hook_points_it_at() {
    let command = git_in(Path::new("/nowhere"));
    let inherited: Vec<_> = std::env::vars_os()
        .map(|(key, _)| key)
        .filter(|key| key.to_string_lossy().starts_with("GIT_"))
        .collect();
    let removed: Vec<_> = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(key, _)| key.to_os_string())
        .collect();
    for key in inherited {
        if key == "GIT_CONFIG_GLOBAL" || key == "GIT_CONFIG_NOSYSTEM" {
            continue;
        }
        assert!(removed.contains(&key), "{key:?}");
    }
}

#[test]
fn git_ignores_the_global_and_system_config() {
    let value = |name: &str| {
        git_in(Path::new("/nowhere"))
            .get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value.map(|value| value.to_os_string()))
    };
    assert_eq!(
        value("GIT_CONFIG_GLOBAL"),
        Some(std::ffi::OsString::from(NULL_CONFIG))
    );
    assert_eq!(
        value("GIT_CONFIG_NOSYSTEM"),
        Some(std::ffi::OsString::from("1"))
    );
}

#[test]
fn git_does_not_read_a_global_config() {
    let root = scratch("global");
    fs::write(root.join(".gitconfig"), "[user]\n\tname = leaked\n").unwrap();
    let output = git_in(&root)
        .args(["config", "--get", "user.name"])
        .env("HOME", &root)
        .env("XDG_CONFIG_HOME", &root)
        .output()
        .unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert!(output.stdout.is_empty());
}
