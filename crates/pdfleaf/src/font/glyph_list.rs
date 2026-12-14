use crate::font::agl_data::AGL;
use crate::font::zapf_dingbats_data::ZAPF_DINGBATS;

fn lookup(table: &'static [(&'static str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(key, _)| key.as_bytes().cmp(name.as_bytes()))
        .ok()
        .and_then(|index| table.get(index))
        .map(|(_, value)| *value)
}

fn parse_hex_scalar(digits: &str) -> Option<char> {
    if digits.is_empty() || !digits.bytes().all(is_upper_hex) {
        return None;
    }
    char::from_u32(u32::from_str_radix(digits, 16).ok()?)
}

fn is_upper_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte)
}

fn uni_groups(digits: &str) -> Option<String> {
    if digits.is_empty() || !digits.len().is_multiple_of(4) || !digits.is_ascii() {
        return None;
    }
    let mut text = String::new();
    let mut rest = digits;
    while !rest.is_empty() {
        let (group, tail) = rest.split_at(4);
        text.push(parse_hex_scalar(group)?);
        rest = tail;
    }
    Some(text)
}

fn component_unicode(component: &str, dingbats: bool) -> Option<String> {
    let listed = lookup(&AGL, component).or_else(|| {
        dingbats
            .then(|| lookup(&ZAPF_DINGBATS, component))
            .flatten()
    });
    if let Some(text) = listed {
        let stem = is_private_use(text)
            .then(|| variant_stem(component))
            .flatten();
        return Some(stem.unwrap_or_else(|| text.to_owned()));
    }
    if let Some(digits) = component.strip_prefix("uni") {
        return uni_groups(digits);
    }
    let digits = component.strip_prefix('u')?;
    if !(4..=6).contains(&digits.len()) {
        return None;
    }
    parse_hex_scalar(digits).map(String::from)
}

fn is_private_use(text: &str) -> bool {
    text.chars()
        .any(|char| ('\u{E000}'..='\u{F8FF}').contains(&char))
}

fn variant_stem(component: &str) -> Option<String> {
    let stem = VARIANT_SUFFIXES
        .iter()
        .find_map(|suffix| component.strip_suffix(suffix))?;
    lookup(&AGL, stem)
        .filter(|text| !is_private_use(text))
        .map(str::to_owned)
}

const VARIANT_SUFFIXES: [&str; 4] = ["small", "oldstyle", "superior", "inferior"];

fn name_unicode(name: &str, dingbats: bool) -> Option<String> {
    let base = name.split('.').next().unwrap_or_default();
    let mut text = String::new();
    for component in base.split('_') {
        text.push_str(&component_unicode(component, dingbats)?);
    }
    if text.is_empty() { None } else { Some(text) }
}

/// The Unicode text a glyph name stands for, by the Adobe Glyph List specification.
pub(crate) fn unicode_for_glyph_name(name: &str) -> Option<String> {
    name_unicode(name, false)
}

/// Like `unicode_for_glyph_name`, but a name the Adobe Glyph List lacks may be one of the
/// ZapfDingbats list, such as `a1`.
pub(crate) fn unicode_for_dingbat_name(name: &str) -> Option<String> {
    name_unicode(name, true)
}

#[cfg(test)]
#[path = "glyph_list.test.rs"]
mod tests;
