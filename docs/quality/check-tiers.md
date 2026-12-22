# Check tiers

Decides which checks run before a commit, before a push, and on a pull request.

## Background

The checks should catch a mistake as early as they can without slowing every commit.

## Decisions

- The `pre-commit` hook runs `mise run check-fast`, the format, guard, and license checks that finish in seconds.
- The `commit-msg` hook checks that the subject is a Conventional Commit and that a `feat` or breaking commit updates the changelog.
- The `pre-push` hook runs `mise run check`.
- `mise run check` adds clippy with warnings denied, rustdoc with warnings denied, and every test.
- Every pull request and every push to `main` runs `mise run check`, packages the crate, and checks every commit subject.
- The integration tests run against a library built with optimization and with every debug check on, and the unit tests against an unoptimized one, whose build takes less time than optimization saves.
- A pull request runs on macOS and Windows only when a file it changes can behave differently there, since those runners are scarce, and every push to `main` runs all three systems and keeps an issue open while one fails.
- A run that GitHub cancelled for want of a free runner alone is started again, up to six attempts.
- Code carries no comments, and doc comments only on items with a visibility modifier, which `ast-grep` rules check.
- Unit tests live in a sibling `<name>.test.rs` file, which an `ast-grep` rule checks.
- Repository files use no en dashes, em dashes, middle dots, or CJK angle and corner brackets, except vendored skills and test PDFs.
- Dependencies must be usable under MIT or Apache-2.0 and come from crates.io, which `cargo deny` checks.

## Open

None
