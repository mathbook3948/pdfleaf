use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use crate::error::ErrorKind;
use crate::error::Result;
use crate::font::cache::Budget;
use crate::font::cache::FontCache;
use crate::font::cache::Shared;
use crate::font::cmap::CMap;
use crate::font::encoding::BaseEncoding;
use crate::font::glyph_list::unicode_for_dingbat_name;
use crate::font::glyph_list::unicode_for_glyph_name;
use crate::font::predefined::Collection;
use crate::font::program::Program;
use crate::font::standard::StandardWidths;
use crate::font::unicode::expand_ligature;
use crate::hash::Seeded;
use crate::syntax::content::ContentParser;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::text::FontStyle;
use crate::work;

const DEFAULT_WIDTH: f64 = 0.5;
const DEFAULT_COMPOSITE_WIDTH: f64 = 1.0;
const DEFAULT_VERTICAL_ORIGIN_Y: f64 = 0.88;
const DEFAULT_VERTICAL_ADVANCE: f64 = -1.0;
const DEFAULT_ASCENT: f64 = 0.8;
const DEFAULT_DESCENT: f64 = -0.2;
const TYPE3_MAX_NORMALIZED_EMS: f64 = 2.0;
const MAX_CID_TO_GLYPH_BYTES: usize = 1 << 17;
const MAX_WIDTH_ENTRIES: usize = 1 << 20;
const FLAG_FIXED_PITCH: i64 = 1;
const FLAG_SYMBOLIC: i64 = 1 << 2;
const SYMBOL_AREA: u32 = 0xF000;
const FLAG_ITALIC: i64 = 1 << 6;
const FLAG_FORCE_BOLD: i64 = 1 << 18;
const FONT_OVERHEAD_BYTES: usize = 32 << 10;
const MAX_MEMOIZED_GLYPHS: usize = 4096;
const MAX_UNCACHED_MEMO_BYTES: usize = 1 << 20;
const MEMO_TEXT_OVERHEAD_BYTES: usize = 16;
const BOLD_WEIGHT: f64 = 600.0;
const CMAP_BYTES_PER_INPUT_BYTE: usize = 16;

/// One character code of a shown string, with its text and advance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) code: u32,
    pub(crate) text: Arc<str>,
    pub(crate) width: f64,
    pub(crate) is_word_space: bool,
    pub(crate) vertical: Option<Vertical>,
}

/// How a glyph is placed and advanced in vertical writing mode, for a 1 pt font.
///
/// `advance` is the displacement along the column, negative when it runs down the page.
/// `origin_x` and `origin_y` are the position vector, from the glyph's horizontal origin to
/// the point on the column's center line where the glyph hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vertical {
    pub(crate) advance: f64,
    pub(crate) origin_x: f64,
    pub(crate) origin_y: f64,
}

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
struct Composite {
    encoding: Arc<CMap>,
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

    fn surrogate(&self, code: u32) -> Option<u16> {
        match self.to_unicode.as_deref() {
            Some(cmap) if cmap.maps(code) => cmap.surrogate(code),
            _ => self.encoding.coded_surrogate(code),
        }
    }

    fn glyph(&self, code: u32, length: usize) -> Glyph {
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

/// The glyphs of one shown string, in order.
pub(crate) struct Shown<'a> {
    font: &'a Font,
    bytes: &'a [u8],
    position: usize,
}

impl Shown<'_> {
    fn pair_text(&self, composite: &Composite, high: u16) -> String {
        if !(0xD800..=0xDBFF).contains(&high) {
            return String::new();
        }
        let Some(rest) = self.bytes.get(self.position..) else {
            return String::new();
        };
        let (code, length) = composite.encoding.read_code(rest);
        if length == 0 {
            return String::new();
        }
        composite
            .surrogate(code)
            .and_then(|low| char::decode_utf16([high, low]).next()?.ok())
            .map(String::from)
            .unwrap_or_default()
    }
}

impl<'a> Iterator for Shown<'a> {
    type Item = Cow<'a, Glyph>;

