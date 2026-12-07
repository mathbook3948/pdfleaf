# Releases

Decides how a version of `pdfleaf` is cut and published.

## Background

The crate is developed in its own repository, and hosts depend on it through crates.io.

## Decisions

- Versions follow Semantic Versioning, and they stay below 1.0 until the public API is declared stable.
- Below 1.0, a breaking change to the public API raises the minor version.
- The maintainer publishes a release from `main` with `cargo publish` and their own crates.io token, and tags it `v<version>`.
- No workflow holds a crates.io token.
- `CHANGELOG.md` keeps an `Unreleased` section, and each user-visible change adds a line to it in the same pull request.
- A `feat` or breaking commit adds that line in the same commit, unless it changes only the unpublished tools, the docs, the guards, the hooks, the CI workflows, or `mise.toml`.
- Cutting a release renames `Unreleased` to the new version and opens a new empty `Unreleased` above it.
- Every pull request checks that the crate packages and runs its doctests from the packaged files alone.
- Every workflow pins each action to a full commit SHA, which a guard rule checks.
- The minimum supported Rust version is the toolchain that `mise.toml` pins, declared as `rust-version`.
- A job on the stable toolchain may fail without failing the workflow.
- The published crate carries both license texts.
- The crate keeps a byte-identical copy of the workspace README, not a symlink, and a check fails when the copy differs.
- Every public item has documentation, which a lint enforces.

## Open

None
