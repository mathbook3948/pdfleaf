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

## Performance

The first partial read surveys every page once to rank headings across the document, so it costs about a full read. Later reads cost only their range, and every allocation a file's own numbers decide is bounded. Timings and memory against other tools come from the benchmark in this repository, and its results go here.

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/CONTRIBUTING.md) explains how to set up, which checks run, and how to write a commit. The design decisions are in [docs](https://github.com/mathbook3948/pdfleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/pdfleaf/blob/main/CHANGELOG.md).

To report a vulnerability, such as a file that makes pdfleaf panic, hang, or run out of memory, use [private vulnerability reporting](https://github.com/mathbook3948/pdfleaf/security/advisories/new) as [SECURITY.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/SECURITY.md) describes, not a public issue.

## Performance

Converting PDFs to text or Markdown on one machine (4 cores of a Xeon at 2.3 GHz), in one process after a warm-up, with the peak memory of a separate process that converts the file once:

| Input | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14-page paper | 39.6 ms, 11 MiB | 3 x slower, 139 MiB | 22 x slower, 42 MiB | 46 x slower, 202 MiB | 41 x slower, 125 MiB | 97 x slower, 391 MiB | 8 x slower, 310 MiB |
| 50-page form | 110 ms, 19 MiB | 2 x slower, 160 MiB | 21 x slower, 44 MiB | 60 x slower, 616 MiB | 42 x slower, 112 MiB | 230 x slower, 536 MiB | 9 x slower, 892 MiB |
| 352-page book | 218 ms, 35 MiB | 4 x slower, 172 MiB | 21 x slower, 46 MiB | 69 x slower, 1428 MiB | 58 x slower, 113 MiB | 190 x slower, 598 MiB | 11 x slower, 1184 MiB |
| 526-page generated text | 1048 ms, 80 MiB | 3 x slower, 166 MiB | 55 x slower, 94 MiB | 86 x slower, 4494 MiB | failed | 108 x slower, 398 MiB | 21 x slower, 2951 MiB |

A cold process, which is what a command line user waits for, takes 2 to 8 ms for a one page file in pdfleaf and 110 ms to 3.5 s in the other tools, since they start a runtime and load a library first. pdfleaf has the lowest peak memory of the seven on every file measured, and pdfplumber and opendataloader-pdf grow with the page count, to several GiB on the 526-page file.

Output quality is a different story, and pdfleaf is not first. On the 200 documents of opendataloader-bench, scored with metrics rebuilt from its description, pdfleaf reads the text about as well as the best tools (reading order NID 0.923 against 0.945 for pymupdf4llm and 0.944 for opendataloader-pdf), but it finds fewer tables (TEDS 0.519 against 0.780 and 0.444) and fewer headings (MHS 0.590 against 0.862 and 0.761), so its overall score of 0.677 is behind pymupdf4llm (0.862) and opendataloader-pdf (0.716), and ahead of the plain text tools and markitdown. On generated documents it reads flowing text, headings, and running headers and footers well, and loses on three column pages, where it turns the columns into a table, on borderless tables, and on lists in some layouts. The full tables, the machine, the versions, the method, and the limits are in [bench/results.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/results.md) and [bench/README.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/README.md). Rerun them with `python3 bench/run.py`. Tools differ in what they produce, so read the speed numbers together with the quality ones.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in pdfleaf by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
