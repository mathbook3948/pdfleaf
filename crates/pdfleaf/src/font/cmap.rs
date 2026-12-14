use crate::error::Error;
use crate::error::Result;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::predefined::Collection;
use crate::font::predefined::LegacyChain;
use crate::font::predefined::lookup_range;
use crate::font::spans::Spans;
use crate::syntax::lexer::Lexer;
use crate::syntax::lexer::Token;
use crate::work;

const MAX_ITEMS: usize = 1 << 20;
const MAX_CODE_LENGTH: usize = 4;
const UNKNOWN_CID_BASE: u32 = 1 << 31;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Codespace {
    length: usize,
    low: u32,
    high: u32,
}

impl Codespace {
    fn contains(&self, bytes: &[u8]) -> bool {
        bytes.len() == self.length
            && bytes.iter().enumerate().all(|(index, byte)| {
                let shift = 8 * (self.length - 1 - index) as u32;
                let low = (self.low >> shift) as u8;
                let high = (self.high >> shift) as u8;
                (low..=high).contains(byte)
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum UnicodeTarget {
    Text(String),
    Incrementing(Vec<u16>),
}

impl UnicodeTarget {
    fn text_at(&self, step: u32) -> String {
        match self {
            UnicodeTarget::Text(text) => text.clone(),
            UnicodeTarget::Incrementing(units) => {
                let mut units = units.clone();
                if let Some(last) = units.last_mut() {
                    *last = last.wrapping_add(step as u16);
                }
                decode_units(&units)
            }
        }
    }

    fn unit_at(&self, step: u32) -> Option<u16> {
        match self {
            UnicodeTarget::Incrementing(units) if units.len() == 1 => {
                units.first().map(|unit| unit.wrapping_add(step as u16))
            }
            _ => None,
        }
    }
}

fn target_of(units: Vec<u16>) -> UnicodeTarget {
    if units.len() == 1 {
        UnicodeTarget::Incrementing(units)
    } else {
        UnicodeTarget::Text(decode_units(&units))
    }
}

fn decode_units(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|unit| unit.unwrap_or('\u{FFFD}'))
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum UnicodeForm {
    #[default]
    Ucs2,
    Utf16,
    Utf8,
    Utf32,
}

const UTF8_CODESPACES: [(usize, u32, u32); 4] = [
    (1, 0x00, 0x7F),
    (2, 0xC080, 0xDFBF),
    (3, 0x00E0_8080, 0x00EF_BFBF),
    (4, 0xF080_8080, 0xF7BF_BFBF),
];

fn utf8_text(code: u32) -> Option<String> {
    let bytes = code.to_be_bytes();
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(3);
    let text = std::str::from_utf8(bytes.get(start..)?).ok()?;
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then(|| String::from(first))
}

/// A CMap stream or predefined CMap: its codespaces and what each code maps to.
///
/// Mappings live in disjoint spans, so a range of a million codes is one entry, and a later
/// definition of a code overrides an earlier one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CMap {
    codespaces: Vec<Codespace>,
    cids: Spans<u32>,
    unicode: Spans<UnicodeTarget>,
    use_cmap: Option<Vec<u8>>,
    vertical: bool,
    unicode_coded: bool,
    unicode_form: UnicodeForm,
    layers: Vec<&'static [u32]>,
    collection: Option<Collection>,
}

fn code_value(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0, |value, byte| value << 8 | u32::from(*byte))
}

fn code_of(token: &Token) -> Option<(u32, usize)> {
    match token {
        Token::String(bytes) if (1..=MAX_CODE_LENGTH).contains(&bytes.len()) => {
            Some((code_value(bytes), bytes.len()))
        }
        _ => None,
    }
}

fn cid_of(token: &Token) -> Option<u32> {
    match token {
        Token::Integer(value) => u32::try_from(*value).ok(),
        _ => None,
    }
}

fn destination_units(token: &Token) -> Option<Vec<u16>> {
    let units: Vec<u16> = match token {
        Token::String(bytes) => match bytes.as_slice() {
            [single] => vec![u16::from(*single)],
            _ => bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[high, low]| u16::from(*high) << 8 | u16::from(*low))
                .collect(),
        },
        Token::Name(name) => {
            let text = unicode_for_glyph_name(std::str::from_utf8(name.as_bytes()).ok()?)?;
            text.encode_utf16().collect()
        }
        _ => return None,
    };
    if units.is_empty() { None } else { Some(units) }
}

fn next_in_section(lexer: &mut Lexer) -> Option<Token> {
    let start = lexer.position();
    match lexer.next_token()? {
        Token::Keyword(keyword) => {
            if !keyword.starts_with(b"end") {
                lexer.set_position(start);
            }
            None
        }
        token => Some(token),
    }
}

fn array_elements(lexer: &mut Lexer) -> Vec<Token> {
    let mut elements = Vec::new();
    loop {
        let start = lexer.position();
        match lexer.next_token() {
            None | Some(Token::ArrayEnd) => break,
            Some(Token::Keyword(_)) => {
                lexer.set_position(start);
                break;
            }
            Some(token) => elements.push(token),
        }
    }
    elements
}

impl CMap {
    /// Read a CMap stream. Malformed entries are skipped; only the entry cap is an error.
    pub(crate) fn parse(bytes: &[u8]) -> Result<CMap> {
        let mut lexer = Lexer::new(bytes, 0);
        let mut cmap = CMap::default();
        let mut previous: Option<Token> = None;
        while let Some(token) = lexer.next_token() {
            match &token {
                Token::Keyword(keyword) => match keyword.as_slice() {
                    b"begincodespacerange" => cmap.read_codespaces(&mut lexer)?,
                    b"begincidrange" => cmap.read_cid_ranges(&mut lexer)?,
                    b"begincidchar" => cmap.read_cid_chars(&mut lexer)?,
                    b"beginbfchar" => cmap.read_bf_chars(&mut lexer)?,
                    b"beginbfrange" => cmap.read_bf_ranges(&mut lexer)?,
                    b"usecmap" => {
                        if let Some(Token::Name(name)) = &previous {
                            cmap.use_cmap = Some(name.as_bytes().to_vec());
                        }
                    }
                    _ => {}
                },
                Token::Integer(value) => {
                    if matches!(&previous, Some(Token::Name(name)) if name.is("WMode")) {
                        cmap.vertical = *value == 1;
                    }
                }
                _ => {}
            }
            previous = Some(token);
        }
        Ok(cmap)
    }

