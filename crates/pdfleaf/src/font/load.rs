use std::borrow::Cow;
use std::sync::Arc;

use crate::font::cache::Shared;
use crate::font::cmap::CMap;
use crate::font::encoding::BaseEncoding;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::load::composite::Composite;
use crate::font::load::simple::SimpleSource;
use crate::font::load::simple::simple_glyphs;
use crate::font::load::type3::Type3;
use crate::font::load::type3::type3_bbox_height;
use crate::font::load::type3::type3_extents;
use crate::font::load::type3::type3_matrix;
use crate::font::load::type3::type3_procs;
use crate::font::program::Program;
use crate::font::unicode::expand_ligature;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::text::FontStyle;
use crate::work;

const DEFAULT_ASCENT: f64 = 0.8;
const DEFAULT_DESCENT: f64 = -0.2;
const FLAG_FIXED_PITCH: i64 = 1;
const SYMBOL_AREA: u32 = 0xF000;
const FLAG_ITALIC: i64 = 1 << 6;
const FLAG_FORCE_BOLD: i64 = 1 << 18;
const FONT_OVERHEAD_BYTES: usize = 32 << 10;
const BOLD_WEIGHT: f64 = 600.0;
const CMAP_BYTES_PER_INPUT_BYTE: usize = 16;
const FIRST_OPERATOR_BYTES: usize = 4096;

/// One character code of a shown string, with its text and advance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) code: u32,
    pub(crate) text: Arc<str>,
    pub(crate) width: f64,
    pub(crate) is_word_space: bool,
    pub(crate) vertical: Option<Vertical>,
}

/// How a glyph is placed and advanced in vertical writing mode, for a 1 pt font.
///
/// `advance` is the displacement along the column, negative when it runs down the page.
/// `origin_x` and `origin_y` are the position vector, from the glyph's horizontal origin to
/// the point on the column's center line where the glyph hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vertical {
    pub(crate) advance: f64,
    pub(crate) origin_x: f64,
    pub(crate) origin_y: f64,
}

/// The glyphs of one shown string, in order.
pub(crate) struct Shown<'a> {
    font: &'a Font,
    bytes: &'a [u8],
    position: usize,
}

impl Shown<'_> {
    fn pair_text(&self, composite: &Composite, high: u16) -> String {
        if !(0xD800..=0xDBFF).contains(&high) {
            return String::new();
        }
        let Some(rest) = self.bytes.get(self.position..) else {
            return String::new();
        };
        let (code, length) = composite.encoding.read_code(rest);
        if length == 0 {
            return String::new();
        }
        composite
            .surrogate(code)
            .and_then(|low| char::decode_utf16([high, low]).next()?.ok())
            .map(String::from)
            .unwrap_or_default()
    }
}

impl<'a> Iterator for Shown<'a> {
    type Item = Cow<'a, Glyph>;

    fn next(&mut self) -> Option<Self::Item> {
        match &self.font.kind {
            Kind::Simple(table) => loop {
                let byte = *self.bytes.get(self.position)?;
                self.position += 1;
                if let Some(glyph) = table.get(usize::from(byte)) {
                    return Some(Cow::Borrowed(glyph));
                }
            },
            Kind::Composite(composite) => {
                let rest = self
                    .bytes
                    .get(self.position..)
                    .filter(|rest| !rest.is_empty())?;
                let (code, length) = composite.encoding.read_code(rest);
                if length == 0 {
                    return None;
                }
                self.position += length;
                let mut glyph = composite.glyph(code, length);
                if let Some(unit) = (&*glyph.text == "\u{FFFD}")
                    .then(|| composite.surrogate(code))
                    .flatten()
                {
                    glyph.text = Arc::from(self.pair_text(composite, unit));
                }
                Some(Cow::Owned(glyph))
            }
        }
    }
}

/// The vertical extent of one glyph, for a 1 pt font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extent {
    pub(crate) ascent: f64,
    pub(crate) descent: f64,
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
    measured: bool,
    type3: Option<Type3>,
    retained_bytes: usize,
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

