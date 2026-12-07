# Product direction

Defines what pdfleaf is.

## Background

Programs that read PDFs for their text, such as search indexers and language model tools, want the words of a page in the order a person reads them, and often want only some pages of a long file. Existing Rust crates either wrap a large PDF library or return text in the order the file draws it.

## Decisions

- pdfleaf is a library crate that reads a PDF and returns the text of its pages.
- It reads and never writes or edits a PDF.
- A host opens a document and asks for pages by index, and pdfleaf reads only the objects those pages need.
- The text of a page comes in reading order, with columns, headings, and lists in the order a person reads them.
- Tables come out with their cells in row order.
- pdfleaf is written from the PDF specification in pure Rust, with no PDF library underneath.
- pdf.js is the reference for objects, streams, fonts, and text, and opendataloader-pdf 2.0 or later is the reference for layout, since both are Apache-2.0.
- No code is taken from GPL projects.
- A damaged or hostile file fails with an error or yields what can be read, and never panics, hangs, or uses memory without bound.
- Rendering, images, OCR, forms, and annotations are out of scope.

## Open

- Whether to read text inside annotations and form fields.
