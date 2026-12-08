# Changelog

All notable changes to `pdfleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- Markdown keeps footnotes as `[^n]` references with `[^n]: text` definitions at the end of each page, and raised and lowered text as `<sup>` and `<sub>`.
- Markdown keeps the nesting of lists, and reads bullets, `1.`, `1)`, `(1)`, lettered, and roman numeral markers, rendering ordered items as numbers.
- Markdown keeps bold and italic text as `**bold**`, `*italic*`, and `***both***`, falling back to `<strong>` and `<em>` where CommonMark would not read the markers, and keeps web, mail, and FTP link annotations as `[text][n]` with each page's `[n]: address` definitions after its content.
- Tables drawn with ruling lines are found and rendered as GitHub tables, with spanning cells, and read in reading order as one unit.
- Tables drawn without ruling lines are found from text aligned in columns and rendered as GitHub tables.
- `Document::markdown` leaves out page numbers that form a sequence across the pages it reads, and keeps the first copy of a running header or footer while leaving out the later copies.

### Changed

- Markdown escapes underscores, so `_text_` in a page stays text and not italics.
- The public API is now `Document` with `open`, `from_bytes`, `page_count`, and `markdown`, plus `Error`, `ErrorKind`, and `Result`. `Page`, `TextLine`, and `Document::page` are no longer public.
- `Document::markdown` returns `ErrorKind::PageOutOfRange` when a bound of its range names a page past the end, instead of cutting the range to the pages that exist.
- A line ends its paragraph when the first word of the next line would have fit after it, so a short line followed by a flush line, such as a source note above a sentence, is no longer merged into one paragraph.

## 0.0.1

### Added

- `Document` opens a PDF from a path or from bytes, reads its cross-reference index, and rebuilds one by scanning when the file's own index does not hold up.
- `Document::page` reads one page and lays out its text, and `Document::markdown` joins a range of pages with a `<!-- page N -->` marker before each.
- `Page::markdown` renders a page as Markdown with headings and lists, `Page::text` as plain text, and `Page::lines` as lines with their box, size, and style.
- Flate, LZW, ASCIIHex, ASCII85, and RunLength stream filters, with the TIFF and PNG predictors.
- Simple and composite fonts, the built-in and named encodings, `/Differences`, embedded and predefined CMaps, and `/ToUnicode`.
- Reading order by a recursive XY cut, with each quarter turn of text laid out in its own frame.
- The decoded data of a stream is kept under its object number, so a form drawn many times on one page decodes once.
- Each read of a page has its own budget of decoded bytes and caps on the content it runs, and a page past them is refused with `LimitExceeded` rather than returned blank.
- The recovery scan reads each object's dictionary only up to the next object, so its time grows with the size of the file, whatever the file holds.
