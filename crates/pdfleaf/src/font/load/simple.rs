use std::sync::Arc;

use super::Glyph;
use super::clean_text;
use super::entry;
use super::from_symbol_area;
use super::is_symbol_font;
use super::number_entry;
use super::numbers;
use super::read_to_unicode;
use super::resolved;
use crate::font::encoding::BaseEncoding;
use crate::font::glyph_list::unicode_for_dingbat_name;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::program::Program;
use crate::font::standard::StandardWidths;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const DEFAULT_WIDTH: f64 = 0.5;
const FLAG_SYMBOLIC: i64 = 1 << 2;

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

fn names_its_code(name: &str, code: u8) -> bool {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    digits.len() < name.len() && digits.parse::<u8>().is_ok_and(|named| named == code)
}

fn code_named_text(name: &str, code: u8) -> Option<String> {
    (names_its_code(name, code) && is_printable_latin1(code)).then(|| char::from(code).to_string())
}

fn is_printable_ascii(code: u8) -> bool {
    matches!(code, 0x20..=0x7E)
}

fn is_printable_latin1(code: u8) -> bool {
    matches!(code, 0x20..=0x7E | 0xA0..=0xFF)
}

pub(super) struct SimpleSource<'a> {
    pub(super) resolver: &'a dyn Resolve,
    pub(super) dict: &'a Dictionary,
    pub(super) descriptor: Option<&'a Dictionary>,
    pub(super) base_font: &'a str,
    pub(super) subtype: &'a [u8],
    pub(super) program: Option<&'a Program>,
}

pub(super) fn glyph_names(source: &SimpleSource) -> Vec<Option<String>> {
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
    let base = builtin.or(named);
    let standard = |code: u8| BaseEncoding::Standard.glyph_name(code).map(str::to_string);
    let mut names: Vec<Option<String>> = (0..=255u8)
        .map(|code| match base {
            Some(base) => base.glyph_name(code).map(str::to_string),
            None => source
                .program
                .and_then(|program| program.builtin_name(code))
                .or_else(|| standard(code)),
        })
        .collect();
    apply_differences(&mut names, &differences);
    names
}

pub(super) fn simple_glyphs(source: &SimpleSource, matrix_scale: f64) -> Vec<Glyph> {
    let resolver = source.resolver;
    let to_unicode = read_to_unicode(resolver, source.dict).map(|shared| shared.value);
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
    let type3 = source.subtype == b"Type3";
    let symbol = is_symbol_font(source.base_font);
    let standard = (!type3)
        .then(|| StandardWidths::for_font(source.base_font))
        .flatten();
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
                let name = names.get(usize::from(byte)).and_then(Option::as_deref)?;
                let text = if type3 {
                    unicode_for_glyph_name(name)
                        .or_else(|| code_named_text(name, byte))
                        .or_else(|| {
                            (!names_its_code(name, byte))
                                .then(|| unicode_for_dingbat_name(name))
                                .flatten()
                        })
                } else {
                    unicode_for_dingbat_name(name)
                };
                text.map(|text| clean_text(&text))
                    .filter(|text| !text.is_empty())
            };
            let from_program = || {
                let text = source.program?.text_for_code(byte)?;
                Some(clean_text(&text)).filter(|text| !text.is_empty())
            };
            let from_latin1 = || {
                let readable = if type3 {
                    is_printable_ascii(byte)
                } else {
                    latin1_fallback && is_printable_latin1(byte)
                };
                readable.then(|| clean_text(&char::from(byte).to_string()))
            };
            let text = from_symbol_area(
                from_cmap
                    .or_else(from_name)
                    .or_else(from_program)
                    .or_else(from_latin1)
                    .unwrap_or_default(),
                symbol,
            );
            let index = i64::from(byte) - first;
            let width = usize::try_from(index)
                .ok()
                .and_then(|index| widths.get(index).copied().flatten())
                .map(|width| width * matrix_scale)
                .or_else(|| {
                    let glyph = names.get(usize::from(byte)).and_then(Option::as_deref)?;
                    standard
                        .as_ref()?
                        .width(glyph)
                        .map(|width| width * matrix_scale)
                })
                .or(missing)
                .unwrap_or(DEFAULT_WIDTH);
            Glyph {
                code,
                text: Arc::from(text),
                width,
                is_word_space: byte == 32,
                vertical: None,
            }
        })
        .collect()
}