    fn next(&mut self) -> Option<Self::Item> {
        match &self.font.kind {
            Kind::Simple(table) => loop {
                let byte = *self.bytes.get(self.position)?;
                self.position += 1;
                if let Some(glyph) = table.get(usize::from(byte)) {
                    return Some(Cow::Borrowed(glyph));
                }
            },
            Kind::Composite(composite) => {
                let rest = self
                    .bytes
                    .get(self.position..)
                    .filter(|rest| !rest.is_empty())?;
                let (code, length) = composite.encoding.read_code(rest);
                if length == 0 {
                    return None;
                }
                self.position += length;
                let mut glyph = composite.glyph(code, length);
                if let Some(unit) = (&*glyph.text == "\u{FFFD}")
                    .then(|| composite.surrogate(code))
                    .flatten()
                {
                    glyph.text = Arc::from(self.pair_text(composite, unit));
                }
                Some(Cow::Owned(glyph))
            }
        }
    }
}

/// The vertical extent of one glyph, for a 1 pt font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extent {
    pub(crate) ascent: f64,
    pub(crate) descent: f64,
}

const FIRST_OPERATOR_BYTES: usize = 4096;

#[derive(Debug)]
struct Proc {
    object: Object,
    declared: OnceLock<Option<(f64, f64)>>,
}

impl Proc {
    fn declared(&self, resolver: &dyn Resolve, scale_y: f64) -> Result<Option<(f64, f64)>> {
        if let Some(read) = self.declared.get() {
            return Ok(*read);
        }
        let read = declared_box(resolver, &self.object, scale_y)?;
        Ok(*self.declared.get_or_init(|| read))
    }
}

#[derive(Debug)]
struct Type3 {
    glyphs: Vec<Option<usize>>,
    procs: Vec<Proc>,
    scale_y: f64,
    bbox_height: Option<f64>,
    em: OnceLock<f64>,
}

impl Type3 {
    fn new(procs: Vec<Option<Object>>, scale_y: f64, bbox_height: Option<f64>) -> Self {
        let mut index: HashMap<ObjRef, usize> = HashMap::new();
        let mut distinct = Vec::new();
        let glyphs = procs
            .into_iter()
            .map(|object| {
                work::add(1);
                let object = object?;
                let reference = object.as_reference();
                let known = reference.and_then(|reference| index.get(&reference).copied());
                Some(known.unwrap_or_else(|| {
                    distinct.push(Proc {
                        object,
                        declared: OnceLock::new(),
                    });
                    if let Some(reference) = reference {
                        index.insert(reference, distinct.len() - 1);
                    }
                    distinct.len() - 1
                }))
            })
            .collect();
        Type3 {
            glyphs,
            procs: distinct,
            scale_y,
            bbox_height,
            em: OnceLock::new(),
        }
    }

    fn glyph_box(&self, resolver: &dyn Resolve, code: u8) -> Option<(f64, f64)> {
        let proc = self.procs.get((*self.glyphs.get(usize::from(code))?)?)?;
        proc.declared(resolver, self.scale_y).ok().flatten()
    }

    fn em(&self, resolver: &dyn Resolve) -> f64 {
        if let Some(em) = self.em.get() {
            return *em;
        }
        let mut tallest: Option<f64> = None;
        let mut complete = true;
        for proc in &self.procs {
            work::add(1);
            match proc.declared(resolver, self.scale_y) {
                Ok(Some((high, low))) => tallest = Some(tallest.unwrap_or(0.0).max(high - low)),
                Ok(None) => {}
                Err(_) => complete = false,
            }
        }
        let height = tallest
            .or(self.bbox_height)
            .filter(|height| height.is_finite() && *height > 0.0)
            .unwrap_or(1.0);
        let em = if height > TYPE3_MAX_NORMALIZED_EMS {
            height
        } else {
            1.0
        };
        if complete {
            *self.em.get_or_init(|| em)
        } else {
            em
        }
    }
}

