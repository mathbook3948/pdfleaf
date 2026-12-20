# Reading order

Decides the order the text of a page comes out in.

## Background

A PDF draws glyphs in whatever order its producer chose, which is often not the order a person reads them. Columns, sidebars, headers, and rotated captions all have to come out as a reader would read them.

## Decisions

- Order comes from where glyphs sit on the page, never from the order the content stream draws them in.
- Glyphs are grouped by the direction their baseline runs, and each group is laid out in the frame where that direction reads left to right, with the group of the most glyphs first.
- Vertical writing is decided from where the glyphs sit, not from the writing mode of their font, and its columns read right to left.
- Text set at an angle of its own, such as a watermark, is a group of its own and never a heading, a running header, or a footnote.
- Glyphs that redraw earlier ones, as fake bold and drop shadows do, are dropped before anything is grouped, so every later step reads the text once.
- Lines join into blocks by the leading the page itself sets, learned from lines that wrap, rather than by one fixed spacing.
- Blocks are ordered by a recursive XY cut: columns read left to right, and bands read top to bottom.
- Where blocks share baselines across a gap, as a grid of choices does, they read row by row instead of column by column.
- A table, a figure, and a code block each take part in the cut as one unit.
- A region that cannot be cut comes out top to bottom, then left to right.
- Page furniture stays in reading order here, and `page-furniture.md` decides which of it to drop.

## Open

None
