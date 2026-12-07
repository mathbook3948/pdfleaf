# Changelog

All notable changes to `pdfleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- `Document` opens a PDF from a path or from bytes, reads its cross-reference index, and rebuilds one by scanning when the file's own index does not hold up.
- `Document::page` reads one page and lays out its text, and `Document::markdown` joins a range of pages with a `<!-- page N -->` marker before each.
- `Page::markdown` renders a page as Markdown with headings and lists, `Page::text` as plain text, and `Page::lines` as lines with their box, size, and style.
- Flate, LZW, ASCIIHex, ASCII85, and RunLength stream filters, with the TIFF and PNG predictors.
- Simple and composite fonts, the built-in and named encodings, `/Differences`, embedded and predefined CMaps, and `/ToUnicode`.
- Reading order by a recursive XY cut, with each quarter turn of text laid out in its own frame.
- The decoded data of a stream is kept under its object number, so a form drawn many times on one page decodes once, and each page has a budget of decoded bytes and of content bytes to run.
- The recovery scan reads no object body, so a file of deeply nested strings no longer takes time that grows with the square of its size.