fn declared_box(resolver: &dyn Resolve, proc: &Object, scale_y: f64) -> Result<Option<(f64, f64)>> {
    let Some(Object::Stream(stream)) = settled(resolver.resolve(proc))? else {
        return Ok(None);
    };
    let Some(prefix) = settled(resolver.decode_prefix(&stream, FIRST_OPERATOR_BYTES))? else {
        return Ok(None);
    };
    let complete = if prefix.len() < FIRST_OPERATOR_BYTES {
        &prefix[..]
    } else {
        let end = prefix
            .iter()
            .rposition(u8::is_ascii_whitespace)
            .unwrap_or(0);
        prefix.get(..end).unwrap_or(&[])
    };
    let Some(first) = ContentParser::resuming(complete, Vec::new()).next() else {
        return Ok(None);
    };
    work::add(first.operands.len() + 1);
    if first.operator != b"d1" || first.operands.len() != 6 {
        return Ok(None);
    }
    let corner = |index: usize| first.operands.get(index)?.as_number();
    let (Some(low), Some(high)) = (corner(3), corner(5)) else {
        return Ok(None);
    };
    let (low, high) = (low * scale_y, high * scale_y);
    let (low, high) = (low.min(high), low.max(high));
    Ok((low.is_finite() && high.is_finite() && high > low).then_some((high, low)))
}

fn settled<T>(read: Result<T>) -> Result<Option<T>> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::LimitExceeded => Err(error),
        Err(_) => Ok(None),
    }
}

#[derive(Debug)]
enum Kind {
    Simple(Vec<Glyph>),
    Composite(Box<Composite>),
}

/// A font of a page, loaded for decoding shown strings.
#[derive(Debug)]
pub(crate) struct Font {
    kind: Kind,
    style: Arc<FontStyle>,
    ascent: f64,
    descent: f64,
    vertical: bool,
    measured: bool,
    type3: Option<Type3>,
    retained_bytes: usize,
}

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    resolver.resolve(object).unwrap_or(Object::Null)
}

fn entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Object> {
    match resolved(resolver, dict.get(key)?) {
        Object::Null => None,
        object => Some(object),
    }
}

fn number_entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<f64> {
    entry(resolver, dict, key)?.as_number()
}

fn numbers(resolver: &dyn Resolve, object: &Object) -> Vec<Option<f64>> {
    object
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|item| resolved(resolver, item).as_number())
        .collect()
}

fn dictionary_entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Dictionary> {
    entry(resolver, dict, key)?.as_dictionary().cloned()
}

fn descendant_of(resolver: &dyn Resolve, dict: &Dictionary) -> Option<Dictionary> {
    entry(resolver, dict, "DescendantFonts")
        .and_then(|object| object.as_array().and_then(|items| items.first().cloned()))
        .map(|item| resolved(resolver, &item))
        .and_then(|object| object.as_dictionary().cloned())
}

fn clean_text(text: &str) -> String {
    work::add(text.len());
    let mut cleaned = String::new();
    for c in text.chars() {
        if let Some(expanded) = expand_ligature(c) {
            cleaned.push_str(expanded);
        } else if c == '\u{A0}' {
            cleaned.push(' ');
        } else if !c.is_control() || c == '\t' {
            cleaned.push(c);
        }
    }
    cleaned
}

fn is_symbol_font(base_font: &str) -> bool {
    strip_subset_prefix(base_font)
        .to_ascii_lowercase()
        .contains("symbol")
}

fn from_symbol_area(text: String, symbol: bool) -> String {
    let in_area = |c: char| (SYMBOL_AREA..=SYMBOL_AREA + 0xFF).contains(&u32::from(c));
    if !symbol || !text.chars().any(in_area) {
        return text;
    }
    text.chars()
        .map(|c| {
            in_area(c)
                .then(|| u8::try_from(u32::from(c) - SYMBOL_AREA).ok())
                .flatten()
                .and_then(|code| BaseEncoding::Symbol.glyph_name(code))
                .and_then(unicode_for_glyph_name)
                .unwrap_or_else(|| c.to_string())
        })
        .collect()
}

fn strip_subset_prefix(name: &str) -> &str {
    match name.split_once('+') {
        Some((prefix, rest))
            if prefix.len() == 6 && prefix.bytes().all(|byte| byte.is_ascii_uppercase()) =>
        {
            rest
        }
        _ => name,
    }
}

