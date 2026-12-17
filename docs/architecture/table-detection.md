# Tables

Decides how pdfleaf finds a table on a page and what it hands to the Markdown renderer.

## Background

A PDF has no table object, only glyphs and the lines drawn around them, so a table has to be recovered from the page's drawing. Read as plain text, a table's cells run together into lines that mean nothing, which is worse for a reader than a grid.

## Decisions

- A table is found from its ruling lines: the stroked straight segments, the stroked rectangles, and the filled rectangles thin enough to be lines that the page and its forms draw.
- A ruling counts only when it runs within a point of horizontal or vertical on the displayed page and is at least two points long, and curves and filled areas that are not thin are not rulings.
- A filled outline of straight sides whose box is thin is a ruling, so a rule drawn as a bevelled shape counts, and a filled outline with a hole, as a frame drawn in one piece is, gives its long straight edges as rulings.
- A page that draws more segments than pdfleaf collects is read as if it drew none, so a chart or a map never costs table detection time, and its text is still read.
- Collinear rulings that touch or overlap are joined, and rulings that cross or meet within two points of each other form one grid.
- A grid's column edges are the distinct positions of its vertical rulings and its row edges those of its horizontal rulings, and a missing ruling between two cells merges them into one spanning cell.
- A grid becomes a table only when it has at least two rows and two columns, at least two of its cells hold text, and no cell holds more lines than a table cell plausibly does, so a page border or a boxed layout stays text.
- A cell with more lines than a table cell usually holds is accepted when the grid has at least three rows, at least six cells with text, and no more than a third of its text cells that long, and no cell is ever accepted past five times that length.
- A grid whose missing rulings would merge cells into a shape that is not a rectangle is not a table.
- A grid becomes a table only when at least two of its rows are split into two or more cells, so a frame that puts one band over columns, as a slide does, stays text.
- A word belongs to the cell that holds the center of its box, and the glyphs the page sets one after another with less than a word gap between them are one word, so a ruling or an edge that passes between them never cuts it, and words outside every cell stay in the page's text.
- A grid reaches past its outer rulings where the horizontal rulings run beyond the outer verticals, or the verticals beyond the last horizontal, and only over a strip that holds text, so a ruling that overshoots a table over empty space adds nothing.
- The strip a grid reaches over above its top row is cut into cells where a vertical ruling crosses it, and cells it leaves joined across a missing vertical, or down into the first row of the grid where the horizontal ruling is missing, are one spanning cell, as the corner cells beside it are.
- A strip whose joined cell would hold lines further apart than the lines of one wrapped paragraph is read with one cell for each ruling.
- A strip whose joined cell would hold words on one baseline set apart by more than 0.6 of their size, the gap that cuts a header line, is read with one cell for each ruling.
- A grid is not a table when most of its cells that hold text hold glyphs taller than the cell, since staff lines and gauges are not cells.
- A band of a grid whose lines share baselines in every column, in at least three rows with no line of wrapped prose in it, or in two rows when every row has a line that ends in dot leaders, is read as one row for each baseline.
- The first lines of a band are one row while each sits closer to the line above it than the median pitch of the band's lines and than every pitch below it, even when every column holds one, and the first line that does not ends the row.
- A line set alone in its column between two such rows joins the row above it when it sits closer than the rows sit to each other, or when the line above it in that column is so full that its first word would not have fitted after it within the column.
- Two bands that overlap are one column only when a line that continues an entry sits in one and the head of that entry in the other, or a lone page-number line indented from the heads opens the column, and no row holds a cell in each.
- Rows of a table that hold no text and follow each other are one row, so a blank form keeps its look without its length.
- A column that holds no text in any row is dropped, and a cell that spanned it keeps only the columns that remain.
- A grid of more than ten thousand cells is not read as a table.
- Table detection on a page stops once it has tested more glyphs against grids than pdfleaf allows, keeping the tables found so far.
- Only text that reads left to right on the displayed page is put in tables.
- A table takes part in reading order as one unit with the box of its grid.
- A cell's lines join with a space, a word hyphenated across them joined without the hyphen.
- A table with no spanning cell renders as a GitHub table whose first row is the header.
- A table with a cell that spans rows or columns renders as an HTML table, with `rowspan` and `colspan` on each spanning cell and no element for the grid cells it covers.
- The first row of an HTML table is its header, as `th` cells in a plain `tr`, and every other cell is a `td`.
- A grid cell that no cell holds in an HTML table is an empty cell.
- A cell span that runs past the grid stops at the grid's edge, and a cell that starts outside the grid is left out, in a GitHub table as in an HTML table.
- A cell that meets a grid slot another cell holds adds its lines to that cell, in a GitHub table as in an HTML table.
- A footnote mark in an HTML table cell is `<sup><a href="#note-n">n</a></sup>`.
- A link in an HTML table cell is an anchor only when its address has a scheme a link may lead through, and is plain text otherwise.
- Each cell of an HTML table keeps its links as anchors and its raised and lowered text as `sup` and `sub`, with its text escaped for HTML and no blank line anywhere in the table.
- The form of a table is chosen for each table as it is written.

