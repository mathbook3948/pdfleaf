use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use super::FONT_OVERHEAD_BYTES;
use super::Font;
use super::Glyph;
use super::Kind;
use super::Vertical;
use super::clean_text;
use super::cmap_bytes;
use super::dictionary_entry;
use super::entry;
use super::from_symbol_area;
use super::is_symbol_font;
use super::number_entry;
use super::numbers;
use super::read_extents;
use super::read_style;
use super::read_to_unicode;
use super::resolved;
use super::shared_cmap;
use crate::font::cache::Budget;
use crate::font::cache::FontCache;
use crate::font::cache::Shared;
use crate::font::cmap::CMap;
use crate::font::predefined::Collection;
use crate::font::program::Program;
use crate::hash::Seeded;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const DEFAULT_COMPOSITE_WIDTH: f64 = 1.0;
const DEFAULT_VERTICAL_ORIGIN_Y: f64 = 0.88;
const DEFAULT_VERTICAL_ADVANCE: f64 = -1.0;
const MAX_CID_TO_GLYPH_BYTES: usize = 1 << 17;
const MAX_WIDTH_ENTRIES: usize = 1 << 20;
const MAX_MEMOIZED_GLYPHS: usize = 4096;
const MAX_UNCACHED_MEMO_BYTES: usize = 1 << 20;
const MEMO_TEXT_OVERHEAD_BYTES: usize = 16;

#[derive(Debug)]
struct VerticalMetrics {
    default_origin_y: f64,
    default_advance: f64,
    singles: HashMap<u32, (f64, f64, f64)>,
    ranges: Vec<(u32, u32, (f64, f64, f64))>,
}

impl VerticalMetrics {
    fn placement(&self, cid: u32, width: f64) -> Vertical {
        work::add(self.ranges.len() + 1);
        let listed = self.singles.get(&cid).copied().or_else(|| {
            self.ranges
                .iter()
                .find(|(first, last, _)| (*first..=*last).contains(&cid))
                .map(|(_, _, metrics)| *metrics)
        });
        match listed {
            Some((advance, origin_x, origin_y)) => Vertical {
                advance,
                origin_x,
                origin_y,
            },
            None => Vertical {
                advance: self.default_advance,
                origin_x: width / 2.0,
                origin_y: self.default_origin_y,
            },
        }
    }
}

struct CidWidths {
    singles: HashMap<u32, f64>,
    ranges: Vec<(u32, u32, f64)>,
}

#[derive(Debug)]
pub(super) struct Composite {
    pub(super) encoding: Arc<CMap>,
    to_unicode: Option<Arc<CMap>>,
    symbol: bool,
    collection: Option<Collection>,
    program_first: bool,
    program: Option<Arc<Program>>,
    cid_to_glyph: Option<Vec<u8>>,
    single_widths: HashMap<u32, f64>,
    range_widths: Vec<(u32, u32, f64)>,
    default_width: f64,
    vertical: Option<VerticalMetrics>,
    memo: Mutex<Memo>,
    budget: Arc<Budget>,
    id: u64,
}

#[derive(Debug)]
struct Memo {
    glyphs: HashMap<u64, Glyph, Seeded>,
    bytes: usize,
}

fn memo_entry_bytes(glyph: &Glyph) -> usize {
    2 * std::mem::size_of::<(u64, Glyph)>() + MEMO_TEXT_OVERHEAD_BYTES + glyph.text.len()
}

impl Drop for Composite {
    fn drop(&mut self) {
        let memo = self.memo.get_mut().unwrap_or_else(PoisonError::into_inner);
        self.budget.release_memo(memo.bytes);
    }
}

impl Composite {
    fn width(&self, cid: u32) -> f64 {
        if let Some(width) = self.single_widths.get(&cid) {
            return *width;
        }
        work::add(self.range_widths.len());
        self.range_widths
            .iter()
            .find(|(first, last, _)| (*first..=*last).contains(&cid))
            .map_or(self.default_width, |(_, _, width)| *width)
    }