fn shared_cmap(
    resolver: &dyn Resolve,
    raw: Option<&Object>,
    read: impl FnOnce(&Stream) -> Option<(CMap, usize)>,
) -> Option<Shared<CMap>> {
    let raw = raw?;
    let Object::Stream(stream) = resolver.resolve(raw).ok()? else {
        return None;
    };
    let read = || read(&stream);
    match (raw.as_reference(), resolver.font_cache()) {
        (Some(reference), Some(cache)) => cache.cmap(reference, read),
        _ => read().map(|(cmap, bytes)| Shared::private(cmap, bytes)),
    }
}

fn cmap_bytes(decoded: usize) -> usize {
    decoded.saturating_mul(CMAP_BYTES_PER_INPUT_BYTE)
}

fn read_to_unicode(resolver: &dyn Resolve, dict: &Dictionary) -> Option<Shared<CMap>> {
    if let Some(Object::Name(name)) = dict.get("ToUnicode").map(|raw| resolved(resolver, raw))
        && matches!(name.as_bytes(), b"Identity-H" | b"Identity-V")
    {
        return Some(Shared::private(CMap::ucs2(false), 0));
    }
    shared_cmap(resolver, dict.get("ToUnicode"), |stream| {
        let bytes = resolver.decode(stream).ok()?;
        let cmap = CMap::parse(&bytes).ok()?;
        Some((cmap, cmap_bytes(bytes.len())))
    })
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

const BOLD_WORDS: [&str; 5] = ["medi", "demi", "bd", "bld", "bol"];

fn read_style(name: &str, descriptor: Option<&Dictionary>, resolver: &dyn Resolve) -> FontStyle {
    let lower = name.to_ascii_lowercase();
    let flags = descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "Flags"))
        .map_or(0, |flags| flags as i64);
    let weight = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "FontWeight"));
    let angle = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "ItalicAngle"));
    let bold = flags & FLAG_FORCE_BOLD != 0
        || weight.is_some_and(|weight| weight >= BOLD_WEIGHT)
        || ["bold", "black", "heavy", "semibold"]
            .iter()
            .any(|word| lower.contains(word))
        || lower
            .split(|char: char| !char.is_ascii_alphanumeric())
            .any(|word| BOLD_WORDS.contains(&word));
    let italic = flags & FLAG_ITALIC != 0
        || angle.is_some_and(|angle| angle != 0.0)
        || lower.contains("italic")
        || lower.contains("oblique");
    let monospace =
        flags & FLAG_FIXED_PITCH != 0 || lower.contains("courier") || lower.contains("mono");
    FontStyle {
        name: name.to_string(),
        bold,
        italic,
        monospace,
    }
}

fn read_extents(resolver: &dyn Resolve, descriptor: Option<&Dictionary>) -> (f64, f64) {
    let ascent = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "Ascent"));
    let descent = descriptor.and_then(|descriptor| number_entry(resolver, descriptor, "Descent"));
    match (ascent, descent) {
        (Some(ascent), Some(descent))
            if ascent > 0.0 && ascent <= 2000.0 && (-1500.0..0.0).contains(&descent) =>
        {
            (ascent / 1000.0, descent / 1000.0)
        }
        _ => (DEFAULT_ASCENT, DEFAULT_DESCENT),
    }
}

fn builtin_encoding(name: &str) -> Option<BaseEncoding> {
    match name {
        "Symbol" => Some(BaseEncoding::Symbol),
        "ZapfDingbats" => Some(BaseEncoding::ZapfDingbats),
        _ => None,
    }
}

fn apply_differences(names: &mut [Option<String>], differences: &[Object]) {
    let mut code = 0usize;
    work::add(differences.len());
    for item in differences {
        match item {
            Object::Name(name) => {
                if let Some(slot) = names.get_mut(code) {
                    *slot = Some(String::from_utf8_lossy(name.as_bytes()).into_owned());
                }
                code += 1;
            }
            other => {
                if let Some(next) = other
                    .as_integer()
                    .and_then(|next| usize::try_from(next).ok())
                {
                    code = next;
                }
            }
        }
    }
}

fn names_its_code(name: &str, code: u8) -> bool {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    digits.len() < name.len() && digits.parse::<u8>().is_ok_and(|named| named == code)
}

fn code_named_text(name: &str, code: u8) -> Option<String> {
    (names_its_code(name, code) && is_printable_latin1(code)).then(|| char::from(code).to_string())
}

