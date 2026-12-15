# Document outline

Decides how pdfleaf reads the bookmarks of a PDF and what the layout takes from them.

## Background

Many untagged PDFs, such as those from LaTeX with hyperref or from Word, carry bookmarks whose titles are the section headings, including headings set at body size in italic or small caps that no size or weight rule finds. The outline is therefore evidence for headings that sits on top of the layout, as the structure tree is, and never a replacement for it.

## Decisions

- The outline is read from the catalog's `/Outlines` the first time a page is laid out, and never for a file without one.
- The catalog's `/Outlines`, `/Dests`, and `/Names` are kept unresolved when the file is opened.
- The walk starts at `/First` of the outline root, goes to siblings by `/Next` and to children by `/First`, and counts a top level item as depth 1.
- Each item reached by reference is read once, which cuts every cycle, and items below the page tree depth limit are not read.
- The walk stops after about two million nodes, with every node counted as work.
- The title is the `/Title` decoded as a PDF text string and set on one line.
- The destination is the item's `/Dest`, else the `/D` of its `/A` when that is a `GoTo` action.
- A destination is an array that starts with an indirect reference to a page and names a fit, a name looked up in the catalog's `/Dests` dictionary, or a string looked up in the `/Names` `/Dests` name tree.
- A looked up value is the array itself or a dictionary that holds it under `/D`.
- The catalog's `/Dests` dictionary is read once the first time a name destination is met.
- The name tree is flattened once into a map the first time a string destination is met, each node is read once, and the walk is bounded by depth and node count and counted as work.
- An item whose destination does not resolve to a page reference is skipped, and its children are still read.
- The top of a destination is its `top` for `/XYZ`, `/FitH`, and `/FitBH` and its top for `/FitR`, when that is a number, and every other fit has none.
- An entry is kept as title, depth clamped to 1 to 6, and top, grouped by the page it points at in the order of the outline.
- Titles and block texts are compared as lower case words split at every character that is not alphanumeric, after the leading words that label a section are dropped.
- A label word contains a digit, is a single letter, or is a Roman numeral written in its standard form, such as `xiv`, and not a word such as `civil` or `mild`.
- A text whose every word is a label keeps its last word when that word is all letters, such as `Mix` or `IV`, and matches nothing otherwise.
- A block matches an entry when both word sequences are equal, and a block with extra words does not match.
- Only blocks of upright text that may be a heading take part, and a block that the structure tree already tags still takes its entry but keeps its own tags.
- Of several matching blocks an entry with a top takes the one whose top edge is nearest to the top mapped onto the displayed page, and an entry without a top takes the first in reading order.
- A block is taken by one entry only, and every line of it then carries a bookmark heading tag of the depth of that entry, kept apart from the heading tags of the structure tree.
- The blocks of a page are indexed once by their words, and no block is compared with every entry.
- The heading rules read an outline heading as a tagged heading that passes the same caption, bullet, and sentence checks, at any size.

## Open

None