    fn program_text(&self, cid: u32) -> Option<String> {
        let program = self.program.as_ref()?;
        let glyph = program.glyph_for_cid(cid, self.cid_to_glyph.as_deref())?;
        let text = clean_text(&program.text_for_glyph(glyph)?);
        Some(text).filter(|text| !text.is_empty())
    }

    fn collection_text(&self, cid: u32) -> Option<String> {
        let text = clean_text(&self.collection?.unicode(cid)?);
        Some(text).filter(|text| !text.is_empty())
    }

    pub(super) fn surrogate(&self, code: u32) -> Option<u16> {
        match self.to_unicode.as_deref() {
            Some(cmap) if cmap.maps(code) => cmap.surrogate(code),
            _ => self.encoding.coded_surrogate(code),
        }
    }

    pub(super) fn glyph(&self, code: u32, length: usize) -> Glyph {
        let key = u64::from(code) | (length as u64) << 32;
        if let Some(glyph) = self
            .memo
            .lock()
            .ok()
            .and_then(|memo| memo.glyphs.get(&key).cloned())
        {
            work::add(1);
            return glyph;
        }
        let glyph = self.read_glyph(code, length);
        if let Ok(mut memo) = self.memo.lock()
            && memo.glyphs.len() < MAX_MEMOIZED_GLYPHS
            && !memo.glyphs.contains_key(&key)
            && self.budget.second_use(self.id, key)
        {
            let bytes = memo_entry_bytes(&glyph);
            if self.budget.charge_memo(bytes) {
                memo.bytes += bytes;
                memo.glyphs.insert(key, glyph.clone());
            }
        }
        glyph
    }

    fn read_glyph(&self, code: u32, length: usize) -> Glyph {
        let cid = self
            .encoding
            .cid(code)
            .or_else(|| self.encoding.bf_cid(code))
            .unwrap_or(code);
        let text = self
            .to_unicode
            .as_ref()
            .and_then(|cmap| cmap.unicode(code))
            .map(|text| clean_text(&text))
            .filter(|text| !text.is_empty())
            .or_else(|| {
                let text = clean_text(&self.encoding.coded_unicode(code)?);
                Some(text).filter(|text| !text.is_empty())
            })
            .or_else(|| {
                if self.program_first {
                    self.program_text(cid).or_else(|| self.collection_text(cid))
                } else {
                    self.collection_text(cid).or_else(|| self.program_text(cid))
                }
            })
            .unwrap_or_default();
        let text = from_symbol_area(text, self.symbol);
        let width = self.width(cid);
        Glyph {
            code,
            text: Arc::from(text),
            width,
            is_word_space: length == 1 && code == 32,
            vertical: self
                .vertical
                .as_ref()
                .map(|metrics| metrics.placement(cid, width)),
        }
    }
}

fn read_encoding_cmap(resolver: &dyn Resolve, dict: &Dictionary) -> Shared<CMap> {
    let raw = dict.get("Encoding");
    let mut cmap = match raw.map(|object| resolved(resolver, object)) {
        Some(Object::Name(name)) => {
            CMap::predefined(name.as_bytes()).unwrap_or_else(|| CMap::identity(false))
        }
        Some(Object::Stream(_)) => {
            let shared = shared_cmap(resolver, raw, |stream| {
                let bytes = resolver.decode(stream).ok();
                let size = cmap_bytes(bytes.as_ref().map_or(0, Vec::len));
                let parsed = bytes.and_then(|bytes| CMap::parse(&bytes).ok());
                let mut parsed = parsed.unwrap_or_default();
                if let Some(parent) = parsed.use_cmap().and_then(CMap::predefined) {
                    parsed.merge_parent(&parent);
                }
                if !parsed.has_codespace() {
                    parsed.merge_parent(&CMap::identity(false));
                }
                Some((parsed, size))
            });
            return shared.unwrap_or_else(|| Shared::private(CMap::identity(false), 0));
        }
        _ => CMap::identity(false),
    };
    if !cmap.has_codespace() {
        cmap.merge_parent(&CMap::identity(false));
    }
    Shared::private(cmap, 0)
}