    /// Identity-H or Identity-V: two-byte codes 0000 to FFFF, each its own CID.
    pub(crate) fn identity(vertical: bool) -> CMap {
        CMap {
            codespaces: vec![Codespace {
                length: 2,
                low: 0,
                high: 0xFFFF,
            }],
            cids: Spans::default(),
            vertical,
            ..CMap::default()
        }
        .with_cids(0, 0xFFFF, 0)
    }

    fn utf16(vertical: bool) -> CMap {
        let mut cmap = CMap::ucs2(vertical);
        cmap.set_unknown_cids();
        cmap.codespaces = vec![
            Codespace {
                length: 2,
                low: 0,
                high: 0xD7FF,
            },
            Codespace {
                length: 4,
                low: 0xD800_DC00,
                high: 0xDBFF_DFFF,
            },
            Codespace {
                length: 2,
                low: 0xE000,
                high: 0xFFFF,
            },
        ];
        cmap.unicode_form = UnicodeForm::Utf16;
        cmap
    }

    fn utf8(vertical: bool) -> CMap {
        let mut cmap = CMap {
            codespaces: UTF8_CODESPACES
                .iter()
                .map(|(length, low, high)| Codespace {
                    length: *length,
                    low: *low,
                    high: *high,
                })
                .collect(),
            vertical,
            unicode_coded: true,
            unicode_form: UnicodeForm::Utf8,
            ..CMap::default()
        };
        cmap.set_unknown_cids();
        cmap
    }

