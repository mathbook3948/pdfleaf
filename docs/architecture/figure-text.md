# Figure text

Decides which text of a page is read as the labels of a chart or a diagram, and where it comes out.

## Background

The axis ticks, legend entries, and data labels of a chart sit scattered about the shapes they label. Read as body text they land between the lines of the paragraphs around the chart, or fall into a table that is not there.

## Decisions

- `text` keeps the box of every path it paints, one for each subpath, and of every image it places, with a kind: straight when the segments are axis parallel and the path is stroked or thin, solid when it is filled and not thin, bent when it has a curve or a slanted segment, and image.
- A fill in the paper color, and a filled box that a shaded grid or a stack of shaded rows takes as a cell, is no drawing, and a page keeps a bounded number of drawings.
- A figure is a cluster of drawings that overlap, with short lines of text inside or beside it, that sit scattered about it.
- Drawings are clustered by overlap in one sweep, and a drawing is compared with a bounded number of clusters that are still open, so the cost stays near linear.
- A drawing that covers more than half of the box of the text of the page is a backdrop and joins no cluster, and a cluster that covers more than half of it is a layout of the page and not a figure.
- A cluster counts as a figure only with at least three solid, bent, or image drawings, or with a bent drawing and one more drawing that is not straight, or with a bent drawing and at least two straight ones, as a curve between two axes.
- The solid, bent, and image drawings of a cluster must not all share one row or all share one column, since a strip of boxes is the header of a table and not a chart.
- A line is a label when it is at most four words, or when every word is a number, and a label is taken when its center lies within three line heights of the box of the cluster, and a line of more words is taken only when its center lies inside the box.
- A cluster is a figure when it takes at least three labels, fewer lines of more words than labels, and lines that are scattered, in at least two rows and two columns and filling no more than half the cells of the grid they span.
- Rows are lines whose baselines agree, and a column is lines that share a left edge, a right edge, or a center, directly or through other lines.
- Tables found from rulings, from shaded cells, and from aligned text take their lines first, so a table inside a drawn box stays a table.
- The lines of a figure are put in one block, from top to bottom and from left to right along a row, which is flagged as a figure, with the box of the cluster joined to the boxes of its lines, and the block takes part in reading order as any block does.
- A figure block is never a heading, a running header or footer, or the body of a footnote, and it sets no body size.
- Only upright text that reads left to right is read for figures.
- The text of a figure is kept and never left out.
- A page tries at most a fixed number of clusters, the ones with the most drawings first, so the cost of finding the lines of each stays near linear.

## Open

- A label beside a figure that sits farther than three line heights from its drawings, such as the names of the bars of a horizontal chart, stays in the text around it.
- A chart drawn as one image with no text of its own has no labels to keep.
