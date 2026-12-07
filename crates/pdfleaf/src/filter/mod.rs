mod ascii85;
mod ascii_hex;
mod flate;
mod lzw;
mod output;
mod predictor;
mod run_length;

use crate::error::Error;
use crate::error::Result;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::Object;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    Flate,
    Lzw,
    AsciiHex,
    Ascii85,
    RunLength,
    Crypt,
}

impl Filter {
    fn from_name(name: &Name) -> Result<Self> {
        match name.as_bytes() {
            b"FlateDecode" | b"Fl" => Ok(Self::Flate),
            b"LZWDecode" | b"LZW" => Ok(Self::Lzw),
            b"ASCIIHexDecode" | b"AHx" => Ok(Self::AsciiHex),
            b"ASCII85Decode" | b"A85" => Ok(Self::Ascii85),
            b"RunLengthDecode" | b"RL" => Ok(Self::RunLength),
            b"Crypt" => Ok(Self::Crypt),
            b"DCTDecode" | b"DCT" | b"JPXDecode" | b"CCITTFaxDecode" | b"CCF" | b"JBIG2Decode" => {
                Err(Error::unsupported(format!(
                    "image filter {} is not decoded",
                    String::from_utf8_lossy(name.as_bytes())
                )))
            }
            other => Err(Error::unsupported(format!(
                "unknown filter {}",
                String::from_utf8_lossy(other)
            ))),
        }
    }
}

/// Decodes the raw bytes of a stream through every filter in its dictionary.
///
/// `dict` holds direct values, as the caller resolves references first. `limit` bounds the
/// output of each stage, so a decompression bomb ends in `LimitExceeded` before it is stored.
/// Damaged Flate, LZW, ASCII85, ASCIIHex, and RunLength data yield the bytes decoded before the
/// damage. Image filters are `Unsupported`.
pub(crate) fn decode(raw: &[u8], dict: &Dictionary, limit: usize) -> Result<Vec<u8>> {
    let filters = filter_list(dict)?;
    let parms = parms_list(dict);
    let mut decoded: Option<Vec<u8>> = None;
    for (index, name) in filters.iter().enumerate() {
        let filter = Filter::from_name(name)?;
        let stage_parms = stage_parms(parms, index)?;
        let input = decoded.as_deref().unwrap_or(raw);
        let output = match filter {
            Filter::Flate => predictor::undo(flate::decode(input, limit)?, stage_parms)?,
            Filter::Lzw => {
                let early_change = match parm_integer(stage_parms, "EarlyChange", 1)? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::damaged("/EarlyChange must be 0 or 1")),
                };
                predictor::undo(lzw::decode(input, early_change, limit)?, stage_parms)?
            }
            Filter::AsciiHex => ascii_hex::decode(input, limit)?,
            Filter::Ascii85 => ascii85::decode(input, limit)?,
            Filter::RunLength => run_length::decode(input, limit)?,
            Filter::Crypt => {
                check_identity_crypt(stage_parms)?;
                continue;
            }
        };
        decoded = Some(output);
    }
    match decoded {
        Some(bytes) => Ok(bytes),
        None if raw.len() <= limit => Ok(raw.to_vec()),
        None => Err(output::limit_error()),
    }
}

fn filter_list(dict: &Dictionary) -> Result<Vec<&Name>> {
    let value = match dict.get("Filter") {
        Some(value) => Some(value),
        None => dict
            .get("F")
            .filter(|value| matches!(value, Object::Name(_) | Object::Array(_))),
    };
    match value {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Name(name)) => Ok(vec![name]),
        Some(Object::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_name()
                    .ok_or_else(|| Error::damaged("a /Filter entry is not a name"))
            })
            .collect(),
        Some(_) => Err(Error::damaged("/Filter is not a name or an array")),
    }
}

fn parms_list(dict: &Dictionary) -> Option<&Object> {
    dict.get("DecodeParms").or_else(|| dict.get("DP"))
}

fn stage_parms(parms: Option<&Object>, index: usize) -> Result<Option<&Dictionary>> {
    let entry = match parms {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Dictionary(dict)) => return Ok(if index == 0 { Some(dict) } else { None }),
        Some(Object::Array(items)) => items.get(index),
        Some(_) => {
            return Err(Error::damaged(
                "/DecodeParms is not a dictionary or an array",
            ));
        }
    };
    match entry {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Dictionary(dict)) => Ok(Some(dict)),
        Some(_) => Err(Error::damaged("a /DecodeParms entry is not a dictionary")),
    }
}

fn parm_integer(parms: Option<&Dictionary>, key: &str, default: i64) -> Result<i64> {
    match parms.and_then(|dict| dict.get(key)) {
        None | Some(Object::Null) => Ok(default),
        Some(value) => value
            .as_integer()
            .ok_or_else(|| Error::damaged(format!("/{key} is not an integer"))),
    }
}

fn check_identity_crypt(parms: Option<&Dictionary>) -> Result<()> {
    match parms.and_then(|dict| dict.get("Name")) {
        None | Some(Object::Null) => Ok(()),
        Some(Object::Name(name)) if name.is("Identity") => Ok(()),
        Some(_) => Err(Error::unsupported(
            "only the Identity crypt filter is supported",
        )),
    }
}

#[cfg(test)]
#[path = "mod.test.rs"]
mod tests;
