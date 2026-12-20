# Font text recovery

Decides where the font layer finds the Unicode text of a character code, and in which order.

## Background

Many files carry no usable `/ToUnicode` map, so the text of a glyph has to come from the encoding or from the embedded font file. Each source below is trusted only where the source before it gives nothing.

A Type3 font sets its own glyph space. A normalized font declares glyph boxes about one to one and a
half ems high, while a font whose matrix does not normalize declares them in glyph units, tens to
thousands high. No real font sits near two ems, so that bound separates the two kinds without
depending on its exact value. The first operator of a glyph procedure, `d1` and six numbers, takes
well under a hundred bytes, so the 4096 byte prefix it is read from is a safety bound: only a
procedure that pads its head with kilobytes of white space loses its box.

## Decisions

- A simple font takes its text from `/ToUnicode`, then from the glyph name its encoding gives, then from the embedded font file, then from Latin-1 for symbolic TrueType fonts.
- A font whose name holds `Symbol`, as Symbol and OpenSymbol do, reads text it maps to U+F020 to U+F0FF, where Word and LibreOffice put its codes, as the character the Symbol encoding gives that code, so a bullet reads as U+2022 and a math sign as its own sign.
- A composite font takes its text from `/ToUnicode`, then from a Unicode-coded predefined CMap, then from the CID to Unicode table of its Adobe character collection, then from the embedded font file.
- The font file is read for text through a `Program`, which hides whether the file is TrueType, OpenType, bare CFF, or Type 1.
- A character identifier reaches a glyph through `/CIDToGIDMap` when it is a stream, and as the glyph id itself otherwise.
- A glyph's text comes from a Unicode `cmap` subtable read backwards, then from the `post` glyph name or CFF charset name through the Adobe Glyph List.
- The reverse `cmap` prefers the full Unicode subtable, then the other Unicode subtables, then the Macintosh one through the Macintosh Roman names.
- The reverse `cmap` skips control codes and private use code points, and keeps the lowest code of a glyph that several codes share.
- A symbolic TrueType simple font finds a glyph through the `(3,0)` subtable in the private use page, or the `(1,0)` subtable, before its text is read backwards.
- A CFF charset that is a predefined one names no glyphs.
- A CFF string identifier below 391 names one of the 391 standard strings of the CFF specification, the expert names such as `ff`, `ffi`, and `zerooldstyle` included, and a higher one names a string of the font's own string index.
- A glyph name that the Adobe Glyph List maps into the private use area U+E000 to U+F8FF reads as the listed text of its stem when it ends in `small`, `oldstyle`, `superior`, or `inferior` and that stem is listed outside the private use area, and as the listed code point otherwise.
- A CID-keyed CFF font gives glyphs by identifier and no names.
- A simple font with no named base encoding takes the built-in encoding of its Type 1 or CFF font file as the base, and falls back to StandardEncoding for the codes the file leaves out.
- A glyph name resolves through the Adobe Glyph List first, then through the ZapfDingbats list, whatever the font is called, in the encoding and in the font file.
- A Type3 glyph name that is letters followed by the character code itself reads as that character, for printable Latin-1 codes, after the Adobe Glyph List and before the ZapfDingbats list.
- Such a code name at a code that is not printable reads as no text and never through the ZapfDingbats list, where `a27` names code 27 and not a dingbat.
- A Type3 glyph that no source above gives text reads as its character code, for printable ASCII codes only, since codes above ASCII carry no agreed text.
- A `/ToUnicode` that is the name `Identity-H` or `Identity-V` reads every code as its own UCS-2 text.
- A code that maps to a single high surrogate, through a `/ToUnicode` or a UCS-2 coded CMap, takes the whole character when the next code of the same string maps to a low surrogate, the low code shows no text, and a surrogate with no partner shows no text.
- A Type0 font that has neither a usable `/DescendantFonts` nor an `/Encoding` is read as a simple Type1 font of its dictionary.
- A font that an indirect object names is loaded once per file and shared by every page, up to a cap on the memory the kept fonts hold.
- A font file, an encoding CMap, or a `/ToUnicode` map that an indirect stream holds is read once per file and shared by every font that names it, whether or not the font dictionary is direct, within the same memory cap, where each kept item counts once.
- A font written directly in a page's resources loads its dictionary-level entries on each page.
- The reverse `cmap` walk is bounded by a step budget that grows with the size of the `cmap` table and stops at a fixed cap, so a small table cannot demand a large walk.
- A Type3 font's widths scale by its font matrix, and its ascent and descent come from its font bounding box scaled the same way.
- A simple font that takes no width from `/Widths`, whether the array is missing or the code lies outside it, takes the Core 14 AFM width of the glyph its encoding names when it is a standard font, and Type3 fonts never do.
- A base font name, without its subset prefix, names a standard font when it is one of the 14 names, or a family stem of Helvetica, Arial, Times, TimesNewRoman, Courier, or CourierNew with a bold, italic, or bold italic style given as a `,Bold` or `-Bold` suffix, with or without a trailing `MT`, and the family and style pick the Helvetica, Times, or Courier face.
- A code takes its width from `/Widths`, then the Core 14 AFM width, then `/MissingWidth`, then half an em.
- A Type3 glyph whose procedure opens with `d1` takes its vertical extent from the box it declares, scaled by the font matrix, and the font bounding box gives the extent of every other glyph.
- A Type3 glyph procedure is read only up to the end of its first operator, from a prefix of its decoded stream that is bounded whatever the length of the stream.
- A Type3 glyph whose text is nothing but private use characters reads as the text of a glyph of the same font and advance whose procedure, of at most 4 KiB decoded, draws the same path moved to another place, as a font maps its alternate of a character, such as a colon raised between figures, to its own private use code point.
- The path of such an alternate is moved by less than its own width across and its own height up or down, so a period raised to a middle dot or a comma raised to an apostrophe, moved clear of where it stood, keeps its private use text.
- A Type3 glyph procedure is read once per stream and font, and the glyphs of a font that name one stream share that read.
- A Type3 glyph procedure whose read ended in an exhausted page decoding budget is not kept, and a later page reads it again.
- A Type3 font whose tallest declared box stands more than two ems high, or that declares none and has a font bounding box that tall, makes the font size of all its text that many times larger.
- A Type3 font whose tallest declared box stays within two ems keeps its font size.
- The two ems that bound a believable font bounding box also tell a normalized Type3 font from one that is not.
- A `bfchar` or `bfrange` entry in an encoding CMap that has no CID entry for a code is read as the code's CID.
- A Unicode-coded predefined CMap gives every code an identifier that no width entry names, so its glyphs take the default width.
- A predefined legacy CMap of ISO 32000-1 Table 118 is generated into sorted `(first code, last code, first CID)` ranges, and a `-V` form holds only the codes it changes and builds on its `-H` form.
- Legacy CMap lookups binary search the decoded ranges, so loading one copies no per-code table.
- A UTF-16 predefined CMap reads its text from the code itself, as a Unicode-coded CMap does, and gives every code the default width.
- A UTF-8 or UTF-32 predefined CMap reads its text from the code itself, as a UTF-16 one does, and gives every code the default width.
- A UTF-8 predefined CMap has the codespace ranges Adobe's resources give, and a code that is not well-formed UTF-8, such as an overlong form or a surrogate, shows no text.
- A UTF-32 predefined CMap has the single four byte codespace up to U+10FFFF, and a surrogate code shows no text.
- A Unicode-coded predefined CMap gives a code no collection maps an unknown CID that is not unique to the code, as codes that differ by 2^31 share one, so nothing reads text or width from an unknown CID.
- A code no codespace range matches is one byte, so reading a string is linear in its length.
- The collection of a composite font is the one its `/CIDSystemInfo` names when the registry is Adobe, and otherwise the one its predefined encoding CMap belongs to.
- The collections are Adobe-GB1, CNS1, Japan1, Korea1, and KR, where KR is the newer Korean collection that `/Ordering (KR)` names and no predefined legacy CMap belongs to.
- The CID to Unicode table of a collection comes from Adobe's `Adobe-<collection>-UCS2` mapping, drops variation selectors, and holds the entries of several characters in a separate list.
- Both tables are stored as deflated binary files that the crate embeds, with the ranges as varint gaps, spans, and identifier steps and the CID to Unicode table as two byte planes, and they are inflated once on first use under a size bound, where a failure means no table.
- Both files come from `cargo run -p xtask -- cmap-data <cmap-resources> <mapping-resources-pdf>`, run on checkouts of Adobe's `cmap-resources` and `mapping-resources-pdf` at the commits in `THIRD-PARTY-NOTICES.md`, and rerunning it gives byte-identical files with nothing else to run.
- The notice of each Adobe repository, with its own copyright line, is in `THIRD-PARTY-NOTICES.md`.
- A predefined legacy CMap fixes the collection of its identifiers and outranks `/CIDSystemInfo`.
- Under an Identity or embedded encoding, `/CIDSystemInfo` is a claim that an embedded font program can contradict.
- An embedded CFF program that is not CID-keyed under the same Adobe ordering voids the claim, and the collection is not read.
- An embedded TrueType program keeps the claim, and with a `/CIDToGIDMap` stream the font's own text is tried before the collection, which stays as the fallback.
- A composite font whose encoding CMap sets vertical writing mode gives each glyph a vertical advance and a position vector from `/DW2` and `/W2`, and a CID that `/W2` leaves out hangs from half its horizontal width with the default advance and origin height of `/DW2`.
- A glyph of a simple font or of a horizontal CMap has no vertical metrics.
- Every table read from a font file is bounded by the file and by a cap on the work it may cause.

## Open

None
