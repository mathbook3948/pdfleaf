//! Turn the pages of a PDF into Markdown, in reading order.
//!
//! pdfleaf parses only the objects the pages it reads need. The first partial read surveys every
//! page once to rank headings across the document, and later reads cost only their range. It is written from the PDF specification, with no PDF library underneath.
//!
//! ```no_run
//! let document = pdfleaf::Document::open("report.pdf")?;
//! println!("{} pages", document.page_count());
//! println!("{}", document.markdown(..)?);
//! # Ok::<(), pdfleaf::Error>(())
//! ```
//!
//! A range of pages, counted from 0, reads on its own, and an [`Error`] says
//! what went wrong through its [`ErrorKind`]:
//!
//! ```no_run
//! use pdfleaf::{Document, ErrorKind};
//!
//! let document = Document::from_bytes(std::fs::read("report.pdf")?)?;
//! match document.markdown(0..3) {
//!     Ok(markdown) => println!("{markdown}"),
//!     Err(error) if error.kind() == ErrorKind::PageOutOfRange => eprintln!("fewer than 3 pages"),
//!     Err(error) => return Err(error.into()),
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Markdown carries the headings, lists, and tables of each page, and its blocks come out in
//! the order a person reads them. [`Document::markdown`] joins a range of pages, each after a
//! `<!-- page N -->` marker, and leaves out page numbers and running headers and footers.
//!
//! A damaged file yields what can be read, or an [`Error`]. Reading is built not to panic, with
//! tests on hostile and damaged files, and every allocation a file's own numbers decide is bounded.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod crypt;
mod document;
mod error;
mod escape;
mod filter;
mod font;
mod footnote;
mod furniture;
mod hash;
mod heading;
mod html;
mod layout;
mod list;
mod markdown;
mod outline;
mod page;
mod plan;
mod punctuation;
mod quote;
mod retain;
mod roman;
#[cfg(feature = "ocr")]
mod scan;
mod sentence;
mod sets;
mod store;
mod syntax;
mod text;
mod work;
mod xref;

#[cfg(test)]
#[path = "angled.test.rs"]
mod angled;
#[cfg(test)]
#[path = "hostile.test.rs"]
mod hostile;
#[cfg(test)]
#[path = "mirrored.test.rs"]
mod mirrored;
#[cfg(test)]
#[path = "scaling.test.rs"]
mod scaling;

pub use document::Document;
pub use error::Error;
pub use error::ErrorKind;
pub use error::Result;
