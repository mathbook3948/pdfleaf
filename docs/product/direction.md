# Product direction

Defines what pdfleaf is.

## Background

Programs that read PDFs for their content, such as search indexers and language model tools, want each page as structured text in the order a person reads it, and often want only some pages of a long file. Existing Rust crates either wrap a large PDF library or return text in the order the file draws it.

## Decisions

- pdfleaf is a library crate that reads a PDF and returns each page as Markdown.
- The Markdown of a page keeps its headings, paragraphs, lists, and tables, in reading order.
- Columns, sidebars, and captions come out in the order a person reads them.
- Tables come out as Markdown tables with their cells in row order.
- A host can also ask for a range of pages as one Markdown document, with a marker before each page.
- It reads and never writes or edits a PDF.
- A host opens a document and asks for pages by index, and pdfleaf reads only the objects those pages need.
- pdfleaf is written from the PDF specification in pure Rust, with no PDF library underneath.
- All code is written fresh for pdfleaf, and nothing is translated or copied from another implementation, whatever its language or license.
- Other implementations serve only to understand the specification and how real files behave, so the crate stays under MIT OR Apache-2.0.
- No GPL or AGPL code is read at all.
- Data tables that the specification or a font vendor publishes, such as glyph lists, are generated from that source.
- The notice of each such source goes in `crates/pdfleaf/THIRD-PARTY-NOTICES.md`, which the change that adds the first data table creates and adds to the package.
- A damaged or hostile file fails with an error or yields what can be read, and never panics, hangs, or uses memory without bound.
- Rendering, images, OCR, forms, and annotations are out of scope.

## Open

- Whether to read text inside annotations and form fields.
- The exact page marker format.
