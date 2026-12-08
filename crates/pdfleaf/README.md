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

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in pdfleaf by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
