# pdfleaf

[![CI](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/pdfleaf.svg)](https://crates.io/crates/pdfleaf)
[![Documentation](https://docs.rs/pdfleaf/badge.svg)](https://docs.rs/pdfleaf)
[![License](https://img.shields.io/crates/l/pdfleaf)](#license)

PDF to Markdown, in reading order. Pure Rust, a small API, and able to read a long file one page range at a time.

pdfleaf is for programs that feed PDFs to a search index or a language model and want each page as structured text in the order a person reads it, not the order the file happens to draw it. It parses only the objects the pages it reads need. The first partial read surveys every page once to rank headings across the document, and later reads cost only their range. It is written from the PDF specification, with no PDF library underneath.

## Install

```bash
cargo add pdfleaf
```

pdfleaf needs Rust 1.100 or newer. To try it from a checkout, which also gives you a command line example:

```bash
git clone https://github.com/mathbook3948/pdfleaf
cd pdfleaf
cargo run --release --example to_markdown -- file.pdf
```

## Usage

```rust
fn main() -> pdfleaf::Result<()> {
    let document = pdfleaf::Document::open("report.pdf")?;
    println!("{} pages", document.page_count());
    println!("{}", document.markdown(..)?);
    Ok(())
}
```

`Document::markdown` takes any range of page indexes, counted from 0. Heading levels are ranked across the whole document, so a page has the same levels whatever range you read it in.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.pdf")?;
    let document = pdfleaf::Document::from_bytes(bytes)?;
    let first_three = document.markdown(0..3)?;
    let from_the_fifth = document.markdown(4..)?;
    Ok(())
}
```

The output is one string. Each page comes after a `<!-- page N -->` marker that counts from 1. This is the real output for the page of a test file with a ruled table (`crates/pdfleaf/tests/fixtures/bordered-table-with-colspan-header.pdf`):

```markdown
<!-- page 1 -->

Before the table.

| Fruit prices | | Unit |
| --- | --- | --- |
| Apple | 1.20 | kg |
| Pear | 2.50 | kg |

After the table.
```

The whole public API is `Document` with `open`, `from_bytes`, `page_count`, and `markdown`, plus `Error`, `ErrorKind`, and `Result`.

## What it reads

- Text in simple, Type 3, and composite fonts, with the embedded font file as a fallback when a font has no Unicode map, and the Chinese, Japanese, and Korean character collections and legacy CMaps for non-embedded CJK fonts.
- Reading order across columns, sidebars, and captions, and vertical writing, which reads as one line per column from the right.
- Tables drawn with ruling lines, with spanning cells, and tables drawn without them from text aligned in columns, as GitHub tables.
- Headings ranked across the whole document, nested bullet and numbered lists in Latin, fullwidth, circled, and CJK numeral styles, bold and italic text, web, mail, and FTP links, and footnotes as `[^n]` references with definitions.
- Raised and lowered text as `<sup>` and `<sub>`.
- Page numbers and running headers and footers, which are left out only when `Document::markdown` reads several pages together, since one page alone cannot show what repeats.
- Optional content: text and lines in layers that the document hides by default are left out.
- Encrypted files that open with the empty user password, with RC4 keys of 40 to 128 bits, AES-128, or AES-256.

## What it does not read

- Scanned pages. There is no OCR, so a page that is a picture of text gives no text.
- Images. They are not extracted or described.
- Text inside annotations and form fields. Only link annotations are read, and only for their address.
- Text at angles other than a quarter turn, or glyph by glyph along a curve.
- Files that need a password. A file locked with a user password is refused with `ErrorKind::Encrypted`. A file locked only by an owner password reads as usual.

Reading is lossy by nature. Headings, tables, and lists are found from how the text is set on the page, so an unusual layout can read as plain paragraphs. Please report wrong output with the file.

## Errors and limits

Every call returns `pdfleaf::Result`. `Error::kind` gives an `ErrorKind`:

| Kind | Meaning |
| --- | --- |
| `Io` | The file could not be read from disk. |
| `NotPdf` | The bytes do not start like a PDF and hold no PDF objects. |
| `Damaged` | The file is damaged where pdfleaf needs it, and nothing around the damage could stand in. |
| `Encrypted` | The file is encrypted in a way pdfleaf cannot open, or needs a password. |
| `Unsupported` | The file uses a feature pdfleaf does not read where it needs it. |
| `PageOutOfRange` | A page index is past the last page. |
| `LimitExceeded` | Reading the file would take more memory, page content, or nesting than pdfleaf allows. |

`ErrorKind` is `#[non_exhaustive]`, so keep a wildcard arm when you match on it.

A damaged file yields what can be read, or an error. A page that cannot be read, including one that passes a limit, appears as its marker alone, and `markdown` returns an error only when no page in the range could be read. Then the error is the first page's, with `ErrorKind::LimitExceeded` when that was a limit. Reading is built not to panic, and tests with hostile and damaged files check it, though no fuzzer has run. Every allocation that a file's own numbers decide is bounded. Among other limits, one decoded stream may not pass 128 MiB, the streams of one page may not decode past 512 MiB together, objects may not nest deeper than 64 levels, and the cross-reference index may not name more than 8 million objects. A file past a limit fails or loses the page, and does not crash on memory, which makes pdfleaf fit for files from strangers.

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/CONTRIBUTING.md) explains how to set up, which checks run, and how to write a commit. The design decisions are in [docs](https://github.com/mathbook3948/pdfleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/pdfleaf/blob/main/CHANGELOG.md).

To report a vulnerability, such as a file that makes pdfleaf panic, hang, or run out of memory, use [private vulnerability reporting](https://github.com/mathbook3948/pdfleaf/security/advisories/new) as [SECURITY.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/SECURITY.md) describes, not a public issue.

## Performance

Converting PDFs to text or Markdown on one machine (4 cores of a Xeon at 2.3 GHz, 15.7 GiB), in one process after a warm-up, with the peak memory of a separate process that converts the file once:

| Input | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14-page paper | 38.5 ms, 13 MiB | 3 x slower, 138 MiB | 22 x slower, 42 MiB | 46 x slower, 202 MiB | 42 x slower, 125 MiB | 101 x slower, 402 MiB | 9 x slower, 298 MiB |
| 50-page form | 131 ms, 11 MiB | 2 x slower, 160 MiB | 18 x slower, 44 MiB | 48 x slower, 616 MiB | 36 x slower, 112 MiB | 191 x slower, 547 MiB | 8 x slower, 884 MiB |
| 352-page book | 242 ms, 21 MiB | 3 x slower, 170 MiB | 19 x slower, 46 MiB | 65 x slower, 1428 MiB | 51 x slower, 113 MiB | 169 x slower, 598 MiB | 9 x slower, 1167 MiB |
| 526-page generated text | 907 ms, 40 MiB | 4 x slower, 165 MiB | 64 x slower, 94 MiB | 95 x slower, 4494 MiB | failed | 85 x slower, 397 MiB | 25 x slower, 3058 MiB |

Over all 18 files measured (17 for markitdown, which failed on the 526-page file), the geometric mean of the in-process time against pdfleaf is 4.1 x for pdf.js, 25 x for pdfminer.six, 43 x for pdfplumber, 45 x for markitdown, 169 x for pymupdf4llm, and 9.2 x for opendataloader-pdf. A cold process, which is what a command line user waits for, takes 2 to 8 ms for a one page file in pdfleaf and 86 ms to 3.2 s in the other tools, since they start a runtime and load a library first. pdfleaf has the lowest peak memory of the seven on every file measured, and pdfplumber and opendataloader-pdf grow with the page count, to several GiB on the 526-page file. The first partial read of a document surveys every page once to rank headings, so it costs about a full read, and later reads cost only their range.

Output quality is close to the best tool, and pdfleaf leads on some metrics and trails on others. On the 200 documents of opendataloader-bench, scored with metrics rebuilt from its description:

| Tool | Overall | NID | TEDS | MHS | Heading F1 | List F1 | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.866 | 0.929 | 0.827 | 0.841 | 0.874 | 0.561 | 0.688 |
| pymupdf4llm | 0.859 | 0.944 | 0.779 | 0.854 | 0.888 | 0.608 | 0.697 |
| opendataloader-pdf | 0.713 | 0.943 | 0.444 | 0.754 | 0.791 | 0.642 | 0.423 |
| markitdown | 0.334 | 0.874 | 0.127 | 0.000 | 0.000 | 0.323 | 0.026 |
| pdf.js | 0.304 | 0.913 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.302 | 0.906 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.292 | 0.876 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

pdfleaf has the highest overall score (0.866 against 0.859 for pymupdf4llm) and the highest table structure score (TEDS 0.827 against 0.779). It trails on table cells (cell F1 0.688 against 0.697 for pymupdf4llm), on reading order and text (NID 0.929 against 0.944 for pymupdf4llm and 0.943 for opendataloader-pdf), on headings (MHS 0.841 against 0.854, heading F1 0.874 against 0.888), and on lists (F1 0.561 against 0.608 and 0.642 for opendataloader-pdf). The plain text tools score 0 on structure by construction. On 18 generated documents of known structure, pdfleaf reads text and order about as well as opendataloader-pdf (NID 0.999 and 0.998, against 0.980 for pymupdf4llm), a heading F1 second only to pymupdf4llm (0.995 against 0.996), the best list F1 (0.909 against 0.899 for pymupdf4llm), and the best table TEDS (0.803 against 0.621 for pymupdf4llm), with a cell F1 of 0.572 just below pymupdf4llm's 0.577. It reads multi-column pages, flowing text, running headers and footers, and the LibreOffice Chinese document without a reading order error. Its table losses on this set concentrate in tables.lo (TEDS 0.479, where pymupdf4llm scores 0.835) and in the LibreOffice CJK documents (cjk-chinese.lo TEDS 0.619, cjk-japanese.lo 0.662, cjk-korean.lo 0.717, with cell F1 between 0.0 and 0.333), and cjk-korean.lo has a list F1 of 0.0.

Method: each tool is called through its documented entry point on pinned versions, and one run on one machine produced every number here, so treat the ratios as indicative and rerun on your own hardware. The full tables, the versions, the method, and the limits are in [bench/results.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/results.md) and [bench/README.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/README.md). Rerun them with `python3 bench/run.py`. Tools differ in what they produce, so read the speed numbers together with the quality ones.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in pdfleaf by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
