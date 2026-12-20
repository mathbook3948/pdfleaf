# Markdown output

Decides what the Markdown of a page holds.

## Background

A host that feeds a PDF to a language model or an index wants the structure of the page, not its coordinates. Markdown carries headings, lists, tables, emphasis, and links, and a reader can still read it as plain text.

## Decisions

- The output is CommonMark with the GitHub Flavored Markdown extensions for tables, strikethrough, and footnotes, plus inline HTML only where Markdown has no form for the structure.
- `Document::markdown` joins a range of pages, each after a `<!-- page N -->` marker that counts from 1, and a page whose text could not be read appears as its marker alone.
- Page numbers, running headers, and running footers are left out, as `page-furniture.md` decides.

### Headings

- A heading is found from its size, its weight, its section number, the structure tree, or the outline, and size alone never makes a figure label, a caption, or a sentence a heading.
- Heading levels are ranked over the whole document, largest style first, so one style has one level on every page whatever range is read.
- The first read of a partial range surveys every page once to rank headings, and later reads cost only their range.

### Text

- Lines of a paragraph join with one space, except where a script written without spaces meets itself, and a word hyphenated across a line break is joined without the hyphen.
- A paragraph that runs on past a column or page break is one paragraph.
- Bold renders as `**`, italic as `*`, and struck-out text as `~~`, and emphasis that covers a whole paragraph is left out, since it says nothing about any one word.
- Where `*` markers would not take effect under CommonMark's flanking rules, emphasis renders as `<strong>` or `<em>` instead.
- Raised and lowered text renders as `<sup>` and `<sub>`.
- Text is escaped only where CommonMark could read it as syntax at that position, so the Markdown stays readable as plain text.
- A flush-left paragraph set in on both sides from the running text is a `>` block quote.

### Lists

- Bullet items render as `-`, and items numbered in digits render as `N.` counting from their first number.
- Items marked with letters, roman numerals, CJK numerals, circled numbers, or outline numbers such as `1.2.` render as `-` items that keep their marker in the text, since CommonMark numbers only in digits.
- A marker is an item only when a neighbouring marker of the same style backs it, so a line that happens to start with `a.` or a year stays text.
- Nesting follows how far each marker is set in.
- A check box or a radio button reads as `☒` when checked and `☐` when not.

### Tables, figures, and code

- A table with no spanning cell renders as a GitHub table whose first row is the header.
- A table with a cell that spans rows or columns renders as an HTML table with `rowspan` and `colspan`, since a GitHub table cannot span.
- The labels of a chart or a diagram come out as one block, one row to a paragraph, as `figure-text.md` decides.
- A tagged figure with alternative text renders as `![alt]()`.
- Lines set in one monospace font one under the other render as a fenced code block that keeps their indentation and is never escaped, and a stretch of monospace inside a line renders as a code span.

### Notes and links

- A footnote reference renders as `[^n]` and its body as `[^n]: text` at the end of its page, numbered in order of appearance across one `Document::markdown` call.
- A link annotation to an http, https, mailto, or ftp address renders as a reference link `[text][n]` with its `[n]: address` definition at the end of its page, numbered across one call, so the text of a line stays short.
- Headings and table cells carry links but no emphasis.

### Memory

- A read holds the text of the pages it returns and a small summary of every other page, so a long document reads in memory close to the size of its output.

## Open

- Whether to mark a heading that a tagged PDF names as one.
