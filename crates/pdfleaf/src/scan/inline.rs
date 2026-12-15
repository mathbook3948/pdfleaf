//! The dictionary of an inline image, written with the abbreviated keys and values of
//! ISO 32000-2 8.9.7, turned into the dictionary of an image XObject.

use std::sync::Arc;

use crate::error::Error;
use crate::error::Result;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::work;

const KEYS: [(&str, &str); 10] = [
    ("BPC", "BitsPerComponent"),
    ("CS", "ColorSpace"),
    ("D", "Decode"),
    ("DP", "DecodeParms"),
    ("F", "Filter"),
    ("H", "Height"),
    ("IM", "ImageMask"),
    ("I", "Interpolate"),
    ("L", "Length"),
    ("W", "Width"),
];

const SPACES: [(&str, &str); 4] = [
    ("G", "DeviceGray"),
    ("RGB", "DeviceRGB"),
    ("CMYK", "DeviceCMYK"),
    ("I", "Indexed"),
];

const FILTERS: [(&str, &str); 7] = [
    ("AHx", "ASCIIHexDecode"),
    ("A85", "ASCII85Decode"),
    ("LZW", "LZWDecode"),
    ("Fl", "FlateDecode"),
    ("RL", "RunLengthDecode"),
    ("CCF", "CCITTFaxDecode"),
    ("DCT", "DCTDecode"),
];

const REFUSED: [&[u8]; 2] = [b"JBIG2Decode", b"JPXDecode"];

fn full(table: &[(&'static str, &'static str)], name: &Name) -> Option<&'static str> {
    table
        .iter()
        .find(|(short, _)| name.is(short))
        .map(|(_, long)| *long)
}

fn named(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn expand_name(table: &[(&'static str, &'static str)], value: &Object) -> Object {
    match value {
        Object::Name(name) => full(table, name).map_or_else(|| value.clone(), named),
        _ => value.clone(),
    }
}

fn is_device(name: &Name) -> bool {
    full(&SPACES, name).is_some()
        || ["DeviceGray", "DeviceRGB", "DeviceCMYK"]
            .iter()
            .any(|device| name.is(device))
}

fn is_indexed(items: &[Object]) -> bool {
    items
        .first()
        .and_then(Object::as_name)
        .is_some_and(|name| name.is("I") || name.is("Indexed"))
}

/// The name of the colour space a dictionary asks for that only the page's `/ColorSpace`
/// resources can explain, or `None` when the name is one of the abbreviations and device names.
/// The name is the colour space itself, or the base of an indexed colour space.
pub(crate) fn resource_space(dict: &Dictionary) -> Option<&Name> {
    let value = dict.get("CS").or_else(|| dict.get("ColorSpace"))?;
    let name = match value {
        Object::Array(items) if is_indexed(items) => items.get(1)?.as_name(),
        Object::Array(_) => None,
        other => other.as_name(),
    };
    name.filter(|name| !is_device(name))
}

fn expand_space(value: &Object, resource: Option<&Object>) -> Object {
    match value {
        Object::Name(name) if !is_device(name) => {
            resource.cloned().unwrap_or_else(|| value.clone())
        }
        Object::Name(_) => expand_name(&SPACES, value),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .enumerate()
                .map(|(at, item)| match (at, item) {
                    (1, Object::Name(name)) if is_indexed(items) && !is_device(name) => {
                        resource.cloned().unwrap_or_else(|| item.clone())
                    }
                    (0 | 1, Object::Name(_)) => expand_name(&SPACES, item),
                    _ => item.clone(),
                })
                .collect(),
        ),
        _ => value.clone(),
    }
}

fn expand_filters(value: &Object) -> Result<Object> {
    let refuse = |item: &Object| match item {
        Object::Name(name) if REFUSED.contains(&name.as_bytes()) => Err(Error::unsupported(
            "an inline image cannot use JBIG2Decode or JPXDecode",
        )),
        other => Ok(expand_name(&FILTERS, other)),
    };
    match value {
        Object::Array(items) => items
            .iter()
            .map(refuse)
            .collect::<Result<Vec<_>>>()
            .map(Object::Array),
        other => refuse(other),
    }
}

/// The dictionary of the image XObject that an inline image dictionary stands for.
///
/// A colour space name that is not an abbreviation, or that is the base of an indexed colour
/// space, is replaced by `resource`, the entry the page's `/ColorSpace` resources hold under that
/// name. An inline image that names `JBIG2Decode` or `JPXDecode`, which the specification does not
/// allow there, is `Unsupported`.
pub(crate) fn expand(dict: &Dictionary, resource: Option<&Object>) -> Result<Dictionary> {
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        work::add(1);
        let key_name = String::from_utf8_lossy(key.as_bytes());
        let long = KEYS
            .iter()
            .find(|(short, _)| *short == key_name)
            .map(|(_, long)| *long);
        if long.is_some_and(|long| dict.get(long).is_some()) {
            continue;
        }
        let long = long.unwrap_or(&key_name);
        let value = match long {
            "ColorSpace" => expand_space(value, resource),
            "Filter" => expand_filters(value)?,
            _ => value.clone(),
        };
        out.insert(Name(long.as_bytes().to_vec()), value);
    }
    Ok(out)
}

/// The stream of an inline image whose dictionary is `dict` and whose bytes are `data`.
pub(crate) fn stream(dict: &Dictionary, resource: Option<&Object>, data: &[u8]) -> Result<Object> {
    work::add(data.len());
    Ok(Object::Stream(Stream {
        dict: expand(dict, resource)?,
        raw: Arc::from(data),
    }))
}

#[cfg(test)]
#[path = "inline.test.rs"]
mod tests;