    fn utf32(vertical: bool) -> CMap {
        let mut cmap = CMap {
            codespaces: vec![Codespace {
                length: 4,
                low: 0,
                high: 0x0010_FFFF,
            }],
            vertical,
            unicode_coded: true,
            unicode_form: UnicodeForm::Utf32,
            ..CMap::default()
        };
        cmap.set_unknown_cids();
        cmap
    }

    fn set_unknown_cids(&mut self) {
        self.cids = Spans::default();
        self.cids.insert(0, 0x7FFF_FFFF, UNKNOWN_CID_BASE);
        self.cids.insert(0x8000_0000, u32::MAX, UNKNOWN_CID_BASE);
    }

    fn legacy(chain: &LegacyChain) -> CMap {
        let mut codespaces: Vec<Codespace> = chain
            .codespaces()
            .map(|(length, low, high)| Codespace { length, low, high })
            .collect();
        work::add(codespaces.len());
        codespaces.sort_by_key(|codespace| (codespace.length, codespace.low, codespace.high));
        codespaces.dedup();
        CMap {
            codespaces,
            vertical: chain.is_vertical(),
            layers: chain.layers(),
            collection: chain.collection(),
            ..CMap::default()
        }
    }

    /// Two-byte codes that are their own Unicode text, as a Unicode-coded UCS-2 CMap has them.
    pub(crate) fn ucs2(vertical: bool) -> CMap {
        let mut cmap = CMap::identity(vertical);
        cmap.cids = Spans::default();
        cmap.cids.insert(0, 0xFFFF, UNKNOWN_CID_BASE);
        cmap.unicode
            .insert(0, 0xFFFF, UnicodeTarget::Incrementing(vec![0]));
        cmap.unicode_coded = true;
        cmap
    }

    /// The predefined CMap with this name: Identity-H, Identity-V, the Unicode-coded ones, and the
    /// multibyte legacy ones of the Adobe character collections.
    pub(crate) fn predefined(name: &[u8]) -> Option<CMap> {
        match name {
            b"Identity-H" => return Some(CMap::identity(false)),
            b"Identity-V" => return Some(CMap::identity(true)),
            _ => {}
        }
        let text = std::str::from_utf8(name).ok()?;
        if let Some(chain) = LegacyChain::find(text) {
            return Some(CMap::legacy(&chain));
        }
        let vertical = match text.rsplit_once('-')? {
            (_, "H") => false,
            (_, "V") => true,
            _ => return None,
        };
        if !text.starts_with("Uni") {
            return None;
        }
        if text.contains("-UCS2-") {
            Some(CMap::ucs2(vertical))
        } else if text.contains("-UTF16-") {
            Some(CMap::utf16(vertical))
        } else if text.contains("-UTF8-") {
            Some(CMap::utf8(vertical))
        } else {
            text.contains("-UTF32-").then(|| CMap::utf32(vertical))
        }
    }

    /// Read one character code from the start of `bytes`: the code and how many bytes it used.
    pub(crate) fn read_code(&self, bytes: &[u8]) -> (u32, usize) {
        for length in 1..=MAX_CODE_LENGTH.min(bytes.len()) {
            let Some(candidate) = bytes.get(..length) else {
                break;
            };
            if self
                .codespaces
                .iter()
                .any(|codespace| codespace.contains(candidate))
            {
                return (code_value(candidate), length);
            }
        }
        match bytes.first() {
            Some(byte) => (u32::from(*byte), 1),
            None => (0, 0),
        }
    }

    /// Whether the CMap defines any codespace range.
    pub(crate) fn has_codespace(&self) -> bool {
        !self.codespaces.is_empty()
    }

    /// The CID a code maps to.
    pub(crate) fn cid(&self, code: u32) -> Option<u32> {
        if let Some((base, step)) = self.cids.get(code) {
            return base.checked_add(step);
        }
        self.layers
            .iter()
            .find_map(|ranges| lookup_range(ranges, code))
    }

