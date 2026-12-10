use crate::font::cmap_tables::LegacyCMap;
use crate::font::cmap_tables::cid_unicode;
use crate::font::cmap_tables::legacy_cmaps;
use crate::work;

const MAX_PARENT_DEPTH: usize = 4;

/// One of the five Adobe character collections that predefined CMaps and CIDFonts refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Collection {
    Gb1,
    Cns1,
    Japan1,
    Korea1,
    Kr,
}

/// A predefined multibyte CMap and the CMaps it builds on, nearest first.
#[derive(Debug)]
pub(crate) struct LegacyChain {
    members: Vec<&'static LegacyCMap>,
}

/// The value a sorted table of `(first, last, start)` triples gives `key`: `start` plus the
/// distance of `key` from `first`.
pub(crate) fn lookup_range(ranges: &[u32], key: u32) -> Option<u32> {
    work::add(1);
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
            b"KR" => Some(Collection::Kr),
            _ => None,
        }
    }

    /// The `/Ordering` string of the collection.
    pub(crate) fn ordering(self) -> &'static str {
        match self {
            Collection::Gb1 => "GB1",
            Collection::Cns1 => "CNS1",
            Collection::Japan1 => "Japan1",
            Collection::Korea1 => "Korea1",
            Collection::Kr => "KR",
        }
    }

    /// The Unicode text of a character identifier of this collection.
    pub(crate) fn unicode(self, cid: u32) -> Option<String> {
        work::add(1);
        let table = cid_unicode(self)?;
        let code = table.table.get(usize::try_from(cid).ok()?).copied();
        if let Some(code) = code.filter(|code| *code != 0) {
            return char::from_u32(u32::from(code)).map(String::from);
        }
        let index = table
            .texts
            .binary_search_by_key(&cid, |(key, _)| *key)
            .ok()?;
        table.texts.get(index).map(|(_, text)| text.clone())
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
            let cmaps = legacy_cmaps();
            work::add(1);
            let index = cmaps
                .binary_search_by(|cmap| cmap.name.as_str().cmp(name))
                .ok()?;
            let cmap = cmaps.get(index)?;
            members.push(cmap);
            next = cmap.parent.as_deref();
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
        work::add_with(|| self.members.iter().map(|cmap| cmap.codespaces.len()).sum());
        self.members
            .iter()
            .flat_map(|cmap| cmap.codespaces.iter())
            .map(|(length, low, high)| (usize::from(*length), *low, *high))
    }

    pub(crate) fn layers(&self) -> Vec<&'static [u32]> {
        work::add(self.members.len());
        self.members
            .iter()
            .map(|cmap| cmap.ranges.as_slice())
            .collect()
    }
}

#[cfg(test)]
#[path = "predefined.test.rs"]
mod tests;
