# Layers

Decides how pdfleaf is split into layers and what each one hands the next.

## Background

Reading one page of a PDF means walking from bytes to objects to a page's content to glyphs on a page to Markdown. Each step has its own failure modes, so each is its own layer with its own tests.

## Decisions

- `syntax` holds the lexer, the object model, the object parser, and the content stream parser, and knows nothing about documents.
- `syntax` keeps an `Object` at 32 bytes, with a dictionary one pointer wide and an array holding exactly its items, so the memory of a parsed object stays a small multiple of the bytes it was parsed from.
- `syntax` parses every object it reads in full, since a file can put junk in any object a reader reads and skipping unread keys would bound only the one object it was written for.
- `syntax` skips a keyword that is not `true`, `false`, `null`, or a keyword of the file's own structure, such as `obj`, `endobj`, and `stream`, where an array item, a dictionary key, or a dictionary value belongs, and a container that then never closes ends at its first skipped keyword, as it did before the skip, while a content stream array skips only `Tc`, `Tw`, `Tz`, `TL`, and `Ts`, which real files write after their number inside a `TJ` array, and keeps the number and ignores the operator, as other readers do, so any other operator there ends the array as unclosed and is read as an operator.
- `filter` decodes stream data, and refuses the image-only filters.
- `xref` reads the cross-reference index of a file, and rebuilds one by scanning when the file's own index does not hold up.
- `crypt` holds MD5, RC4, AES, and SHA-2 and the Standard security handler, and opens a file protected with the empty user password, or failing that the empty owner password, to decrypt its strings and streams by object.
- `store` opens a file that has no `%PDF-` header in its first 1024 bytes when `xref` reads an index for it, which is one through `startxref` or a scan, and when the file holds an object whose dictionary has `/Type /Page`, and refuses it as `NotPdf` otherwise.
- `store` owns the bytes of one file and hands out objects by reference, caching what it parsed, and implements the `Resolve` trait that every layer above uses to follow references and decode streams.
- `font` turns a font dictionary into the text and the width of each character code.
- `text` runs a page's content streams and places each glyph and each horizontal or vertical ruling on the page as it is displayed, with the direction a glyph's baseline runs, which is a quarter turn or a tilt of its own, and for a glyph of a vertical font the direction its column runs and a flag that it is vertical, with the advance down the column and the position vector applied, leaving out what the document's default configuration hides as optional content, and gives each glyph the address of the link annotation whose box holds the glyph's center.
- `text` places a glyph shown at a negative font size as the same glyph at the positive size turned a half turn about its origin, with the advance still running along the signed size and the text rise unturned.
- `text` spans a glyph that a quarter turn places, slanted or not, along its baseline by its advance alone and across it by its whole box, so a slanted glyph, as a word processor draws an italic it has no italic font for, reaches no further along the line than its upright form and does not run over the glyph after it.
- `text` places a horizontal glyph shown at a negative horizontal scale `Tz` as the same glyph at the positive scale mirrored across its origin's vertical, like a mirrored text matrix, with the advance still running along the signed scale.
- `text` gives each ruling the width it is painted across its length, which is the line width set by `w` or by the `LW` of a graphics state for a stroke, carried through the current matrix across that axis, and the short side of a thin filled box.
- `text` also draws the appearances of widget, free text, and stamp annotations as forms and places the value of a field that has no appearance, as `form-fields.md` decides, and `document` reads the AcroForm defaults once, when it opens a file.
- `layout` drops the glyphs that redraw an earlier one, marks the upright glyphs that stack down a column as vertical, leaves out the tilted glyphs whose angle no other glyph shares, groups glyphs into lines, lines into blocks, finds the tables the rulings draw and the tables that aligned text implies, and puts blocks and tables in reading order, in the frame where their direction reads left to right.
- `text` drops the glyphs, rulings, and shapes that lie wholly outside the displayed crop box, which is the crop box intersected with the media box, measured after the page rotation and from the box's own corner, in one pass over what it found.
- `text` keeps the clipping path set with `W` and `W*` as the intersection of the boxes of its paths in the graphics state, in device space, which is exact for a rectangle and a superset of any other clip, saved by `q` and restored by `Q`, and applied after the next painting operator or `n`.
- `text` narrows the clip for the length of a form, an annotation appearance included, by the box of its `BBox` carried through the form `Matrix` and the current matrix, and restores it when the form ends, where a `BBox` that is missing, not four finite numbers, or has no area narrows nothing.
- `text` narrows the clip at `ET` by the bounding box of the boxes of the glyphs shown in rendering modes 4 to 7 in that text object, which a `Q` restores, and a text object with no such glyph, or with a glyph whose font gives no widths, narrows nothing.
- `text` leaves out a painted path and an image whose box has no overlap with the clip, and marks a glyph whose box has none as clipped and carries the clip edges on a glyph whose box reaches past them, judging a glyph only when its font gives its own widths.
- `layout` leaves out a word only when every glyph of it is clipped, right after `text` returns the glyphs and before bullets, links, or any line, column, or block, where a word is the glyphs that the lines would join with no space between them, and, once it has left out the glyphs drawn again, it clamps the box of each glyph whose center the clip leaves out onto the clip edge along the way the word runs, so a kept word takes only the room its visible ink takes.
- A string that one show operator draws is kept whole when any of its glyphs touches the page, and a page whose crop box has no area, or that leaves none of its glyphs inside, is kept whole with its rulings and dots.
- `text` also returns the small closed shapes a page paints, with their boxes and colors, the boxes of the small images it places, found by the matrix at the placement and never by reading pixels, and the color each glyph is painted in, and `layout` turns the shapes and images that lead a line into bullet glyphs before it groups glyphs into lines.
- `text` also returns the box of every painted subpath and every placed image, as `figure-text.md` decides, and `layout` takes the labels of a chart or a diagram out of the lines of a page before it looks for tables that aligned text implies.
- A short line one line pitch below a line of more words that the figure leaves out, flush with its left edge and in its style and size, is the wrapped tail of that line and is no label, and a third line that continues the second is left out as well.
- `layout` learns the leading of each kind of line on a page once from how its lines with letters wrap, never from rows of figures or dot leaders alone, and the aligned text detector, the plain text detector, and the stacking of lines into blocks all judge a line pitch by it, where the fixed limit applies only to a kind of line with no leading learned.
- `layout` judges how far apart the rows of a table may stand by the gaps between its own rows, never by the leading of prose.
- `layout` does not run a line set in past the indent of a paragraph onto a line above by the learned leading, unless the block opens with a marker or the page repeats a shape of indentation that joins it.
- `layout` reads a column that repeats an indented first line over flush lines, or a flush first line over indented lines, as paragraphs of that shape, where the lines after the opener continue it and a new paragraph starts where the shape restarts.
- `layout` takes the pitch of the lines that a repeated shape joins as evidence of the leading of the page.
- A column of aligned text runs on as prose when a line of two or more words is full before the next line, measured against the right edge of the column itself, with no minimum width.
- A link annotation's box is mapped into the displayed page with the same transform as the glyphs, and a glyph in several boxes takes the smallest.
- Link boxes are bucketed by horizontal band of the page, so a glyph only meets the boxes that reach its band.
- Only http, https, mailto, and ftp addresses are kept, and a page keeps a bounded number of link annotations.
- A line carries runs that cover its text, each with its bold, italic, raised or lowered place, and link, and a space inserted between words belongs to the run before it and sits on the baseline.
- A line is built so that a smaller glyph shifted off the baseline by a fraction of the body size joins the line, and the line's baseline and size come from the body glyphs.
- `layout` also keeps for each line a grid of its columns, the text with a space for each column no glyph fills, when every glyph of it that shows ink is in a monospace font of one advance and carries no link, and takes the runs of such lines that lie one under the other out of the lines of a page, after tables, figures, and aligned text are found and before the lines are stacked into blocks, as a code block.
- `layout` lays out a glyph that a mirrored matrix placed, which reads right to left with the glyph still upright, in the frame of its direction flipped top to bottom, in a group of its own, and turns the box of its blocks back onto the page, and `text` marks no glyph of a Type3 font as mirrored.
- `layout` counts the lines that start at the right edge of a column gap only from blocks that could start there, and leaves out a block whose lines all start past the edge and inside the extent of the lines flush at it.
- `layout` cuts the blocks of a mirrored group of horizontal glyphs together with those of the largest upright left-to-right group, by their box on the page and with no line of theirs seen by the cut, and keeps their own order when the page has no such group.
- `footnote` runs on the blocks of one page, finds the footnote bodies and the references that cite them, and hands `markdown` the blocks without the bodies, each matched reference marked with its label, and the definitions.
- `page` hides footnote bodies from the furniture candidates, so furniture and footnotes never claim the same block.
- `markdown` turns laid-out blocks into Markdown.
- `store` decrypts each object as it parses it from the file, so an object stream is decrypted once and the objects inside it are not decrypted again.
- Cross-reference streams, the encryption dictionary, and metadata the file leaves in the clear are not decrypted.
- A stream that names its own crypt filter is decrypted by `store` with that filter, and `filter` passes every crypt filter through.
- `document` and `page` are the public API, and nothing below them is public.
- A layer never reaches around the one below it, so a page's text depends on the file's bytes only through `store`.
- Every layer tolerates damage: it returns what it could read, or an error, and never panics.
- A limit guards every allocation that a file's own numbers decide.
- `store` keeps the decoded data of a stream under its object number while it is worth keeping, so a form drawn many times on one page decodes once.
- `store` keeps each object that fails to load and each object stream that fails to open as a failure for the whole document, at most one per index entry, apart from the byte limits of the cached raw streams and object streams.
- Each read of a page gets its own budget of decoded stream bytes, held by the reader for that page and shared with no other read, so pages read at once on different threads cannot spend or refill each other's budget.
- `font` keeps the glyphs of its composite fonts in memos that draw on a small share of the document's font memory set apart for them, admits a glyph only on its second use, and gives a font's memo back when the font drops.
- A page also has caps on the content bytes it runs, the glyphs it shows, and the forms it draws.
- A page past any cap or past its decoding budget is refused with `LimitExceeded`, never returned with part of its text missing.
- Damage is skipped, not refused: a missing font, a form that draws itself, nesting deeper than the interpreter follows, or a content stream or form that cannot be decoded leaves the rest of the page as it reads.
- `document` walks the page tree once, when it opens a file, into a list of pages that holds each page's object and what it inherits, and every page after that is read from the list in constant time.
- `document` reads the page tree through direct or indirect dictionaries, takes a node without `/Kids` as a page, and when the catalog gives no usable page tree falls back to the objects of `/Type /Page` that `store` finds in the file, in object order, with what they inherit through `/Parent`.
- The content streams of a page are run one after another without being copied together, and an operand of the stream before it carries over.
- The recovery scan records where each object starts, then reads each object's or trailer's dictionary only up to where the next one starts, so the scan reads every byte of the file at most twice however many objects it holds.

## Open

- The outlines of glyphs in text rendering modes 4 to 7 are not used, so their clip is only the bounding box of the glyph boxes.
- Images are not read, so none is clipped.
