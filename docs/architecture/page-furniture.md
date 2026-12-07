# Page furniture

Decides how pdfleaf recognizes running headers, running footers, and page numbers, and what it does with them.

## Background

Most documents repeat a header, a footer, or a page number on every page. Left in, they break paragraphs that run across pages and repeat the same words once per page, which is noise for a reader and for a language model.

## Decisions

- Only a text block that lies wholly within the top or bottom tenth of the displayed page, with no other text block between it and that edge, can be furniture.
- A block whose whole text is a number, a Roman numeral, or one of those with the word Page or a slash or "of" and a total, optionally between dashes or brackets, reads as a value in one of three styles, Arabic, lower Roman, or upper Roman.
- Such a block is a page number only when at least three pages read together, or both pages of a two-page range, hold one at the same edge, in the same style, whose value minus its page index in the document is the same, so a lone `2024` or `mix` stays and years at the foot of two pages of a longer range stay too.
- `Document::markdown` drops every copy of a page number sequence, and a range of one page never drops a page number.
- A block that belongs to a page number sequence takes no part in the running header and footer count.
- Such a block is a running header or footer when the same text, with every run of digits read as one placeholder, lies at the same edge within a few points of the same height on at least half of the pages read together and on at least three of them, and the first copy, on the lowest page index of the range, stays while every later copy is dropped.
- A block set larger than its page's body size, as a heading is, is never a running header or footer, so a chapter title that sits at the same height on every page stays.
- `Document::markdown` decides running headers and footers over the pages of its range, so one call sees the repetition across them.
- `Document::markdown` drops page numbers and the later copies of running headers and footers, and there is no per-page API.

## Open

- Furniture placed beside the text, such as a running title down the outer margin.
