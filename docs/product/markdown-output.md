# Markdown output

Decides what the Markdown of a page holds.

## Background

A host that feeds a PDF to a language model or an index wants the structure of the page, not its coordinates. Markdown carries headings, lists, and tables, and a reader can still read it as plain text.

## Decisions

- A page renders as Markdown blocks separated by a blank line, and the text ends with one newline.
- The size that covers the most characters of a page is its body size, and a block larger than that by a tenth is a heading.
- Heading levels follow the distinct heading sizes of the page, largest first, and stay contiguous from `#`, so a page's own sizes decide its levels.
- A bold single line at body size that does not end a sentence is a heading one level below every size-based heading.
- A block that ends with a sentence is never a heading.
- A line that starts with a bullet character becomes a `-` item, and a line that starts with a number and a dot or a bracket becomes a numbered item, keeping its own number.
- The lines that wrap under a list item join that item.
- Consecutive items of the same kind are one list, and a different kind starts a new one.
- A word hyphenated across a line break is joined without the hyphen.
- Text that Markdown would read as structure is escaped, so a page renders as what it says.
- A table renders as a GitHub table, as table-detection decides, and its cells count toward neither the body size nor the headings.
- `Document::markdown` joins a range of pages, each after a `<!-- page N -->` marker that counts from 1.
- Markdown leaves out page numbers, running headers, and running footers, as page furniture decides.
- A page whose text could not be read appears as its marker alone.
- `Page::lines` exposes each line with its box, size, and style, for a host that wants to lay the page out itself.

## Open

- Whether to mark a heading that a tagged PDF names as one.
