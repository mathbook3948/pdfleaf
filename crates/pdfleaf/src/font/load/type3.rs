use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::OnceLock;

use super::DEFAULT_ASCENT;
use super::DEFAULT_DESCENT;
use super::FIRST_OPERATOR_BYTES;
use super::Glyph;
use super::dictionary_entry;
use super::entry;
use super::numbers;
use super::simple::SimpleSource;
use super::simple::glyph_names;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::font::sfnt::is_private_use;
use crate::syntax::content::ContentParser;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const TYPE3_MAX_NORMALIZED_EMS: f64 = 2.0;
const OUTLINE_BYTES: usize = 4096;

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
pub(super) struct Type3 {
    glyphs: Vec<Option<usize>>,
    procs: Vec<Proc>,
    scale_y: f64,
    bbox_height: Option<f64>,
    em: OnceLock<f64>,
}

impl Type3 {
    pub(super) fn new(procs: Vec<Option<Object>>, scale_y: f64, bbox_height: Option<f64>) -> Self {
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

    /// Gives each glyph whose text is nothing but private use characters the text of a glyph
    /// of the same advance whose procedure draws the same outline moved by less than the
    /// outline's own width and height, as a font draws its alternate of a character, such as a
    /// colon raised between figures, and maps it to the private use area of its own. An outline
    /// moved clear of where it stood, such as a period raised to a middle dot or a comma raised to
    /// an apostrophe, is another character and keeps its text.
    pub(super) fn read_alternates(&self, resolver: &dyn Resolve, glyphs: &mut [Glyph]) {
        let private = |text: &str| !text.is_empty() && text.chars().all(is_private_use);
        let advances: HashSet<u64> = glyphs
            .iter()
            .filter(|glyph| private(&glyph.text))
            .map(|glyph| glyph.width.to_bits())
            .collect();
        if advances.is_empty() {
            return;
        }
        let outline_of = |glyph: &Glyph| {
            let proc = self
                .glyphs
                .get(usize::try_from(glyph.code).ok()?)
                .copied()??;
            outline(resolver, &self.procs.get(proc)?.object)
        };
        let mut known: HashMap<(u64, String), (Outline, Arc<str>)> = HashMap::new();
        for glyph in glyphs.iter() {
            work::add(1);
            if glyph.text.is_empty()
                || private(&glyph.text)
                || !advances.contains(&glyph.width.to_bits())
            {
                continue;
            }
            if let Some(outline) = outline_of(glyph) {
                known
                    .entry((glyph.width.to_bits(), outline.shape.clone()))
                    .or_insert_with(|| (outline, glyph.text.clone()));
            }
        }
        for glyph in glyphs.iter_mut() {
            work::add(1);
            if !private(&glyph.text) {
                continue;
            }
            let text = outline_of(glyph).and_then(|outline| {
                let (base, text) = known.get(&(glyph.width.to_bits(), outline.shape.clone()))?;
                outline.overlaps(base).then(|| text.clone())
            });
            if let Some(text) = text {
                glyph.text = text;
            }
        }
    }

    pub(super) fn glyph_box(&self, resolver: &dyn Resolve, code: u8) -> Option<(f64, f64)> {
        let proc = self.procs.get((*self.glyphs.get(usize::from(code))?)?)?;
        proc.declared(resolver, self.scale_y).ok().flatten()
    }

    pub(super) fn em(&self, resolver: &dyn Resolve) -> f64 {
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

struct Outline {
    shape: String,
    origin: (f64, f64),
    reach: (f64, f64),
}

impl Outline {
    fn overlaps(&self, base: &Outline) -> bool {
        let within = |moved: f64, reach: f64| moved == 0.0 || moved < reach;
        within((self.origin.0 - base.origin.0).abs(), base.reach.0)
            && within((self.origin.1 - base.origin.1).abs(), base.reach.1)
    }
}

fn outline(resolver: &dyn Resolve, proc: &Object) -> Option<Outline> {
    let Object::Stream(stream) = resolver.resolve(proc).ok()? else {
        return None;
    };
    let data = resolver.decode_prefix(&stream, OUTLINE_BYTES + 1).ok()?;
    if data.len() > OUTLINE_BYTES {
        return None;
    }
    let mut origin: Option<(f64, f64)> = None;
    let mut shape = String::new();
    let mut low = (f64::INFINITY, f64::INFINITY);
    let mut high = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for operation in ContentParser::resuming(&data, Vec::new()) {
        work::add(operation.operands.len() + 1);
        let numbers: Option<Vec<f64>> = operation.operands.iter().map(Object::as_number).collect();
        let numbers = numbers?;
        let pairs = match operation.operator {
            b"d0" | b"d1" => continue,
            b"m" | b"l" | b"c" | b"v" | b"y" => numbers.len() / 2,
            b"re" => 1,
            b"BI" | b"Do" | b"sh" => return None,
            _ => 0,
        };
        if pairs > 0 && origin.is_none() {
            origin = Some((numbers[0], numbers[1]));
        }
        let (x, y) = origin.unwrap_or_default();
        shape.push_str(&String::from_utf8_lossy(operation.operator));
        for (at, number) in numbers.iter().enumerate() {
            let shift = match at {
                at if at >= 2 * pairs => 0.0,
                at if at % 2 == 0 => {
                    low.0 = low.0.min(*number);
                    high.0 = high.0.max(*number);
                    x
                }
                _ => {
                    low.1 = low.1.min(*number);
                    high.1 = high.1.max(*number);
                    y
                }
            };
            let moved = ((number - shift) * 1000.0).round() / 1000.0 + 0.0;
            shape.push_str(&format!(" {moved:.3}"));
        }
        if let (b"re", [x, y, width, height]) = (operation.operator, numbers.as_slice()) {
            low = (low.0.min(x + width), low.1.min(y + height));
            high = (high.0.max(x + width), high.1.max(y + height));
        }
        shape.push('\n');
    }
    origin.map(|origin| Outline {
        shape,
        origin,
        reach: (high.0 - low.0, high.1 - low.1),
    })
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

pub(super) fn type3_matrix(resolver: &dyn Resolve, dict: &Dictionary) -> (f64, f64) {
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

pub(super) fn type3_extents(resolver: &dyn Resolve, dict: &Dictionary, scale_y: f64) -> (f64, f64) {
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

pub(super) fn type3_bbox_height(
    resolver: &dyn Resolve,
    dict: &Dictionary,
    scale_y: f64,
) -> Option<f64> {
    let bbox = entry(resolver, dict, "FontBBox").map(|bbox| numbers(resolver, &bbox))?;
    let corner = |index: usize| bbox.get(index).copied().flatten();
    Some((corner(3)? - corner(1)?).abs() * scale_y.abs())
}

pub(super) fn type3_procs(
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
