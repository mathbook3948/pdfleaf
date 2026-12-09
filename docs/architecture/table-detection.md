# Tables

Decides how pdfleaf finds a table on a page and what it hands to the Markdown renderer.

## Background

A PDF has no table object, only glyphs and the lines drawn around them, so a table has to be recovered from the page's drawing. Read as plain text, a table's cells run together into lines that mean nothing, which is worse for a reader than a grid.

## Decisions

- A table is found from its ruling lines: the stroked straight segments, the stroked rectangles, and the filled rectangles thin enough to be lines that the page and its forms draw.
- A ruling counts only when it runs within a point of horizontal or vertical on the displayed page and is at least two points long, and curves and filled areas that are not thin are not rulings.
- A page that draws more segments than pdfleaf collects is read as if it drew none, so a chart or a map never costs table detection time, and its text is still read.
- Collinear rulings that touch or overlap are joined, and rulings that cross or meet within two points of each other form one grid.
- A grid's column edges are the distinct positions of its vertical rulings and its row edges those of its horizontal rulings, and a missing ruling between two cells merges them into one spanning cell.
- A grid becomes a table only when it has at least two rows and two columns, at least two of its cells hold text, and no cell holds more lines than a table cell plausibly does, so a page border or a boxed layout stays text.
- A cell with more lines than a table cell usually holds is accepted when the grid has at least three rows, at least six cells with text, and no more than a third of its text cells that long, and no cell is ever accepted past five times that length.
- A grid whose missing rulings would merge cells into a shape that is not a rectangle is not a table.
- A grid becomes a table only when at least two of its rows are split into two or more cells, so a frame that puts one band over columns, as a slide does, stays text.
- A glyph belongs to the cell that holds its center, and glyphs outside every cell stay in the page's text.
- A grid of more than ten thousand cells is not read as a table.
- Table detection on a page stops once it has tested more glyphs against grids than pdfleaf allows, keeping the tables found so far.
- Only text that reads left to right on the displayed page is put in tables.
- A table takes part in reading order as one unit with the box of its grid.
- A cell's lines join with a space, a word hyphenated across them joined without the hyphen.
- A table renders as a GitHub table whose first row is the header, with each spanning cell's text in its top left grid cell and the cells it covers left empty.