    /// The Unicode text a code maps to through `bfchar` and `bfrange`.
    pub(crate) fn unicode(&self, code: u32) -> Option<String> {
        let (target, step) = self.unicode.get(code)?;
        Some(target.text_at(step))
    }

    /// The UTF-16 surrogate a code maps to on its own, half of a character that the next or the
    /// previous code completes.
    pub(crate) fn surrogate(&self, code: u32) -> Option<u16> {
        let (target, step) = self.unicode.get(code)?;
        target
            .unit_at(step)
            .filter(|unit| (0xD800..=0xDFFF).contains(unit))
    }

    /// Whether `bfchar` or `bfrange` maps the code at all.
    pub(crate) fn maps(&self, code: u32) -> bool {
        self.unicode.get(code).is_some()
    }

    /// The surrogate a code stands for when the CMap itself is UCS-2 coded.
    pub(crate) fn coded_surrogate(&self, code: u32) -> Option<u16> {
        (self.unicode_coded && self.unicode_form == UnicodeForm::Ucs2)
            .then(|| self.surrogate(code))
            .flatten()
    }

    /// The identifier a `bfchar` or `bfrange` entry names, for an encoding CMap that misuses them as CIDs.
    pub(crate) fn bf_cid(&self, code: u32) -> Option<u32> {
        let text = self.unicode(code)?;
        let mut chars = text.chars();
        let first = chars.next()?;
        chars.next().is_none().then_some(u32::from(first))
    }

    /// The text a code stands for when the CMap itself is Unicode-coded, as UniJIS-UCS2-H is.
    pub(crate) fn coded_unicode(&self, code: u32) -> Option<String> {
        if !self.unicode_coded {
            return None;
        }
        match self.unicode_form {
            UnicodeForm::Utf16 if code > 0xFFFF => {
                let units = [(code >> 16) as u16, code as u16];
                Some(decode_units(&units)).filter(|text| !text.contains('\u{FFFD}'))
            }
            UnicodeForm::Utf8 => utf8_text(code),
            UnicodeForm::Utf32 => char::from_u32(code).map(String::from),
            UnicodeForm::Ucs2 | UnicodeForm::Utf16 => self.unicode(code),
        }
    }

    /// The character collection the CMap's codes map into, for a legacy predefined CMap.
    pub(crate) fn collection(&self) -> Option<Collection> {
        self.collection
    }

    /// The name given to `usecmap`.
    pub(crate) fn use_cmap(&self) -> Option<&[u8]> {
        self.use_cmap.as_deref()
    }

    /// Whether the CMap sets `/WMode 1`.
    pub(crate) fn is_vertical(&self) -> bool {
        self.vertical
    }

    /// Fill the gaps of this CMap from the parent named by `usecmap`; own entries win.
    pub(crate) fn merge_parent(&mut self, parent: &CMap) {
        work::add(
            (parent.codespaces.len() + self.codespaces.len())
                .saturating_add(parent.cids.len() + self.cids.len())
                .saturating_add(parent.unicode.len() + self.unicode.len()),
        );
        let mut codespaces = parent.codespaces.clone();
        codespaces.extend_from_slice(&self.codespaces);
        codespaces.sort_by_key(|codespace| (codespace.length, codespace.low, codespace.high));
        codespaces.dedup();
        self.codespaces = codespaces;
        let mut cids = parent.cids.clone();
        cids.overlay(&self.cids);
        self.cids = cids;
        let mut unicode = parent.unicode.clone();
        unicode.overlay(&self.unicode);
        self.unicode = unicode;
        self.unicode_coded |= parent.unicode_coded;
        if parent.unicode_coded {
            self.unicode_form = parent.unicode_form;
        }
        self.layers.extend_from_slice(&parent.layers);
        self.collection = self.collection.or(parent.collection);
    }

    fn with_cids(mut self, low: u32, high: u32, cid: u32) -> Self {
        self.cids.insert(low, high, cid);
        self
    }

