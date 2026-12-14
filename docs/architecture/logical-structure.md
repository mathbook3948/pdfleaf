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
- The image block takes the top edge of its box as a box with no height, so it reads before the text that sits under that edge in the order of the largest group of upright text, and after every block when the page has no such text.
- The text a figure paints, such as the labels of a chart, is read as before, as blocks of its own.
- A figure inside a heading or a table is left out, so its image never splits that heading or that table, and a figure inside a paragraph is an image block of its own.
- Content painted by a form XObject keeps the marked-content id around the form for the figure box only, never for tags.
- The tree is read lazily and only for a file with a `/StructTreeRoot`, so an untagged file costs nothing.

## Open

None
