use std::collections::HashMap;

use crate::font::cff_data::STANDARD_STRINGS;
use crate::font::encoding::BaseEncoding;
use crate::work;

const FIRST_CUSTOM_SID: usize = 391;
const MAX_OPERANDS: usize = 48;
const OP_WEIGHT: u16 = 4;
const OP_CHARSET: u16 = 15;
const OP_ENCODING: u16 = 16;
const OP_CHAR_STRINGS: u16 = 17;
const OP_ROS: u16 = 0x0C1E;
const OP_ESCAPE: u8 = 12;

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

fn u8_at(data: &[u8], at: usize) -> Option<usize> {
    data.get(at).map(|byte| usize::from(*byte))
}

struct Index {
    items: Vec<(usize, usize)>,
}

impl Index {
    fn parse(data: &[u8], at: usize) -> Option<(Index, usize)> {
        let count = usize::from(u16_at(data, at)?);
        if count == 0 {
            return Some((Index { items: Vec::new() }, at + 2));
        }
        let size = u8_at(data, at + 2).filter(|size| (1..=4).contains(size))?;
        work::add(count);
        let offsets_at = at + 3;
        let base = offsets_at.checked_add((count + 1) * size)?.checked_sub(1)?;
        let offset = |index: usize| -> Option<usize> {
            let bytes = data.get(offsets_at + index * size..offsets_at + (index + 1) * size)?;
            Some(
                bytes
                    .iter()
                    .fold(0usize, |acc, byte| acc << 8 | usize::from(*byte)),
            )
        };
        let mut items = Vec::with_capacity(count);
        for index in 0..count {
            let start = base.checked_add(offset(index)?)?;
            let end = base.checked_add(offset(index + 1)?)?;
            if start > end || end > data.len() {
                return None;
            }
            items.push((start, end));
        }
        let next = base.checked_add(offset(count)?)?;
        Some((Index { items }, next))
    }

    fn get<'a>(&self, data: &'a [u8], index: usize) -> Option<&'a [u8]> {
        let (start, end) = *self.items.get(index)?;
        data.get(start..end)
    }
}

fn parse_dict(bytes: &[u8]) -> Vec<(u16, Vec<i64>)> {
    let mut entries = Vec::new();
    let mut operands: Vec<i64> = Vec::new();
    let mut at = 0;
    while let Some(byte) = bytes.get(at).copied() {
        at += 1;
        let value = match byte {
            0..=21 => {
                let operator = if byte == OP_ESCAPE {
                    let next = bytes.get(at).copied().unwrap_or(0);
                    at += 1;
                    u16::from(OP_ESCAPE) << 8 | u16::from(next)
                } else {
                    u16::from(byte)
                };
                entries.push((operator, std::mem::take(&mut operands)));
                continue;
            }
            28 => {
                let value = u16_at(bytes, at).map(|value| i64::from(value as i16));
                at += 2;
                value
            }
            29 => {
                let value = bytes
                    .get(at..at + 4)
                    .and_then(|raw| raw.try_into().ok())
                    .map(|raw: [u8; 4]| i64::from(i32::from_be_bytes(raw)));
                at += 4;
                value
            }
            30 => {
                while let Some(pair) = bytes.get(at).copied() {
                    at += 1;
                    if pair & 0x0F == 0x0F || pair >> 4 == 0x0F {
                        break;
                    }
                }
                Some(0)
            }
            32..=246 => Some(i64::from(byte) - 139),
            247..=250 => {
                let next = bytes.get(at).copied().unwrap_or(0);
                at += 1;
                Some((i64::from(byte) - 247) * 256 + i64::from(next) + 108)
            }
            251..=254 => {
                let next = bytes.get(at).copied().unwrap_or(0);
                at += 1;
                Some(-(i64::from(byte) - 251) * 256 - i64::from(next) - 108)
            }
            _ => None,
        };
        if operands.len() < MAX_OPERANDS {
            operands.push(value.unwrap_or(0));
        }
    }
    entries
}

