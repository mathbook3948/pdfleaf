# Reading order

Decides the order the text of a page comes out in.

## Background

A PDF draws glyphs in whatever order its producer chose, which is often not the order a person reads them. Columns, sidebars, headers, and rotated captions all have to come out as a reader would read them.

## Decisions

- Glyphs are grouped by the direction their baseline runs, to the nearest quarter turn, and each group is laid out in the frame where that direction reads left to right.
- Glyphs shown in vertical writing mode are a group of their own for each direction, apart from rotated text that runs the same way.
- A vertical column is decided from where the glyphs sit, and the writing mode of a glyph's font does not decide it.
- Upright glyphs form a vertical column when the content stream shows several of them one after another, each below the last at about one glyph size, in the same place across, each filling its cell.
- A stack of upright glyphs with horizontal text beside most of its glyphs is a table column or a list, and stays horizontal.
- A shorter stack of upright glyphs is a column when it lines up with a longer column.
- Glyphs side by side on a baseline never form a column.
- An upright glyph a column takes in is laid out as a vertical glyph is, on the center line of its cell and reaching up to the glyph above when the two nearly touch.
- A glyph in vertical writing mode joins the column it sits in, in order from top to bottom, wherever the stream shows it.
- A vertical glyph stays upright, hangs from its position vector on the center line of its column, and its box spans its advance along the column, so the column reads as one line top to bottom.
- A vertical column has no tables and no aligned text, and its columns come out right to left as the lines of its frame come out top to bottom.
- Two glyphs of vertical columns sit side by side across a column when their centre lines are within four tenths of the size, or when their sizes are within a quarter of each other, neither cell reaches past twice its size, and the cross-axis extents of their cells overlap by at least six tenths of the narrower one.
- A column is followed glyph by glyph along its length, each glyph joining the column whose latest glyph it sits beside, and never by chaining centre lines across the page, so two columns that lean into each other's place stay two lines.
- A line of a vertical column continues across glyphs that sit side by side by the same rule as the column does.
- The group with the most glyphs comes first, so the body of a rotated page reads as text rather than breaking the page up.
- A baseline within 10 degrees of a quarter turn reads as that quarter turn, and any other baseline is tilted and keeps its own angle.
- Tilted glyphs that share an angle to within the rounding of the numbers that placed them are one group, laid out in the frame where that angle reads left to right, with its own lines and blocks and with no tables or aligned text, as a group of vertical glyphs is.
- Two glyphs that run the same way are the evidence that they lie on a line, so a tilted glyph whose angle no other glyph shares is dropped.
- Glyphs that follow one another in the content at one size, each starting within 0.15 em of where the one before it ends, narrower than a word space, are one run, and the glyphs of a run that each turn another way than their neighbours are text along a curve, laid out along the straight line from the first of them to the last, while glyphs at its ends that run the same way as a neighbour and sit on its baseline, to a thousandth of an em, stay where they are.
- An angle is never rounded to a coarser grid to make glyphs share it, so lines set at slightly different angles are separate groups.
- The grain that angles are compared at sits between the error of matrix arithmetic and the precision producers print, so it acts as exact equality.
- A tilted glyph in vertical writing mode is dropped.
- A tilted glyph is laid out by the box it fills upright in the frame of its baseline, and not by the box that surrounds its tilted outline.
- A tilted group is ordered by its glyph count with the other groups, so a diagonal watermark over a body of text comes after the body, and a page set wholly at one angle reads as its own text.
- A tilted block is never a heading, never a running header or footer, and never the body of a footnote.
- A tilted block sets no body size and counts as no neighbor in the heading survey.
- A block turned a quarter is never a heading on a page whose upright lines outnumber its turned lines, so the arXiv stamp down the side of a first page stays plain text.
- On a page set on its side, where turned lines are the majority, its turned headings still count.
- Text in vertical writing mode is not turned in this sense and keeps its headings.
- Glyphs join a line while they stay on its baseline, do not step far back, and do not jump far ahead.
- A space glyph says nothing about where the line goes, so glyphs on either side of one that stay on a line with each other stay on it, wherever the producer drew the space.
- Two stretches of glyphs on one baseline, at about one size, whose glyphs fit between each other with no gap wider than a third of the size where one stops and the other starts, are one line, and their glyphs go in order from left to right, as when a producer shows every glyph of one font and then every glyph of a fallback font.
- A stretch of only spaces that lies within such a line's ink and fits its word gaps, as when a producer shows the word spaces of a line in another font before or after its words, is dropped, since the gaps already part the words, and taking it out of the stream does not part the glyphs it stood between, so a marker shown before those spaces still starts the line of words it sits on.
- A stretch of white space only is never put in order this way, and glyphs that overlap each other by more than a tenth of the size are not.
- A stretch that is moved away from the stretches around it never joins them: the stretches it leaves side by side stay apart, so a small glyph that sat between two lines is not read as a subscript of the line it now follows.
- Only stretches near a newly shown stretch are tried for a join with it, and once the checks that fail on a page have cost a multiple of its glyph count no more joins are tried on that page, so the cost stays near linear however the glyphs are drawn.
- A gap wider than a sixth of the font size between two glyphs becomes one space.
- A gap between a letter or digit of a script written with wide characters, as Hangul or Han, and one of another script is no space when it is narrower than the narrowest word space or no-break space drawn on the page in the fonts of its two letters, the narrower one where both draw spaces, measured against the font size, so a gap as wide as that space within a hair stays a space either way it falls.
- In a line that draws a space glyph, the tracking of a font and size that draws one is the median gap between each of its drawn spaces and the glyph beside it, the narrower side where it has two, and a gap between two of its glyphs is a space only by how far it passes the tracking, so letters a browser spaces out with CSS letter spacing read as words, while a kerned pair, figures set apart in a table row, or word spacing added after a space never set it.
- Pieces of one size that a line was cut into at its stretched word gaps join again when all the gaps between their words are about as wide, as the gaps of a justified line are, and the line one pitch below crosses the gap in one piece and ends where the last piece ends, so a line set beside a drop cap reads as one line.
- A drop cap, a word of at most two letters at least twice the size of the lines beside it, joins the start of the top line beside it when two or more lines of one size start just right of it the lowest of them shares its baseline, and its capitals reach the top of the top one, with a space only when that line starts with a drawn space, so the cap and the rest of its word read as one word.
- Glyphs that redraw earlier ones are dropped before any glyph is grouped, so every later step reads the text once.
- A glyph redraws another when it shows the same text in the same font, direction, and writing mode, at about the same size, and sits where the other does.
- Two glyphs sit in the same place when their boxes mostly overlap or their origins are close compared with the size and with the box of the glyph itself.
- A run is the glyphs one text-showing operator produces, and it is dropped only when every glyph redraws, in order, one stretch of consecutive kept glyphs shown before it.
- The earlier stretch may be part of a longer run or span several runs.
- Fake bold, a drop shadow offset by a small fraction of the glyph size, and a string or block shown twice all count as redraws, and the copy shown first is the one kept.
- A run that overlaps earlier text in part keeps all its glyphs.
- A glyph of a partly matching run is dropped alone only when it redraws a glyph that a whole run already redrew.
- A glyph that redraws an earlier glyph of its own run, as when a string backs up over itself, is dropped alone.
- Glyphs that are only white space are not compared and go with their run.
- Glyphs set one advance apart, such as repeated letters, digits, or CJK characters, are not redraws however alike they are.
- Glyphs of different text, such as a letter and its combining mark, or of a different size or font, are not redraws.
- Redraws are found through a grid of cells that grow with the glyph size, so the cost stays near linear in the number of glyphs.
- A lookup starts from the first glyph of a run and reads a bounded number of candidates.
- Lines join a block while they are close in baseline, overlap horizontally, and keep the same size.
- Lines are close in baseline within one and a half lines of leading, or within the leading their own page sets that type with, when most of the wrapped lines of that font, size, weight, and slant sit one pitch from the line above, with at least three such lines and at most a tenth over that pitch, where one pitch holding at least three and half of all is the limit itself, and otherwise the two neighbouring steps that hold the most pitches count as one, so the limit is the upper of them, and they must hold at least three and half of all, so a page set on loose leading joins its paragraphs and a gap wider than its own leading still breaks them.
- The leading of a page is read from the lines that wrap, those whose line above is wide enough to wrap and left no room for their first word, and never from a one line caption, a column of numbers, or the gaps between paragraphs.
- A type whose wrapped lines within one and four fifths lines agree on no leading takes its leading from its wrapped lines further apart, by the same majority rule, counting only a line below a line that ends in a letter, a comma, or a hyphen, and that starts in a lower case letter or a letter of a script without case, where neither line starts a list item.
- A leading taken from lines further apart is at most three and three fifths lines, the triple spacing of a word processor, which is the widest setting such software offers for running text.
- A type whose wrapped lines are too few to agree on a leading takes the narrowest pitch beyond one and four fifths lines as its leading when every pair at that pitch runs on into lower case from a word that reaches at least as far right as the line below, and every pair set wider apart ends a sentence, and then joins only lines that run on that way, so a short double spaced page keeps its two line paragraphs.
- Otherwise a line is never joined to the paragraph above when it is more than one and four fifths lines below it, and a line that starts a list item starts a block of its own when it sits further than one and a half lines below.
- A line more than one and a half lines below joins the line above only when that line is wide enough to wrap and left no room for the first word of the line or, in unspaced script, for one more character, and never when it starts left of the marker of an item above, so a short run of numbers and a heading that starts with a marker stay apart.
- A line above counts as reaching the right margin only when at least three lines of the same column, font, size, weight, and slant confirm it by ending within one character of it in unspaced script, or within the average word width in spaced text, so lines of verse and the short lines of a list do not make a margin of their own.
- The margin is the right end of the stretch of confirmed line ends, and lines are of one column when their boxes overlap across the page, directly or through other lines, so the line ends of one column never confirm or extend the margin of another.
- A line of unspaced script that starts with anything but a Latin letter or digit is full when it falls short of the margin by less than one character and a space, plus the characters that the line breaking rules for East Asian text move down with the one that would have fit, where a character moves down when the next one may not start a line, as `、`, `。`, `，`, a closing bracket, or a small kana, and an opening bracket moves down with what it opens, looking ahead at most four characters.
- The leading of a page is learned only from lines that reach such a margin and whose line below does not start left of them or far to their right.
- A line never joins a block whose last line ends in a page number set apart by leader dots or by a gap at least twice the widest other gap between words of its line, since that line closes an entry of a table of contents.
- On leading looser than a line and a half, a line that ends in any such short token, such as the arrow that leads to the box of a form, joins no line below it either, since a form sets its rows apart.
- Finding the leading of a page looks at a bounded number of lines above each line, so its cost grows with the number of lines.
- Outside centered text, a short last line followed by an indented line starts a new block.
- A line ends its paragraph when the first word of the next line would have fit after it within the block's right edge, unless the line ends with a hyphen.
- A line keeps its block when the next line is centered on it, with both ends of the next line away from its ends and the margins on either side nearly equal, as in a centered title, unless the next line starts at the block's left edge.
- A centered title whose third line is as wide as its first splits before the third line, since from positions alone it reads the same as a paragraph whose centered last line is followed by a new paragraph.
- The first word's width is measured from its glyphs when the line is built, and in a script written without spaces it is one character wide.
- Lines of a block join with one space, except that two lines whose text meets in a script written without spaces join without one, in rows and in vertical columns alike.
- Blocks are ordered by a recursive XY cut: a region splits at its leftmost vertical gap that no block crosses and that is a column gap, giving columns read left to right, and where it has none, at its topmost horizontal gap, giving bands read top to bottom.
- A vertical gap is a column gap when it is wider than four fifths of the font size, or when it is wider than three tenths of it and at least three lines of prose, at least half of those that wrap in the column on its left, wrap at its left edge with the first word of the next line unable to fit, and at least half of the lines of the column on its right start at its right edge.
- A region with no vertical gap through all of it is cut into its bands in one sweep, and consecutive bands that no block crosses a common column gap of are read column by column as one slice, so two columns above, below, or between full-width blocks come out as columns and a figure that spans both ends the slice.
- A band whose own column gap a block of the bands above it reaches over starts a new slice, so the column headings under a centred title open their columns instead of being read with the title.
- When a band that crosses the column gap ends a slice, a last band of one single line block that sits in a column left of the last and nearer to that band than to the block above it goes with what follows, so a heading set at the left edge under two columns heads the full-width text below it while the end of a longer left column stays in its column.
- Such a slice is read by columns only when prose wraps at the gap, and a slice whose blocks start on shared baselines, or whose bands hold a cell on each side that start and end together, is read row by row, as a form or a listing of code and its comments is.
- Prose evidence for a narrow gap asks for several lines and half of the lines, the same majority evidence as the leading rule, so a few lines that happen to end at an edge do not make a column.
- The column start allowance is smaller than a paragraph indent, so the indented first lines of paragraphs do not count as lines starting at the column edge.
- The narrow gutter floor is wider than a word space, so the gap between two words of a line is never taken for a gutter.
- Bands that make no such slice are cut from the top as before, so the text below a spanning block still splits into columns when it has a gap of its own.
- A placed image that is no backdrop, lies in no figure, and overlaps no line of text or table is an obstacle of the cut, which takes up room in the gaps and bands and is never put in the order.
- A page keeps at most a fixed number of such obstacles, the largest first among those that overlap no line or table.
- An obstacle shorter than the typical line size of its region is left out of the cut.
- An obstacle across a column gap closes the gap only where no side runs on through the level of the obstacle.
- A side runs on through the level of an obstacle when its blocks, joined where the hole between two is shorter than the typical line size, make one run that starts above the obstacle and ends below it.
- Where a region has no column gap with its obstacles but has one without them, and an obstacle that closes the gap lies across it, the region is cut into the items wholly above the topmost such obstacle, the items level with it, and the items wholly below it, read in that order.
- Where every obstacle across such a gap has a side that runs on through its level, the region is cut at the gap as if it had no obstacle.
- Obstacles take no part in the size, the numbering, the baselines, or the facing blocks of a region.
- A table is one unit of the cut, with the box of its grid, so the text around it is cut as it would be around any other block.
- Blocks that share baselines across most of a horizontal group read row by row, so the entries of a list set in columns keep the pairs they sit in, and each part cut from a group read this way keeps reading row by row while its blocks still share baselines across the gap, however few rows it holds, so the last rows of a glossary or a form keep their pairs.
- Blocks on the two sides of a column gap read row by row when every block that faces another across the gap starts with a marker of a numbered lane, and the pairs of blocks whose markers are of one lane and count on from the left one to the right one along a baseline outnumber the pairs that count on down each side, with at least two rows that each hold such a pair, so a grid of choices keeps its order whatever lane each question uses.
- A single row of choices is left to the gutter.
- A region decided as such a grid passes the decision on to the parts above and below the rows it cuts, as long as their blocks that face each other still start with a marker of a numbered lane and no column cut has come between, so a short last row or a line under the grid is not decided again on less evidence.
- A grid of choices that unruled table detection leaves as lines is read here by these rules.
- A full-width block, or a block with nothing beside it across the gap, is outside the gap and does not need a marker.
- Only the first line of a block counts, and the markers that count together share one wrapping, case, and kind.
- A number of up to three digits and a space and then text with a letter in it counts as a marker of one lane of its own.
- A gap whose sides hold prose beside numbered heads reads by columns.
- Blocks on the two sides of a column gap read column by column when the markers of their numbered items count on down each side more often than along the rows, whatever baselines the blocks share, and only when both sides hold such a pair, so numbered terms beside unnumbered descriptions are left to the rows.
- The markers are counted in one pass over the blocks, so the cost grows with the number of blocks.
- A region that cannot be cut comes out top to bottom, then left to right.
- Running headers, footers, and page numbers stay in reading order here, and page furniture decides which of them to drop.
- A code block is one block, ordered by its box as any text block is.
- A horizontal rule that meets no other rule, with one row of glyphs over it and one under it that each lie within it and reach within their size of its ends, and a glyph beside it standing across it above its baseline, is the bar of a stacked fraction, read on that line as numerator, slash, and denominator.

## Open

- A vertical column whose advance runs more than 10 degrees off the vertical, as a sheared vertical column does, is dropped whole instead of read as a leaning column.
- Choices of a grid set with tight cell padding, such as `(A)` above `(C)` under a narrow stem, can join into one block and read as one line.
- A text set in two parallel columns that number their lines 1, 2, 3 in plain digits on both sides reads column by column.
- A block of short lines with no confirmed right margin on the page, such as four lines of opening hours, takes the end of its longest line as its right edge, so each line looks full against it and the lines join into one paragraph.
