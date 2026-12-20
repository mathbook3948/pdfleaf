# Layers

Decides how pdfleaf is split into layers and what each one hands the next.

## Background

Reading one page of a PDF means walking from bytes to objects to a page's content to glyphs on a page to Markdown. Each step has its own failure modes, so each is its own layer with its own tests.

## Decisions

- `syntax` parses objects and content streams and knows nothing about documents.
- `filter` decodes stream data, `xref` reads or rebuilds the cross-reference index, and `crypt` decrypts files that open with an empty password.
- `store` owns the bytes of one file, hands out objects by reference, and caches what it parsed and decoded within byte caps.
- `font` turns a font dictionary into the text and the width of each character code.
- `text` runs a page's content streams and places each glyph, ruling, shape, and image on the displayed page.
- `scan`, behind the `ocr` feature, reads the text of the images a page draws, as `scanned-pages.md` decides.
- `layout` groups glyphs into lines and blocks, finds tables and figures, and puts everything in reading order.
- `footnote`, `furniture`, `heading`, `list`, and `markdown` turn the laid-out blocks of a range of pages into Markdown.
- `document` and `page` are the public API, and nothing below them is public.
- A layer never reaches around the one below it, so a page's text depends on the file's bytes only through `store`.
- Every layer tolerates damage: it returns what it could read, or an error, and never panics.
- Damage is skipped, not refused, so a missing font or a broken form leaves the rest of the page as it reads.
- A limit guards every allocation that a file's own numbers decide.
- A page past a limit is refused with `LimitExceeded`, never returned with part of its text missing.
- Each read of a page gets its own budget, shared with no other read, so pages read at once on different threads cannot spend each other's budget.
- Every step that could grow faster than linearly is metered by a work counter, and tests assert how the work scales, never wall-clock time.

## Open

None