fn has_cid_to_gid_stream(resolver: &dyn Resolve, descendant: &Dictionary) -> bool {
    matches!(
        entry(resolver, descendant, "CIDToGIDMap"),
        Some(Object::Stream(_))
    )
}

fn read_collection(
    resolver: &dyn Resolve,
    descendant: &Dictionary,
    encoding: &CMap,
    program: Option<&Program>,
) -> Option<Collection> {
    if let Some(collection) = encoding.collection() {
        return Some(collection);
    }
    let info = dictionary_entry(resolver, descendant, "CIDSystemInfo")?;
    let registry = entry(resolver, &info, "Registry")?;
    let ordering = entry(resolver, &info, "Ordering")?;
    (registry.as_string()? == b"Adobe").then_some(())?;
    let collection = Collection::from_ordering(ordering.as_string()?)?;
    let foreign = program.is_some_and(|program| !program.follows_collection(collection.ordering()));
    (!foreign).then_some(collection)
}

fn read_cid_to_glyph(resolver: &dyn Resolve, descendant: &Dictionary) -> Option<Vec<u8>> {
    let Object::Stream(stream) = entry(resolver, descendant, "CIDToGIDMap")? else {
        return None;
    };
    resolver
        .decode(&stream)
        .ok()
        .filter(|map| map.len() <= MAX_CID_TO_GLYPH_BYTES)
}

fn read_vertical_metrics(resolver: &dyn Resolve, descendant: &Dictionary) -> VerticalMetrics {
    let defaults = entry(resolver, descendant, "DW2")
        .map(|object| numbers(resolver, &object))
        .unwrap_or_default();
    let (default_origin_y, default_advance) = match defaults.as_slice() {
        [Some(origin_y), Some(advance)] => (origin_y / 1000.0, advance / 1000.0),
        _ => (DEFAULT_VERTICAL_ORIGIN_Y, DEFAULT_VERTICAL_ADVANCE),
    };
    let mut metrics = VerticalMetrics {
        default_origin_y,
        default_advance,
        singles: HashMap::new(),
        ranges: Vec::new(),
    };
    let Some(Object::Array(items)) = entry(resolver, descendant, "W2") else {
        return metrics;
    };
    work::add(items.len());
    let items: Vec<Object> = items.iter().map(|item| resolved(resolver, item)).collect();
    let mut index = 0;
    while let Some(first) = items.get(index).and_then(Object::as_integer) {
        let Ok(first) = u32::try_from(first) else {
            break;
        };
        match items.get(index + 1) {
            Some(Object::Array(values)) => {
                work::add(values.len());
                let values = numbers(resolver, &Object::Array(values.clone()));
                for (offset, triple) in values.as_chunks::<3>().0.iter().enumerate() {
                    let cid = u32::try_from(offset)
                        .ok()
                        .and_then(|offset| first.checked_add(offset));
                    if let (Some(cid), [Some(advance), Some(origin_x), Some(origin_y)]) =
                        (cid, triple)
                        && metrics.singles.len() < MAX_WIDTH_ENTRIES
                    {
                        metrics.singles.insert(
                            cid,
                            (advance / 1000.0, origin_x / 1000.0, origin_y / 1000.0),
                        );
                    }
                }
                index += 2;
            }
            Some(last) => {
                let last = last.as_integer().and_then(|last| u32::try_from(last).ok());
                let triple: Vec<Option<f64>> = (2..5)
                    .map(|offset| items.get(index + offset).and_then(Object::as_number))
                    .collect();
                if let (Some(last), [Some(advance), Some(origin_x), Some(origin_y)]) =
                    (last, triple.as_slice())
                    && metrics.ranges.len() < MAX_WIDTH_ENTRIES
                {
                    metrics.ranges.push((
                        first,
                        last,
                        (advance / 1000.0, origin_x / 1000.0, origin_y / 1000.0),
                    ));
                }
                index += 5;
            }
            None => break,
        }
    }
    metrics
}

