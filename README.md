# pdfleaf

[![CI](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/pdfleaf.svg)](https://crates.io/crates/pdfleaf)
[![Documentation](https://docs.rs/pdfleaf/badge.svg)](https://docs.rs/pdfleaf)
[![License](https://img.shields.io/crates/l/pdfleaf)](#license)

English | [한국어](https://github.com/mathbook3948/pdfleaf/blob/main/README.ko.md)

A PDF to Markdown converter in pure Rust that keeps the reading order.

pdfleaf is for programs that feed PDFs to a search index or a language model. It gives you each page as Markdown, with headings, lists, and tables intact, in the order a person would read it rather than the order the file happens to draw it. `Document` has just four methods, long files can be read a page range at a time, and there is no other PDF library underneath.

Here is a page of a sample PDF next to the Markdown pdfleaf gives for it, unedited, as GitHub shows it. The PDF and the script that makes it are in [.github/assets](https://github.com/mathbook3948/pdfleaf/tree/main/.github/assets).

<table>
<tr>
<th>Input PDF</th>
<th>pdfleaf output</th>
</tr>
<tr>
<td valign="top"><img src="https://raw.githubusercontent.com/mathbook3948/pdfleaf/main/.github/assets/showcase.png" alt="A PDF page with a title, two columns of text, and a ruled table whose header cells span two columns" width="400"></td>
<td valign="top">

<!-- page 1 -->

# Coastal Survey 2026

## Findings

The spring survey counted birds at four sites along the coast. Every site gained species over last year, and the dunes gained the most after the fences went up in March.

Plant cover recovered more slowly. Salt damage from the winter storms still shows on the north headland.

## Next steps

1. Repeat the bird count at dawn.
2. Map the salt damage with drones.
3. Share the counts with the parks office before the June meeting.

| Site | Birds (species) | | Plants (% cover) | |
| --- | --- | --- | --- | --- |
| | 2025 | 2026 | 2025 | 2026 |
| Dunes | 41 | 58 | 12 | 19 |
| Estuary | 63 | 70 | 22 | 24 |
| Headland | 27 | 31 | 9 | 8 |
| Salt marsh | 52 | 66 | 30 | 37 |

</td>
</tr>
</table>

## Install

```bash
cargo add pdfleaf
```

pdfleaf needs Rust 1.100 or newer. To try the command line example from a clone:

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

`Document::markdown` takes any range of page indexes, counted from 0. Heading levels are ranked across the whole document, so a page gets the same levels whatever range it is read in. The first partial read surveys every page once to do that, and later reads cost only their range.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.pdf")?;
    let document = pdfleaf::Document::from_bytes(bytes)?;
    let first_three = document.markdown(0..3)?;
    let from_the_fifth = document.markdown(4..)?;
    Ok(())
}
```

The output is one string, with each page after a `<!-- page N -->` marker counted from 1. This is the actual output for a test file with a ruled table (`crates/pdfleaf/tests/fixtures/bordered-table-with-colspan-header.pdf`):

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

- Text in simple, Type 3, and composite fonts. A font with no Unicode map falls back to its embedded font file, and non-embedded CJK fonts use the Chinese, Japanese, and Korean character collections and legacy CMaps.
- Reading order across columns, sidebars, and captions. Vertical writing reads as one line per column, from the right.
- Tables, as GitHub tables: ruled ones with spanning cells, and unruled ones found from text aligned in columns.
- Headings ranked across the document, nested bullet and numbered lists (Latin, fullwidth, circled, and CJK numerals), bold and italic, web, mail, and FTP links, and footnotes as `[^n]` with definitions.
- Raised and lowered text as `<sup>` and `<sub>`.
- Page numbers and running headers and footers, which are dropped when several pages are read together (one page alone cannot show what repeats).
- Optional content: text and lines in layers hidden by default are dropped.
- Encrypted files that open with the empty user password: RC4 with 40 to 128 bit keys, AES-128, or AES-256.

## What it does not read

- Scanned pages. There is no OCR, so a page that is a picture of text gives no text.
- Images. They are not extracted or described.
- Text inside annotations and form fields. Link annotations are read only for their address.
- Text at angles other than a quarter turn, or set glyph by glyph along a curve.
- Files that need a password. A user password gives `ErrorKind::Encrypted`. A file locked only by an owner password reads as usual.

Reading is lossy by nature. Headings, tables, and lists are inferred from how text sits on the page, so an unusual layout can come out as plain paragraphs. Please report wrong output with the file.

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

A damaged file yields what can be read. A page that cannot be read, including one past a limit, appears as its marker alone. `markdown` returns an error only when no page in the range could be read, and then it is the first page's error, `ErrorKind::LimitExceeded` when that was a limit.

pdfleaf is meant for files from strangers. Reading is built not to panic, which tests with hostile and damaged files check, though no fuzzer has run yet. Every allocation sized by the file's own numbers is bounded: among other limits, one decoded stream stays under 128 MiB, one page's streams under 512 MiB together, objects nest at most 64 levels, and the cross-reference index names at most 8 million objects. A file past a limit fails or loses the page instead of running out of memory.

## Contributing and security

Contributions are welcome. [CONTRIBUTING.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/CONTRIBUTING.md) covers setup, checks, and commit style. Design decisions are in [docs](https://github.com/mathbook3948/pdfleaf/blob/main/docs/README.md), and changes are in the [changelog](https://github.com/mathbook3948/pdfleaf/blob/main/CHANGELOG.md).

Report a file that makes pdfleaf panic, hang, or run out of memory through [private vulnerability reporting](https://github.com/mathbook3948/pdfleaf/security/advisories/new), as [SECURITY.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/SECURITY.md) describes, not in a public issue.

## Performance

Time to convert each file in one process after a warm-up, and peak memory of a separate process that converts it once, on one machine (4 cores of a Xeon at 2.3 GHz, 15.7 GiB):

| Input | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14-page paper | 38.5 ms, 13 MiB | 3 x slower, 138 MiB | 22 x slower, 42 MiB | 46 x slower, 202 MiB | 42 x slower, 125 MiB | 101 x slower, 402 MiB | 9 x slower, 298 MiB |
| 50-page form | 131 ms, 11 MiB | 2 x slower, 160 MiB | 18 x slower, 44 MiB | 48 x slower, 616 MiB | 36 x slower, 112 MiB | 191 x slower, 547 MiB | 8 x slower, 884 MiB |
| 352-page book | 242 ms, 21 MiB | 3 x slower, 170 MiB | 19 x slower, 46 MiB | 65 x slower, 1428 MiB | 51 x slower, 113 MiB | 169 x slower, 598 MiB | 9 x slower, 1167 MiB |
| 526-page generated text | 907 ms, 40 MiB | 4 x slower, 165 MiB | 64 x slower, 94 MiB | 95 x slower, 4494 MiB | failed | 85 x slower, 397 MiB | 25 x slower, 3058 MiB |

Across all 18 files (17 for markitdown, which failed on the 526-page file), the others are slower by a geometric mean of 4.1 x (pdf.js), 9.2 x (opendataloader-pdf), 25 x (pdfminer.six), 43 x (pdfplumber), 45 x (markitdown), and 169 x (pymupdf4llm). A fresh process on a one-page file takes 2 to 8 ms in pdfleaf and 86 ms to 3.2 s in the others, which start a runtime and load a library first. pdfleaf has the lowest peak memory on every file.

Quality on the 200 documents of opendataloader-bench, scored with metrics rebuilt from its description:

| Tool | Overall | NID | TEDS | MHS | Heading F1 | List F1 | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.866 | 0.929 | 0.827 | 0.841 | 0.874 | 0.561 | 0.688 |
| pymupdf4llm | 0.859 | 0.944 | 0.779 | 0.854 | 0.888 | 0.608 | 0.697 |
| opendataloader-pdf | 0.713 | 0.943 | 0.444 | 0.754 | 0.791 | 0.642 | 0.423 |
| markitdown | 0.334 | 0.874 | 0.127 | 0.000 | 0.000 | 0.323 | 0.026 |
| pdf.js | 0.304 | 0.913 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.302 | 0.906 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.292 | 0.876 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

pdfleaf has the best overall and table structure (TEDS) scores, and trails pymupdf4llm or opendataloader-pdf on text order (NID), headings, lists, and table cells. The plain text tools score 0 on structure by design. [bench/results.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/results.md) also scores 18 generated documents of known structure, per document.

Each tool runs through its documented entry point at a pinned version, and every number comes from one run on one machine, so treat the ratios as indicative. The versions, method, and limits are in [bench/README.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/README.md), and `python3 bench/run.py` reruns everything. Tools differ in what they produce, so read speed together with quality.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in pdfleaf by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
