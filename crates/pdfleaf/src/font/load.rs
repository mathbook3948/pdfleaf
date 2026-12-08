use std::collections::HashMap;
use std::sync::Arc;

use crate::font::cmap::CMap;
use crate::font::encoding::BaseEncoding;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::unicode::expand_ligature;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::FontStyle;
use crate::work;

const DEFAULT_WIDTH: f64 = 0.5;
const DEFAULT_COMPOSITE_WIDTH: f64 = 1.0;
const DEFAULT_ASCENT: f64 = 0.8;
const DEFAULT_DESCENT: f64 = -0.2;
const MAX_WIDTH_ENTRIES: usize = 1 << 20;
const FLAG_FIXED_PITCH: i64 = 1;
const FLAG_SYMBOLIC: i64 = 1 << 2;
const FLAG_ITALIC: i64 = 1 << 6;
const FLAG_FORCE_BOLD: i64 = 1 << 18;
const BOLD_WEIGHT: f64 = 600.0;

/// One character code of a shown string, with its text and advance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) code: u32,
    pub(crate) text: String,
    pub(crate) width: f64,
    pub(crate) is_word_space: bool,
}

struct CidWidths {
    singles: HashMap<u32, f64>,
    ranges: Vec<(u32, u32, f64)>,
}

#[derive(Debug)]
struct Composite {
    encoding: CMap,
    to_unicode: Option<CMap>,
    single_widths: HashMap<u32, f64>,
    range_widths: Vec<(u32, u32, f64)>,
    default_width: f64,
}

impl Composite {
    fn width(&self, cid: u32) -> f64 {
        if let Some(width) = self.single_widths.get(&cid) {
            return *width;
        }
        work::add(self.range_widths.len());
        self.range_widths
            .iter()
            .find(|(first, last, _)| (*first..=*last).contains(&cid))
            .map_or(self.default_width, |(_, _, width)| *width)
    }

    fn glyph(&self, code: u32, length: usize) -> Glyph {
        let cid = self.encoding.cid(code).unwrap_or(code);
        let text = self
            .to_unicode
            .as_ref()
            .and_then(|cmap| cmap.unicode(code))
            .map(|text| clean_text(&text))
            .unwrap_or_default();
        Glyph {
            code,
            text,
            width: self.width(cid),
            is_word_space: length == 1 && code == 32,
        }
    }
}

#[derive(Debug)]
enum Kind {
    Simple(Vec<Glyph>),
    Composite(Box<Composite>),
}

/// A font of a page, loaded for decoding shown strings.
#[derive(Debug)]
pub(crate) struct Font {
    kind: Kind,
    style: Arc<FontStyle>,
    ascent: f64,
    descent: f64,
    vertical: bool,
}

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    resolver.resolve(object).unwrap_or(Object::Null)
}

fn entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Object> {
    match resolved(resolver, dict.get(key)?) {
        Object::Null => None,
        object => Some(object),
    }
}

fn number_entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<f64> {
    entry(resolver, dict, key)?.as_number()
}

fn numbers(resolver: &dyn Resolve, object: &Object) -> Vec<Option<f64>> {
    object
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|item| resolved(resolver, item).as_number())
        .collect()
}

fn dictionary_entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Dictionary> {
    entry(resolver, dict, key)?.as_dictionary().cloned()
}

fn clean_text(text: &str) -> String {
    work::add(text.len());
    let mut cleaned = String::new();
    for c in text.chars() {
        if let Some(expanded) = expand_ligature(c) {
            cleaned.push_str(expanded);
        } else if c == '\u{A0}' {
            cleaned.push(' ');
        } else if !c.is_control() || c == '\t' {
            cleaned.push(c);
        }
    }
    cleaned
}

fn strip_subset_prefix(name: &str) -> &str {
    match name.split_once('+') {
        Some((prefix, rest))
            if prefix.len() == 6 && prefix.bytes().all(|byte| byte.is_ascii_uppercase()) =>
        {
            rest
        }
        _ => name,
    }
}

fn read_to_unicode(resolver: &dyn Resolve, dict: &Dictionary) -> Option<CMap> {
    let Object::Stream(stream) = entry(resolver, dict, "ToUnicode")? else {
        return None;
    };
    let bytes = resolver.decode(&stream).ok()?;
    CMap::parse(&bytes).ok()
}