fn read_composite_widths(resolver: &dyn Resolve, descendant: &Dictionary) -> CidWidths {
    let mut singles = HashMap::new();
    let mut ranges = Vec::new();
    let Some(Object::Array(items)) = entry(resolver, descendant, "W") else {
        return CidWidths { singles, ranges };
    };
    work::add(items.len());
    let items: Vec<Object> = items.iter().map(|item| resolved(resolver, item)).collect();
    let mut index = 0;
    while let Some(first) = items.get(index).and_then(Object::as_integer) {
        let Ok(first) = u32::try_from(first) else {
            break;
        };
        match items.get(index + 1) {
            Some(Object::Array(widths)) => {
                work::add(widths.len());
                for (offset, width) in numbers(resolver, &Object::Array(widths.clone()))
                    .into_iter()
                    .enumerate()
                {
                    let cid = u32::try_from(offset)
                        .ok()
                        .and_then(|offset| first.checked_add(offset));
                    if let (Some(cid), Some(width)) = (cid, width)
                        && singles.len() < MAX_WIDTH_ENTRIES
                    {
                        singles.insert(cid, width / 1000.0);
                    }
                }
                index += 2;
            }
            Some(last) => {
                let last = last.as_integer().and_then(|last| u32::try_from(last).ok());
                let width = items.get(index + 2).and_then(Object::as_number);
                if let (Some(last), Some(width)) = (last, width)
                    && ranges.len() < MAX_WIDTH_ENTRIES
                {
                    ranges.push((first, last, width / 1000.0));
                }
                index += 3;
            }
            None => break,
        }
    }
    CidWidths { singles, ranges }
}

impl Font {
    pub(super) fn load_composite(
        resolver: &dyn Resolve,
        dict: &Dictionary,
        base_font: &str,
        descendant: Dictionary,
    ) -> Font {
        let descriptor = dictionary_entry(resolver, &descendant, "FontDescriptor")
            .or_else(|| dictionary_entry(resolver, dict, "FontDescriptor"));
        let encoding = read_encoding_cmap(resolver, dict);
        let vertical = encoding.value.is_vertical();
        let widths = read_composite_widths(resolver, &descendant);
        let default_width = number_entry(resolver, &descendant, "DW")
            .map_or(DEFAULT_COMPOSITE_WIDTH, |width| width / 1000.0);
        let (ascent, descent) = read_extents(resolver, descriptor.as_ref());
        let program = descriptor
            .as_ref()
            .and_then(|descriptor| Program::load(resolver, descriptor));
        let collection = read_collection(
            resolver,
            &descendant,
            &encoding.value,
            program.as_ref().map(|shared| &*shared.value),
        );
        let style = Arc::new(read_style(
            base_font,
            descriptor.as_ref(),
            program.as_ref().map(|shared| &*shared.value),
            resolver,
        ));
        let program_first =
            encoding.value.collection().is_none() && has_cid_to_gid_stream(resolver, &descendant);
        let to_unicode = read_to_unicode(resolver, dict);
        let retained_bytes = FONT_OVERHEAD_BYTES
            + encoding.private_bytes
            + program.as_ref().map_or(0, |shared| shared.private_bytes)
            + to_unicode.as_ref().map_or(0, |shared| shared.private_bytes);
        let budget = resolver.font_cache().map_or_else(
            || {
                Arc::new(Budget::new(
                    MAX_UNCACHED_MEMO_BYTES,
                    MAX_UNCACHED_MEMO_BYTES,
                ))
            },
            FontCache::budget,
        );
        let id = budget.next_font();
        Font {
            kind: Kind::Composite(Box::new(Composite {
                encoding: encoding.value,
                to_unicode: to_unicode.map(|shared| shared.value),
                symbol: is_symbol_font(base_font),
                collection,
                program_first,
                program: program.map(|shared| shared.value),
                cid_to_glyph: read_cid_to_glyph(resolver, &descendant),
                single_widths: widths.singles,
                range_widths: widths.ranges,
                default_width,
                vertical: vertical.then(|| read_vertical_metrics(resolver, &descendant)),
                memo: Mutex::new(Memo {
                    glyphs: HashMap::with_hasher(Seeded::new()),
                    bytes: 0,
                }),
                budget,
                id,
            })),
            style,
            ascent,
            descent,
            vertical,
            measured: true,
            type3: None,
            retained_bytes,
        }
    }
}
