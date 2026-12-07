use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::filter;
use crate::syntax::lexer::Lexer;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::parser::object_stream_offsets;
use crate::syntax::parser::parse_indirect_object;
use crate::syntax::parser::parse_object;
use crate::syntax::resolve::Resolve;
use crate::xref::Entry;
use crate::xref::Xref;

/// The most bytes any stream may decode to.
pub(crate) const MAX_DECODED_STREAM: usize = 256 << 20;

const MAX_REFERENCE_CHAIN: usize = 32;
const HEADER_WINDOW: usize = 1024;

#[derive(Debug)]
struct ObjectStream {
    data: Vec<u8>,
    offsets: Vec<(u32, usize)>,
}

/// The objects of one file, loaded on demand and cached.
#[derive(Debug)]
pub(crate) struct Store {
    bytes: Arc<[u8]>,
    xref: Xref,
    cache: Mutex<HashMap<u32, Object>>,
    streams: Mutex<HashMap<u32, Arc<ObjectStream>>>,
    rebuilt: OnceLock<Option<Xref>>,
}

impl Store {
    /// Checks the header, reads the cross-reference index, and refuses encrypted files.
    pub(crate) fn open(bytes: Arc<[u8]>) -> Result<Store> {
        let window = bytes.get(..HEADER_WINDOW).unwrap_or(&bytes);
        if !window.windows(5).any(|candidate| candidate == b"%PDF-") {
            return Err(Error::new(
                ErrorKind::NotPdf,
                "the file has no %PDF- header",
            ));
        }
        let xref = Xref::read(&bytes)?;
        if xref.trailer().get("Encrypt").is_some() {
            return Err(Error::new(
                ErrorKind::Encrypted,
                "encrypted files are not supported yet",
            ));
        }
        Ok(Store {
            bytes,
            xref,
            cache: Mutex::new(HashMap::new()),
            streams: Mutex::new(HashMap::new()),
            rebuilt: OnceLock::new(),
        })
    }

    /// The merged trailer dictionary.
    pub(crate) fn trailer(&self) -> &Dictionary {
        self.xref.trailer()
    }

    /// The object a reference names, exactly as stored, or `Null` for a free or missing one.
    pub(crate) fn object(&self, reference: ObjRef) -> Result<Object> {
        let number = reference.number;
        let cached = self
            .cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&number)
            .cloned();
        if let Some(object) = cached {
            return Ok(object);
        }
        let object = self.load(number)?;
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(number, object.clone());
        Ok(object)
    }

    fn load(&self, number: u32) -> Result<Object> {
        let error = match self.load_with(&self.xref, number) {
            Ok(object) => return Ok(object),
            Err(error) => error,
        };
        if self.xref.is_scanned() {
            return Err(error);
        }
        let rebuilt = self
            .rebuilt
            .get_or_init(|| Xref::rebuild(&self.bytes).ok())
            .as_ref();
        match rebuilt.map(|xref| self.load_with(xref, number)) {
            Some(Ok(object)) => Ok(object),
            _ => Err(error),
        }
    }

    fn load_with(&self, xref: &Xref, number: u32) -> Result<Object> {
        match xref.entry(number) {
            None | Some(Entry::Free) => Ok(Object::Null),
            Some(Entry::InFile { offset, .. }) => self.parse_at(number, offset),
            Some(Entry::InStream { stream, index }) => {
                self.load_member(xref, number, stream, index)
            }
        }
    }

    fn parse_at(&self, number: u32, offset: usize) -> Result<Object> {
        let mut length_of = |reference: ObjRef| self.length_of(reference);
        let (header, object) = parse_indirect_object(&self.bytes, offset, &mut length_of)?;
        if header.number != number {
            return Err(Error::damaged("object header does not match its entry"));
        }
        Ok(object)
    }

    fn length_of(&self, reference: ObjRef) -> Option<usize> {
        let Some(Entry::InFile { offset, .. }) = self.xref.entry(reference.number) else {
            return None;
        };
        let (header, object) = parse_indirect_object(&self.bytes, offset, &mut |_| None).ok()?;
        if header.number != reference.number {
            return None;
        }
        match object {
            Object::Integer(length) => usize::try_from(length).ok(),
            _ => None,
        }
    }

    fn load_member(&self, xref: &Xref, number: u32, stream: u32, index: usize) -> Result<Object> {
        let container = self.object_stream(xref, stream)?;
        let position = container
            .offsets
            .get(index)
            .filter(|(member, _)| *member == number)
            .map(|(_, position)| *position)
            .ok_or_else(|| Error::damaged("object is not at its place in the object stream"))?;
        parse_object(&mut Lexer::new(&container.data, position))
    }

    fn object_stream(&self, xref: &Xref, number: u32) -> Result<Arc<ObjectStream>> {
        let cached = self
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&number)
            .cloned();
        if let Some(found) = cached {
            return Ok(found);
        }
        let Some(Entry::InFile { offset, .. }) = xref.entry(number) else {
            return Err(Error::damaged("object stream is not a plain object"));
        };
        let Object::Stream(stream) = self.parse_at(number, offset)? else {
            return Err(Error::damaged("object stream is not a stream"));
        };
        let count = integer_entry(&stream.dict, "N")?;
        let first = integer_entry(&stream.dict, "First")?;
        let data = filter::decode(&stream.raw, &stream.dict, MAX_DECODED_STREAM)?;
        let offsets = object_stream_offsets(&data, count, first)?;
        let container = Arc::new(ObjectStream { data, offsets });
        self.streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(number, container.clone());
        Ok(container)
    }

    fn resolve_each(&self, value: &Object) -> Result<Object> {
        match self.resolve(value)? {
            Object::Array(items) => items
                .iter()
                .map(|item| self.resolve(item))
                .collect::<Result<Vec<_>>>()
                .map(Object::Array),
            other => Ok(other),
        }
    }
}

fn integer_entry(dict: &Dictionary, key: &str) -> Result<usize> {
    dict.get(key)
        .and_then(Object::as_integer)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| Error::damaged(format!("object stream has no usable /{key}")))
}

impl Resolve for Store {
    fn resolve(&self, object: &Object) -> Result<Object> {
        let mut current = object.clone();
        for _ in 0..MAX_REFERENCE_CHAIN {
            let Object::Reference(reference) = current else {
                return Ok(current);
            };
            current = self.object(reference)?;
        }
        match current {
            Object::Reference(_) => Err(Error::damaged("reference chain is too long or loops")),
            direct => Ok(direct),
        }
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        let mut dict = Dictionary::new();
        for (key, value) in stream.dict.iter() {
            let value = if key.is("Filter") || key.is("DecodeParms") {
                self.resolve_each(value)?
            } else {
                value.clone()
            };
            dict.insert(key.clone(), value);
        }
        filter::decode(&stream.raw, &dict, MAX_DECODED_STREAM)
    }
}

#[cfg(test)]
#[path = "store.test.rs"]
mod tests;
