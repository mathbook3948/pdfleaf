use std::collections::HashMap;
use std::sync::OnceLock;

use super::DEFAULT_ASCENT;
use super::DEFAULT_DESCENT;
use super::FIRST_OPERATOR_BYTES;
use super::dictionary_entry;
use super::entry;
use super::numbers;
use super::simple::SimpleSource;
use super::simple::glyph_names;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::syntax::content::ContentParser;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const TYPE3_MAX_NORMALIZED_EMS: f64 = 2.0;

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