- A ruled or shaded grid whose cells are panels is not a table: each panel is read as its own text, row by row and left to right, and takes part in reading order as one unit with the box of its grid, so the heading of a panel stays a heading.
- A grid whose every cell in the top row, or in the first column, is one short line is a table, for a header names its columns or rows from outside the cells, however much prose the other cells hold.
- Otherwise a grid is panels when most of its cells that hold text are headed, each with a first line set larger or bolder than the lines under it that read as words, so a table of prose cells without a header stays a table, as wrapping alone makes no panels.
- A grid of a single row has no rows to pair, so most of its cells wrapping into paragraphs is enough there, as in a boxed article of two columns.

- A filled upright rectangle that is not thin and not white is a shade, and a page that draws more shades than pdfleaf collects has none.
- Shades that tile a region without a hole, at least four of them in at least two rows and two columns whose edges meet, give the edges of their cells as the rulings of a shaded grid.
- Cells whose shared edges differ by less than the two points that join rulings count as sharing them, and a lone box, two boxes, a box with an accent bar, a backdrop, and a highlight are no grid.
- A page with a shaded grid is read twice, with and without its edges as rulings, and the grid counts only when the second reading keeps every table of the first, so shading adds tables to what the rulings and the text give and never replaces one.
- Three or more shades of one width that stack without overlapping and repeat a color, as the shaded rows of a zebra table do, are bands, and the segments of a bar in different colors are not.
- An aligned table that lies within the width of bands takes its rows from them: the lines in one band, or in one gap between two, are one row, and its columns stay those the text gave.
- A table is not read again from bands when a line crosses the edge of a band, when a row of it sits partly over the bands, when it has spanning cells, or when a band would join rows that each hold an entry, since only a row that leaves a column empty continues the row above it.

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
- Line numbers beside prose are left out before tables are detected, so a grid of prose never counts them.
- A line that fits inside one column belongs to the cell above it when its first word would not have fit after that cell's last line within the column's reach, and the reach of a column comes from the rows around it.
- A line under the widest cell of its column counts as a wrapped part only when it sits closer below that cell than the rows sit to each other.
- Rows sit apart by the median pitch of rows that follow each other directly, and a line counts as closer when its pitch falls short of it by a clear fraction of the font size.
- A line between rows that is not a wrapped part becomes a row of its own with one filled cell, and such a line after the last row stays text.
- A justified line that a gap splits into fragments joins again when the entries around it cross that gap with one line of text.
- A first row whose cells are fused into one line is split at the gaps the following rows show, and the same split mends a later row whose cells fuse.
- A line mended into a row by the words at the column edges is kept only when the pieces that land in a column of figures, one whose recent cells hold a number more often than not, include a number and hold nothing else but numbers or single words, so a paragraph line cut at those edges stays a paragraph and a real fused row such as `Shipping | 1 | included` stays a row.
- A line is cut in one pass over its words and the columns it crosses, however many cells fused into it.
- A run is read again with the lines cut at a gap that a later row shows between two cells in one column, when every line of the run across that gap has a word starting at the right edge of that gap, since a justified line has no such shared edge.
- A cut or a join that no table keeps is undone, so text that is not a table reads as it was set.
- A grid of two columns is a table only when its rows are uneven and its columns are set apart or one is short, and a column of list markers never makes one.
- A grid whose every cell starts with a list marker of one lane that is not a bare number, with values that count on by one in row-major order across at least three cells, is an enumeration and not a table, so choices set in rows stay lines.
- Such a grid may hold a run of three or more cells in one lane after a run in another, each run beginning at the start of a row and in a lane the runs before it did not use, so the choices of several questions set one under the other stay lines.
- A leading row of one unmarked cell above such a grid is a stem and stays out of it.
- A grid of at least two rows and two columns with no empty cell, whose every cell is a number of up to three digits and a space and then text with a letter in it, is an enumeration and not a table when the numbers count on from one by one in row-major order across every cell and no text repeats.
- A grid with data in the cells beside its markers, or with markers that do not count on across the rows, stays a table.
- A run of lines that reads as columns and is not a table comes out row by row where its entries line up, and column by column where they do not.
- A list of short labels with values becomes a table, since its entries line up as cells.
- A table of contents is not a table: rows whose last column holds a page number in each row that has one, at least three of them, never run back among arabic or among roman numbers, and rise by more than a page between at least half of the entries, with a title in each row, are read as one line per row, the title and its page number joined, so each entry reads and numbers as the list item or the line it is.
- A grid whose every column is mostly entries of a term and its page numbers, at least three in each, an entry being its first line with the lines that wrap it, is an index and not a table, read down each column from the left, with an entry's wrapped lines kept in it and the lines that follow a column past the grid kept in that column.
- The entries of an index are the items of one nested Markdown list, so a main entry and its subentries share one form.
- The level of an index line is the rank of its left edge among the distinct left edges of its column, so the indent step comes from the column.
- A line that sits right of the head of the entry above it continues that entry when the line above does not end in a page reference and the line is a page reference alone or the line above is full before its first word, and otherwise starts an entry at its level.
- The first line of a column continues the last entry of the column before it by the same rule.
- A subentry nests one level under the entry above it, and never more than one level deeper than that entry.
- A main entry with no page numbers, such as a term that only its subentries give pages for, is an entry like any other.
- A grid is an index only when its first row is not a header of non-reference cells flush with the left edge of every column and at least four in five consecutive entry heads, read down each column from the left, do not fall back in the alphabet.
- An entry without page numbers counts against a column of an index only at the left edge of the column, so subentries of any form never do.
- The levels before the first entry at the left edge of an index are lowered by the shallowest of them, so a page that opens with the end of an entry from the page before reads as a flat list.
- A page number takes n, f or ff only as its last letters.
- A line that ends in a page number set apart by leader dots or by a gap at least twice the widest other gap between words of its line is not a heading.
- The first row of an unruled table is its header, as in a ruled one.
- Lines above the first row of an unruled table that fit its columns join it as header rows, judged by the columns the rows below establish and not by the line builder's gaps.
- A header line is cut where two words are set apart by more than a half of its size, or by more than a third where they lie in different columns, which is wider than any ordinary space, and cells that fall in one column join again.
- A header cell wider than one column is kept whole in the first column it covers and leaves the others empty.
- A header cell spans the columns whose centers it covers when its neighbors on the right in its row are empty and the row below holds cells in at least two of those columns, and a header with no such cell takes no spans.
- A header cell that covers one column spans the widest run of two or more adjacent columns, with no other cell above it in its row, whose cells below it are all filled and whose center lies within a tenth of the cell's size of its own.
- A header cell spans the header rows below it whose slots under it are empty.
- A header line that sits wholly in the gutter between two columns goes to the nearer of them, unless another line on its baseline goes there too.
- A row above the header of two or more lines, each in a gutter and centered over its own run of two or more filled cells of the header row, short of all columns, is a row of group titles, and the header row under it joins the header.
- A group title spans exactly the run it was taken in for.
- A header line centered over a run of filled cells in the row under it covers that run when a header row has to reach across the columns, unless a line one line pitch above it sits on the same center, as a wrapped title's first line does.
- A centered run may end at the column a header cell sits in as well as start there.
- A header cell and the one under it in the same column are one cell when each holds the center of the other and the second sits at the pitch of a wrapped line, unless every cell of the row would join the row above.
- The header rows that take spans are the leading rows of the grown header that leave a column empty, and the row after them.
- Lines that stack within the extent of one line above them in a header are one cell with it, and a column edge never cuts them.
- A header row needs words in at least two columns and half of all columns, or in all columns when only two have words and neither spans columns, unless a header row already sits below it.
- The leading rows of an unruled table that hold no number are one row when each of them after the first holds cells only in columns the row above it holds, in fewer of them, each sitting under the cell above it, in a column whose cells below the header rows all hold a number, so a line of text under a heading in a column of figures is the heading's continuation and one in a column of words is a row.
- Header lines that overlap in height, as centered cells do, make one row, and a lone line above a row at a wider pitch than a wrapped line is a row of its own.
- A header line may sit as far above the row below it as the rows of the table sit apart, and must be no larger than the rows, so a caption, a title, or a running header stays text.
- Lines join one header row only when their sizes agree, and a wrapped line set bolder than the line it wraps under is a heading and stays outside, so a heading between a row and a table does not become a header cell.
- A header cell that reads as prose is not a header: a line of several words that runs on into the line below it in the same column of the rows, as a column of a page does, stays text.
- A header cell that reads as data is not a header: two numbers in one cell, or a row of numbers set over numbers in the same columns, is a row of the table or of a table next to it.
- A column holds figures for a wrapped header when every non-empty cell below the header rows holds a number or is one word without a digit, and its numbers outnumber the distinct words, so a placeholder such as `n/a` or a repeated `-` does not keep the header from joining.
- A wrapped header line also joins over columns of words when it holds a cell under every column of figures, at least one column holds figures, and the rows below the leading rows that hold no number outnumber those rows, so a row that leaves a column of figures empty, as a data row with a missing value does, stays a row, and a table of glyphs with one figure at its foot has no header.
- A line is never joined into the header when a row of the same shape, with the same cells filled and empty and no number, comes again in the body, since a header continuation is unique to the head of the table and a repeated one is a section row.
- Header rows are looked for above runs that are tables, and above runs that are short of rows only when one header row, set over every column, makes them a table, so a run with enough rows that is not a table stays text whatever is set over it.
- No header rows are looked for above a run whose cells carry a sentence on from one row into the next within a column, as prose cut into rows does, so a list of references set in columns keeps its first entry as a row and a table whose cells each end within their row keeps its header.
- Looking for header rows costs a fixed number of lines for each run, whatever the page holds.

