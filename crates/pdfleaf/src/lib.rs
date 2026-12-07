//! Turn the pages of a PDF into Markdown, in reading order.
//!
//! pdfleaf reads only what a page needs, so a host that wants three pages of a long file pays
//! for three pages. It is written from the PDF specification, with no PDF library underneath.
//!
//! ```no_run
//! let document = pdfleaf::Document::open("report.pdf")?;
//! println!("{} pages", document.page_count());
//! println!("{}", document.page(0)?.markdown());
//! # Ok::<(), pdfleaf::Error>(())
//! ```
//!
//! A page's Markdown carries its headings and lists, and its blocks come out in the order a
//! person reads them. [`Document::markdown`] joins a range of pages, each after a
//! `<!-- page N -->` marker. [`Page::lines`] gives the lines with their box, size, and style,
//! for a host that lays the page out itself.
//!
//! A damaged file yields what can be read, or an [`Error`]. Reading never panics, and every
//! allocation a file's own numbers decide is bounded.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod document;
mod error;
mod filter;
mod font;
mod furniture;
mod layout;
mod markdown;
mod page;
mod store;
mod syntax;
mod text;
mod xref;

pub use document::Document;
pub use error::Error;
pub use error::ErrorKind;
pub use error::Result;
pub use page::Page;
pub use page::TextLine;
