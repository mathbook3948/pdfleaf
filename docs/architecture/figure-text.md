# Figure text

Decides which text of a page is read as the labels of a chart or a diagram, and where it comes out.

## Background

The axis ticks, legend entries, and data labels of a chart sit scattered about the shapes they label. Read as body text they land in the middle of paragraphs or form false tables.

## Decisions

- A figure is a cluster of drawn shapes with short lines of text scattered in or beside it.
- `text` keeps the box of every path it paints and every image it places for this, and never reads image pixels.
- Fills that cover the page or a band of it are backdrops and never make a figure.
- The text of a figure is kept, never left out, and comes out as one block, one row to a paragraph, top to bottom.
- A legend is kept with the figure it belongs to and comes after its other labels.
- A figure block is never a heading, a running header or footer, or the body of a footnote, and sets no body size.
- Figures are found after ruled and shaded tables and before tables of aligned text, so chart labels never form a false table.
- Only upright text that reads left to right is read for figures.
- A page tries a bounded number of clusters, so the cost stays near linear in what it draws.

## Open

None