- On a page with no prose in another face, a block of monospace lines laid one under the other has a column channel wherever two or more grid cells in a row are blank on every row of the block, and one blank cell is a word space and never a channel.
- Such a block is an unruled table when its channels cut at least three of its rows into two or more cells and cut every row between its first and its last cut row, and the rows that no channel cuts at either end are a title and a note and stay text.
- A row between the cut rows that no channel cuts is kept only as a wrapped cell, whose words lie inside one column's extent under a cell of the row above in that column.
- A row after the last cut row that no channel cuts is kept as a wrapped cell when it passes the same test as one between the cut rows and its first word would not have fitted after the cell's last line within the column's extent end, so the last line of a wrapped cell stays in its row and a note at the left edge of the table, across its columns, or one that would have fitted on the line above stays text.
- A wrapped cell is cut as a piece trimmed to its own ink, as is the first piece of any cut line, so the unruled-table rules judge its wrap by where its words stand and not by the blank cells before them.
- A block with a semicolon, a brace, or a backtick, or with a column whose cells open with the same sign, such as an equals sign, a colon, or a comment mark, on every row, is code and not a table, and a doubled sign such as `--` counts as a comment mark when more follows it in its cell, so a column of `-5` or of a lone `-` or `--` is still a table.
- A block that holds such a code column is a listing, so its lines are marked as code and the listing pass keeps them as a fenced block without the tests of symbols, indentation, and prose.
- A row whose cells are made only of dashes, equals signs, or underscores is a rule, which takes no part in the channels or the count of rows and is dropped from the table.
- A block ends where the step to the next row passes two of its own usual steps, the median of the typed rows it sits among, and the slack of the grid.
- The lines of such a block are cut at its channels and read by the rules of unruled tables, a cell of figures taking the width of its column on the grid, and a line that no table takes in is whole again unless the block is columns of prose.
- A column of a block reads as prose when it has more lines than a table has rows and flows by the rule of a column of prose, the lines the block holds above and below its cut rows counting when they sit inside the column.
- A column of three lines or fewer has no flow to judge, so it reads as prose when every line above its last is a run of words, fails when a line of it opens with a comment mark or another sign that opens the tail of code, and is no evidence otherwise.
- A block is columns of prose when at least two columns hold lines, at least one reads as prose, and none fails.
- The lines of columns of prose stay cut at the channels, so each column reads as text of its own and reading order takes them one after the other.

