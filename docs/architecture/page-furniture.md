# Page furniture

Decides how pdfleaf recognizes running headers, running footers, and page numbers, and what it does with them.

## Background

Most documents repeat a header, a footer, or a page number on every page. Left in, they break paragraphs that run across pages and repeat the same words many times over.

## Decisions

- Furniture is decided by repetition across the pages one `Document::markdown` call reads, so a range of one page never drops anything.
- Page numbers are dropped from every page.
- A running header, footer, or side stamp keeps its first copy, and later copies are dropped.
- Text that repeats with only its digits changed counts as a repeat.
- Only text near the top or bottom edge, or turned at a side edge, can be furniture.
- A title that repeats set larger than the body text on every page it is on stays on every page.
- Line numbers in a margin, as legal and review documents print them, are left out before lines are built.
- The line numbers of a code listing are left out, so the listing reads as code.
- A code block and a footnote body are never furniture.
- There is no per-page API, so the furniture of a page is always judged with the pages read beside it.

## Open

None
