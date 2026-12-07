//! Extract the text of a PDF one page at a time, in reading order.
//!
//! pdfleaf reads only what a page needs, so a host that wants three pages of a long file pays
//! for three pages.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
