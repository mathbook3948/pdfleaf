use crate::font::encoding_data::MAC_EXPERT;
use crate::font::encoding_data::MAC_ROMAN;
use crate::font::encoding_data::STANDARD;
use crate::font::encoding_data::SYMBOL;
use crate::font::encoding_data::WIN_ANSI;
use crate::font::encoding_data::ZAPF_DINGBATS;

/// The predefined simple-font encodings of ISO 32000 Annex D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BaseEncoding {
    /// StandardEncoding.
    Standard,
    /// WinAnsiEncoding.
    WinAnsi,
    /// MacRomanEncoding.
    MacRoman,
    /// MacExpertEncoding.
    MacExpert,
    /// The built-in encoding of the Symbol font.
    Symbol,
    /// The built-in encoding of the ZapfDingbats font.
    ZapfDingbats,
}

impl BaseEncoding {
    /// The encoding a `/BaseEncoding` or `/Encoding` name selects.
    pub(crate) fn from_name(name: &[u8]) -> Option<Self> {
        match name {
            b"StandardEncoding" => Some(Self::Standard),
            b"WinAnsiEncoding" => Some(Self::WinAnsi),
            b"MacRomanEncoding" => Some(Self::MacRoman),
            b"MacExpertEncoding" => Some(Self::MacExpert),
            _ => None,
        }
    }

    /// The glyph name this encoding gives `code`, or `None` when the code is undefined.
    pub(crate) fn glyph_name(self, code: u8) -> Option<&'static str> {
        let table = match self {
            Self::Standard => &STANDARD,
            Self::WinAnsi => &WIN_ANSI,
            Self::MacRoman => &MAC_ROMAN,
            Self::MacExpert => &MAC_EXPERT,
            Self::Symbol => &SYMBOL,
            Self::ZapfDingbats => &ZAPF_DINGBATS,
        };
        table
            .get(usize::from(code))
            .copied()
            .filter(|name| !name.is_empty())
    }
}

#[cfg(test)]
#[path = "encoding.test.rs"]
mod tests;
