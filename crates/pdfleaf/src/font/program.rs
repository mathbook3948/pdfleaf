use crate::font::cache::Shared;
use crate::font::cff::Cff;
use crate::font::glyph_list::unicode_for_dingbat_name;
use crate::font::sfnt::Sfnt;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const MAX_PROGRAM_BYTES: usize = 32 << 20;
const MAX_TYPE1_ENCODING_BYTES: usize = 32 << 10;
const FONT_FILE_KEYS: [&str; 3] = ["FontFile2", "FontFile3", "FontFile"];

fn type1_encoding(data: &[u8]) -> Option<Vec<Option<String>>> {
    work::add(data.len());
    let start = data.windows(9).position(|window| window == b"/Encoding")?;
    let window = data.get(start + 9..)?;
    let window = window.get(..MAX_TYPE1_ENCODING_BYTES).unwrap_or(window);
    work::add(window.len());
    let text = String::from_utf8_lossy(window);
    let mut tokens = text.split_ascii_whitespace();
    let mut names: Vec<Option<String>> = vec![None; 256];
    let mut seen = false;
    while let Some(token) = tokens.next() {
        match token {
            "StandardEncoding" => return None,
            "dup" => {
                let code = tokens.next().and_then(|code| code.parse::<usize>().ok());
                let name = tokens.next().and_then(|name| name.strip_prefix('/'));
                if let (Some(code), Some(name)) = (code, name)
                    && let Some(slot) = names.get_mut(code)
                {
                    *slot = Some(name.to_string());
                    seen = true;
                }
            }
            "def" | "readonly" if seen => break,
            _ => {}
        }
    }
    seen.then_some(names)
}

fn type1_weight(data: &[u8]) -> Option<String> {
    let clear = data
        .windows(5)
        .position(|window| window == b"eexec")
        .map_or(data, |end| &data[..end]);
    work::add(clear.len());
    let start = clear.windows(7).position(|window| window == b"/Weight")?;
    let rest = &clear[start + 7..];
    let open = rest.iter().position(|byte| !byte.is_ascii_whitespace())?;
    let rest = rest[open..].strip_prefix(b"(")?;
    let close = rest.iter().position(|byte| *byte == b')')?;
    Some(String::from_utf8_lossy(&rest[..close]).into_owned())
}

/// The parts of an embedded font file that give glyphs a Unicode text.
#[derive(Debug, Default)]
pub(crate) struct Program {
    sfnt: Option<Sfnt>,
    cff: Option<Cff>,
    type1_names: Option<Vec<Option<String>>>,
    type1_weight: Option<String>,
    bytes: usize,
}

impl Program {
    /// Reads the font file a font descriptor points at, or `None` when there is none to read.
    ///
    /// A font file that an indirect stream holds is read once per file.
    pub(crate) fn load(resolver: &dyn Resolve, descriptor: &Dictionary) -> Option<Shared<Program>> {
        let (raw, stream) = FONT_FILE_KEYS.iter().find_map(|key| {
            let raw = descriptor.get(key)?;
            match resolver.resolve(raw).ok()? {
                Object::Stream(stream) => Some((raw, stream)),
                _ => None,
            }
        })?;
        let read = || {
            let program = Program::parse(resolver.decode(&stream).ok()?)?;
            let bytes = program.bytes();
            Some((program, bytes))
        };
        match (raw.as_reference(), resolver.font_cache()) {
            (Some(reference), Some(cache)) => cache.program(reference, read),
            _ => read().map(|(program, bytes)| Shared::private(program, bytes)),
        }
    }

