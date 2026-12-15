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
use crate::work;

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
        if filter != Filter::Crypt {
            decoded = Some(apply(filter, input, stage_parms, limit)?);
        }
    }
    finish(decoded, raw, limit)
}

fn apply(
    filter: Filter,
    input: &[u8],
    stage_parms: Option<&Dictionary>,
    limit: usize,
) -> Result<Vec<u8>> {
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
        Filter::Crypt => return Ok(input.to_vec()),
    };
    work::add(output.len());
    Ok(output)
}

fn finish(decoded: Option<Vec<u8>>, raw: &[u8], limit: usize) -> Result<Vec<u8>> {
    match decoded {
        Some(bytes) => Ok(bytes),
        None if raw.len() <= limit => {
            work::add(raw.len());
            Ok(raw.to_vec())
        }
        None => Err(output::limit_error()),
    }
}

/// What is left of an image stream after every filter that [`decode_image`] runs.
#[cfg(feature = "ocr")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tail {
    Samples,
    Ccitt(Dictionary),
    Jbig2(Dictionary),
    Dct,
    Jpx,
}

#[cfg(feature = "ocr")]
fn tail_of(name: &Name, parms: Option<&Dictionary>) -> Option<Tail> {
    let own = || parms.cloned().unwrap_or_default();
    match name.as_bytes() {
        b"CCITTFaxDecode" | b"CCF" => Some(Tail::Ccitt(own())),
        b"JBIG2Decode" => Some(Tail::Jbig2(own())),
        b"DCTDecode" | b"DCT" => Some(Tail::Dct),
        b"JPXDecode" => Some(Tail::Jpx),
        _ => None,
    }
}

/// The bytes of an image stream after every filter but a last `CCITTFaxDecode`, `JBIG2Decode`,
/// `DCTDecode`, or `JPXDecode`, with that filter's parameters when the chain ends in one.
///
/// A chain that holds one of those four filters anywhere but last is `Unsupported`.
#[cfg(feature = "ocr")]
pub(crate) fn decode_image(raw: &[u8], dict: &Dictionary, limit: usize) -> Result<(Vec<u8>, Tail)> {
    let filters = filter_list(dict)?;
    let parms = parms_list(dict);
    let mut decoded: Option<Vec<u8>> = None;
    for (index, name) in filters.iter().enumerate() {
        let stage_parms = stage_parms(parms, index)?;
        if index + 1 == filters.len()
            && let Some(tail) = tail_of(name, stage_parms)
        {
            return Ok((finish(decoded, raw, limit)?, tail));
        }
        let filter = Filter::from_name(name)?;
        let input = decoded.as_deref().unwrap_or(raw);
        if filter != Filter::Crypt {
            decoded = Some(apply(filter, input, stage_parms, limit)?);
        }
    }
    finish(decoded, raw, limit).map(|bytes| (bytes, Tail::Samples))
}

/// The first `limit` bytes of what [`decode`] would produce, or all of it when that is shorter.
///
/// Every filter reads its input in order, so a stage stops as soon as it holds as many bytes as
/// the caller can still use. A later stage may need more of an earlier stage's output than
/// `limit` to produce `limit` bytes, so the read is repeated with twice the stage bound for as
/// long as a stage was cut short, the result is still short, and the longer read yielded more.
/// The cost is within a constant factor of the input the prefix needs, whatever the stream's
/// length.
pub(crate) fn decode_prefix(raw: &[u8], dict: &Dictionary, limit: usize) -> Result<Vec<u8>> {
    let mut bound = limit;
    let mut shortest: Option<usize> = None;
    loop {
        let (mut bytes, clipped) = prefix_through(raw, dict, bound)?;
        bytes.truncate(limit);
        let stalled = shortest.is_some_and(|before| bytes.len() <= before);
        if bytes.len() >= limit || !clipped || stalled {
            return Ok(bytes);
        }
        shortest = Some(bytes.len());
        bound = bound.saturating_mul(2);
    }
}

fn prefix_through(raw: &[u8], dict: &Dictionary, bound: usize) -> Result<(Vec<u8>, bool)> {
    let filters = filter_list(dict)?;
    let parms = parms_list(dict);
    let mut decoded: Option<Vec<u8>> = None;
    let mut any_clipped = false;
    for (index, name) in filters.iter().enumerate() {
        let filter = Filter::from_name(name)?;
        let stage_parms = stage_parms(parms, index)?;
        let input = decoded.as_deref().unwrap_or(raw);
        let (output, clipped) = match filter {
            Filter::Flate => {
                let (bytes, clipped) = flate::prefix(input, bound);
                (predictor::undo(bytes, stage_parms)?, clipped)
            }
            Filter::Lzw => {
                let early_change = match parm_integer(stage_parms, "EarlyChange", 1)? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::damaged("/EarlyChange must be 0 or 1")),
                };
                let (bytes, clipped) = lzw::prefix(input, early_change, bound);
                (predictor::undo(bytes, stage_parms)?, clipped)
            }
            Filter::AsciiHex => ascii_hex::prefix(input, bound),
            Filter::Ascii85 => ascii85::prefix(input, bound),
            Filter::RunLength => run_length::prefix(input, bound),
            Filter::Crypt => continue,
        };
        work::add(output.len());
        any_clipped |= clipped;
        decoded = Some(output);
    }
    let bytes = decoded.unwrap_or_else(|| {
        let kept = bound.min(raw.len());
        work::add(kept);
        any_clipped = kept < raw.len();
        raw.get(..kept).unwrap_or(raw).to_vec()
    });
    Ok((bytes, any_clipped))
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

#[cfg(test)]
#[path = "mod.test.rs"]
mod tests;
