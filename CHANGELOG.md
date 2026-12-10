# Changelog

All notable changes to `pdfleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

### Added

- The text of a chart or a diagram stays together as one block in its place on the page, where its axis ticks, legend entries, and data labels were read between the lines of the paragraphs around it, as a broken table, or as one paragraph each. A cluster of painted shapes that are not rules, such as bars, wedges, curves, arrows, or the shapes of a diagram, with short lines of text scattered in and around it, makes a figure, and its lines come out top to bottom and left to right along a row, one row to a paragraph, so that a value stays on the row of its label. A large or bold line above the labels of a figure is its title, and is read as any other text, so it can be a heading. A ruled or shaded table, a strip of shaded cells such as a table header, a box around a paragraph, and a page laid out in boxes are not figures. The text of a figure is never a heading, a running header or footer, or a footnote.

### Fixed

- Answer choices set in a grid, such as `(A)` and `(B)` on one row and `(C)` and `(D)` on the next, or `①` to `④` in two rows of two, are read row by row, where the gap between the two columns of choices cut them into `(A)`, `(C)`, `(B)`, `(D)`. Two sides of a column gap read by rows when every block that faces another across the gap starts with a marker of one numbered lane and those markers count on along a baseline more often than down each side in at least two rows, and a part cut off above or below the rows of such a grid keeps the reading by rows while its facing blocks still start with a marker, and by columns when they count on down each side, so two columns of prose with numbered section heads, a list that runs from the left column into the right one, or a list of its own in each still read column by column even when their lines share baselines.
- Two neighbouring columns of vertical text stay two lines when their glyphs step sideways down the column, as a slightly sheared vertical column does, and a glyph narrower than the rest of its column stays in that column. Columns are followed glyph by glyph along their length and glyphs sit side by side by the overlap of their cross-axis extents when their sizes are close and neither cell is much wider than its glyph, so a large title column or an oversized cell does not take in the small glyphs beside it, where columns that leaned into each other's place were chained into one and read out of order, one glyph to a line.

## 0.1.1

### Added

- Text set at any angle is read, where glyphs more than 10 degrees from a quarter turn were dropped. Glyphs that share a baseline angle, such as a line at 30 or 45 degrees, a diagonal watermark, or a page set at an angle, are read as lines of their own in the frame where they read left to right, after the main text when they are fewer. A tilted block is never a heading, and a glyph whose angle no other glyph shares, as in text along a curve with a matrix per glyph, is still left out.
- Tables marked only by filled background rectangles are found. Shaded cells that tile a region edge to edge make a table where the text and the rulings of the page give none, and the shaded rows of a zebra table, three or more bands of one width that repeat a color, decide where each wrapped entry of an aligned table ends. A box around a paragraph, a page background, a highlighted run, and a bar chart's segments stay text.
- Markdown reads bullets that a page draws as small images, image objects and inline images such as a check mark or an icon, as list items when the same image repeats at the same size in one column in front of several lines, and a lone icon, images that only look alike, an icon in a table cell, or an image higher than its line stays out of the list.
- Text that lives in form fields and annotations is read: the normal appearance of each visible widget, free text, and stamp annotation is drawn through its rectangle, so filled-in forms keep their values, and a text or choice field whose appearance draws nothing has its value placed in the field's rectangle. Hidden and no-view annotations, annotations in hidden layers, password fields, and push button captions are left out.

### Fixed

- A row of numbered items set side by side on one baseline, such as the answer choices `1. k  2. 2k  3. 3k` of an exam, is one flat list, where each item was nested one level deeper than the one before it because its marker sat further right. The marker positions of such a row (up to 16) are all kept as one level, so a second column that starts beside the last item of the first, or a second row of choices filled only in its second column, stays at that level, while an item at any other position nests or pops by its x against the level as before.
- Markdown escapes what CommonMark would read as syntax and nothing more: a backslash at the end of a paragraph, list item, or footnote body is escaped so it cannot make a hard break, a `*` or `_` that nothing can pair with and a `<` that is no tag, comment, or autolink stay plain, a thematic break is escaped at its first mark, a `=` or `|` at the start of a line is left alone, an entity is escaped only with the digit counts the spec allows, and a nested numbered list that starts above 1 follows a blank line so it stays a list.
- A form field that sits under a deep or looping `/Parent` chain reads the same attributes whichever of its widgets the page reaches first: the values of a field node are composed from the root of its chain down, a chain cut at 32 levels or a loop cut at its lowest object number gives every node one answer, and a node no longer keeps values that were truncated or filled with defaults by the widget that read it first.
- A form field whose `/V`, `/FT`, `/Ff`, `/DA`, or `/Q` is present but cannot be used, such as a name for `/V`, no longer takes the value of its parent, as inheritance goes by the presence of the key.
- A ruled or shaded grid of panels, such as a slide of four boxes or a row of feature cards that each hold a heading over wrapped words, is no longer read as a table that merges each heading into its paragraph: when most of its cells are headed, each panel is read as its own text in reading order and keeps its heading. A table whose top row or first column is made of short labels stays a table however much prose its other cells hold, and so does a table of prose cells without a header.
- A page with many inline images that carry no length no longer counts the rest of its content stream again for each image, so a long list of inline image bullets stays within the work allowed for a page.
- Two columns that sit above, below, or between full-width blocks such as a figure and its caption are read column by column, where the paragraph gaps of the two columns used to line up and make the reading alternate between them. A gutter narrower than four fifths of the font size counts when prose wraps against it on both sides, and a form or a listing of code and its comments that sits in rows is still read row by row.
- Lines of verse set on loose leading stay lines: a line above counts as reaching the right margin only when at least three other lines of the page and style end near the same place, and the leading of a page is learned only from such lines.
- Adjacent lists of different shapes, such as a bullet list and then a lettered list, no longer merge into one Markdown list: their bullets alternate `-` and `*`.
- A line of unspaced script counts as full when it falls short of its right margin by less than one more character plus the characters the line breaking rules for East Asian text would move down with it, such as a character before `。` or `，` and an opening bracket with the characters up to its closing one, where a fixed allowance of three characters stood before. A paragraph whose last line ends within two characters of the margin and whose next paragraph is indented now starts a new paragraph.
- The right margin of a line is confirmed only by lines of the same column, those that overlap it across the page, so the line ends of one column of a page no longer make a margin for the lines of another.
- A bold or italic quotation that its lines broke into several paragraphs keeps its bold or italic, as a paragraph set wholly in one style loses it only when the paragraphs stacked right under and over it in the same style are wholly in it too.

## 0.1.0

### Added

- Markdown reads bullets that a page draws as shapes, as browsers do for the bullets of a list, a bullet or number set far from its text by a hanging indent, and the Wingdings arrow, check, and square bullets, and a list that goes on in the next column stays at its first level. A check box or a radio button before a line is no bullet, and a lone number in brackets stays apart from the text beside it.
- Markdown reads fullwidth letters and digits, circled and parenthesized numbers, and CJK numerals such as `一、` and `（一）` as list markers, and the fullwidth bullets katakana middle dot, `◆`, `◇`, `※`, and `◎`. A marker that could start a sentence becomes an item only beside a neighbour of its own style.
- Markdown keeps footnotes as `[^n]` references with `[^n]: text` definitions at the end of each page, and raised and lowered text as `<sup>` and `<sub>`.
- Markdown finds headings by the evidence of the whole document: heading levels are ranked across all pages, sparse pages take the body size most full pages share, bold headings at body size rank by the depth of their section numbers, a section number set apart from its title joins it, and captions, numbers, bullet lines, bold lines set under one another, and bold table cells are no longer headings. A page has the same heading levels whatever range of pages is read, bold text followed by regular text in one line and sentences that end with Chinese or Japanese stops are no longer headings, and a heading at the top of a column beside a table is kept.
- Markdown keeps the nesting of lists, and reads bullets, `1.`, `1)`, `(1)`, lettered, and roman numeral markers, rendering items marked with digits as numbers and items marked with a letter, a roman numeral, a CJK numeral, or a circled number as `-` items that keep their marker in the text, such as `- C. Audio`.
- Markdown keeps bold and italic text as `**bold**`, `*italic*`, and `***both***`, falling back to `<strong>` and `<em>` where CommonMark would not read the markers, and keeps web, mail, and FTP link annotations as `[text][n]` with each page's `[n]: address` definitions after its content.
- Files encrypted with the Standard security handler open when the empty user password opens them, with RC4 or AES keys of 40 to 256 bits.
- Tables drawn with ruling lines are found and rendered as GitHub tables, with spanning cells, and read in reading order as one unit.
- Tables drawn without ruling lines are found from text aligned in columns and rendered as GitHub tables, including tables with padded cells, wrapped descriptions beside short entries, and cells that a justified line fuses together.
- Tables drawn without ruling lines keep their header rows: header cells set closer than a line's gap, two-line and vertically centered headers, a unit line under a header, and a header cell over several columns (its text in the first of them) join the table instead of staying text above it, and a ruled grid with long cells is a table when it is a lattice of text cells.
- Tables whose rulings are thin filled shapes or one filled frame outline are found, a ruled grid reaches the text beside it where its horizontal rulings run past the outer verticals or its verticals run past the last ruling, a band of lines that share baselines in every column is read as rows, and a column with no text is dropped. Tables framed by horizontal rulings alone, with rows set apart by the rules or by a bold header over single entries, are found, including tables of only two rows. A table never cuts a word at a cell edge, rows of dot leaders stack into rows, and runs of blank rows are one row.
- `Document::markdown` leaves out page numbers that form a sequence across the pages it reads, and keeps the first copy of a running header or footer while leaving out the later copies.
- Type3 fonts read as text: glyph names that carry their own character code, such as `a73` or `g100`, give that character, and the glyph box follows the font matrix and the font bounding box.
- A composite font with no usable `/ToUnicode` map reads its text from the embedded TrueType, OpenType, or CFF file, through `/CIDToGIDMap`, the Unicode `cmap`, and the `post` or charset glyph names.
- A simple font reads codes its encoding does not name from the embedded font file, and a simple font with no named base encoding starts from the built-in encoding of its Type 1 or CFF file.
- Predefined Unicode-coded CMaps such as `UniJIS-UCS2-H` give the text of non-embedded Japanese, Chinese, and Korean fonts.
- An encoding CMap that writes character identifiers with `bfchar` entries finds its glyphs.
- Text and lines in optional content that the document's default configuration hides, through `/OC` marked content, form XObjects, and membership dictionaries with policies and visibility expressions (groups whose intent does not match the configuration's have no effect), are left out of the Markdown.
- The predefined legacy CMaps of ISO 32000-1 Table 118, such as `GBK-EUC-H`, `B5pc-H`, `ETen-B5-H`, `90ms-RKSJ-H`, `EUC-H`, `KSCms-UHC-H`, and their `-V` forms, read their multibyte codes, and the `UniGB`, `UniCNS`, `UniJIS`, and `UniKS` `UTF16` CMaps give text.
- A CIDFont of the Adobe GB1, CNS1, Japan1, or Korea1 collection with no `/ToUnicode` map reads its text through the collection's CID to Unicode table, with `Identity-H` or any legacy CMap.
- Text in vertical writing mode, such as `Identity-V` or `UniJIS-UCS2-V` fonts, reads as one line per column from top to bottom with the columns right to left, using the `/DW2` and `/W2` vertical metrics and position vectors.
- Vertical text set one upright glyph at a time down a column, with a vertical font only for its punctuation and brackets, reads as one line per column, decided from where the glyphs sit and not from the writing mode of their font.

### Fixed

- Lines of a paragraph set on loose leading, such as 9 point text on 14 point leading, join into one paragraph and one list item, where each used to be its own paragraph. A page's leading is read from its wrapped lines, so a gap wider than that leading still breaks, a line that starts an item starts a block, and the entries of a table of contents with leader dots stay apart. A line joins above the usual pitch only when the line above is full and wide enough to wrap, whatever script it is set in, and a line that starts left of the marker of an item above, such as a heading numbered `(三)`, stays apart. A line closes a table of contents entry when its page number is set apart by at least twice the widest other gap of the line, so a justified line that ends in a year does not.
- A table of contents with titles and page numbers reads as one line or list item per entry, and its bold entries are no longer headings, where it used to become a two column table.
- Lettered, roman, and bracketed single digit items whose bodies run over several paragraphs are found as lists when the next marker is a few blocks away at the same indent.
- A fill-in blank of underscores that ends a paragraph or a list item is left out.
- Text, lines, and shapes that a page draws wholly outside its crop box, such as a second page drawn off the right edge of the first, are left out of the Markdown, while a string that touches the page stays whole and a page whose crop box has no area or shows none of its text is left as it is.
- A line that a file shows in several fonts, one font after the other, such as a body font with a fallback font for the characters it lacks, reads as one line in order instead of falling apart into fragments.
- Markdown escapes text that CommonMark would read as structure or lose, so headings keep a closing `#` such as `C#`, list items and lone markers such as `-`, `+`, `1.`, `---`, and `~~~` stay text, and emphasis next to Unicode punctuation, such as CJK brackets, curly quotes, and no-break spaces, gets `*` markers where they parse and moves edge punctuation outside them instead of falling back to tags.
- Text drawn twice at nearly the same spot, as fake bold by overprinting, a drop shadow, or a string shown twice does, comes out once instead of doubled, while different strings that overlap by chance keep every glyph.
- A page tree no longer keeps a copy of each page dictionary while the document is open, so a file whose page tree names one page many times, or a tree of many pages, opens in memory that grows with the page count and not with the size of the page dictionaries.
- Markdown escapes a character of running text only where CommonMark could read it as syntax there: underscores inside identifiers, a lone `*` between spaces, `a < b`, `x<=y`, a stray `]`, and `[text]` that cannot make a link stay plain, and the pass over a line is linear in its length.
- Markdown escapes runs of `~` that could pair as GFM strikethrough, and a `[^` that a footnote reference could read, wherever the text holds a closing bracket later, even when the brackets do not pair.
- Markdown escapes a `#` at the start of a line only where an ATX heading could start there, so `#b79` and `#hashtag` stay as written.
- A page whose content streams are longer than pdfleaf runs is refused before any of the oversized stream is decoded or copied, and no stream is decoded past what is left of the page's decoding budget, so a page that repeats one huge stream no longer decodes it several times before it is refused.
- A page with a crowd of glyphs under many nested ruled grids no longer reads the crowd once per grid, so ruled tables are still found on such a page instead of detection stopping at its budget.
- A dictionary with many keys, a page that names many fonts or forms, and a line set in many fonts no longer cost time that grows with the square of their number.
- Files whose user password is not empty but whose owner password is empty open, with the key found from the owner entries.
- A content stream that cannot be decoded, such as one with an image-only filter, is skipped and the other streams of the page still run.
- A document whose catalog has no usable page tree, or whose page tree is made of direct dictionaries, reads the page objects it holds.
- The recovery scan treats a comment after `obj`, after `trailer`, or inside a dictionary as white space, so a file with comments there is read through its catalog and page tree instead of its page objects alone.
- With keys shorter than 128 bits, the empty owner password hashes the full digest 50 times as the standard says, and an owner entry made from the shortened digest, as qpdf writes it, still opens.
- Matching footnote references to their bodies costs work in step with the number of footnotes on a page, where many footnotes used to cost time that grows with the square of their number.
- Matching link annotations to glyphs, and setting emphasis and links in a line, cost work in step with the number of links and runs on a page, where many links down a page used to cost time that grows with the square of their number.
- Glyph names such as `a73` in a dvips Type3 font read as their character code rather than as ZapfDingbats symbols, while ZapfDingbats names still resolve in dingbat fonts under any name, such as `Dingbats` or `D050000L`.
- A font shared by many pages is loaded once per file, and a font file or CMap stream shared by fonts written directly on each page is read once per file, and the work of reading a font's `cmap` backwards is bounded by the size of the table, so a small font file no longer costs time on every page.
- Lines of a paragraph in Japanese or Chinese, including the columns of vertical text, join without a space where a sentence runs on from one line to the next, instead of reading as "並び に".
- Reading every page of a document no longer takes time quadratic in the page count. The page tree is walked once when the file opens, where each page used to walk it again from the root, so a flat tree of 6400 pages reads in a fraction of a second instead of seconds. A document whose `/Count` disagrees with the pages the tree holds now reports the pages the tree holds.

