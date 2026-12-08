use std::fmt;

/// The kind of failure an [`Error`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The file could not be read from disk.
    Io,
    /// The bytes do not start like a PDF and hold no PDF objects.
    NotPdf,
    /// The file is damaged where pdfleaf needs it, and nothing around the damage could stand in.
    Damaged,
    /// The file is encrypted in a way pdfleaf cannot open, or needs a password it was not given.
    Encrypted,
    /// The file uses a feature pdfleaf does not read where it needs it.
    Unsupported,
    /// The page index is not below the page count.
    PageOutOfRange,
    /// Reading the file would take more memory, page content, or nesting than pdfleaf allows.
    LimitExceeded,
}

/// A failure to read a document or a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn damaged(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Damaged, message)
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unsupported, message)
    }

    pub(crate) fn limit(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::LimitExceeded, message)
    }

    /// The kind of failure.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The result of a pdfleaf call.
pub type Result<T> = std::result::Result<T, Error>;
