# Font text recovery

Decides where the font layer finds the Unicode text of a character code, and in which order.

## Background

Many files carry no usable `/ToUnicode` map, so the text of a glyph has to come from the encoding or from the embedded font file. Each source below is trusted only where the source before it gives nothing.

## Decisions

- A simple font takes its text from `/ToUnicode`, then from the glyph name its encoding gives, then from the embedded font file, then from Latin-1 for symbolic TrueType fonts.
- A composite font takes its text from `/ToUnicode`, then from a Unicode-coded predefined CMap, then from the CID to Unicode table of its Adobe character collection, then from the embedded font file.
- The embedded font file is read for text the same way whether it is TrueType, OpenType, bare CFF, or Type 1.
- A code that a font maps into the private use area reads as the character it stands for wherever the font or its producer makes that knowable, since private use text means nothing to a reader of the Markdown.
- A predefined legacy CMap fixes the character collection of its identifiers and outranks `/CIDSystemInfo`, and an embedded font program can contradict what `/CIDSystemInfo` claims.
- Non-embedded CJK fonts read through the Adobe-GB1, CNS1, Japan1, Korea1, and KR collections, so a file that embeds no font still gives its text.
- Predefined CMaps and the CID to Unicode tables are generated from Adobe's published resources by an `xtask` command and embedded in the crate, and never edited by hand.
- A code takes its width from `/Widths`, then from the metrics of the standard 14 fonts, then from `/MissingWidth`.
- A font is loaded once per file and shared by every page, within a cap on the memory kept fonts take.
- Every table read from a font file is bounded by the file and by a cap on the work it may cause.

## Open

None