### Changed

- `Document::markdown` lays out each page once and holds the text of the pages it returns and a small summary of every page, instead of every laid-out page until the whole range is read, so a whole read of a long document takes about a third of the memory and the first read of a range costs one layout per page.
- Markdown escapes underscores, so `_text_` in a page stays text and not italics.
- The public API is now `Document` with `open`, `from_bytes`, `page_count`, and `markdown`, plus `Error`, `ErrorKind`, and `Result`. `Page`, `TextLine`, and `Document::page` are no longer public.
- `Document::markdown` returns `ErrorKind::PageOutOfRange` when a bound of its range names a page past the end, instead of cutting the range to the pages that exist.
- A line ends its paragraph when the first word of the next line would have fit after it, so a short line followed by a flush line, such as a source note above a sentence, is no longer merged into one paragraph.
- Reading a page takes about two fifths less time: glyph text is shared instead of copied, a glyph is looked up once per font code, lines are cut from the glyphs in place, and glyphs that cannot overlap skip the search for redrawn copies. The Markdown is unchanged.

## 0.0.1

### Added

- `Document` opens a PDF from a path or from bytes, reads its cross-reference index, and rebuilds one by scanning when the file's own index does not hold up.
- `Document::page` reads one page and lays out its text, and `Document::markdown` joins a range of pages with a `<!-- page N -->` marker before each.
- `Page::markdown` renders a page as Markdown with headings and lists, `Page::text` as plain text, and `Page::lines` as lines with their box, size, and style.
- Flate, LZW, ASCIIHex, ASCII85, and RunLength stream filters, with the TIFF and PNG predictors.
- Simple and composite fonts, the built-in and named encodings, `/Differences`, embedded and predefined CMaps, and `/ToUnicode`.
- Reading order by a recursive XY cut, with each quarter turn of text laid out in its own frame.
- The decoded data of a stream is kept under its object number, so a form drawn many times on one page decodes once.
- Each read of a page has its own budget of decoded bytes and caps on the content it runs, and a page past them is refused with `LimitExceeded` rather than returned blank.
- The recovery scan reads each object's dictionary only up to the next object, so its time grows with the size of the file, whatever the file holds.