fn is_printable_ascii(code: u8) -> bool {
    matches!(code, 0x20..=0x7E)
}

fn is_printable_latin1(code: u8) -> bool {
    matches!(code, 0x20..=0x7E | 0xA0..=0xFF)
}

struct SimpleSource<'a> {
    resolver: &'a dyn Resolve,
    dict: &'a Dictionary,
    descriptor: Option<&'a Dictionary>,
    base_font: &'a str,
    subtype: &'a [u8],
    program: Option<&'a Program>,
}

fn glyph_names(source: &SimpleSource) -> Vec<Option<String>> {
    let builtin = builtin_encoding(source.base_font);
    let encoding = entry(source.resolver, source.dict, "Encoding");
    let (named, differences) = match &encoding {
        Some(Object::Name(name)) => (BaseEncoding::from_name(name.as_bytes()), Vec::new()),
        Some(Object::Dictionary(dict)) => {
            let base = entry(source.resolver, dict, "BaseEncoding").and_then(|base| {
                base.as_name()
                    .and_then(|name| BaseEncoding::from_name(name.as_bytes()))
            });
            let differences = entry(source.resolver, dict, "Differences")
                .and_then(|object| object.as_array().map(<[Object]>::to_vec))
                .unwrap_or_default();
            let differences = differences
                .iter()
                .map(|item| resolved(source.resolver, item))
                .collect();
            (base, differences)
        }
        _ => (None, Vec::new()),
    };
    let base = builtin.or(named);
    let standard = |code: u8| BaseEncoding::Standard.glyph_name(code).map(str::to_string);
    let mut names: Vec<Option<String>> = (0..=255u8)
        .map(|code| match base {
            Some(base) => base.glyph_name(code).map(str::to_string),
            None => source
                .program
                .and_then(|program| program.builtin_name(code))
                .or_else(|| standard(code)),
        })
        .collect();
    apply_differences(&mut names, &differences);
    names
}

fn simple_glyphs(source: &SimpleSource, matrix_scale: f64) -> Vec<Glyph> {
    let resolver = source.resolver;
    let to_unicode = read_to_unicode(resolver, source.dict).map(|shared| shared.value);
    let names = glyph_names(source);
    let first = number_entry(resolver, source.dict, "FirstChar").map_or(0, |first| first as i64);
    let widths = entry(resolver, source.dict, "Widths")
        .map(|object| numbers(resolver, &object))
        .unwrap_or_default();
    let missing = source
        .descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "MissingWidth"))
        .map(|width| width * matrix_scale);
    let symbolic = source
        .descriptor
        .and_then(|descriptor| number_entry(resolver, descriptor, "Flags"))
        .is_none_or(|flags| flags as i64 & FLAG_SYMBOLIC != 0);
    let latin1_fallback = source.subtype == b"TrueType" && symbolic;
    let type3 = source.subtype == b"Type3";
    let symbol = is_symbol_font(source.base_font);
    let standard = (!type3)
        .then(|| StandardWidths::for_font(source.base_font))
        .flatten();
    work::add(256 + widths.len());
    (0..=255u8)
        .map(|byte| {
            let code = u32::from(byte);
            let from_cmap = to_unicode
                .as_ref()
                .and_then(|cmap| cmap.unicode(code))
                .map(|text| clean_text(&text))
                .filter(|text| !text.is_empty());
            let from_name = || {
                let name = names.get(usize::from(byte)).and_then(Option::as_deref)?;
                let text = if type3 {
                    unicode_for_glyph_name(name)
                        .or_else(|| code_named_text(name, byte))
                        .or_else(|| {
                            (!names_its_code(name, byte))
                                .then(|| unicode_for_dingbat_name(name))
                                .flatten()
                        })
                } else {
                    unicode_for_dingbat_name(name)
                };
                text.map(|text| clean_text(&text))
                    .filter(|text| !text.is_empty())
            };
            let from_program = || {
                let text = source.program?.text_for_code(byte)?;
                Some(clean_text(&text)).filter(|text| !text.is_empty())
            };
            let from_latin1 = || {
                let readable = if type3 {
                    is_printable_ascii(byte)
                } else {
                    latin1_fallback && is_printable_latin1(byte)
                };
                readable.then(|| clean_text(&char::from(byte).to_string()))
            };
            let text = from_symbol_area(
                from_cmap
                    .or_else(from_name)
                    .or_else(from_program)
                    .or_else(from_latin1)
                    .unwrap_or_default(),
                symbol,
            );
            let index = i64::from(byte) - first;
            let width = usize::try_from(index)
                .ok()
                .and_then(|index| widths.get(index).copied().flatten())
                .map(|width| width * matrix_scale)
                .or_else(|| {
                    let glyph = names.get(usize::from(byte)).and_then(Option::as_deref)?;
                    standard
                        .as_ref()?
                        .width(glyph)
                        .map(|width| width * matrix_scale)
                })
                .or(missing)
                .unwrap_or(DEFAULT_WIDTH);
            Glyph {
                code,
                text: Arc::from(text),
                width,
                is_word_space: byte == 32,
                vertical: None,
            }
        })
        .collect()
}