fn descendant_of(resolver: &dyn Resolve, dict: &Dictionary) -> Option<Dictionary> {
    entry(resolver, dict, "DescendantFonts")
        .and_then(|object| object.as_array().and_then(|items| items.first().cloned()))
        .map(|item| resolved(resolver, &item))
        .and_then(|object| object.as_dictionary().cloned())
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

fn is_symbol_font(base_font: &str) -> bool {
    strip_subset_prefix(base_font)
        .to_ascii_lowercase()
        .contains("symbol")
}

fn from_symbol_area(text: String, symbol: bool) -> String {
    let in_area = |c: char| (SYMBOL_AREA..=SYMBOL_AREA + 0xFF).contains(&u32::from(c));
    if !symbol || !text.chars().any(in_area) {
        return text;
    }
    text.chars()
        .map(|c| {
            in_area(c)
                .then(|| u8::try_from(u32::from(c) - SYMBOL_AREA).ok())
                .flatten()
                .and_then(|code| BaseEncoding::Symbol.glyph_name(code))
                .and_then(unicode_for_glyph_name)
                .unwrap_or_else(|| c.to_string())
        })
        .collect()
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

fn shared_cmap(
    resolver: &dyn Resolve,
    raw: Option<&Object>,
    read: impl FnOnce(&Stream) -> Option<(CMap, usize)>,
) -> Option<Shared<CMap>> {
    let raw = raw?;
    let Object::Stream(stream) = resolver.resolve(raw).ok()? else {
        return None;
    };
    let read = || read(&stream);
    match (raw.as_reference(), resolver.font_cache()) {
        (Some(reference), Some(cache)) => cache.cmap(reference, read),
        _ => read().map(|(cmap, bytes)| Shared::private(cmap, bytes)),
    }
}

fn cmap_bytes(decoded: usize) -> usize {
    decoded.saturating_mul(CMAP_BYTES_PER_INPUT_BYTE)
}

fn read_to_unicode(resolver: &dyn Resolve, dict: &Dictionary) -> Option<Shared<CMap>> {
    if let Some(Object::Name(name)) = dict.get("ToUnicode").map(|raw| resolved(resolver, raw))
        && matches!(name.as_bytes(), b"Identity-H" | b"Identity-V")
    {
        return Some(Shared::private(CMap::ucs2(false), 0));
    }
    shared_cmap(resolver, dict.get("ToUnicode"), |stream| {
        let bytes = resolver.decode(stream).ok()?;
        let cmap = CMap::parse(&bytes).ok()?;
        Some((cmap, cmap_bytes(bytes.len())))
    })
}

const BOLD_WORDS: [&str; 5] = ["medi", "demi", "bd", "bld", "bol"];

fn names_bold(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["bold", "black", "heavy", "semibold"]
        .iter()
        .any(|word| lower.contains(word))
        || lower
            .split(|char: char| !char.is_ascii_alphanumeric())
            .any(|word| BOLD_WORDS.contains(&word))
}

fn read_style(
    name: &str,
    descriptor: Option<&Dictionary>,
    program: Option<&Program>,
    resolver: &dyn Resolve,
) -> FontStyle {
    let lower = name.to_ascii_lowercase();
    let flags = descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "Flags"))
        .map_or(0, |flags| flags as i64);
    let weight = descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "FontWeight"))
        .or_else(|| program.and_then(Program::weight_class).map(f64::from));
    let angle = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "ItalicAngle"));
    let bold = flags & FLAG_FORCE_BOLD != 0
        || weight.is_some_and(|weight| weight >= BOLD_WEIGHT)
        || names_bold(name)
        || program.and_then(Program::weight).is_some_and(names_bold);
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
        let descendant = descendant_of(resolver, dict);
        let codeless = descendant.is_none() && entry(resolver, dict, "Encoding").is_none();
        if subtype == b"Type0" && !codeless {
            return Font::load_composite(
                resolver,
                dict,
                &base_font,
                descendant.unwrap_or_default(),
            );
        }
        let subtype = if subtype == b"Type0" {
            b"Type1".to_vec()
        } else {
            subtype
        };
        let descriptor = dictionary_entry(resolver, dict, "FontDescriptor");
        let (scale, scale_y) = if subtype == b"Type3" {
            type3_matrix(resolver, dict)
        } else {
            (0.001, 0.001)
        };
        let program = descriptor
            .as_ref()
            .and_then(|descriptor| Program::load(resolver, descriptor))
            .map(|shared| shared.value);
        let source = SimpleSource {
            resolver,
            dict,
            descriptor: descriptor.as_ref(),
            base_font: &base_font,
            subtype: &subtype,
            program: program.as_deref(),
        };
        let mut glyphs = simple_glyphs(&source, scale);
        let measured = entry(resolver, dict, "Widths")
            .and_then(|object| object.as_array().map(|items| !items.is_empty()))
            .unwrap_or(false);
        let (ascent, descent) = if subtype == b"Type3" {
            type3_extents(resolver, dict, scale_y)
        } else {
            read_extents(resolver, descriptor.as_ref())
        };
        let type3 = (subtype == b"Type3").then(|| {
            Type3::new(
                type3_procs(resolver, dict, &source),
                scale_y,
                type3_bbox_height(resolver, dict, scale_y),
            )
        });
        if let Some(type3) = &type3 {
            type3.read_alternates(resolver, &mut glyphs);
        }
        Font {
            kind: Kind::Simple(glyphs),
            style: Arc::new(read_style(
                &base_font,
                descriptor.as_ref(),
                program.as_deref(),
                resolver,
            )),
            ascent,
            descent,
            vertical: false,
            measured,
            type3,
            retained_bytes: FONT_OVERHEAD_BYTES,
        }
    }
    /// The glyphs of a shown string, one per character code.
    pub(crate) fn shown<'a>(&'a self, bytes: &'a [u8]) -> Shown<'a> {
        work::add(bytes.len());
        Shown {
            font: self,
            bytes,
            position: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn glyphs(&self, bytes: &[u8]) -> Vec<Glyph> {
        self.shown(bytes).map(Cow::into_owned).collect()
    }

    /// The memory a kept copy of the font holds, counting its font file.
    pub(crate) fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    /// The name and style of the font.
    pub(crate) fn style(&self) -> Arc<FontStyle> {
        Arc::clone(&self.style)
    }

    /// The vertical extent of the glyph of `code`.
    ///
    /// A Type3 glyph whose procedure opens with `d1` has the box that it declares, and every
    /// other glyph has the extent of the font.
    pub(crate) fn extent(&self, resolver: &dyn Resolve, code: u32) -> Extent {
        let declared = self.type3.as_ref().and_then(|type3| {
            let code = u8::try_from(code).ok()?;
            type3.glyph_box(resolver, code)
        });
        match declared {
            Some((ascent, descent)) => Extent { ascent, descent },
            None => Extent {
                ascent: self.ascent,
                descent: self.descent,
            },
        }
    }

    /// How many font sizes the text of this font stands, at least 1.
    ///
    /// A Type3 font whose font matrix does not map its glyphs to an em shows its real size through
    /// the boxes of its glyphs, so the font size is taken as that many times larger. It is one
    /// number for the whole font, so that the words of one font are judged by one size.
    pub(crate) fn em(&self, resolver: &dyn Resolve) -> f64 {
        self.type3.as_ref().map_or(1.0, |type3| type3.em(resolver))
    }

    /// Whether the advance of each glyph comes from the font's own widths, so that a glyph
    /// lands where the page draws it.
    ///
    /// A font with `/Widths` still guesses the width of a code outside `FirstChar` to `LastChar`,
    /// and the layout leaves out a clipped word only when all its glyphs are clipped, which makes
    /// such a guess harmless.
    pub(crate) fn is_measured(&self) -> bool {
        self.measured
    }

    /// Whether the glyphs are drawn by procedures of the page, whose own drawing decides which
    /// way up they stand, so that no matrix tells whether they are mirrored.
    pub(crate) fn is_type3(&self) -> bool {
        self.type3.is_some()
    }

    /// Whether the font writes top to bottom.
    pub(crate) fn is_vertical(&self) -> bool {
        self.vertical
    }
}

mod composite;
mod simple;
mod type3;

#[cfg(test)]
#[path = "load.test.rs"]
mod tests;
