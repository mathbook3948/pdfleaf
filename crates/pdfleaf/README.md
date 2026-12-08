# pdfleaf

[![CI](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/pdfleaf.svg)](https://crates.io/crates/pdfleaf)
[![Documentation](https://docs.rs/pdfleaf/badge.svg)](https://docs.rs/pdfleaf)
[![License](https://img.shields.io/crates/l/pdfleaf)](#license)

Turn the pages of a PDF into Markdown, in reading order, in pure Rust.

pdfleaf keeps headings, lists, and tables, and reads only the objects a page needs, so pulling three pages out of a long file costs three pages.
It is written from the PDF specification, with no PDF library underneath.

```rust
let document = pdfleaf::Document::open("report.pdf")?;
println!("{} pages", document.page_count());
println!("{}", document.markdown(..)?);
# Ok::<(), pdfleaf::Error>(())
```

Markdown carries the headings, lists, tables, bold and italic text, and web links of each page, and its blocks come out in the order a person reads them. `Document::markdown` joins a range of pages, each after a `<!-- page N -->` marker, and leaves out page numbers and running headers and footers.

A damaged file yields what can be read, or an error. Reading never panics, and every allocation a file's own numbers decide is bounded.

pdfleaf is in early development and its API will change.

Page numbers and running headers and footers are left out only when `Document::markdown` reads several pages together, since one page alone cannot show what repeats. A file locked with a user password is refused with `ErrorKind::Encrypted`, while one locked only by an owner password reads as usual. Text inside annotations is not read yet.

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
