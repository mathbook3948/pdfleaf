# Corpus

Decides how pdfleaf is regression tested against the public test PDFs of other projects without storing those PDFs.

## Background

Real files break a reader in ways hand-built fixtures do not, and other projects already collect thousands of them. Their files come from many authors under many terms, so this repository points at them and does not copy them.

## Decisions

- `corpus/sources.toml` lists each source with its name, git URL, pinned commit, path inside the repository, the repository's license, and where its files come from.
- The sources are the `test/pdfs` folder of pdf.js (Apache-2.0 repository, files from many authors under their own terms), the `samples` folder of pdfminer.six (MIT, and its README says the files can be distributed freely without explicit terms), and the `tests/pdfs` folder of pdfplumber (MIT).
- The PDFs are fetched into `.corpus/<name>`, outside `target/` so that no build cache prunes it by `mise run corpus-fetch` with a shallow, blobless, sparse checkout of the pinned commit, and are never committed.
- A fetched source that sits at its pinned commit with a work tree equal to it is not fetched again, and any other state, or a failed fetch, removes the directory and fetches from scratch.
- A source moves to a new commit only by editing `corpus/sources.toml`, so a run depends on nothing but this repository.
- `cargo run --package xtask -- corpus` reads every PDF of every source in process through the public API, each file on its own thread with its own time limit, and catches panics.
- The outcome of a file is `ok`, the name of the `ErrorKind` it failed with, `panic`, or `timeout`.
- The run writes a tab separated report with the source, the path, the outcome, the page count, the output bytes, and the milliseconds of every file.
- `corpus/expected.tsv` holds the source, path, and outcome of every file, sorted, and a run fails and prints every file whose outcome changed, appeared, or went missing, and also when the number of PDFs read differs from the number of rows.
- `--update` rewrites `corpus/expected.tsv` from the run, and a pull request that changes an outcome commits that change with its reason.
- A file that is not `ok` is expected only when its damage leaves no page to read or it needs a real password, and every other outcome is a bug to fix.
- `mise run corpus` fetches and runs, is not part of `mise run check`, and runs in its own workflow on pull requests and every week, with `.corpus` cached on a hash of `corpus/sources.toml`.

## Open

None
