# Public API

Decides what pdfleaf makes public and what it keeps crate-private.

## Background

pdfleaf is a light parser that turns a PDF into Markdown, and every public item is a promise to keep. A small surface keeps the promise cheap and the crate easy to learn.

## Decisions

- Only what Markdown conversion needs is public, which is its input, its output, its limits, and its errors.
- Something else becomes public only once a real caller needs it.
- Error kinds are public.
- The means to read a large file in parts stays public, as a page range of `Document::markdown`.
- Internal models and coordinates are never public.
- `Document::open`, `Document::from_bytes`, `Document::page_count`, and `Document::markdown`, with `Error`, `ErrorKind`, and `Result`, are the whole public API.
- A range of `Document::markdown` that names a page past the end is an `ErrorKind::PageOutOfRange` error, and an unbounded end means the last page.

## Open

None
