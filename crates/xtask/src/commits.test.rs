use super::*;

#[test]
fn accepts_conventional_subjects() {
    for subject in [
        "fix: drop a stale key",
        "fix(index): drop a stale key",
        "refactor(query-plan)!: rename the planner",
        "docs(changelog): record a fix",
    ] {
        assert!(parse_subject(subject).is_some(), "{subject}");
    }
}

#[test]
fn rejects_subjects_outside_the_convention() {
    for subject in [
        "Fix a stale key",
        "feature: add a thing",
        "fix(Index): drop a stale key",
        "fix(): drop a stale key",
        "fix:  drop a stale key",
        "fix: ",
        "fix(index) drop a stale key",
    ] {
        assert!(parse_subject(subject).is_none(), "{subject}");
    }
}

#[test]
fn reads_the_type_and_the_breaking_mark() {
    assert_eq!(
        parse_subject("feat(index)!: drop the old format"),
        Some(Subject {
            kind: "feat",
            breaking: true
        })
    );
}

#[test]
fn requires_the_changelog_with_a_feat_commit() {
    assert_eq!(
        commit_problems("feat(text): read a page", &["crates/pdfleaf/src/lib.rs"]).len(),
        1
    );
    assert!(
        commit_problems(
            "feat(text): read a page",
            &["crates/pdfleaf/src/lib.rs", "CHANGELOG.md"]
        )
        .is_empty()
    );
}

#[test]
fn requires_the_changelog_with_a_breaking_commit_of_any_type() {
    assert_eq!(
        commit_problems("refactor!: rename Document", &["src/lib.rs"]).len(),
        1
    );
}

#[test]
fn lets_a_feat_commit_to_unpublished_tools_docs_and_ci_leave_the_changelog_alone() {
    assert!(
        commit_problems(
            "feat(xtask): check the hooks",
            &[
                "crates/xtask/src/main.rs",
                "docs/quality/verification.md",
                "guards/no-comments.yml",
                "guard-tests/no-comments-test.yml",
                ".githooks/pre-commit",
                ".github/workflows/check.yml",
                ".claude/skills/rigor-mode/SKILL.md",
                "mise.toml",
            ]
        )
        .is_empty()
    );
    assert!(commit_problems("feat!: drop an xtask flag", &["crates/xtask/src/main.rs"]).is_empty());
}

#[test]
fn requires_the_changelog_once_a_feat_commit_also_touches_the_published_crate() {
    for published in [
        "crates/pdfleaf/src/lib.rs",
        "Cargo.toml",
        "Cargo.lock",
        "README.md",
    ] {
        assert_eq!(
            commit_problems(
                "feat(xtask): check the hooks",
                &["crates/xtask/src/main.rs", published]
            )
            .len(),
            1,
            "{published}"
        );
    }
}

#[test]
fn lets_other_types_leave_the_changelog_alone() {
    assert!(commit_problems("fix(font): keep a width", &["src/bind.rs"]).is_empty());
}

#[test]
fn the_commit_message_hook_skips_merges_fixups_and_squashes() {
    for subject in ["Merge branch 'main'", "fixup! feat: a", "squash! feat: a"] {
        assert!(message_problems(subject, &[]).is_empty(), "{subject}");
    }
}

#[test]
fn a_pushed_commit_is_checked_whatever_its_subject_starts_with() {
    for subject in ["Merge in new page API", "fixup! feat: a", "squash! feat: a"] {
        assert_eq!(
            commit_problems(subject, &["crates/pdfleaf/src/lib.rs"]).len(),
            1,
            "{subject}"
        );
    }
}

#[test]
fn reports_a_subject_outside_the_convention() {
    assert_eq!(commit_problems("Add a thing", &["CHANGELOG.md"]).len(), 1);
}
