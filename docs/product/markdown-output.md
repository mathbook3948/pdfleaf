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
- A line that starts with a bullet character becomes a `-` item, and the bullet characters include the round, square, and arrow glyphs, the hyphen, the asterisk, the en dash, and the private-use bullets of Symbol and Wingdings.
- A line that starts with a number, a letter, or a roman numeral followed by a dot, a bracket, or both brackets becomes a numbered item.
- A numbered item renders as `N.` and counts within its list level, starting at the first item's own number for digits, and for a letter or roman numeral that reads only one way.
- A first marker that reads two ways, such as `i`, `c`, or `d`, starts its list at 1.
- A long number, such as a year, is never a marker.
- A letter, a roman numeral, or a single digit with a bracket is an item only when another marker of the same style one step away sits beside it, so a sentence that starts with an initial stays a paragraph.
- A line indented past a list item's marker joins that item.
- A line that starts at the item's marker, with no hanging indent, joins that item only when the first word of the line would not have fitted after the line above.
- A line that starts at the item's marker never joins an item whose predecessor was a single full line, so the paragraph after a list of one-line items stays a paragraph.
- A line that starts at the item's marker after a line it would have fitted on ends the list, and so does a line clearly left of the marker.
- A line is never a marker when it carries on the line above, meaning the line above was full and does not end a sentence, so initials and numbers inside wrapped prose stay text.
- A numbered marker that sits at the open item's marker, has its style, and carries the next number starts the next item even after a full line, so items that are each one full line stay a list.
- A marker is backed by looking up its two neighbours in an index of its stretch of blocks, so the cost grows with the number of markers.
- An item whose marker sits clearly right of the item before it opens a deeper level, and an item whose marker sits left of it returns to the level it matches, or the nearest shallower one.
- A deeper item is indented by the width of its parent's marker and the space after it, and numbered and bulleted lists nest in each other.
- Nesting is bounded, and an item past the bound stays at the deepest level.
- A list that spans several blocks of a page is one list, and a paragraph or a heading ends it.
- Consecutive items of the same kind at one level are one list, and a different kind starts a new one.
- A word hyphenated across a line break is joined without the hyphen.
- A character of running text is escaped only where CommonMark could read it as syntax at that position, in a paragraph, heading, list item, table cell, link text, and emphasis alike, so a page renders as what it says and is not littered with backslashes.
- Whatever starts a paragraph or list item, such as a list marker, a thematic break, a tilde fence, or a lone number with its dot, is escaped so it stays text.
- A run of `*` or `_` is escaped when the spec's flanking rules let it open or close emphasis there, so intraword underscores in identifiers and a lone `*` between spaces stay plain, and a run that touches an emphasis marker of ours is always escaped.
- A bracket pair is escaped when it could make a link or reference, meaning it is followed by `(`, holds a number that one of our own `[n]` link definitions could match, opens with `^` as a footnote reference does, or starts the line as a definition or a task box, while a lone `]`, a pair followed by another bracket, and a pair that cannot link stay plain and a bracket inside the text of one of our links is always escaped.
- A run of `~` is escaped when another run before or after it could pair with it as strikethrough under the flanking rules, or when it touches an emphasis marker, so a lone `~5` or an approximate range stays plain.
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
- A glyph that sits clearly above or below the baseline of the body glyphs of its line, and is set clearly smaller, is raised or lowered text of that line, and it never starts a line or a block of its own.
- A line takes its baseline and size from its body glyphs, so raised and lowered glyphs do not move them.
- A space between words never counts as raised or lowered text.
- Raised text renders as `<sup>text</sup>` and lowered text as `<sub>text</sub>`, and neither carries emphasis.
- A raised run that is a short number, or one of the footnote symbols asterisk, dagger, double dagger, and section sign, that follows text without a space is a footnote reference when its page holds a footnote body for it.
- A footnote body is a text block in the lower part of the page, set smaller than the page's body size, whose first line starts with the same mark, raised or as plain text followed by text, so a ruling or a gap above it is not needed.
- When several raised runs on a page carry the same mark, the reference is the one set after a word of more than one letter, or after closing punctuation, so an exponent after a single letter, a digit, or a closing parenthesis comes last in line.
- Among such candidates, one that reads after the reference of the previous note number wins first, and the better scored one next.
- A body whose reference is missing, and a reference whose body is missing, stay in the flow as ordinary text and `<sup>`.
- A line inside a body block that starts with another matched mark begins another footnote, and a small block that sits right below a body and starts with no mark continues it.
- A footnote reference renders as `[^n]` and its body as `[^n]: text` with its lines joined as a paragraph, and the body leaves the normal flow.
- Footnote definitions go at the end of their page's section, one per paragraph, before the link definitions.
- Footnote names are renumbered in order of appearance, whatever mark the page printed.
- Footnote labels count from 1 in the order the references read and keep counting across the pages of one `Document::markdown` call, so each label is unique in the output whatever mark the page printed.
- A footnote body is never page furniture, so a note repeated on every page stays on each of them.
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

- A list of letters or roman numerals whose items are each one full line without closing punctuation reads as one paragraph, because a sibling letter cannot be told from the initials of two names.
- Whether to mark a heading that a tagged PDF names as one.
