use std::collections::HashMap;
use std::sync::OnceLock;

use crate::font::encoding::BaseEncoding;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::sfnt_data::MAC_GLYPH_NAMES;
use crate::work;

const MAX_TABLES: usize = 512;
const MAX_REVERSE_STEPS: usize = 1 << 20;
const REVERSE_STEPS_BASE: usize = 1 << 16;
const REVERSE_STEPS_PER_BYTE: usize = 1 << 10;
const MAX_POST_NAMES: usize = 1 << 16;
const MAC_NAME_COUNT: usize = MAC_GLYPH_NAMES.len();
const VERSION_TRUETYPE: u32 = 0x0001_0000;
const VERSION_TRUE: u32 = 0x7472_7565;
const VERSION_OTTO: u32 = 0x4F54_544F;
const VERSION_TYP1: u32 = 0x7479_7031;
const VERSION_POST_MAC: u32 = 0x0001_0000;
const VERSION_POST_INDEXED: u32 = 0x0002_0000;
const POST_NAME_INDEX_AT: usize = 34;
const POST_GLYPH_COUNT_AT: usize = 32;
const SYMBOL_PAGES: [u32; 4] = [0, 0xF000, 0xF100, 0xF200];

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

#[derive(Debug)]
struct Table {
    tag: [u8; 4],
    offset: usize,
    length: usize,
}

#[derive(Debug)]
struct Subtable {
    platform: u16,
    encoding: u16,
    offset: usize,
}

/// The tables of a TrueType or OpenType font that give glyphs their Unicode text.
#[derive(Debug)]
pub(crate) struct Sfnt {
    data: Vec<u8>,
    tables: Vec<Table>,
    subtables: Vec<Subtable>,
    reverse: OnceLock<HashMap<u32, char>>,
    post_strings: OnceLock<Vec<String>>,
}

fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

