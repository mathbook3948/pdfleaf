# Font text recovery

Decides where the font layer finds the Unicode text of a character code, and in which order.

## Background

Many files carry no usable `/ToUnicode` map, so the text of a glyph has to come from the encoding or from the embedded font file. Each source below is trusted only where the source before it gives nothing.

## Decisions

- A simple font takes its text from `/ToUnicode`, then from the glyph name its encoding gives, then from the embedded font file, then from Latin-1 for symbolic TrueType fonts.
- A composite font takes its text from `/ToUnicode`, then from a Unicode-coded predefined CMap, then from the CID to Unicode table of its Adobe character collection, then from the embedded font file.
- The font file is read for text through a `Program`, which hides whether the file is TrueType, OpenType, bare CFF, or Type 1.
- A character identifier reaches a glyph through `/CIDToGIDMap` when it is a stream, and as the glyph id itself otherwise.
- A glyph's text comes from a Unicode `cmap` subtable read backwards, then from the `post` glyph name or CFF charset name through the Adobe Glyph List.
- The reverse `cmap` prefers the full Unicode subtable, then the other Unicode subtables, then the Macintosh one through the Macintosh Roman names.
- The reverse `cmap` skips control codes and private use code points, and keeps the lowest code of a glyph that several codes share.
- A symbolic TrueType simple font finds a glyph through the `(3,0)` subtable in the private use page, or the `(1,0)` subtable, before its text is read backwards.
- A CFF charset that is a predefined one names no glyphs.
- A CID-keyed CFF font gives glyphs by identifier and no names.
- A simple font with no named base encoding takes the built-in encoding of its Type 1 or CFF font file as the base, and falls back to StandardEncoding for the codes the file leaves out.
- A glyph name resolves through the Adobe Glyph List first, then through the ZapfDingbats list, whatever the font is called, in the encoding and in the font file.
- A Type3 glyph name that is letters followed by the character code itself reads as that character, for printable Latin-1 codes, after the Adobe Glyph List and before the ZapfDingbats list.
- A font that an indirect object names is loaded once per file and shared by every page, up to a cap on the memory the kept fonts hold.
- A font file, an encoding CMap, or a `/ToUnicode` map that an indirect stream holds is read once per file and shared by every font that names it, whether or not the font dictionary is direct, within the same memory cap, where each kept item counts once.
- A font written directly in a page's resources loads its dictionary-level entries on each page.
- The reverse `cmap` walk is bounded by a step budget that grows with the size of the `cmap` table and stops at a fixed cap, so a small table cannot demand a large walk.
- A Type3 font's widths scale by its font matrix, and its ascent and descent come from its font bounding box scaled the same way.
- A `bfchar` or `bfrange` entry in an encoding CMap that has no CID entry for a code is read as the code's CID.
- A Unicode-coded predefined CMap gives every code an identifier that no width entry names, so its glyphs take the default width.
- A predefined legacy CMap of ISO 32000-1 Table 118 is generated into sorted `(first code, last code, first CID)` ranges, and a `-V` form holds only the codes it changes and builds on its `-H` form.
- Legacy CMap lookups binary search the static ranges, so loading one copies no per-code table.
- A UTF-16 predefined CMap reads its text from the code itself, as a Unicode-coded CMap does, and gives every code the default width.
- The collection of a composite font is the one its `/CIDSystemInfo` names when the registry is Adobe, and otherwise the one its predefined encoding CMap belongs to.
- The CID to Unicode table of a collection comes from Adobe's `Adobe-<collection>-UCS2` mapping, drops variation selectors, and holds the entries of several characters in a separate list.
- Both generated tables come from `cargo run -p xtask -- cmap-data`, from Adobe's `cmap-resources` and `mapping-resources-pdf`, and their notice is in `THIRD-PARTY-NOTICES.md`.
- A composite font whose encoding CMap sets vertical writing mode gives each glyph a vertical advance and a position vector from `/DW2` and `/W2`, and a CID that `/W2` leaves out hangs from half its horizontal width with the default advance and origin height of `/DW2`.
- A glyph of a simple font or of a horizontal CMap has no vertical metrics.
- Every table read from a font file is bounded by the file and by a cap on the work it may cause.

## Open

- The Adobe-KR collection and the UTF-8 and UTF-32 predefined CMaps are not read.
