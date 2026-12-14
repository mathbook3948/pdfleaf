# Logical structure

Decides how pdfleaf reads the structure tree of a tagged PDF and what the layout takes from it.

## Background

A tagged PDF names the heading and the paragraph of its text in a structure tree, but many files tag badly: a heading as a paragraph, a whole page as one span, or nothing at all. The tree is therefore evidence that sits on top of the layout, never a replacement for it.

## Decisions

- The structure tree is read from the catalog's `/StructTreeRoot` the first time a page is laid out, and never for a file without one.
- The walk starts at the root's `/K` and goes down `/K` as an integer, a marked-content reference dictionary, a structure element, a reference to one, or an array of these.
- The page of a marked-content id is the `/Pg` of its own reference, else of the nearest ancestor element that names one, and an id with no page is dropped.
- A marked-content reference with a `/Stm`, an object reference, and an id that is not a non-negative 32-bit integer are left out.
- An element type is resolved through the root's `/RoleMap` to a standard type in at most 8 steps, and a type that does not reach one has no tag.
- `H` and `H1` to `H6` tag their content as a heading of that number, `P` tags it as a paragraph, and every other standard type tags nothing.
- The inline types such as `Span`, `Link`, and `Quote` take the tag of the element around them, so a heading holding a span is still a heading.
- A paragraph inside a heading is a paragraph, as the nearest tagging element wins.
- Each element reached by reference is read once, which cuts every cycle, and a shared element keeps the page and tag of the first parent that reaches it.
- Elements nested deeper than the page tree limit are not read, and the walk stops after about two million nodes, with every node counted as work.
- A kid held directly in an array or dictionary is read in place and never copied, so each item of a nested direct value costs one unit once, and a reference is queued to be read when its turn comes.
- The table kept in memory holds one small entry per tagged marked-content id, so its size follows the number of tags.
- The interpreter tracks the id of the innermost open marked-content sequence that has one, through `BDC` with an inline dictionary or a name in the `/Properties` resources, and a sequence with none keeps the id around it.
- A form XObject and an annotation appearance start with no id, and the id around the form comes back after it.
- Each glyph carries the tag of its id, and a line carries the tag its glyphs with ink share, or none when they differ.
- A block is a heading by its tags only when every line of it that is not an annotation is tagged as a heading, so the tags never join or split blocks.
- A tagged heading must also be at the body size or larger, pass the checks that rule out a caption, a bullet, a block of numbers, and a block with hardly any letters, and not end as a statement longer than one short sentence, with no limit of its own on lines or characters.
- A tagged block ranks as the size or bold style it already has, and a tagged block with neither takes the level of the larger or bold headings that carry the same heading number, or sits below every other style by its number when no such heading exists.
- A paragraph tag never vetoes a heading that size or boldness sets apart.
- A `Figure` element, resolved through the `/RoleMap`, that has alternative text becomes an image block `![alt]()` with no address, and one with none, or with text that is empty after it is set on one line, becomes nothing.
- The alternative text is the `/Alt` of the element, else its `/ActualText`, decoded as a PDF text string in PDFDocEncoding, UTF-16 with a byte order mark, or UTF-8 with its mark.
- The text is set on one line by turning every run of white space and control characters into one space and trimming the ends, and the escaper of the page text escapes it for image text, so it is never cut short.
- An `/Alt` or `/ActualText` that is an indirect object shared by several figures is read for the first figure only, so a repeated reference cannot repeat a long text.
- A figure is shown on the page of the first marked-content reference that reaches it, else on the page of the element, and the references it holds on other pages count for nothing.
- The place of a figure is the union of the boxes of what its marked-content ids paint on that page, which are placed images, painted paths, and glyphs, form XObjects drawn inside its sequence included, else the box of the `/BBox` in its `/A` attribute when that is a rectangle with area, else the figure is left out.
- A figure whose box lies wholly outside the displayed page is left out.
- The image block takes the top edge of its box as a box with no height, and it is placed into the finished reading order of the text and never takes part in ordering it, so an image never moves a block of text.
- An image goes after the last block that holds both its left edge and its top, else before the first block of the finished order that overlaps its columns and starts at or below its top, else after the last block that overlaps its columns, else at the end.
- Images are placed only among the upright blocks that read left to right, so on a page with no such text, such as one turned a quarter, every image goes after all the blocks.
- The placement walks the images by their tops with one segment tree over the x edges of the blocks, to find the blocks that hold an image's left edge and top, and one over the x edges of the images, to seat each image at the first block in its band, so each costs a logarithm of the blocks and images.
- The text a figure paints, such as the labels of a chart, is replaced by its image, and its glyphs still count toward the box of the figure.
- A figure that reaches an annotation through an object reference, an `OBJR` entry whose `/Obj` is a stamp or other annotation, adds the `/Rect` of that annotation to its box, mapped through the crop box and the rotation like a `/BBox`.
- An object reference counts only when `/Obj` is a dictionary that is an annotation by its `/Type`, if it has one, and its `/Subtype`, whose `/Rect` has area, and whose flags do not hide it or keep it from view.
- The page of an annotation is the `/Pg` of the object reference, else the `/P` of the annotation, else the page of the element, and a figure that holds marked content is shown on the page of that content, so its annotations on other pages count for nothing.
- The appearance text of an annotation a figure reaches is replaced by the image and counts toward the box of the figure, and an annotation reached from an element that is not a figure, or from a figure that is left out, changes nothing.
- A figure whose annotation sits in a layer that is off still takes the `/Rect` for its box, as the layer is read from the page and not from the structure tree.
- A figure inside a heading or a table is left out, so its image never splits that heading or that table, and a figure inside a paragraph is an image block of its own.
- Content painted by a form XObject keeps the marked-content id around the form for the figure box only, never for tags.
- A `Table` element numbers its `TR` rows in the order the walk reaches them, through `THead`, `TBody`, and `TFoot`, and a `TH` or `TD` in a row takes the sum of the column spans of the cells before it as its column, so a cell is marked as table, row, column, and the spans it names.
- A span is read only from an `/A` that is one attribute dictionary or an array of them, as the integers `ColSpan` and `RowSpan`, and any other value, or an integer below one, counts as one.
- Everything inside a cell, a paragraph and a table nested in it included, belongs to the cell, and a `TD` outside a row or a `TR` outside a table is no cell.
- A table with a heading element in one of its cells is a layout and keeps the tags its content would have without it, since a heading tag is evidence the table would otherwise hide.
- A line holds the cell its glyphs with ink share, and a line with glyphs of two cells of one table is marked as mixing that table, so the layout can tell a spoiled table from a missing one.
- A tagged table is read after every geometric reader had its turn, and only from the blocks of a page, so a table that a ruled, aligned, or fixed-width reader took is never read again.
- A table is read from its tags only when every block that holds a line of it holds lines of it only, a block of a listing, a figure, or turned text is none of them, and the page holds as many lines of it as the blocks do.
- A tagged table needs at least two rows of at least two cells among the cells present, and the cells of one row stand left to right in column order, or all right to left, with each row that holds a one row cell lower on the page than the row before.
- A table whose every cell opens like a list item, with a marker or a bare number before words, is a grid of choices and is left to the list reading.
- Cells that share no vertical line in a column are read by where they stand instead, when the table has no spans, as a header row that lacks the cell over its first column is, and only when every stretch of the page holds cells of at least two rows and no row holds two cells of one stretch.
- A row or a column no cell of the page fills is left out, and a span covers the rows and columns that remain under it, since a table spread over pages names rows and columns the page does not show.
- Spans may cover no more slots than there are cells, and a grid with more empty slots than filled ones is not read from tags, so a hostile span or one huge row over many tiny ones costs no more than the cells it holds.
- A cell that spans leaves the slots it covers empty, since a GitHub table cannot span, and a cell under a row span moves across the slots above it that a span covers.
- The first row of a tagged table is its header row whether it holds `TH` cells or not, as with every other table, so `THead` and `TH` are not kept apart from the body.
- A table that fails any of these stays text as it would without tags.
- The tree is read lazily and only for a file with a `/StructTreeRoot`, so an untagged file costs nothing.

## Open

None
