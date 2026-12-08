# Markdown output

Decides what the Markdown of a page holds.

## Background

A host that feeds a PDF to a language model or an index wants the structure of the page, not its coordinates. Markdown carries headings, lists, tables, emphasis, and links, and a reader can still read it as plain text.

## Decisions

- A page renders as Markdown blocks separated by a blank line, and the text ends with one newline.
- The size that covers the most characters of a page is its body size, and so is a slightly larger size that covers nearly as many.
- A page with little text takes the body size that most full pages of the document share.
- A block larger than the body size by a tenth is a heading.
- Heading levels follow the distinct heading sizes of all pages of the document, largest first, with sizes close to each other sharing a level, so one style has one level on every page.
- Levels stay contiguous from `#`, so the sizes of the document decide its levels.
- A bold block of at most two lines at body size that does not end a statement is a heading one level below every size-based heading.
- A block is bold only when all its text is bold, so bold text followed by regular text in the same line is a run-in label and stays a paragraph, rendered with its bold words inline.
- The depth of a leading section number, such as `2.1` or `B.1`, ranks headings of one style, and a heading with no number ranks with the shallowest depth.
- A section number set on the same line as its title, apart from it, joins the title when the two read as a heading together.
- A block that ends as a statement, with a full stop, a comma, or a semicolon, ASCII or fullwidth, or an ideographic stop or enumeration comma, is never a heading, except a single short sentence set clearly larger than the body, and a title may end in a question mark or a colon.
- Whether text ends a sentence or a statement is decided by one function for Latin, Chinese, and Japanese stops, shared by every part of the crate that reads sentence ends.
- A figure or table caption, a block of numbers, a block with hardly any letters, and a line that starts with a bullet are never headings.
- Lines of one size and one boldness set directly under one another, larger than the body or bold, are a paragraph and not headings.
- Bold lines set directly under one another are a paragraph, and so are bold blocks that share a line with several other blocks, as the cells of a row do, unless the block is set far apart from them, with a gap more than four times the widest gap between them, as a column heading beside a table in the next column is.
- A font is bold when its descriptor or its name says so, and the name check includes the demi weight and `Medi`, the bold face of the URW Nimbus fonts, such as `NimbusRomNo9L-Medi`, which carry no weight in their descriptor and stand for Times Bold.
- A medium weight under any other name is not bold.
- The first call of `Document::markdown` that does not cover every page lays out each page once, one at a time, to rank the headings of the whole document, keeping the body size of each page and the heading styles it holds, and every later call reads only its own range, so a page has the same heading levels whatever range it is read in.
- The first partial read costs about one whole read when the pages it keeps fit in its memory allowance, and up to about one and a half whole reads on long files, where the pages that do not fit are laid out again.
- That first pass keeps each laid-out page until it knows the furniture of the whole document, within a fixed memory allowance, and lays out again a page that does not fit.
- A page with too little text to tell its body size is kept the same way until the body size of the document is known.
- That first pass decides page numbers and running headers over the whole document and leaves them out before any heading is decided, and a page that cannot be read adds nothing to it, as it adds only its marker to a range.
- Page numbers, running headers, footnote labels, and link labels still follow the range that is read, and only heading levels do not.
- A line that starts with a bullet character becomes a `-` item, and the bullet characters include the round, square, and arrow glyphs, the hyphen, the asterisk, the en dash, and the private-use bullets of Symbol and Wingdings.
- A line that starts with a number, a letter, or a roman numeral followed by a dot, a bracket, or both brackets becomes a numbered item.
- A numbered item renders as `N.` and counts within its list level, starting at the first item's own number for digits, and for a letter or roman numeral that reads only one way.
- A first marker that reads two ways, such as `i`, `c`, or `d`, starts its list at 1.
- A marker also reads fullwidth letters and digits, the closers `．`, `、`, and `）`, and the wrapped `（`, circled numbers up to fifty, their parenthesized and full stop forms, and CJK numerals up to ninety-nine, each as the ASCII value it stands for.
- A fullwidth letter or digit with no closer is a marker when a space follows, and a marker that is circled or ends in `、` or a fullwidth closer or is wrapped by `（` may be followed by its text without a space.
- A circled number, a CJK numeral, and a bare fullwidth letter or digit is an item only when the marker of the same style right before it is one step lower or the marker right after it is one step higher, however large its number.
- A bullet that is the katakana middle dot, `◆`, `◇`, `※`, or `◎`, and a `●`, `○`, `■`, or `□` with no space after it, is an item only when another bullet of the same glyph sits in the same stretch of blocks.
- A long number, such as a year, is never a marker.
- A letter, a roman numeral, or a single digit with a bracket is an item only when the marker of the same style right before it is one step lower or the marker right after it is one step higher, so a sentence that starts with an initial stays a paragraph and a descending run never backs itself.
- A bullet or a number that stands alone on its line joins the text after it on the same baseline across a hanging indent, except the hyphen, the asterisk, and the en dash, which a cell or a line also holds.
- A small round shape, or a small filled square, that a page paints just left of the first glyph of a line is a bullet.
- A painted shape is a bullet only when it is painted in the color of the glyph it leads and has nothing close to its left on the line, so chart legends and inline separators stay text.
- A painted shape is a bullet only when another shape of its kind sits in its column on the page.
- A painted shape in front of text larger than the body is no bullet.
- A painted shape in front of a glyph that is a list marker already, such as a hyphen or an asterisk, adds no bullet.
- A painted shape that holds a smaller one, or sits inside a larger one, is a check box or a radio button and no bullet, and the line after it stays plain text with no checked state kept.
- A filled shape, not outlined, that holds a smaller filled shape painted in white, the color of the paper, is a hollow bullet and counts as one bullet of the outer shape.
- An outlined frame, or an inner shape of any other color than white, keeps a nested pair a check box or a radio button.
- A page records only a limited number of small shapes, so bullets beyond that limit are not recognized.
- A bullet or a number that stands alone on its line joins its text across the hanging indent only when another marker of its kind starts in the same column on the page.
- A list item that sits higher on the page than the item before it starts a new column, and it returns to the first level.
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
- The kind of an ordered item is its closer or wrapping, its case, its script (ASCII, fullwidth, or circled), and whether it reads as a number or as a letter, and a change of any of them at one level starts a new list.
- An ordered list that directly follows another ordered list at the same level closes its numbers with the other of `.` and `)`, so CommonMark reads two lists and not one loose list.
- A list of fullwidth letters or CJK numerals counts from 1, as an ASCII letter list does, and a list that opens with a circled number or a digit counts from that number.
- A circled number, a CJK numeral, a letter, or a roman numeral that repeats the value of the marker before it of its style starts a new run, so a lone item before a list that restarts at the same value stays prose.
- Within one kind, an item continues the open list only when its number is the one after the item before it, and any other number starts a new list at its own value, so a restart, a skip, and a descending run keep the numbers of the source.
- A letter or roman numeral that reads two ways, such as `i`, `v`, or `x`, continues the list under whichever reading gives the next value, and when neither does it starts a new list.
- Letters and roman numerals never share a list, so `a. b. i. ii.` is two lists.
- The fixture `mixed-list-marker-kinds.pdf` is the LibreOffice conversion of the HTML beside it, set in WenQuanYi Zen Hei with `soffice --headless --convert-to pdf`.
- The fixture `checked-boxes-before-lines.pdf` is written by hand, a stroked square with a filled square in it before each of four lines.
- The fixtures `vector-bullet-lists.pdf`, `hanging-markers-far-from-text.pdf`, and `bullet-list-in-two-columns.pdf` are Chrome prints of the HTML beside them, made with `google-chrome --headless --print-to-pdf`.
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

- A heading that differs from body text only by capitals or by the space around it is not found.
- A list of letters or roman numerals whose items are each one full line without closing punctuation reads as one paragraph, because a sibling letter cannot be told from the initials of two names.
- Whether to mark a heading that a tagged PDF names as one.
- A short label set larger or bold inside a drawn diagram can still read as a heading, because the text layer does not say which text lies in a drawn shape.
