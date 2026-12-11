# Figure text

Decides which text of a page is read as the labels of a chart or a diagram, and where it comes out.

## Background

The axis ticks, legend entries, and data labels of a chart sit scattered about the shapes they label. Read as body text they land between the lines of the paragraphs around the chart, or fall into a table that is not there.

## Decisions

- `text` keeps the box of every path it paints, one for each subpath, and of every image it places, with a kind: straight when the segments are axis parallel and the path is stroked or thin, solid when it is filled and not thin, bent when it has a curve or a slanted segment, and image.
- A fill in the paper color, and a filled box that a shaded grid or a stack of shaded rows takes as a cell, is no drawing, and a page keeps a bounded number of drawings.
- A figure is a cluster of drawings that overlap, with short lines of text inside or beside it, that sit scattered about it.
- Drawings are clustered by overlap in one sweep along x, taken in order of their left edge, where a cluster whose right edge lies left of the next drawing is closed and a drawing is compared only with the clusters still open.
- At most a fixed number of clusters stay open and the oldest is closed when one more opens, which only a page built to be hostile reaches.
- The page is its displayed crop box, and backdrops and layouts are judged against it and not against the box of the text of the page, which a chart on a page of little text covers.
- A filled or image drawing that covers more than half of the page, or is as wide as the page and no more than four line heights tall, or as tall as the page and no more than four line heights wide, is a backdrop and joins no cluster, and a cluster that covers more than half of the page is a layout of the page and not a figure.
- A line height is the median size of the lines of the page.
- A cluster counts as a figure only with at least three solid, bent, or image drawings, or with a bent drawing and one more drawing that is not straight, or with a bent drawing and at least two straight ones, as a curve between two axes.
- The solid, bent, and image drawings of a cluster must not all share one row or all share one column, since a strip of boxes is the header of a table and not a chart.
- A bent drawing with at least three slanted segments on one open subpath is a curve, and a cluster with a curve is not a strip, so a chart of several lines or areas over one x range is a figure.
- A subpath counts its slants only when it is open, with an end that does not meet its start, or when it is closed with more sides than a polygon of a marker has and is not convex, so a triangle, a diamond, an arrowhead, a rounded box, or a circle drawn as a polygon never counts and the closed outline of an area, whose top edge rises and falls, does.
- A path is not a curve when its box overlaps a line of text horizontally and stays inside that line's rect grown by half its size, as the radical of a formula does, since it belongs to the text and not to a series.
- A line is a label when it is at most four words, or when every word is a number, and a line that starts with a list marker is never a label.
- Words are counted by whitespace, and a run of characters of a script written with no spaces counts one word for every two characters.
- A label is taken when the gap between its box and the box of the cluster is at most three of its line heights, and a line of more words is taken only when its center lies inside the box of the cluster.
- The reach of three line heights is a constant and not the line pitch of the labels, since a lone tick or a legend entry has no pitch to measure.
- A line of more words that sits within reach of a cluster, on the row of a label the figure takes and between two of that row, is a run of labels set close and is taken with them.
- A cluster whose box is smaller than three line heights each way is a form control or an icon and not a figure.
- The lines of the largest size of a figure, no numbers, that exceed every other line of it by more than a rounding epsilon are its titles, and each is left out of the block and read as any block, so heading detection applies to it.
- A line of the largest size is a label and not a title when some drawing of its cluster, of any kind and stroked boxes too, takes in at least half of the line's width and half of its height, with its center inside, and takes in no other line of the cluster, so node names, the center word of a donut or a pie, and big values over bars stay in the figure, and the title of a panel, which its backdrop holds with other labels, stays a title.
- Image drawings of a cluster whose facing edges meet within a point of each other, measured between the two edges and not along a chain of edges, and overlap along that edge are one drawing for that test, so a chart background cut into tiles is one box and a title alone in one tile is a title.
- Vector shapes are never merged for that test, since adjacent nodes can be separate, and images that overlap without meeting edge to edge are left apart.
- Lines of the largest size that stack directly, one line pitch apart and overlapping across, are one wrapped run that shares one fate, found for every pair of the tier and not only for neighbours in baseline order, so two titles side by side that wrap onto two lines each are two runs, and when one line of a run is a label the whole run is.
- The cost of that test is the figural drawings of a cluster times the lines of the cluster, to count what each holds once, and then the same drawings times the lines of its largest tier, and then the pairs of that tier to find its runs, and the drawings and the tier are capped at a fixed number.
- Merging the images costs a sort of their edges and one sweep over them, within the same cap on drawings.
- A figure with titles is split into one panel for each title, and one for the labels above the first, where each panel takes the labels and drawings below its title up to the next title, by the titles' rows and, in one row, by the nearest title across.
- A panel is a figure when it passes the tests of a figure by itself, and its box joins its labels with the drawings that lie wholly below its title, so it reads after its title even where a backdrop covers the title.
- A title that lies inside the box of another cluster than the one that took it is the title of that cluster too.
- A cluster is a figure when it takes at least three labels, fewer lines of more words than labels, and lines that are scattered, in at least two rows and two columns and filling no more than half the cells of the grid they span.
- Rows are lines whose baselines agree, and a column is lines that share a left edge, a right edge, or a center, directly or through other lines.
- Tables found from rulings and from shaded cells take their lines first, then figures, then tables found from aligned text and the ruled tables that need no frame, so a table inside a drawn box stays a table and the lines of a chart are not read as an aligned table.
- The lines of a figure are put in one block, from top to bottom and from left to right along a row, which is flagged as a figure, with the box of the cluster, or of the panel, joined to the boxes of its lines, and the block takes part in reading order as any block does.
- A figure block is written one row to a paragraph with a blank line between rows, which any Markdown reader reads as separate lines and which leaves the escaping of a paragraph as it is.
- A figure block is never a heading, a running header or footer, or the body of a footnote, and it sets no body size.
- A page with too little text of its own to tell a body size ranks its headings against the body size of the other pages when any has one, and otherwise against the median size of the labels of its figures.
- Only upright text that reads left to right is read for figures.
- The text of a figure is kept and never left out.
- A legend is a run of at least two handles, each a filled box or a marker, each between 0.4 and 1.6 line heights tall and between 0.4 and 3 wide, each with a short line that starts within two line heights right of it, that stack in one column at a steady pitch or sit in one row at a steady gap.
- Only filled boxes and markers make a legend, so a list with image bullets and a column of stroked check boxes are none.
- A marker is a bent drawing, such as a dot, a triangle, a diamond, or a cross, whose box is about square and is sized as a box is.
- A handle that sits inside another handle of the same label, as the dot of a radio button does, is not the handle of that label.
- Of two handles of one label with the same box, a filled one is the handle and an edge stroked around it is not, whichever was painted first.
- When several handles reach one label, the one painted last is its handle, since a key is painted over the data points it names.
- A short stroked horizontal line of the width of a box, in the color it is stroked in, is a legend entry like a box, so the key of a line chart is a legend.
- A legend needs at least two distinct inks among its handles, where two inks are distinct when some channel differs by more than the margin that tells shaded cells apart, so a run of filled check boxes or bullet dots in one color is none.
- Up to three short lines that wrap under an entry of a legend at its left edge are part of the entry.
- A legend joins the figure nearest to it within eight line heights, and a cluster that holds nothing but the legend is not that figure.
- The reach of eight line heights is kept, since a reach of six or ten gives the same text on the corpus and the benchmark.
- The lines of a legend are not labels of the figure, are never titles, and come out after the other lines of their figure, one legend after another, from top to bottom and from left to right.
- A legend of a figure split into panels joins the panel whose box is nearest to it.
- A figure with no labels but a legend of at least three entries is kept when its cluster has at least three bent drawings, as a pie with a legend beside it.
- A page tries at most a fixed number of clusters, the ones with the most drawings first, so the cost of finding the lines of each stays near linear.

## Open

- A label beside a figure that sits farther than three line heights from its drawings, such as the names of the bars of a horizontal chart, stays in the text around it.
- A chart drawn as one image with no text of its own has no labels to keep.
- A page keeps at most 4000 drawings and drops the rest, so a figure drawn after the cap has fewer shapes than it has, and a chart that falls wholly past the cap has none, so its labels stay in the text around it.
- A legend whose markers all have one ink and differ only in shape is not found.
- A chart of curves drawn with curve segments only and no slanted line segment is still a strip when they all span the same x range.
- A series that runs along a line of text, such as a line chart whose flat series sits within half a line height of one label, is not counted as a curve.
- A cluster that grows over a cluster that was already closed by the sweep does not take it in.
- A page that is a screenshot of a web or app UI is read as a figure, since its input boxes and buttons are drawings that each hold one line.
- On the page 9 of nlp2004slides, the annotation "1995年11月4日ラビン首相暗殺" inside a graph still becomes a heading, since no drawing holds that line alone. Page 10, of the same shape, comes out as labels.
- Labels of a figure that share a row are written on one line however far apart they sit, so a tick of an axis and the value of a bar at the same height come out together, as "25 23" on 01030000000072 of the benchmark, where the two sit about six font sizes apart.
