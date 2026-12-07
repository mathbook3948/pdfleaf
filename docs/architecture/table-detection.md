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
- Plain text renders a table one row per line with its cells separated by tabs.

## Open

- Tables drawn without ruling lines, found from the alignment of their text.