- Horizontal rulings alone frame a table when two or more of them have the same extent, since a single rule under a heading, over footnotes, or at the edge of a page proves nothing.
- The text between the rules of a frame is cut into columns at the gaps that no line crosses, and a gap counts when it is wider than most of an em of the frame's own type size.
- A frame whose rules set three or more bands of text apart reads each band as a row, so a cell that wraps inside its band stays in it, and this is read before the aligned rows of unruled text.
- A frame with fewer bands reads its rows from the text, a line starting a row when it sits further below the line above it than a wrapped line does, and this is read only after the aligned rows, from the lines they leave.
- A frame of two rules only is a table when its first row is set apart by a type style that no other line has, so a block of labels and values in one style stays text.
- A frame holds no table when text crosses one of its rules, when a band taller than a line holds no text, when its type sizes differ by more than a quarter, when the pitch between rows is wider than the lines of a row and its air allow, or when fewer than half of its cells hold text.
- A frame is no table when two or more of its cells in a third of its rows, and at least three rows, hold a line of several words, since that is columns of prose.
- A frame whose bands are three or more reaches one band beyond its outer rules for a row that fits its columns in the same way, and a frame that already holds another table is left alone.
- Frames are read only when a page draws few horizontal rules, and at most a fixed number of them, so the cost stays in step with the lines.

