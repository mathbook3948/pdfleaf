# Markdown output

Decides what the Markdown of a page holds.

## Background

A host that feeds a PDF to a language model or an index wants the structure of the page, not its coordinates. Markdown carries headings, lists, tables, emphasis, and links, and a reader can still read it as plain text.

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
- A character of running text is escaped only where CommonMark could read it as syntax at that position, in a paragraph, heading, list item, table cell, link text, and emphasis alike, so a page renders as what it says and is not littered with backslashes.
- Whatever starts a paragraph or list item, such as a list marker, a thematic break, a tilde fence, or a lone number with its dot, is escaped so it stays text.
- A run of `*` or `_` is escaped when the spec's flanking rules let it open or close emphasis there, so intraword underscores in identifiers and a lone `*` between spaces stay plain, and a run that touches an emphasis marker of ours is always escaped.
- A bracket pair is escaped when it could make a link or reference, meaning it is followed by `(` or `[`, holds a number that a `[n]` definition could match, starts with `^`, or starts the line as a definition or a task box, while a lone `]` or a pair that cannot link stays plain and a bracket inside the text of one of our links is always escaped.
- A `<` is escaped when markup could start there, a tag, comment, or autolink with a `>` later in the line or any such start at the line start, so `a < b` and `x<=y` stay plain.
- A backtick run is escaped when a later run of the same length, counting each escaped backtick as a run of one, could close it, and a run of three or more at the line start is always escaped.
- A backslash is escaped only before ASCII punctuation, and an ampersand only where an entity could start.
- A heading that ends in `#` characters keeps them.
- Bold text renders between double asterisks, italic between single ones, and both between triple ones.
- Emphasis markers never touch white space, so spaces at the edge of an emphasized stretch move outside them.
- A stretch gets `*` markers only where the opening run is left-flanking and the closing run is right-flanking in the final text, as CommonMark defines them with Unicode white space and Unicode punctuation and symbols, so full-width and curly punctuation and no-break spaces count as the spec says.
- The Unicode punctuation and white space tables are generated from `UnicodeData.txt` of Unicode 15.1.0 by `mise run unicode-tables <path or URL>` (categories P and S, and Zs plus tab, line feed, form feed, and carriage return), and the file is not vendored, so a new Unicode version is one run of that task.
- A stretch whose markers would not flank moves its edge punctuation outside them, and renders as `<strong>` or `<em>` tags only if the markers still would not flank.
- Two emphasized stretches that touch each other both render as tags, so two delimiter runs never meet.
- A neighbor whose character class is not known for certain, such as an invisible format character, counts as not flanking.
- A stretch of only white space or punctuation gets no emphasis markers.
- A white space only stretch between two stretches of the same style takes that style, so a space set in another font does not split a phrase.
- Emphasis that covers a whole paragraph or list item is left out, since it says nothing about any one word.
- A link annotation that leads to an http, https, mailto, or ftp address renders as `[text][n]` around the glyphs inside its box, and every other annotation and action is ignored.
- A page writes each distinct address once, as a `[n]: address` definition after its content and a blank line, numbered in order of first use, so the output grows with the input and not with how often a page repeats an address.
- Labels keep counting across the pages of one `Document::markdown` call, so no two pages define the same label and each reference resolves to its own page's address.
- An address with spaces or parentheses is wrapped in angle brackets, an entity lookalike in it has its ampersand escaped, and angle brackets, backslashes, and line breaks in it are percent-encoded.
- A bang before a link is escaped, so the link never reads as an image.
- A link that wraps across lines is one link.
- Headings and table cells carry links but no emphasis.
- A table renders as a GitHub table, as table-detection decides, and its cells count toward neither the body size nor the headings.
- `Document::markdown` joins a range of pages, each after a `<!-- page N -->` marker that counts from 1.
- Markdown leaves out page numbers, running headers, and running footers, as page furniture decides.
- A page whose text could not be read appears as its marker alone.

## Open

- Whether to mark a heading that a tagged PDF names as one.
