# References

Decides which outside sources pdfleaf consults, under which license, and for what.

## Background

pdfleaf is written fresh from the PDF specification, but real files break the specification in ways only other readers document. Each source below is read to understand behavior, and no code is translated or copied from it.

## Decisions

- ISO 32000-2 (PDF 2.0) and ISO 32000-1 (PDF 1.7) are the specification every layer is written from.
- RFC 1321 (MD5), RFC 6229 (RC4 test vectors), FIPS 197 (AES), NIST SP 800-38A (CBC mode), and FIPS 180-4 (SHA-2) define the primitives behind encryption.
- The OpenType specification defines the `cmap`, `post`, and `maxp` tables of a font file, and Adobe Technical Note 5176 the Compact Font Format.
- ITU-T T.81 (JPEG) and ITU-T T.800 (JPEG 2000) are the specifications the image decoders of the `ocr` feature are written from.
- Adobe Technical Note 5014 defines the CMap syntax, and Adobe Technical Note 5411 the ToUnicode mapping.
- pdf.js (Apache-2.0) is consulted for how a reader tolerates damaged objects, streams, cross-reference tables, fonts, and text.
- PDFium (BSD-3-Clause) is consulted for how a reader joins glyphs into words and lines.
- Apache PDFBox (Apache-2.0) is consulted for cross-reference recovery, encryption, and font encoding quirks.
- pdfminer.six (MIT) is consulted for grouping characters into lines and text boxes.
- opendataloader-pdf 2.0 or later (Apache-2.0) is consulted for XY-Cut++ reading order, heading and list detection, and table detection.
- pdfplumber (MIT), Camelot (MIT), and tabula-java (MIT) are consulted for ruled and unruled table detection.
- hayro (MIT OR Apache-2.0) is consulted for how a Rust PDF parser can be structured.
- The Adobe Glyph List and the ITC Zapf Dingbats glyph list (BSD-3-Clause) are data that pdfleaf generates its glyph name tables from.
- Adobe's `cmap-resources` and `mapping-resources-pdf` (BSD-3-Clause) are data that pdfleaf generates its predefined CMap and CID to Unicode tables from.
- The Unicode Character Database is data that pdfleaf generates its punctuation and white space tables from.
- Adobe's Core 14 AFM files (Adobe's own license, kept in the third-party notices) are data that pdfleaf generates its standard font width table from.
- MuPDF (AGPL), Poppler and Xpdf (GPL), and iText (AGPL) are never read.
- A source's license is checked in its own repository before it is first consulted.

## Open

None
