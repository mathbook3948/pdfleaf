# Logical structure

Decides how pdfleaf reads the structure tree of a tagged PDF and what the layout takes from it.

## Background

A tagged PDF names the heading and the paragraph of its text in a structure tree, but many files tag badly: a heading as a paragraph, a whole page as one span, or nothing at all. The tree is therefore evidence that sits on top of the layout, never a replacement for it.

## Decisions

- The tree is read lazily and only for a file with a `/StructTreeRoot`, so an untagged file costs nothing.
- Element types resolve through the `/RoleMap` to standard types, and only headings, paragraphs, figures, and tables are used.
- A tagged heading still has to pass the checks that rule out a caption, a bullet, or a sentence, and a paragraph tag never vetoes a heading that size or boldness sets apart.
- A tagged heading ranks by the size or bold style it already has, and one with neither ranks by its section number.
- A `Figure` with alternative text becomes an image block `![alt]()` in its place on the page, replacing the text it paints.
- A tagged table is read only after every geometric reader had its turn, and only where its tags agree with the blocks of the page.
- A tag that does not hold up against the page is ignored, and the page reads as it would without tags.
- The walk reads each element once and stops at a node budget, so a cyclic or huge tree stays bounded.

## Open

None