fn operand(entries: &[(u16, Vec<i64>)], operator: u16) -> Option<i64> {
    entries
        .iter()
        .find(|(op, _)| *op == operator)
        .and_then(|(_, operands)| operands.last().copied())
}

fn read_charset(data: &[u8], offset: usize, glyphs: usize) -> Option<Vec<u16>> {
    let mut charset: Vec<u16> = vec![0];
    work::add(glyphs);
    match u8_at(data, offset)? {
        0 => {
            for index in 0..glyphs.saturating_sub(1) {
                charset.push(u16_at(data, offset + 1 + 2 * index)?);
            }
        }
        format @ (1 | 2) => {
            let mut at = offset + 1;
            while charset.len() < glyphs {
                let first = usize::from(u16_at(data, at)?);
                let left = if format == 1 {
                    let left = u8_at(data, at + 2)?;
                    at += 3;
                    left
                } else {
                    let left = usize::from(u16_at(data, at + 2)?);
                    at += 4;
                    left
                };
                for sid in first..=first + left {
                    if charset.len() >= glyphs {
                        break;
                    }
                    charset.push(u16::try_from(sid).ok()?);
                }
            }
        }
        _ => return None,
    }
    Some(charset)
}

fn read_custom_encoding(
    data: &[u8],
    offset: usize,
    glyphs: usize,
    charset: &[u16],
) -> Vec<Option<u32>> {
    let mut encoding = vec![None; 256];
    let Some(format) = u8_at(data, offset) else {
        return encoding;
    };
    let mut at = offset + 1;
    let mut next_glyph = 1u32;
    let mut assign = |code: usize, glyph: u32| {
        if let Some(slot) = encoding.get_mut(code)
            && (glyph as usize) < glyphs
        {
            *slot = Some(glyph);
        }
    };
    match format & 0x7F {
        0 => {
            let count = u8_at(data, at).unwrap_or(0);
            at += 1;
            for index in 0..count {
                let Some(code) = u8_at(data, at + index) else {
                    break;
                };
                assign(code, next_glyph);
                next_glyph += 1;
            }
            at += count;
        }
        1 => {
            let ranges = u8_at(data, at).unwrap_or(0);
            at += 1;
            for index in 0..ranges {
                let (Some(first), Some(left)) =
                    (u8_at(data, at + 2 * index), u8_at(data, at + 2 * index + 1))
                else {
                    break;
                };
                for code in first..=first + left {
                    assign(code, next_glyph);
                    next_glyph += 1;
                }
            }
            at += 2 * ranges;
        }
        _ => return encoding,
    }
    if format & 0x80 != 0 {
        let count = u8_at(data, at).unwrap_or(0);
        for index in 0..count {
            let base = at + 1 + 3 * index;
            let (Some(code), Some(sid)) = (u8_at(data, base), u16_at(data, base + 1)) else {
                break;
            };
            work::add(charset.len());
            if let Some(glyph) = charset.iter().position(|candidate| *candidate == sid) {
                assign(code, glyph as u32);
            }
        }
    }
    encoding
}

/// The glyph names and built-in encoding of a Compact Font Format font program.
#[derive(Debug)]
pub(crate) struct Cff {
    glyph_count: usize,
    names: Vec<Option<String>>,
    cid_to_glyph: Option<HashMap<u32, u32>>,
    ros: Option<(String, String)>,
    encoding: Vec<Option<u32>>,
    weight: Option<String>,
}