## Open

- A row of text with a missing value under a header cell, in a column of figures, as `Total` and `n/a` under `Year`, `Q1` and `Q2`, still reads as the rest of the header.
- A first body row of placeholders under an empty first cell, as `pending`, `n/a` and `-`, joins a wrapped header the same way a units row such as `USD`, `pct` and `USD` does, since the layout of the two is the same.
- A header that wraps over lines that hold a number, or that sits at the pitch of the rows of a ruled band, still reads as one row for each line.
- A line that spans columns under a wrapped header, as a caption over three columns does, stays a row of its own.
- A column of an index page that holds fewer than three entries, as the short last column of an index, still reads as text.
- The tail of a wrapped entry alone on a page, with no entry beside it, reads as text.
- A column of typed prose beside a column that does not flow, as labels do, still interleaves line by line.
- A column of comments on a page that has prose in another font is not marked, so the listing pass still judges it by its symbols and indentation.
- A column of one or two lines beside a long column of typed prose is not cut, since a block needs three cut rows, so it still interleaves.
- A table shaded in alternate cells, or one whose shading covers a strip of it, gives no grid, since the unshaded cells have no edge, and its columns come from the text alone.
- Shading drawn as an image, or as shapes of no opacity, shows no cells.
- A frame whose rows each need two cells of text would drop forms with a column left blank to fill in, so a frame still needs only half of its cells held, and a column of free text beside labels that sit on every other row, answers alternating in two languages, still reads as a table.
- A ruled grid whose cells make a sentence run across an edge, as a line of a form does across its check boxes, still reads as a table, with its words whole.
- An index set in one column of a page, with no grid beside it, reads as paragraphs without its levels.
- Prose in a script written without spaces never flows, so columns of it still read as tables.
- Choices marked with bare numbers that do not start at one, that repeat a text, or that leave a cell empty still read as a table.
