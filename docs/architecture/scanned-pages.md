# Scanned pages

Decides how the optional `ocr` feature reads the text of a page that is a picture.

## Background

A scanned page draws one image and no text, so the glyph layout has nothing to read. The `ocr` feature, off by default, turns the images of a page into glyphs before layout.

## Decisions

- The `ocr` Cargo feature adds the ocrleaf, hayro-ccitt, and hayro-jbig2 dependencies and changes no public API.
- Without the feature none of those dependencies is built, and a scanned page gives no text.
- Recognized words become glyphs that go through the same layout as drawn text, so a scanned page gets the same reading order, tables, and headings.
- OCR glyphs never make a heading by size alone and never count toward a body size, since their size is only as good as the scan.
- A word that lies over text the page draws itself, such as an invisible text layer, is left out, so a searchable scan is not read twice.
- Only pages inside the range asked for are read with OCR, and each image object is read once per document.
- JPEG and JPEG 2000 are decoded by pdfleaf's own decoders, written from their specifications, and CCITT and JBIG2 by the hayro crates.
- Images that a scanner split into strips of one page are joined and read as one image.
- A high-resolution image is read at a resolution that is enough for OCR, not at full size.
- Each call for Markdown has a pixel budget that grows with the file size, so a long scan reads whole when its pages are asked for a few at a time, and a page reads a bounded number of images, largest first.
- An image that cannot be decoded is skipped, and the page still reads.

## Open

None