impl Cff {
    /// Reads the header, the top dictionary, the charset, and the encoding of a CFF font.
    pub(crate) fn parse(data: &[u8]) -> Option<Cff> {
        if *data.first()? != 1 {
            return None;
        }
        let header_size = u8_at(data, 2)?;
        let (_, after_names) = Index::parse(data, header_size)?;
        let (tops, after_tops) = Index::parse(data, after_names)?;
        let (strings, _) = Index::parse(data, after_tops)?;
        let top = parse_dict(tops.get(data, 0)?);
        let char_strings = usize::try_from(operand(&top, OP_CHAR_STRINGS)?).ok()?;
        let glyph_count = usize::from(u16_at(data, char_strings)?);
        let charset_offset = operand(&top, OP_CHARSET).unwrap_or(0);
        let cid_keyed = top.iter().any(|(op, _)| *op == OP_ROS);
        let charset = match usize::try_from(charset_offset).ok()? {
            0..=2 => Vec::new(),
            offset => read_charset(data, offset, glyph_count).unwrap_or_default(),
        };
        let string = |sid: u16| -> Option<String> {
            let sid = usize::from(sid);
            if let Some(name) = STANDARD_STRINGS.get(sid) {
                return Some((*name).to_string());
            }
            let custom = sid.checked_sub(FIRST_CUSTOM_SID)?;
            strings
                .get(data, custom)
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        };
        let weight = operand(&top, OP_WEIGHT)
            .and_then(|sid| u16::try_from(sid).ok())
            .and_then(string);
        if cid_keyed {
            work::add(charset.len());
            let cid_to_glyph = charset
                .iter()
                .enumerate()
                .map(|(glyph, cid)| (u32::from(*cid), glyph as u32))
                .collect();
            let ros = top
                .iter()
                .find(|(op, _)| *op == OP_ROS)
                .and_then(|(_, operands)| {
                    let registry = string(u16::try_from(*operands.first()?).ok()?)?;
                    let ordering = string(u16::try_from(*operands.get(1)?).ok()?)?;
                    Some((registry, ordering))
                });
            return Some(Cff {
                glyph_count,
                names: Vec::new(),
                cid_to_glyph: Some(cid_to_glyph),
                ros,
                encoding: Vec::new(),
                weight,
            });
        }
        work::add(charset.len());
        let names: Vec<Option<String>> = charset.iter().map(|sid| string(*sid)).collect();
        let encoding = match operand(&top, OP_ENCODING).unwrap_or(0) {
            0 => {
                let by_name: HashMap<&str, u32> = names
                    .iter()
                    .enumerate()
                    .filter_map(|(glyph, name)| Some((name.as_deref()?, glyph as u32)))
                    .collect();
                (0..=255u8)
                    .map(|code| {
                        let name = BaseEncoding::Standard.glyph_name(code)?;
                        by_name.get(name).copied()
                    })
                    .collect()
            }
            1 => vec![None; 256],
            offset => {
                let offset = usize::try_from(offset).ok()?;
                read_custom_encoding(data, offset, glyph_count, &charset)
            }
        };
        Some(Cff {
            glyph_count,
            names,
            cid_to_glyph: None,
            ros: None,
            encoding,
            weight,
        })
    }

    /// The weight the top dictionary names, such as `Bold`.
    pub(crate) fn weight(&self) -> Option<&str> {
        self.weight.as_deref()
    }

    /// Whether the font is CID-keyed under the character collection of this registry and ordering.
    pub(crate) fn is_keyed_by(&self, registry: &str, ordering: &str) -> bool {
        self.ros
            .as_ref()
            .is_some_and(|(own_registry, own_ordering)| {
                own_registry == registry && own_ordering == ordering
            })
    }

    /// The glyph a character identifier selects.
    pub(crate) fn glyph_for_cid(&self, cid: u32) -> Option<u32> {
        match &self.cid_to_glyph {
            Some(map) => map.get(&cid).copied(),
            None => ((cid as usize) < self.glyph_count).then_some(cid),
        }
    }

    /// The glyph the font's own encoding gives a character code.
    pub(crate) fn glyph_for_code(&self, code: u8) -> Option<u32> {
        self.encoding.get(usize::from(code)).copied().flatten()
    }

    /// The charset name of a glyph, which a CID-keyed font does not have.
    pub(crate) fn glyph_name(&self, glyph: u32) -> Option<&str> {
        self.names.get(glyph as usize)?.as_deref()
    }
}

#[cfg(test)]
#[path = "cff.test.rs"]
mod tests;