- A table drawn without rulings is found, after ruled tables, from lines of text that sit apart on one baseline: each such run of glyphs is a cell candidate, and a baseline holding two or more of them is a row candidate.
- A row of an unruled table is a baseline shared by two or more runs of glyphs, and a line of text that continues the entry above it belongs to that entry's row instead of starting one.
- A row also begins at a line that sits alone when the lines above and below it show that its column holds an entry there, so a long wrapped description beside short entries on the first line of each row stays one cell.
- Columns come from the edges and gutters that the rows share, and a cell goes to the column its center falls in, or its covered center when it spans several.
- Consecutive entries form a table when enough of them repeat the same row structure, and rows that are alike in shape count together even where one cell wraps further than the next.
- Rows join while the air between them stays within a share above what the rows before them kept, and a line closer than the lines of one paragraph can sit is never a row.
- An unruled table must have short cells, at most a few words each on average, or a column whose cells are mostly numbers, so two columns of prose that share baselines stay text.
- A grid of unruled rows is columns of prose, not a table, when one of its columns flows and no other column holds stacked entries.
- A column flows when its lines, read top to bottom at the line pitch, continue each other: a line flows into the one below when it is a wide line of several words that are mostly letters, the first word of the next line would not have fitted after it within the column's right edge, and the next line neither starts a new entry with a capital letter or a digit after a line that does not end a sentence nor is a short last line.
- A wide line is one whose width, in ems of its own type size, is more than a short phrase takes, so large and small type judge alike and a line that is only a label or a pair of words never counts.
- A line is mostly letters when, apart from spaces, it holds little but letters beyond the punctuation and the odd digit that a sentence carries, so a line of figures, codes, or leader dots never counts.
- A column needs at least two such line breaks, no more than a third of its line breaks that are neither a flow nor the end of a sentence, and no more than half that end a sentence, so a column of descriptions that each end with a period stays a table.
- A column of stacked entries is one with at least two line breaks that are neither a flow nor a sentence end and that is not a column of figures, so a column of names, labels, or lower case phrases keeps its grid a table.
- A column of figures is one whose characters are at least half digits, and a grid of prose has at most one, the margin of line numbers.
- A grid of prose also needs a third of its rows to hold a line in every column that is not figures, so wrapped lines that sit beside a single row of labels stay a table.
- Line numbers beside prose stay text, in a block of their own that reads before the lines they number.
- A line that fits inside one column belongs to the cell above it when its first word would not have fit after that cell's last line within the column's reach, and the reach of a column comes from the rows around it.
- A line under the widest cell of its column counts as a wrapped part only when it sits closer below that cell than the rows sit to each other.
- Rows sit apart by the median pitch of rows that follow each other directly, and a line counts as closer when its pitch falls short of it by a clear fraction of the font size.
- A line between rows that is not a wrapped part becomes a row of its own with one filled cell, and such a line after the last row stays text.
- A justified line that a gap splits into fragments joins again when the entries around it cross that gap with one line of text.
- A first row whose cells are fused into one line is split at the gaps the following rows show, and the same split mends a later row whose cells fuse.
- A line is cut in one pass over its words and the columns it crosses, however many cells fused into it.
- A cut or a join that no table keeps is undone, so text that is not a table reads as it was set.
- A grid of two columns is a table only when its rows are uneven and its columns are set apart or one is short, and a column of list markers never makes one.
- A run of lines that reads as columns and is not a table comes out row by row where its entries line up, and column by column where they do not.
- A table of contents, with titles and page numbers set apart, and a list of short labels with values become tables, since their entries line up as cells.
- The first row of an unruled table is its header, as in a ruled one.
- Lines above the first row of an unruled table that fit its columns join it as header rows, judged by the columns the rows below establish and not by the line builder's gaps.
- A header line is cut where two words are set apart by more than a half of its size, or by more than a third where they lie in different columns, which is wider than any ordinary space, and cells that fall in one column join again.
- A header cell wider than one column is kept whole in the first column it covers and leaves the others empty.
- A header row needs words in at least two columns and half of all columns, or in all columns when only two have words and neither spans columns, unless a header row already sits below it.
- Header lines that overlap in height, as centered cells do, make one row, and a lone line above a row at a wider pitch than a wrapped line is a row of its own.
- A header line may sit as far above the row below it as the rows of the table sit apart, and must be no larger than the rows, so a caption, a title, or a running header stays text.
- Lines join one header row only when their sizes agree, and a wrapped line set bolder than the line it wraps under is a heading and stays outside, so a heading between a row and a table does not become a header cell.
- A header cell that reads as prose is not a header: a line of several words that runs on into the line below it in the same column of the rows, as a column of a page does, stays text.
- A header cell that reads as data is not a header: two numbers in one cell, or a row of numbers set over numbers in the same columns, is a row of the table or of a table next to it.
- Header rows are looked for above runs that are tables, and above runs that are short of rows only when one header row, set over every column, makes them a table, so a run with enough rows that is not a table stays text whatever is set over it.
- No header rows are looked for above a run whose cells carry a sentence on from one row into the next within a column, as prose cut into rows does, so a list of references set in columns keeps its first entry as a row and a table whose cells each end within their row keeps its header.
- Looking for header rows costs a fixed number of lines for each run, whatever the page holds.

## Open

- A two column index of short entries with page numbers, and a few lines of footnotes next to a margin of line numbers, still read as tables because their runs hold too few flowing lines or none.
- Prose in a script written without spaces never flows, so columns of it still read as tables.
