# Layers

Decides how pdfleaf is split into layers and what each one hands the next.

## Background

Reading one page of a PDF means walking from bytes to objects to a page's content to glyphs on a page to Markdown. Each step has its own failure modes, so each is its own layer with its own tests.

## Decisions

- `syntax` holds the lexer, the object model, the object parser, and the content stream parser, and knows nothing about documents.
- `filter` decodes stream data, and refuses the image-only filters.
- `xref` reads the cross-reference index of a file, and rebuilds one by scanning when the file's own index does not hold up.
- `store` owns the bytes of one file and hands out objects by reference, caching what it parsed, and implements the `Resolve` trait that every layer above uses to follow references and decode streams.
- `font` turns a font dictionary into the text and the width of each character code.
- `text` runs a page's content streams and places each glyph on the page as it is displayed, with the direction its baseline runs.
- `layout` groups glyphs into lines, lines into blocks, and puts blocks in reading order, in the frame where their direction reads left to right.
- `markdown` turns laid-out blocks into Markdown.
- `document` and `page` are the public API, and nothing below them is public.
- A layer never reaches around the one below it, so a page's text depends on the file's bytes only through `store`.
- Every layer tolerates damage: it returns what it could read, or an error, and never panics.
- A limit guards every allocation that a file's own numbers decide.
- `store` keeps the decoded data of a stream under its object number while it is worth keeping, so a form drawn many times on one page decodes once.
- Each page gets a budget of decoded stream bytes and a budget of content bytes to run, so one page's work is bounded whatever the file claims.
- The content streams of a page are run one after another without being copied together, and an operand of the stream before it carries over.
- The recovery scan records where each object starts and reads no object body, and it looks at a bounded window of a dictionary to find the catalog.

## Open

None