fn read_encoding_cmap(resolver: &dyn Resolve, dict: &Dictionary) -> CMap {
    let identity = CMap::identity(false);
    let mut cmap = match entry(resolver, dict, "Encoding") {
        Some(Object::Name(name)) => CMap::predefined(name.as_bytes()).unwrap_or(identity),
        Some(Object::Stream(stream)) => {
            let parsed = resolver
                .decode(&stream)
                .ok()
                .and_then(|bytes| CMap::parse(&bytes).ok());
            let mut parsed = parsed.unwrap_or_default();
            if let Some(parent) = parsed.use_cmap().and_then(CMap::predefined) {
                parsed.merge_parent(&parent);
            }
            if !parsed.has_codespace() {
                parsed.merge_parent(&identity);
            }
            parsed
        }
        _ => identity,
    };
    if !cmap.has_codespace() {
        cmap.merge_parent(&CMap::identity(false));
    }
    cmap
}

fn read_composite_widths(resolver: &dyn Resolve, descendant: &Dictionary) -> CidWidths {
    let mut singles = HashMap::new();
    let mut ranges = Vec::new();
    let Some(Object::Array(items)) = entry(resolver, descendant, "W") else {
        return CidWidths { singles, ranges };
    };
    work::add(items.len());
    let items: Vec<Object> = items.iter().map(|item| resolved(resolver, item)).collect();
    let mut index = 0;
    while let Some(first) = items.get(index).and_then(Object::as_integer) {
        let Ok(first) = u32::try_from(first) else {
            break;
        };
        match items.get(index + 1) {
            Some(Object::Array(widths)) => {
                work::add(widths.len());
                for (offset, width) in numbers(resolver, &Object::Array(widths.clone()))
                    .into_iter()
                    .enumerate()
                {
                    let cid = u32::try_from(offset)
                        .ok()
                        .and_then(|offset| first.checked_add(offset));
                    if let (Some(cid), Some(width)) = (cid, width)
                        && singles.len() < MAX_WIDTH_ENTRIES
                    {
                        singles.insert(cid, width / 1000.0);
                    }
                }
                index += 2;
            }
            Some(last) => {
                let last = last.as_integer().and_then(|last| u32::try_from(last).ok());
                let width = items.get(index + 2).and_then(Object::as_number);
                if let (Some(last), Some(width)) = (last, width)
                    && ranges.len() < MAX_WIDTH_ENTRIES
                {
                    ranges.push((first, last, width / 1000.0));
                }
                index += 3;
            }
            None => break,
        }
    }
    CidWidths { singles, ranges }
}

fn read_style(name: &str, descriptor: Option<&Dictionary>, resolver: &dyn Resolve) -> FontStyle {
    let lower = name.to_ascii_lowercase();
    let flags = descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "Flags"))
        .map_or(0, |flags| flags as i64);
    let weight = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "FontWeight"));
    let angle = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "ItalicAngle"));
    let bold = flags & FLAG_FORCE_BOLD != 0
        || weight.is_some_and(|weight| weight >= BOLD_WEIGHT)
        || ["bold", "black", "heavy", "semibold"]
            .iter()
            .any(|word| lower.contains(word));
    let italic = flags & FLAG_ITALIC != 0
        || angle.is_some_and(|angle| angle != 0.0)
        || lower.contains("italic")
        || lower.contains("oblique");
    let monospace =
        flags & FLAG_FIXED_PITCH != 0 || lower.contains("courier") || lower.contains("mono");
    FontStyle {
        name: name.to_string(),
        bold,
        italic,
        monospace,
    }
}

fn read_extents(resolver: &dyn Resolve, descriptor: Option<&Dictionary>) -> (f64, f64) {
    let ascent = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "Ascent"));
    let descent = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "Descent"));
    match (ascent, descent) {
        (Some(ascent), Some(descent))
            if ascent > 0.0 && ascent <= 2000.0 && (-1500.0..0.0).contains(&descent) =>
        {
            (ascent / 1000.0, descent / 1000.0)
        }
        _ => (DEFAULT_ASCENT, DEFAULT_DESCENT),
    }
}

fn builtin_encoding(name: &str) -> Option<BaseEncoding> {
    match name {
        "Symbol" => Some(BaseEncoding::Symbol),
        "ZapfDingbats" => Some(BaseEncoding::ZapfDingbats),
        _ => None,
    }
}

