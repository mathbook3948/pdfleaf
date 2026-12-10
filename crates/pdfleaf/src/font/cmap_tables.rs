use std::sync::OnceLock;

use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::font::predefined::Collection;

const CMAP_DATA: &[u8] = include_bytes!("cmap_data.bin");
const CID_UNICODE_DATA: &[u8] = include_bytes!("cid_unicode_data.bin");
const MAX_INFLATED_BYTES: usize = 4 << 20;
const COLLECTIONS: [Collection; 5] = [
    Collection::Gb1,
    Collection::Cns1,
    Collection::Japan1,
    Collection::Korea1,
    Collection::Kr,
];

#[derive(Debug)]
pub(super) struct LegacyCMap {
    pub(super) name: String,
    pub(super) parent: Option<String>,
    pub(super) collection: Collection,
    pub(super) vertical: bool,
    pub(super) codespaces: Vec<(u8, u32, u32)>,
    pub(super) ranges: Vec<u32>,
}

#[derive(Debug)]
pub(super) struct CidUnicode {
    pub(super) table: Vec<u16>,
    pub(super) texts: Vec<(u32, String)>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn varint(&mut self) -> Option<u32> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = self.byte()?;
            if shift == 28 && byte > 0x0F {
                return None;
            }
            value |= u32::from(byte & 0x7F).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn zigzag(&mut self) -> Option<i64> {
        let folded = i64::from(self.varint()?);
        Some(folded >> 1 ^ -(folded & 1))
    }

    fn text(&mut self) -> Option<String> {
        let length = usize::from(self.byte()?);
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }

    fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}

pub(super) fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    decompress_to_vec_zlib_with_limit(data, MAX_INFLATED_BYTES).ok()
}

fn read_runs(reader: &mut Reader) -> Option<Vec<u32>> {
    let count = reader.varint()?;
    let mut ranges = Vec::new();
    let mut next_first = 0u32;
    let mut next_cid = 0i64;
    for _ in 0..count {
        let first = next_first.checked_add(reader.varint()?)?;
        let last = first.checked_add(reader.varint()?)?;
        let cid = next_cid.checked_add(reader.zigzag()?)?;
        let start = u32::try_from(cid).ok()?;
        ranges.extend([first, last, start]);
        next_first = last.checked_add(1)?;
        next_cid = cid + i64::from(last - first) + 1;
    }
    Some(ranges)
}

pub(super) fn decode_cmaps(bytes: &[u8]) -> Option<Vec<LegacyCMap>> {
    let mut reader = Reader { bytes, at: 0 };
    let count = reader.varint()?;
    let mut cmaps: Vec<LegacyCMap> = Vec::new();
    for _ in 0..count {
        let name = reader.text()?;
        let parent = Some(reader.text()?).filter(|parent| !parent.is_empty());
        let collection = *COLLECTIONS.get(usize::from(reader.byte()?))?;
        let vertical = reader.byte()? != 0;
        let mut codespaces = Vec::new();
        for _ in 0..reader.varint()? {
            let length = reader.byte()?;
            codespaces.push((length, reader.varint()?, reader.varint()?));
        }
        let ranges = read_runs(&mut reader)?;
        if cmaps.last().is_some_and(|last| last.name >= name) {
            return None;
        }
        cmaps.push(LegacyCMap {
            name,
            parent,
            collection,
            vertical,
            codespaces,
            ranges,
        });
    }
    reader.done().then_some(cmaps)
}

pub(super) fn decode_cid_unicode(bytes: &[u8]) -> Option<Vec<CidUnicode>> {
    let mut reader = Reader { bytes, at: 0 };
    let mut tables = Vec::new();
    for _ in COLLECTIONS {
        let size = usize::try_from(reader.varint()?).ok()?;
        let high = reader.take(size)?;
        let low = reader.take(size)?;
        let table = high
            .iter()
            .zip(low)
            .map(|(high, low)| u16::from(*high) << 8 | u16::from(*low))
            .collect();
        let mut texts = Vec::new();
        let mut cid = 0u32;
        for _ in 0..reader.varint()? {
            cid = cid.checked_add(reader.varint()?)?;
            texts.push((cid, reader.text()?));
        }
        tables.push(CidUnicode { table, texts });
    }
    reader.done().then_some(tables)
}

pub(super) fn legacy_cmaps() -> &'static [LegacyCMap] {
    static CMAPS: OnceLock<Vec<LegacyCMap>> = OnceLock::new();
    CMAPS.get_or_init(|| {
        inflate(CMAP_DATA)
            .and_then(|bytes| decode_cmaps(&bytes))
            .unwrap_or_default()
    })
}

pub(super) fn cid_unicode(collection: Collection) -> Option<&'static CidUnicode> {
    static TABLES: OnceLock<Vec<CidUnicode>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        inflate(CID_UNICODE_DATA)
            .and_then(|bytes| decode_cid_unicode(&bytes))
            .unwrap_or_default()
    });
    let index = COLLECTIONS.iter().position(|each| *each == collection)?;
    tables.get(index)
}

#[cfg(test)]
#[path = "cmap_tables.test.rs"]
mod tests;