fn type3_matrix(resolver: &dyn Resolve, dict: &Dictionary) -> (f64, f64) {
    let matrix = entry(resolver, dict, "FontMatrix").map(|matrix| numbers(resolver, &matrix));
    let component = |index: usize| {
        matrix
            .as_ref()
            .and_then(|matrix| matrix.get(index).copied().flatten())
            .filter(|scale| scale.is_finite() && *scale != 0.0)
            .unwrap_or(0.001)
    };
    (component(0), component(3))
}

fn type3_extents(resolver: &dyn Resolve, dict: &Dictionary, scale_y: f64) -> (f64, f64) {
    let bbox = entry(resolver, dict, "FontBBox").map(|bbox| numbers(resolver, &bbox));
    let corner = |index: usize| {
        bbox.as_ref()
            .and_then(|bbox| bbox.get(index).copied().flatten())
            .map(|value| value * scale_y)
            .filter(|value| value.is_finite())
    };
    match (corner(1), corner(3)) {
        (Some(low), Some(high))
            if high > 0.0 && high <= TYPE3_MAX_NORMALIZED_EMS && (-1.5..=0.0).contains(&low) =>
        {
            (high, low)
        }
        _ => (DEFAULT_ASCENT, DEFAULT_DESCENT),
    }
}

fn type3_bbox_height(resolver: &dyn Resolve, dict: &Dictionary, scale_y: f64) -> Option<f64> {
    let bbox = entry(resolver, dict, "FontBBox").map(|bbox| numbers(resolver, &bbox))?;
    let corner = |index: usize| bbox.get(index).copied().flatten();
    Some((corner(3)? - corner(1)?).abs() * scale_y.abs())
}

fn type3_procs(
    resolver: &dyn Resolve,
    dict: &Dictionary,
    source: &SimpleSource,
) -> Vec<Option<Object>> {
    let Some(procs) = dictionary_entry(resolver, dict, "CharProcs") else {
        return Vec::new();
    };
    glyph_names(source)
        .iter()
        .map(|name| {
            work::add(1);
            procs.get(name.as_deref()?).cloned()
        })
        .collect()
}