fn apply_differences(names: &mut [Option<String>], differences: &[Object]) {
    let mut code = 0usize;
    work::add(differences.len());
    for item in differences {
        match item {
            Object::Name(name) => {
                if let Some(slot) = names.get_mut(code) {
                    *slot = Some(String::from_utf8_lossy(name.as_bytes()).into_owned());
                }
                code += 1;
            }
            other => {
                if let Some(next) = other
                    .as_integer()
                    .and_then(|next| usize::try_from(next).ok())
                {
                    code = next;
                }
            }
        }
    }
}

fn is_printable_latin1(code: u8) -> bool {
    matches!(code, 0x20..=0x7E | 0xA0..=0xFF)
}

struct SimpleSource<'a> {
    resolver: &'a dyn Resolve,
    dict: &'a Dictionary,
    descriptor: Option<&'a Dictionary>,
    base_font: &'a str,
    subtype: &'a [u8],
}

fn glyph_names(source: &SimpleSource) -> Vec<Option<String>> {
    let builtin = builtin_encoding(source.base_font);
    let encoding = entry(source.resolver, source.dict, "Encoding");
    let (named, differences) = match &encoding {
        Some(Object::Name(name)) => (BaseEncoding::from_name(name.as_bytes()), Vec::new()),
        Some(Object::Dictionary(dict)) => {
            let base = entry(source.resolver, dict, "BaseEncoding").and_then(|base| {
                base.as_name()
                    .and_then(|name| BaseEncoding::from_name(name.as_bytes()))
            });
            let differences = entry(source.resolver, dict, "Differences")
                .and_then(|object| object.as_array().map(<[Object]>::to_vec))
                .unwrap_or_default();
            let differences = differences
                .iter()
                .map(|item| resolved(source.resolver, item))
                .collect();
            (base, differences)
        }
        _ => (None, Vec::new()),
    };
    let base = builtin.or(named).unwrap_or(BaseEncoding::Standard);
    let mut names: Vec<Option<String>> = (0..=255u8)
        .map(|code| base.glyph_name(code).map(str::to_string))
        .collect();
    apply_differences(&mut names, &differences);
    names
}

fn simple_glyphs(source: &SimpleSource, matrix_scale: f64) -> Vec<Glyph> {
    let resolver = source.resolver;
    let to_unicode = read_to_unicode(resolver, source.dict);
    let names = glyph_names(source);
    let first = number_entry(resolver, source.dict, "FirstChar").map_or(0, |first| first as i64);
    let widths = entry(resolver, source.dict, "Widths")
        .map(|object| numbers(resolver, &object))
        .unwrap_or_default();
    let missing = source
        .descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "MissingWidth"))
        .map(|width| width * matrix_scale);
    let symbolic = source
        .descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "Flags"))
        .is_none_or(|flags| flags as i64 & FLAG_SYMBOLIC != 0);
    let latin1_fallback = source.subtype == b"TrueType" && symbolic;
    work::add(256 + widths.len());
    (0..=255u8)
        .map(|byte| {
            let code = u32::from(byte);
            let from_cmap = to_unicode
                .as_ref()
                .and_then(|cmap| cmap.unicode(code))
                .map(|text| clean_text(&text))
                .filter(|text| !text.is_empty());
            let from_name = || {
                names
                    .get(usize::from(byte))
                    .and_then(Option::as_deref)
                    .and_then(unicode_for_glyph_name)
                    .map(|text| clean_text(&text))
                    .filter(|text| !text.is_empty())
            };
            let from_latin1 = || {
                (latin1_fallback && is_printable_latin1(byte))
                    .then(|| clean_text(&char::from(byte).to_string()))
            };
            let text = from_cmap
                .or_else(from_name)
                .or_else(from_latin1)
                .unwrap_or_default();
            let index = i64::from(byte) - first;
            let width = usize::try_from(index)
                .ok()
                .and_then(|index| widths.get(index).copied().flatten())
                .map(|width| width * matrix_scale)
                .or(missing)
                .unwrap_or(DEFAULT_WIDTH);
            Glyph {
                code,
                text,
                width,
                is_word_space: byte == 32,
            }
        })
        .collect()
}

