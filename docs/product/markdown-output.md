# Markdown output

Decides what the Markdown of a page holds.

## Background

A host that feeds a PDF to a language model or an index wants the structure of the page, not its coordinates. Markdown carries headings, lists, tables, emphasis, and links, and a reader can still read it as plain text.

## Decisions

- A page renders as Markdown blocks separated by a blank line, and the text ends with one newline.
- The size that covers the most characters of a page is its body size, and so is a slightly larger size that covers nearly as many.
- A page with little text takes the body size that most full pages of the document share.
- A block larger than the body size by a tenth is a heading.
- Heading levels follow the distinct heading sizes of all pages in the range, largest first, with sizes close to each other sharing a level, so one style has one level on every page.
- Levels stay contiguous from `#`, so the sizes of the document decide its levels.
- A bold block of at most two lines at body size that does not end a sentence is a heading one level below every size-based heading.
- The depth of a leading section number, such as `2.1` or `B.1`, ranks headings of one style, and a heading with no number ranks with the shallowest depth.
- A section number set on the same line as its title, apart from it, joins the title when the two read as a heading together.
- A block that ends with a sentence is never a heading, except a single short sentence set clearly larger than the body.
- A figure or table caption, a block of numbers, a block with hardly any letters, and a line that starts with a bullet are never headings.
- Bold lines set directly under one another are a paragraph, and so are bold blocks that share a line with several other blocks, as the cells of a row do.
- A font is bold when its descriptor or its name says so, and the name check includes the medium and demi weights.
- `Document::markdown` ranks headings across the pages of the range it is given, so a page read alone can take other levels than the same page read within its document.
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
- Text that Markdown would read as structure is escaped, underscores and entity lookalikes included, so a page renders as what it says.
- Bold text renders between double asterisks, italic between single ones, and both between triple ones.
- Emphasis markers never touch white space, so spaces at the edge of an emphasized stretch move outside them.
- A stretch gets `*` markers only where the opening run is left-flanking and the closing run is right-flanking in the final text, as CommonMark defines them, and otherwise it renders as `<strong>` or `<em>` tags.
- Two emphasized stretches that touch each other both render as tags, so two delimiter runs never meet.
- A neighbor whose character class is not known for certain, such as a non-ASCII symbol, counts as not flanking.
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

- A heading that differs from body text only by capitals or by the space around it is not found.
- A list of letters or roman numerals whose items are each one full line without closing punctuation reads as one paragraph, because a sibling letter cannot be told from the initials of two names.
- Whether to mark a heading that a tagged PDF names as one.