    fn ensure_room(&self) -> Result<()> {
        let size = self.codespaces.len() + self.cids.len() + self.unicode.len();
        if size >= MAX_ITEMS {
            return Err(Error::limit("CMap has too many entries"));
        }
        Ok(())
    }

    fn add_cids(&mut self, low: u32, high: u32, cid: u32) -> Result<()> {
        self.ensure_room()?;
        self.cids.insert(low, high, cid);
        Ok(())
    }

    fn add_unicode(&mut self, low: u32, high: u32, target: UnicodeTarget) -> Result<()> {
        self.ensure_room()?;
        self.unicode.insert(low, high, target);
        Ok(())
    }

    fn read_codespaces(&mut self, lexer: &mut Lexer) -> Result<()> {
        while let Some(first) = next_in_section(lexer) {
            let Some(second) = next_in_section(lexer) else {
                break;
            };
            if let (Some((low, low_length)), Some((high, high_length))) =
                (code_of(&first), code_of(&second))
                && low_length == high_length
            {
                self.ensure_room()?;
                self.codespaces.push(Codespace {
                    length: low_length,
                    low,
                    high,
                });
            }
        }
        Ok(())
    }

    fn read_cid_ranges(&mut self, lexer: &mut Lexer) -> Result<()> {
        while let Some(first) = next_in_section(lexer) {
            let Some(second) = next_in_section(lexer) else {
                break;
            };
            let Some(third) = next_in_section(lexer) else {
                break;
            };
            if let (Some((low, low_length)), Some((high, high_length)), Some(cid)) =
                (code_of(&first), code_of(&second), cid_of(&third))
                && low_length == high_length
                && low <= high
            {
                self.add_cids(low, high, cid)?;
            }
        }
        Ok(())
    }

    fn read_cid_chars(&mut self, lexer: &mut Lexer) -> Result<()> {
        while let Some(first) = next_in_section(lexer) {
            let Some(second) = next_in_section(lexer) else {
                break;
            };
            if let (Some((code, _)), Some(cid)) = (code_of(&first), cid_of(&second)) {
                self.add_cids(code, code, cid)?;
            }
        }
        Ok(())
    }

    fn read_bf_chars(&mut self, lexer: &mut Lexer) -> Result<()> {
        while let Some(first) = next_in_section(lexer) {
            let Some(second) = next_in_section(lexer) else {
                break;
            };
            if let (Some((code, _)), Some(units)) = (code_of(&first), destination_units(&second)) {
                self.add_unicode(code, code, target_of(units))?;
            }
        }
        Ok(())
    }

    fn read_bf_ranges(&mut self, lexer: &mut Lexer) -> Result<()> {
        while let Some(first) = next_in_section(lexer) {
            let Some(second) = next_in_section(lexer) else {
                break;
            };
            let Some(third) = next_in_section(lexer) else {
                break;
            };
            let (Some((low, low_length)), Some((high, high_length))) =
                (code_of(&first), code_of(&second))
            else {
                if third == Token::ArrayStart {
                    array_elements(lexer);
                }
                continue;
            };
            let valid = low_length == high_length && low <= high;
            if third == Token::ArrayStart {
                let elements = array_elements(lexer);
                if valid {
                    self.add_array_range(low, high, &elements)?;
                }
            } else if valid && let Some(units) = destination_units(&third) {
                self.add_incrementing_range(low, high, &units)?;
            }
        }
        Ok(())
    }

    fn add_array_range(&mut self, low: u32, high: u32, elements: &[Token]) -> Result<()> {
        work::add(elements.len());
        for (code, element) in (low..=high).zip(elements) {
            if let Some(units) = destination_units(element) {
                self.add_unicode(code, code, target_of(units))?;
            }
        }
        Ok(())
    }

    fn add_incrementing_range(&mut self, low: u32, high: u32, units: &[u16]) -> Result<()> {
        self.add_unicode(low, high, UnicodeTarget::Incrementing(units.to_vec()))
    }
}

#[cfg(test)]
#[path = "cmap.test.rs"]
mod tests;
