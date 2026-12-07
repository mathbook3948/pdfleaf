# Page furniture

Decides how pdfleaf recognizes running headers, running footers, and page numbers, and what it does with them.

## Background

Most documents repeat a header, a footer, or a page number on every page. Left in, they break paragraphs that run across pages and repeat the same words once per page, which is noise for a reader and for a language model.

## Decisions

- Only a text block that lies wholly within the top or bottom tenth of the displayed page, with no other text block between it and that edge, can be furniture.
- Such a block whose whole text is a page number is furniture on its own page, whatever the other pages hold.
- A page number is a number, a Roman numeral, or one of those with the word Page or a slash or "of" and a total, optionally between dashes or brackets.
- Such a block is a running header or footer when the same text, with every run of digits read as one placeholder, lies at the same edge within a few points of the same height on at least half of the pages read together and on at least three of them.
- A block set larger than its page's body size, as a heading is, is never a running header or footer, so a chapter title that sits at the same height on every page stays.
- `Document::markdown` decides running headers and footers over the pages of its range, so one call sees the repetition across them.
- `Page::markdown` drops page numbers, since one page cannot show what repeats.
- Furniture is dropped from Markdown, and `Page::text` and `Page::lines` keep every line, for a host that wants all of it.

## Open

- Furniture placed beside the text, such as a running title down the outer margin.