    /// Reads a TrueType, OpenType, bare CFF, or Type 1 font file.
    pub(crate) fn parse(data: Vec<u8>) -> Option<Program> {
        let bytes = data.len();
        work::add(1);
        if bytes > MAX_PROGRAM_BYTES {
            return None;
        }
        if data.starts_with(b"%!") || data.first() == Some(&0x80) {
            let type1_names = type1_encoding(&data);
            return Some(Program {
                type1_names,
                type1_weight: type1_weight(&data),
                bytes,
                ..Program::default()
            });
        }
        if data.first() == Some(&1) && data.get(1) == Some(&0) {
            let cff = Cff::parse(&data)?;
            return Some(Program {
                cff: Some(cff),
                bytes,
                ..Program::default()
            });
        }
        let sfnt = Sfnt::parse(data)?;
        let cff = sfnt.table(b"CFF ").and_then(Cff::parse);
        Some(Program {
            sfnt: Some(sfnt),
            cff,
            type1_names: None,
            type1_weight: None,
            bytes,
        })
    }

    /// The weight the font file names for itself, such as `Bold`, from a Type 1 font's clear
    /// text or a CFF top dictionary.
    pub(crate) fn weight(&self) -> Option<&str> {
        self.type1_weight
            .as_deref()
            .or_else(|| self.cff.as_ref()?.weight())
    }

    /// The weight class an OpenType or TrueType font file gives in its `OS/2` table.
    pub(crate) fn weight_class(&self) -> Option<u16> {
        self.sfnt.as_ref()?.weight_class()
    }

    /// The size of the font file, which is what keeping the program costs.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    /// The glyph a character identifier of a composite font selects, given its CIDToGIDMap.
    pub(crate) fn glyph_for_cid(&self, cid: u32, map: Option<&[u8]>) -> Option<u32> {
        if let Some(map) = map {
            let at = usize::try_from(cid).ok()?.checked_mul(2)?;
            let bytes = map.get(at..at + 2)?;
            return Some(u32::from(u16::from_be_bytes([bytes[0], bytes[1]])));
        }
        match (&self.cff, &self.sfnt) {
            (Some(cff), _) => cff.glyph_for_cid(cid),
            (None, Some(_)) => (cid <= 0xFFFF).then_some(cid),
            _ => None,
        }
    }

    /// Whether the character identifiers of a composite font reach this program's glyphs by the
    /// numbering of an Adobe character collection.
    ///
    /// A CFF program says so itself through its `ROS` operator. A TrueType program does not number
    /// glyphs by collection, so it is taken at the word of the font's `/CIDSystemInfo`.
    pub(crate) fn follows_collection(&self, ordering: &str) -> bool {
        match (&self.cff, &self.sfnt) {
            (Some(cff), _) => cff.is_keyed_by("Adobe", ordering),
            (None, Some(_)) => true,
            _ => false,
        }
    }

    /// The text of a glyph, from the Unicode `cmap` or else the glyph's name.
    pub(crate) fn text_for_glyph(&self, glyph: u32) -> Option<String> {
        if let Some(c) = self
            .sfnt
            .as_ref()
            .and_then(|sfnt| sfnt.unicode_of_glyph(glyph))
        {
            return Some(c.to_string());
        }
        let name = self
            .sfnt
            .as_ref()
            .and_then(|sfnt| sfnt.glyph_name(glyph))
            .or_else(|| {
                let cff = self.cff.as_ref()?;
                cff.glyph_name(glyph).map(str::to_string)
            })?;
        unicode_for_dingbat_name(&name)
    }

    /// The name the font's own encoding gives a character code, for Type 1 and CFF fonts.
    pub(crate) fn builtin_name(&self, code: u8) -> Option<String> {
        if let Some(names) = &self.type1_names {
            return names.get(usize::from(code))?.clone();
        }
        let cff = self.cff.as_ref()?;
        let glyph = cff.glyph_for_code(code)?;
        cff.glyph_name(glyph).map(str::to_string)
    }

    /// The text of a character code of a simple font, found through the font file alone.
    pub(crate) fn text_for_code(&self, code: u8) -> Option<String> {
        if let Some(sfnt) = &self.sfnt
            && let Some(glyph) = sfnt.glyph_for_code(code)
            && let Some(text) = self.text_for_glyph(glyph)
        {
            return Some(text);
        }
        let name = self.builtin_name(code)?;
        unicode_for_dingbat_name(&name)
    }
}

#[cfg(test)]
#[path = "program.test.rs"]
mod tests;
