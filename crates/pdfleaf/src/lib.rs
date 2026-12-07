//! Turn the pages of a PDF into Markdown, in reading order.
//!
//! pdfleaf reads only what a page needs, so a host that wants three pages of a long file pays
//! for three pages.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
