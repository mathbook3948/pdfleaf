use super::*;
use std::path::PathBuf;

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

fn origin_with_two_commits(root: &Path) -> (PathBuf, String, String) {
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
    (origin, first, second)
}

fn source_at(origin: &Path, commit: &str) -> Source {
    Source {
        name: "origin".into(),
        url: origin.display().to_string(),
        commit: commit.into(),
        path: "pdfs".into(),
        license: "MIT".into(),
        provenance: "test".into(),
    }
}

#[test]
fn fetches_the_pinned_commit_and_moves_to_a_newer_one() {
    let root = scratch("fetch");
    let (origin, first, second) = origin_with_two_commits(&root);
    let checkout = root.join("checkout");

    fetch(&source_at(&origin, &first), &checkout).unwrap();
    let after_first = (
        checkout.join("pdfs/a.pdf").exists(),
        checkout.join("pdfs/b.pdf").exists(),
    );
    fetch(&source_at(&origin, &first), &checkout).unwrap();
    fetch(&source_at(&origin, &second), &checkout).unwrap();
    let after_second = checkout.join("pdfs/b.pdf").exists();
    let head = git(&checkout, &["rev-parse", "HEAD"]).unwrap();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(after_first, (true, false));
    assert!(after_second);
    assert_eq!(head, second);
}

#[test]
fn a_deleted_work_tree_is_restored_by_the_next_fetch() {
    let root = scratch("deleted");
    let (origin, _, second) = origin_with_two_commits(&root);
    let checkout = root.join("checkout");
    let source = source_at(&origin, &second);
    fetch(&source, &checkout).unwrap();

    fs::remove_dir_all(checkout.join("pdfs")).unwrap();
    fetch(&source, &checkout).unwrap();
    let restored = (
        checkout.join("pdfs/a.pdf").is_file(),
        checkout.join("pdfs/b.pdf").is_file(),
    );

    fs::remove_file(checkout.join("pdfs/a.pdf")).unwrap();
    fetch(&source, &checkout).unwrap();
    let file_restored = checkout.join("pdfs/a.pdf").is_file();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(restored, (true, true));
    assert!(file_restored);
}

#[test]
fn a_corrupt_head_is_fetched_again() {
    let root = scratch("corrupt");
    let (origin, _, second) = origin_with_two_commits(&root);
    let checkout = root.join("checkout");
    let source = source_at(&origin, &second);
    fetch(&source, &checkout).unwrap();

    fs::write(checkout.join(".git/HEAD"), "garbage\n").unwrap();
    fetch(&source, &checkout).unwrap();
    let head = git(&checkout, &["rev-parse", "HEAD"]).unwrap();
    let file = checkout.join("pdfs/b.pdf").is_file();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(head, second);
    assert!(file);
}

#[test]
fn a_failed_fetch_leaves_no_directory_behind() {
    let root = scratch("failed");
    let (origin, _, _) = origin_with_two_commits(&root);
    let checkout = root.join("checkout");
    let source = source_at(&origin, "0123456789abcdef0123456789abcdef01234567");

    let result = fetch(&source, &checkout);
    let left = checkout.exists();
    fs::remove_dir_all(&root).unwrap();

    assert!(result.is_err());
    assert!(!left);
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
