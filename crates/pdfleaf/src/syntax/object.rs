use std::collections::HashMap;
use std::sync::Arc;

use crate::work;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ObjRef {
    pub(crate) number: u32,
    pub(crate) generation: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Name(pub(crate) Vec<u8>);

impl Name {
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn is(&self, other: &str) -> bool {
        self.0 == other.as_bytes()
    }
}

const INDEXED_FROM: usize = 16;

#[derive(Clone, Debug, Default, PartialEq)]
struct Body {
    entries: Vec<(Name, Object)>,
    slots: HashMap<Vec<u8>, usize>,
}

/// A dictionary object, one pointer wide so an `Object` stays small and an empty one allocates
/// nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Dictionary {
    body: Option<Box<Body>>,
}

impl Dictionary {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn entries(&self) -> &[(Name, Object)] {
        self.body.as_ref().map_or(&[], |body| &body.entries)
    }

    fn position(&self, key: &[u8]) -> Option<usize> {
        let body = self.body.as_ref()?;
        if body.slots.is_empty() {
            work::add(body.entries.len());
            body.entries
                .iter()
                .position(|(name, _)| name.as_bytes() == key)
        } else {
            work::add(1);
            body.slots.get(key).copied()
        }
    }

    pub(crate) fn insert(&mut self, key: Name, value: Object) {
        if let Some(at) = self.position(key.as_bytes()) {
            let body = self.body.get_or_insert_default();
            body.entries[at].1 = value;
            return;
        }
        let body = self.body.get_or_insert_default();
        let at = body.entries.len();
        if !body.slots.is_empty() {
            body.slots.insert(key.0.clone(), at);
        }
        body.entries.push((key, value));
        if body.slots.is_empty() && body.entries.len() >= INDEXED_FROM {
            body.slots = body
                .entries
                .iter()
                .enumerate()
                .map(|(at, (name, _))| (name.0.clone(), at))
                .collect();
        }
    }

    /// Gives back the memory a finished dictionary does not use.
    pub(crate) fn settle(&mut self) {
        if let Some(body) = self.body.as_mut() {
            body.entries.shrink_to_fit();
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Object> {
        let at = self.position(key.as_bytes())?;
        self.entries().get(at).map(|(_, value)| value)
    }

    pub(crate) fn weight(&self) -> usize {
        self.entries()
            .iter()
            .fold(self.entries().len(), |sum, (_, value)| {
                sum.saturating_add(value.weight())
            })
    }

    #[cfg(test)]
    fn reserved(&self) -> usize {
        self.body.as_ref().map_or(0, |body| {
            let kept = body
                .entries
                .iter()
                .map(|(name, value)| name.0.capacity().saturating_add(value.reserved()));
            let slots = std::mem::size_of::<Body>()
                + body.entries.capacity() * std::mem::size_of::<(Name, Object)>();
            kept.fold(slots, usize::saturating_add)
        })
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries().len()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&Name, &Object)> {
        self.entries().iter().map(|(name, value)| (name, value))
    }

    pub(crate) fn map_values(self, mut change: impl FnMut(Object) -> Object) -> Dictionary {
        let Some(body) = self.body else {
            return Dictionary::new();
        };
        let Body { entries, slots } = *body;
        Dictionary {
            body: Some(Box::new(Body {
                entries: entries
                    .into_iter()
                    .map(|(name, value)| (name, change(value)))
                    .collect(),
                slots,
            })),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stream {
    pub(crate) dict: Dictionary,
    pub(crate) raw: Arc<[u8]>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Object {
    Null,
    Boolean(bool),
    Integer(i64),
    Real(f64),
    String(Vec<u8>),
    Name(Name),
    Array(Vec<Object>),
    Dictionary(Dictionary),
    Stream(Stream),
    Reference(ObjRef),
}

impl Object {
    pub(crate) fn weight(&self) -> usize {
        match self {
            Object::Array(items) => items
                .iter()
                .fold(items.len(), |sum, item| sum.saturating_add(item.weight())),
            Object::Dictionary(dict) => dict.weight(),
            Object::Stream(stream) => stream.dict.weight(),
            Object::String(bytes) => bytes.len(),
            _ => 0,
        }
    }

    /// The bytes the buffers of this object and of everything inside it have reserved.
    #[cfg(test)]
    pub(crate) fn reserved(&self) -> usize {
        match self {
            Object::Array(items) => items
                .iter()
                .map(Object::reserved)
                .sum::<usize>()
                .saturating_add(items.capacity() * std::mem::size_of::<Object>()),
            Object::Dictionary(dict) => dict.reserved(),
            Object::Stream(stream) => stream.dict.reserved(),
            Object::String(bytes) => bytes.capacity(),
            Object::Name(name) => name.0.capacity(),
            _ => 0,
        }
    }

    pub(crate) fn as_integer(&self) -> Option<i64> {
        match self {
            Object::Integer(value) => Some(*value),
            Object::Real(value) if value.fract() == 0.0 && value.is_finite() => Some(*value as i64),
            _ => None,
        }
    }

    pub(crate) fn as_number(&self) -> Option<f64> {
        match self {
            Object::Integer(value) => Some(*value as f64),
            Object::Real(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn as_name(&self) -> Option<&Name> {
        match self {
            Object::Name(name) => Some(name),
            _ => None,
        }
    }

    pub(crate) fn as_string(&self) -> Option<&[u8]> {
        match self {
            Object::String(bytes) => Some(bytes),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Object]> {
        match self {
            Object::Array(items) => Some(items),
            _ => None,
        }
    }

    pub(crate) fn as_dictionary(&self) -> Option<&Dictionary> {
        match self {
            Object::Dictionary(dict) => Some(dict),
            Object::Stream(stream) => Some(&stream.dict),
            _ => None,
        }
    }

    pub(crate) fn as_reference(&self) -> Option<ObjRef> {
        match self {
            Object::Reference(reference) => Some(*reference),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "object.test.rs"]
mod tests;
