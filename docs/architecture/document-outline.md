# Document outline

Decides how pdfleaf reads the bookmarks of a PDF and what the layout takes from them.

## Background

Many untagged PDFs, such as those from LaTeX with hyperref or from Word, carry bookmarks whose titles are the section headings, including headings set at body size in italic or small caps that no size or weight rule finds. The outline is therefore evidence for headings that sits on top of the layout, as the structure tree is, and never a replacement for it.

## Decisions

- The outline is read lazily, only for a file that has one.
- A bookmark marks a block as a heading only when the block's words equal the bookmark title's, on the page the bookmark points at.
- A block can be taken by one bookmark only.
- A block the structure tree already tags is left to the tags.
- A heading found from a bookmark passes the same checks as a tagged heading, at any size, and ranks among the other headings as a tagged heading does.
- The walk reads each item once and stops at a node budget, so a cyclic or huge outline stays bounded.

## Open

None