impl Font {
    /// Reads a font dictionary; whatever cannot be read falls back to a default.
    pub(crate) fn load(resolver: &dyn Resolve, dict: &Dictionary) -> Font {
        let subtype = entry(resolver, dict, "Subtype")
            .and_then(|object| object.as_name().map(|name| name.as_bytes().to_vec()))
            .unwrap_or_default();
        let base_font = entry(resolver, dict, "BaseFont")
            .and_then(|object| {
                object
                    .as_name()
                    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            })
            .unwrap_or_default();
        let base_font = strip_subset_prefix(&base_font).to_string();
        let descendant = descendant_of(resolver, dict);
        let codeless = descendant.is_none() && entry(resolver, dict, "Encoding").is_none();
        if subtype == b"Type0" && !codeless {
            return Font::load_composite(
                resolver,
                dict,
                &base_font,
                descendant.unwrap_or_default(),
            );
        }
        let subtype = if subtype == b"Type0" {
            b"Type1".to_vec()
        } else {
            subtype
        };
        let descriptor = dictionary_entry(resolver, dict, "FontDescriptor");
        let (scale, scale_y) = if subtype == b"Type3" {
            type3_matrix(resolver, dict)
        } else {
            (0.001, 0.001)
        };
        let program = descriptor
            .as_ref()
            .and_then(|descriptor| Program::load(resolver, descriptor))
            .map(|shared| shared.value);
        let source = SimpleSource {
            resolver,
            dict,
            descriptor: descriptor.as_ref(),
            base_font: &base_font,
            subtype: &subtype,
            program: program.as_deref(),
        };
        let glyphs = simple_glyphs(&source, scale);
        let measured = entry(resolver, dict, "Widths")
            .and_then(|object| object.as_array().map(|items| !items.is_empty()))
            .unwrap_or(false);
        let (ascent, descent) = if subtype == b"Type3" {
            type3_extents(resolver, dict, scale_y)
        } else {
            read_extents(resolver, descriptor.as_ref())
        };
        let type3 = (subtype == b"Type3").then(|| {
            Type3::new(
                type3_procs(resolver, dict, &source),
                scale_y,
                type3_bbox_height(resolver, dict, scale_y),
            )
        });
        Font {
            kind: Kind::Simple(glyphs),
            style: Arc::new(read_style(&base_font, descriptor.as_ref(), resolver)),
            ascent,
            descent,
            vertical: false,
            measured,
            type3,
            retained_bytes: FONT_OVERHEAD_BYTES,
        }
    }

    fn load_composite(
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
            style: Arc::new(read_style(base_font, descriptor.as_ref(), resolver)),
            ascent,
            descent,
            vertical,
            measured: true,
            type3: None,
            retained_bytes,
        }
    }

    /// The glyphs of a shown string, one per character code.
    pub(crate) fn shown<'a>(&'a self, bytes: &'a [u8]) -> Shown<'a> {
        work::add(bytes.len());
        Shown {
            font: self,
            bytes,
            position: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn glyphs(&self, bytes: &[u8]) -> Vec<Glyph> {
        self.shown(bytes).map(Cow::into_owned).collect()
    }

    /// The memory a kept copy of the font holds, counting its font file.
    pub(crate) fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    /// The name and style of the font.
    pub(crate) fn style(&self) -> Arc<FontStyle> {
        Arc::clone(&self.style)
    }

    /// The vertical extent of the glyph of `code`.
    ///
    /// A Type3 glyph whose procedure opens with `d1` has the box that it declares, and every
    /// other glyph has the extent of the font.
    pub(crate) fn extent(&self, resolver: &dyn Resolve, code: u32) -> Extent {
        let declared = self.type3.as_ref().and_then(|type3| {
            let code = u8::try_from(code).ok()?;
            type3.glyph_box(resolver, code)
        });
        match declared {
            Some((ascent, descent)) => Extent { ascent, descent },
            None => Extent {
                ascent: self.ascent,
                descent: self.descent,
            },
        }
    }

    /// How many font sizes the text of this font stands, at least 1.
    ///
    /// A Type3 font whose font matrix does not map its glyphs to an em shows its real size through
    /// the boxes of its glyphs, so the font size is taken as that many times larger. It is one
    /// number for the whole font, so that the words of one font are judged by one size.
    pub(crate) fn em(&self, resolver: &dyn Resolve) -> f64 {
        self.type3.as_ref().map_or(1.0, |type3| type3.em(resolver))
    }

    /// Whether the advance of each glyph comes from the font's own widths, so that a glyph
    /// lands where the page draws it.
    ///
    /// A font with `/Widths` still guesses the width of a code outside `FirstChar` to `LastChar`,
    /// and the layout leaves out a clipped word only when all its glyphs are clipped, which makes
    /// such a guess harmless.
    pub(crate) fn is_measured(&self) -> bool {
        self.measured
    }

    /// Whether the glyphs are drawn by procedures of the page, whose own drawing decides which
    /// way up they stand, so that no matrix tells whether they are mirrored.
    pub(crate) fn is_type3(&self) -> bool {
        self.type3.is_some()
    }

    /// Whether the font writes top to bottom.
    pub(crate) fn is_vertical(&self) -> bool {
        self.vertical
    }
}

#[cfg(test)]
#[path = "load.test.rs"]
mod tests;
