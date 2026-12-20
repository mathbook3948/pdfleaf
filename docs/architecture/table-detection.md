# Tables

Decides how pdfleaf finds a table on a page and what it hands to the Markdown renderer.

## Background

A PDF has no table object, only glyphs and the lines drawn around them, so a table has to be recovered from the page's drawing. Read as plain text, a table loses which value belongs to which row and column.

## Decisions

- Tables are found in a fixed order of evidence: ruled grids first, then grids of shaded cells, then figures, then frames of horizontal rules, then text aligned in columns, and each takes the lines the ones before it left.
- A grid needs at least two rows and two columns with text, so a lone box or a frame around a paragraph is not a table.
- A grid whose cells are panels of prose, each with a heading of its own, is read as separate blocks, not as a table.
- Text aligned in columns is a table only when its cells are short or hold figures, so columns of prose stay prose.
- A table of contents and an index are not tables: an index becomes a nested list.
- A word belongs to the cell that holds the center of its box.
- The first row of every table is its header row.
- Rows and columns that hold no text in any cell are dropped.
- A cut or a join that no table keeps is undone, so text that is not a table reads as it was set.
- Only text that reads left to right on the displayed page is put in tables.
- A page that draws more rulings or shades than pdfleaf collects is read as if it drew none, so a chart or a map never costs table detection time.
- Table detection on a page has a budget of work and keeps the tables found when it runs out.
- `markdown-output.md` decides how a table is written.

## Open

None