pub(super) fn is_private_use(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

fn segment_glyph(sub: &[u8], segments: usize, index: usize, code: u32) -> Option<u32> {
    let end = u32::from(u16_at(sub, 14 + 2 * index)?);
    let start = u32::from(u16_at(sub, 16 + 2 * segments + 2 * index)?);
    if code < start || code > end {
        return None;
    }
    let delta = u32::from(u16_at(sub, 16 + 4 * segments + 2 * index)?);
    let range_at = 16 + 6 * segments + 2 * index;
    let range = usize::from(u16_at(sub, range_at)?);
    let glyph = if range == 0 {
        code
    } else {
        let at = range_at
            .checked_add(range)?
            .checked_add(usize::try_from(code - start).ok()?.checked_mul(2)?)?;
        let glyph = u32::from(u16_at(sub, at)?);
        if glyph == 0 {
            return None;
        }
        glyph
    };
    let glyph = glyph.wrapping_add(delta) & 0xFFFF;
    (glyph != 0).then_some(glyph)
}

fn lookup_format4(sub: &[u8], code: u32) -> Option<u32> {
    let segments = usize::from(u16_at(sub, 6)?) / 2;
    (0..segments)
        .find(|index| u16_at(sub, 14 + 2 * index).is_some_and(|end| u32::from(end) >= code))
        .and_then(|index| segment_glyph(sub, segments, index, code))
}

fn group_at(sub: &[u8], index: usize) -> Option<(u32, u32, u32)> {
    let at = 16usize.checked_add(index.checked_mul(12)?)?;
    Some((u32_at(sub, at)?, u32_at(sub, at + 4)?, u32_at(sub, at + 8)?))
}

fn group_count(sub: &[u8]) -> usize {
    let declared = u32_at(sub, 12).map_or(0, |count| count as usize);
    declared.min(sub.len().saturating_sub(16) / 12)
}

fn lookup(sub: &[u8], code: u32) -> Option<u32> {
    let glyph = match u16_at(sub, 0)? {
        0 if code < 256 => sub.get(6 + code as usize).copied().map(u32::from),
        4 => {
            work::add(usize::from(u16_at(sub, 6)?) / 2);
            lookup_format4(sub, code)
        }
        6 => {
            let first = u32::from(u16_at(sub, 6)?);
            let count = u32::from(u16_at(sub, 8)?);
            let offset = code.checked_sub(first).filter(|offset| *offset < count)?;
            let at = 10usize.checked_add(usize::try_from(offset).ok()?.checked_mul(2)?)?;
            Some(u32::from(u16_at(sub, at)?))
        }
        12 => {
            work::add(group_count(sub));
            (0..group_count(sub))
                .filter_map(|index| group_at(sub, index))
                .find(|(start, end, _)| (*start..=*end).contains(&code))
                .and_then(|(start, _, glyph)| glyph.checked_add(code - start))
        }
        _ => None,
    }?;
    (glyph != 0).then_some(glyph)
}

fn reverse_step_budget(table_bytes: usize) -> usize {
    table_bytes
        .saturating_mul(REVERSE_STEPS_PER_BYTE)
        .saturating_add(REVERSE_STEPS_BASE)
        .min(MAX_REVERSE_STEPS)
}

fn emit(budget: &mut usize, visit: &mut dyn FnMut(u32, u32), code: u32, glyph: Option<u32>) {
    if *budget == 0 {
        return;
    }
    *budget -= 1;
    work::add(1);
    if let Some(glyph) = glyph.filter(|glyph| *glyph != 0) {
        visit(code, glyph);
    }
}

fn visit_entries(sub: &[u8], budget: &mut usize, visit: &mut dyn FnMut(u32, u32)) {
    match u16_at(sub, 0) {
        Some(0) => {
            for code in 0..256 {
                emit(budget, visit, code, lookup(sub, code));
            }
        }
        Some(4) => {
            let segments = usize::from(u16_at(sub, 6).unwrap_or(0)) / 2;
            for index in 0..segments {
                if *budget == 0 {
                    return;
                }
                let (Some(start), Some(end)) = (
                    u16_at(sub, 16 + 2 * segments + 2 * index),
                    u16_at(sub, 14 + 2 * index),
                ) else {
                    break;
                };
                for code in u32::from(start)..=u32::from(end).min(0xFFFE) {
                    if *budget == 0 {
                        return;
                    }
                    emit(
                        budget,
                        visit,
                        code,
                        segment_glyph(sub, segments, index, code),
                    );
                }
            }
        }
        Some(6) => {
            let first = u32::from(u16_at(sub, 6).unwrap_or(0));
            let count = u32::from(u16_at(sub, 8).unwrap_or(0));
            for code in first..first + count {
                emit(budget, visit, code, lookup(sub, code));
            }
        }
        Some(12) => {
            for index in 0..group_count(sub) {
                if *budget == 0 {
                    return;
                }
                let Some((start, end, glyph)) = group_at(sub, index) else {
                    break;
                };
                if end < start || end > 0x10FFFF {
                    continue;
                }
                for code in start..=end {
                    if *budget == 0 {
                        return;
                    }
                    emit(budget, visit, code, glyph.checked_add(code - start));
                }
            }
        }
        _ => {}
    }
}

impl Sfnt {
    /// Reads the table directory of a TrueType, OpenType, or TrueType collection font.
    pub(crate) fn parse(data: Vec<u8>) -> Option<Sfnt> {
        let base = if data.starts_with(b"ttcf") {
            usize::try_from(u32_at(&data, 12)?).ok()?
        } else {
            0
        };
        let version = u32_at(&data, base)?;
        if !matches!(
            version,
            VERSION_TRUETYPE | VERSION_TRUE | VERSION_OTTO | VERSION_TYP1
        ) {
            return None;
        }
        let count = usize::from(u16_at(&data, base.checked_add(4)?)?).min(MAX_TABLES);
        work::add(count);
        let mut tables = Vec::new();
        for index in 0..count {
            let Some(at) = index
                .checked_mul(16)
                .and_then(|entry| entry.checked_add(base)?.checked_add(12))
                .filter(|at| at.checked_add(16).is_some())
            else {
                break;
            };
            let Some(tag) = data
                .get(at..)
                .and_then(|rest| rest.get(..4))
                .and_then(|tag| tag.try_into().ok())
            else {
                break;
            };
            let offset = usize::try_from(u32_at(&data, at + 8)?).ok()?;
            let length = usize::try_from(u32_at(&data, at + 12)?).ok()?;
            tables.push(Table {
                tag,
                offset,
                length,
            });
        }
        let mut sfnt = Sfnt {
            data,
            tables,
            subtables: Vec::new(),
            reverse: OnceLock::new(),
            post_strings: OnceLock::new(),
        };
        sfnt.subtables = sfnt.read_subtables();
        Some(sfnt)
    }

    /// The weight class the `OS/2` table gives, from 100 for thin to 900 for black.
    pub(crate) fn weight_class(&self) -> Option<u16> {
        u16_at(self.table(b"OS/2")?, 4)
    }

    /// The bytes of the table with `tag`, cut at the end of the font.
    pub(crate) fn table(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        let table = self.tables.iter().find(|table| &table.tag == tag)?;
        let rest = self.data.get(table.offset..)?;
        Some(rest.get(..table.length).unwrap_or(rest))
    }

    fn read_subtables(&self) -> Vec<Subtable> {
        let Some(cmap) = self.table(b"cmap") else {
            return Vec::new();
        };
        let count = usize::from(u16_at(cmap, 2).unwrap_or(0));
        work::add(count);
        (0..count)
            .filter_map(|index| {
                let at = 4 + index * 8;
                Some(Subtable {
                    platform: u16_at(cmap, at)?,
                    encoding: u16_at(cmap, at + 2)?,
                    offset: usize::try_from(u32_at(cmap, at + 4)?).ok()?,
                })
            })
            .collect()
    }

    fn subtable_data(&self, subtable: &Subtable) -> Option<&[u8]> {
        self.table(b"cmap")?.get(subtable.offset..)
    }

    /// The glyph a character code of a simple font selects through a symbolic `cmap`.
    pub(crate) fn glyph_for_code(&self, code: u8) -> Option<u32> {
        let code = u32::from(code);
        let symbol = self
            .subtables
            .iter()
            .filter(|subtable| subtable.platform == 3 && subtable.encoding == 0)
            .filter_map(|subtable| self.subtable_data(subtable))
            .find_map(|sub| {
                SYMBOL_PAGES
                    .iter()
                    .find_map(|page| lookup(sub, page + code))
            });
        symbol.or_else(|| {
            self.subtables
                .iter()
                .filter(|subtable| subtable.platform == 1 && subtable.encoding == 0)
                .filter_map(|subtable| self.subtable_data(subtable))
                .find_map(|sub| lookup(sub, code))
        })
    }

    fn reverse_map(&self) -> &HashMap<u32, char> {
        self.reverse.get_or_init(|| {
            let rank = |subtable: &Subtable| match (subtable.platform, subtable.encoding) {
                (3, 10) => Some(0),
                (0, _) => Some(1),
                (3, 1) => Some(2),
                _ => None,
            };
            let mut ranked: Vec<(u8, &Subtable)> = self
                .subtables
                .iter()
                .filter_map(|subtable| Some((rank(subtable)?, subtable)))
                .collect();
            ranked.sort_by_key(|(rank, _)| *rank);
            let mut map: HashMap<u32, char> = HashMap::new();
            let table_bytes = self.table(b"cmap").map_or(0, <[u8]>::len);
            let mut budget = reverse_step_budget(table_bytes);
            for (_, subtable) in ranked {
                let Some(sub) = self.subtable_data(subtable) else {
                    continue;
                };
                let mut found: Vec<(u32, char)> = Vec::new();
                visit_entries(sub, &mut budget, &mut |code, glyph| {
                    if let Some(c) = char::from_u32(code)
                        && code >= 0x20
                        && !c.is_control()
                        && !is_private_use(c)
                    {
                        found.push((glyph, c));
                    }
                });
                work::add(found.len());
                found.sort_by_key(|(_, c)| *c);
                for (glyph, c) in found {
                    map.entry(glyph).or_insert(c);
                }
            }
            for subtable in self
                .subtables
                .iter()
                .filter(|subtable| subtable.platform == 1 && subtable.encoding == 0)
            {
                let Some(sub) = self.subtable_data(subtable) else {
                    continue;
                };
                let mut found: Vec<(u32, char)> = Vec::new();
                visit_entries(sub, &mut budget, &mut |code, glyph| {
                    let c = u8::try_from(code)
                        .ok()
                        .and_then(|code| BaseEncoding::MacRoman.glyph_name(code))
                        .and_then(unicode_for_glyph_name)
                        .and_then(|text| single_char(&text));
                    if let Some(c) = c.filter(|c| *c >= ' ' && !c.is_control()) {
                        found.push((glyph, c));
                    }
                });
                work::add(found.len());
                found.sort_by_key(|(_, c)| *c);
                for (glyph, c) in found {
                    map.entry(glyph).or_insert(c);
                }
            }
            map
        })
    }

    /// The character a Unicode `cmap` subtable maps `glyph` from, ignoring private use.
    pub(crate) fn unicode_of_glyph(&self, glyph: u32) -> Option<char> {
        self.reverse_map().get(&glyph).copied()
    }

    fn post_strings(&self, post: &[u8]) -> &[String] {
        self.post_strings.get_or_init(|| {
            let count = usize::from(u16_at(post, POST_GLYPH_COUNT_AT).unwrap_or(0));
            let mut at = POST_NAME_INDEX_AT + 2 * count;
            let mut strings = Vec::new();
            while strings.len() < MAX_POST_NAMES {
                let Some(length) = post.get(at).map(|length| usize::from(*length)) else {
                    break;
                };
                let Some(bytes) = post.get(at + 1..at + 1 + length) else {
                    break;
                };
                strings.push(String::from_utf8_lossy(bytes).into_owned());
                at += 1 + length;
            }
            work::add(strings.len());
            strings
        })
    }

    /// The name the `post` table gives `glyph`.
    pub(crate) fn glyph_name(&self, glyph: u32) -> Option<String> {
        let post = self.table(b"post")?;
        let glyph = usize::try_from(glyph).ok()?;
        match u32_at(post, 0)? {
            VERSION_POST_MAC => MAC_GLYPH_NAMES.get(glyph).map(|name| (*name).to_string()),
            VERSION_POST_INDEXED => {
                let count = usize::from(u16_at(post, POST_GLYPH_COUNT_AT)?);
                if glyph >= count {
                    return None;
                }
                let index = usize::from(u16_at(post, POST_NAME_INDEX_AT + 2 * glyph)?);
                match index.checked_sub(MAC_NAME_COUNT) {
                    None => MAC_GLYPH_NAMES.get(index).map(|name| (*name).to_string()),
                    Some(extra) => self.post_strings(post).get(extra).cloned(),
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "sfnt.test.rs"]
mod tests;
