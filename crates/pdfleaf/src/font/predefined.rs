use crate::font::cid_unicode_data::CID_UNICODE;
use crate::font::cmap_data::LEGACY_CMAPS;

const MAX_PARENT_DEPTH: usize = 4;

/// One of the four Adobe character collections that predefined CMaps and CIDFonts refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Collection {
    Gb1,
    Cns1,
    Japan1,
    Korea1,
}

#[derive(Debug)]
pub(super) struct LegacyCMap {
    pub(super) name: &'static str,
    pub(super) parent: Option<&'static str>,
    pub(super) collection: Collection,
    pub(super) vertical: bool,
    pub(super) codespaces: &'static [(u8, u32, u32)],
    pub(super) ranges: &'static [u32],
}

#[derive(Debug)]
pub(super) struct CidUnicode {
    pub(super) collection: Collection,
    pub(super) table: &'static str,
    pub(super) texts: &'static [(u32, &'static str)],
}

/// A predefined multibyte CMap and the CMaps it builds on, nearest first.
#[derive(Debug)]
pub(crate) struct LegacyChain {
    members: Vec<&'static LegacyCMap>,
}

/// The value a sorted table of `(first, last, start)` triples gives `key`: `start` plus the
/// distance of `key` from `first`.
pub(crate) fn lookup_range(ranges: &[u32], key: u32) -> Option<u32> {
    let triples = ranges.as_chunks::<3>().0;
    let after = triples.partition_point(|[first, _, _]| *first <= key);
    let [first, last, start] = triples.get(after.checked_sub(1)?)?;
    (key <= *last).then(|| start.saturating_add(key - first))
}

impl Collection {
    /// The collection an `/Ordering` string names, such as `Japan1`.
    pub(crate) fn from_ordering(ordering: &[u8]) -> Option<Collection> {
        match ordering {
            b"GB1" => Some(Collection::Gb1),
            b"CNS1" => Some(Collection::Cns1),
            b"Japan1" => Some(Collection::Japan1),
            b"Korea1" => Some(Collection::Korea1),
            _ => None,
        }
    }

    /// The Unicode text of a character identifier of this collection.
    pub(crate) fn unicode(self, cid: u32) -> Option<String> {
        let table = CID_UNICODE.iter().find(|table| table.collection == self)?;
        let start = usize::try_from(cid).ok()?.checked_mul(4)?;
        let digits = table.table.get(start..start.checked_add(4)?);
        if let Some(code) = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok())
            && code != 0
        {
            return char::from_u32(code).map(String::from);
        }
        let index = table
            .texts
            .binary_search_by_key(&cid, |(key, _)| *key)
            .ok()?;
        table.texts.get(index).map(|(_, text)| (*text).to_owned())
    }
}

impl LegacyChain {
    /// The predefined multibyte CMap with this name, such as `GBK-EUC-H`.
    pub(crate) fn find(name: &str) -> Option<LegacyChain> {
        let mut members = Vec::new();
        let mut next = Some(name);
        while let Some(name) = next {
            if members.len() >= MAX_PARENT_DEPTH {
                break;
            }
            let index = LEGACY_CMAPS
                .binary_search_by(|cmap| cmap.name.cmp(name))
                .ok()?;
            let cmap = LEGACY_CMAPS.get(index)?;
            members.push(cmap);
            next = cmap.parent;
        }
        Some(LegacyChain { members })
    }

    pub(crate) fn collection(&self) -> Option<Collection> {
        self.members.first().map(|cmap| cmap.collection)
    }

    pub(crate) fn is_vertical(&self) -> bool {
        self.members.first().is_some_and(|cmap| cmap.vertical)
    }

    pub(crate) fn codespaces(&self) -> impl Iterator<Item = (usize, u32, u32)> + '_ {
        self.members
            .iter()
            .flat_map(|cmap| cmap.codespaces.iter())
            .map(|(length, low, high)| (usize::from(*length), *low, *high))
    }

    pub(crate) fn layers(&self) -> Vec<&'static [u32]> {
        self.members.iter().map(|cmap| cmap.ranges).collect()
    }
}

#[cfg(test)]
#[path = "predefined.test.rs"]
mod tests;