fn type3_scale(resolver: &dyn Resolve, dict: &Dictionary) -> f64 {
    entry(resolver, dict, "FontMatrix")
        .map(|matrix| numbers(resolver, &matrix))
        .and_then(|matrix| matrix.first().copied().flatten())
        .filter(|scale| scale.is_finite() && *scale != 0.0)
        .unwrap_or(0.001)
}

impl Font {
    /// Reads a font dictionary; whatever cannot be read falls back to a default.
    pub(crate) fn load(resolver: &dyn Resolve, dict: &Dictionary) -> Font {
        let subtype = entry(resolver, dict, "Subtype")
            .and_then(|object| object.as_name().map(|name| name.as_bytes().to_vec()))
            .unwrap_or_default();
        let base_font = entry(resolver, dict, "BaseFont")
            .and_then(|object| {
                object
                    .as_name()
                    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            })
            .unwrap_or_default();
        let base_font = strip_subset_prefix(&base_font).to_string();
        if subtype == b"Type0" {
            return Font::load_composite(resolver, dict, &base_font);
        }
        let descriptor = dictionary_entry(resolver, dict, "FontDescriptor");
        let scale = if subtype == b"Type3" {
            type3_scale(resolver, dict)
        } else {
            0.001
        };
        let source = SimpleSource {
            resolver,
            dict,
            descriptor: descriptor.as_ref(),
            base_font: &base_font,
            subtype: &subtype,
        };
        let glyphs = simple_glyphs(&source, scale);
        let (ascent, descent) = read_extents(resolver, descriptor.as_ref());
        Font {
            kind: Kind::Simple(glyphs),
            style: Arc::new(read_style(&base_font, descriptor.as_ref(), resolver)),
            ascent,
            descent,
            vertical: false,
        }
    }

    fn load_composite(resolver: &dyn Resolve, dict: &Dictionary, base_font: &str) -> Font {
        let descendant = entry(resolver, dict, "DescendantFonts")
            .and_then(|object| object.as_array().and_then(|items| items.first().cloned()))
            .map(|item| resolved(resolver, &item))
            .and_then(|object| object.as_dictionary().cloned())
            .unwrap_or_default();
        let descriptor = dictionary_entry(resolver, &descendant, "FontDescriptor")
            .or_else(|| dictionary_entry(resolver, dict, "FontDescriptor"));
        let encoding = read_encoding_cmap(resolver, dict);
        let vertical = encoding.is_vertical();
        let widths = read_composite_widths(resolver, &descendant);
        let default_width = number_entry(resolver, &descendant, "DW")
            .map_or(DEFAULT_COMPOSITE_WIDTH, |width| width / 1000.0);
        let (ascent, descent) = read_extents(resolver, descriptor.as_ref());
        Font {
            kind: Kind::Composite(Box::new(Composite {
                encoding,
                to_unicode: read_to_unicode(resolver, dict),
                single_widths: widths.singles,
                range_widths: widths.ranges,
                default_width,
            })),
            style: Arc::new(read_style(base_font, descriptor.as_ref(), resolver)),
            ascent,
            descent,
            vertical,
        }
    }

    /// The glyphs of a shown string, one per character code.
    pub(crate) fn glyphs(&self, bytes: &[u8]) -> Vec<Glyph> {
        work::add(bytes.len());
        match &self.kind {
            Kind::Simple(table) => bytes
                .iter()
                .filter_map(|byte| table.get(usize::from(*byte)).cloned())
                .collect(),
            Kind::Composite(composite) => {
                let mut glyphs = Vec::new();
                let mut position = 0;
                while let Some(rest) = bytes.get(position..).filter(|rest| !rest.is_empty()) {
                    let (code, length) = composite.encoding.read_code(rest);
                    if length == 0 {
                        break;
                    }
                    glyphs.push(composite.glyph(code, length));
                    position += length;
                }
                glyphs
            }
        }
    }

    /// The name and style of the font.
    pub(crate) fn style(&self) -> Arc<FontStyle> {
        Arc::clone(&self.style)
    }

    /// The height above the baseline, for a 1 pt font.
    pub(crate) fn ascent(&self) -> f64 {
        self.ascent
    }

    /// The depth below the baseline, for a 1 pt font; negative.
    pub(crate) fn descent(&self) -> f64 {
        self.descent
    }

    /// Whether the font writes top to bottom.
    pub(crate) fn is_vertical(&self) -> bool {
        self.vertical
    }
}

#[cfg(test)]
#[path = "load.test.rs"]
mod tests;
