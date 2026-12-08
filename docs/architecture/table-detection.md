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
- Consecutive row candidates form a table when at least three of them share column edges, a column being a band of the page that every cell of those rows fits inside and that no cell crosses.
- Rows join while each next baseline lies within two and a half times the font size below the one above, so a table ends where a paragraph or a heading begins.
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
- A line that fits inside one column and sits within the line pitch is a wrapped part of the cell above it only when its first word would not have fit after that cell's last line within the column's right edge.
- The column's right edge for that test comes from the other rows, so a line under the widest cell of its column is a wrapped part only when it sits closer below that cell than the rows sit to each other.
- Rows sit apart by the median pitch of rows that follow each other directly, and a line counts as closer when its pitch falls short of it by a clear fraction of the font size.
- A wrapped line is never wider than the column's right edge from the other rows.
- A line between rows that is not a wrapped part becomes a row of its own with one filled cell, and such a line after the last row stays text.
- In a table whose rows sit as close as the lines in a cell, a wrapped cell that is the widest of its column loses its wrapped line to the text, which keeps a source line under the table out of the cell.
- A table of contents, with titles and page numbers set apart, and a list of short labels with values become tables, since their entries line up as cells.
- The first row of an unruled table is its header, as in a ruled one.

## Open

- A two column index of short entries with page numbers, and a few lines of footnotes next to a margin of line numbers, still read as tables because their runs hold too few flowing lines or none.
- Prose in a script written without spaces never flows, so columns of it still read as tables.
