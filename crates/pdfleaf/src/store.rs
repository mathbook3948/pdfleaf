use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use crate::crypt::security::Security;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::filter;
use crate::font::cache::FontCache;
use crate::syntax::lexer::Lexer;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::parser::object_stream_offsets;
use crate::syntax::parser::parse_indirect_object;
use crate::syntax::parser::parse_object;
use crate::syntax::resolve::Resolve;
use crate::work;
use crate::xref::Entry;
use crate::xref::Xref;

/// The most bytes any one stream may decode to.
pub(crate) const MAX_DECODED_STREAM: usize = 128 << 20;

/// The most bytes one page may decode in all, counting a stream once while it stays cached.
pub(crate) const MAX_PAGE_DECODE: usize = 512 << 20;

const MAX_CACHED_DECODED: usize = 16 << 20;

const MAX_CACHED_RAW: usize = 8 << 20;

const MAX_CACHED_CONTAINERS: usize = 8 << 20;

const MAX_REFERENCE_CHAIN: usize = 32;
const HEADER_WINDOW: usize = 1024;

#[derive(Debug, Default)]
struct DecodedStreams {
    held: HashMap<u32, (Arc<[u8]>, u64)>,
    bytes: usize,
    uses: u64,
}

impl DecodedStreams {
    fn take(&mut self, number: u32) -> Option<Arc<[u8]>> {
        self.uses += 1;
        let uses = self.uses;
        let (data, last_used) = self.held.get_mut(&number)?;
        *last_used = uses;
        Some(Arc::clone(data))
    }

    fn keep(&mut self, number: u32, data: &Arc<[u8]>) {
        if data.len() > MAX_CACHED_DECODED {
            return;
        }
        self.uses += 1;
        work::add(self.held.len());
        if let Some((old, _)) = self.held.insert(number, (Arc::clone(data), self.uses)) {
            self.bytes -= old.len();
        }
        self.bytes += data.len();
        while self.bytes > MAX_CACHED_DECODED {
            let Some(oldest) = self
                .held
                .iter()
                .min_by_key(|(_, (_, last_used))| *last_used)
                .map(|(number, _)| *number)
            else {
                break;
            };
            if let Some((dropped, _)) = self.held.remove(&oldest) {
                self.bytes -= dropped.len();
            }
        }
    }
}

#[derive(Debug)]
struct ObjectStream {
    data: Vec<u8>,
    offsets: Vec<(u32, usize)>,
}

#[derive(Debug, Default)]
struct Objects {
    held: HashMap<u32, Arc<Object>>,
    failed: HashMap<u32, Error>,
    raw: usize,
}

impl Objects {
    fn get(&self, number: u32) -> Option<Arc<Object>> {
        self.held.get(&number).cloned()
    }

    fn failure(&self, number: u32) -> Option<Error> {
        self.failed.get(&number).cloned()
    }

    fn insert_failure(&mut self, number: u32, error: Error) {
        self.failed.insert(number, error);
    }

    fn make_room(&mut self, size: usize) {
        if self.raw + size > MAX_CACHED_RAW {
            self.held
                .retain(|_, held| !matches!(**held, Object::Stream(_)));
            self.raw = 0;
        }
    }

    fn insert(&mut self, number: u32, object: Arc<Object>) {
        let raw = raw_size(&object);
        self.make_room(raw);
        if let Some(old) = self.held.insert(number, object) {
            self.raw = self.raw.saturating_sub(raw_size(&old));
        }
        self.raw += raw;
    }

    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

fn raw_size(object: &Object) -> usize {
    match object {
        Object::Stream(stream) => stream.raw.len(),
        _ => 0,
    }
}

#[derive(Debug, Default)]
struct Containers {
    held: HashMap<(u32, usize), Arc<ObjectStream>>,
    failed: HashMap<(u32, usize), Error>,
    bytes: usize,
}

impl Containers {
    fn get(&self, at: (u32, usize)) -> Option<Result<Arc<ObjectStream>>> {
        if let Some(error) = self.failed.get(&at) {
            return Some(Err(error.clone()));
        }
        self.held.get(&at).cloned().map(Ok)
    }

    fn insert(&mut self, at: (u32, usize), container: Result<Arc<ObjectStream>>) {
        let container = match container {
            Ok(container) => container,
            Err(error) => {
                self.failed.insert(at, error);
                return;
            }
        };
        let bytes = container.data.len();
        if self.bytes + bytes > MAX_CACHED_CONTAINERS {
            self.held.clear();
            self.bytes = 0;
        }
        self.bytes += bytes;
        self.held.insert(at, container);
    }
}

/// The objects of one file, loaded on demand and cached.
#[derive(Debug)]
pub(crate) struct Store {
    bytes: Box<[u8]>,
    xref: Xref,
    cache: Mutex<Objects>,
    streams: Mutex<Containers>,
    decoded: Mutex<DecodedStreams>,
    fonts: FontCache,
    rebuilt: OnceLock<Option<Xref>>,
    security: Option<(Security, u32)>,
}

impl Store {
    /// Reads the cross-reference index, which a file with no header must also give, and opens an
    /// encrypted file when the empty user password does.
    ///
    /// A file with no header opens only when it holds a page, an object whose dictionary has
    /// `/Type /Page`, because a catalog alone is also what text quoting PDF syntax holds.
    pub(crate) fn open(bytes: Box<[u8]>) -> Result<Store> {
        let window = bytes.get(..HEADER_WINDOW).unwrap_or(&bytes);
        let headed = window.windows(5).any(|candidate| candidate == b"%PDF-");
        let xref = match Xref::read(&bytes) {
            Ok(xref) => xref,
            Err(error) if headed => return Err(error),
            Err(_) => {
                return Err(Error::new(
                    ErrorKind::NotPdf,
                    "the file has no %PDF- header and no catalog or page object",
                ));
            }
        };
        let encrypt = xref.trailer().get("Encrypt").cloned();
        let plain = Store::plain(bytes, xref);
        if !headed && plain.page_dictionaries(1).is_empty() {
            return Err(Error::new(
                ErrorKind::NotPdf,
                "the file has no %PDF- header and no page object",
            ));
        }
        let Some(encrypt) = encrypt else {
            return Ok(plain);
        };
        let security = plain.security_of(&encrypt)?;
        let Store { bytes, xref, .. } = plain;
        Ok(Store {
            security: Some(security),
            ..Store::plain(bytes, xref)
        })
    }

    fn plain(bytes: Box<[u8]>, xref: Xref) -> Store {
        Store {
            bytes,
            xref,
            cache: Mutex::new(Objects::default()),
            streams: Mutex::new(Containers::default()),
            decoded: Mutex::new(DecodedStreams::default()),
            fonts: FontCache::default(),
            rebuilt: OnceLock::new(),
            security: None,
        }
    }

    fn security_of(&self, encrypt: &Object) -> Result<(Security, u32)> {
        let number = match encrypt {
            Object::Reference(reference) => reference.number,
            _ => 0,
        };
        let Object::Dictionary(dict) = self.resolve(encrypt)? else {
            return Err(Error::new(
                ErrorKind::Encrypted,
                "the file's /Encrypt entry is not a dictionary",
            ));
        };
        let mut resolved = Dictionary::new();
        for (key, value) in dict.iter() {
            resolved.insert(key.clone(), self.resolve_deep(value)?);
        }
        let first_id = self
            .trailer()
            .get("ID")
            .and_then(Object::as_array)
            .and_then(|ids| ids.first())
            .and_then(Object::as_string)
            .unwrap_or_default()
            .to_vec();
        Ok((Security::open(&resolved, &first_id)?, number))
    }

    fn resolve_deep(&self, value: &Object) -> Result<Object> {
        Ok(match self.resolve(value)? {
            Object::Dictionary(dict) => {
                let mut resolved = Dictionary::new();
                for (key, value) in dict.iter() {
                    let value = match value {
                        Object::Dictionary(_) => self.resolve_deep(value)?,
                        other => self.resolve(other)?,
                    };
                    resolved.insert(key.clone(), value);
                }
                Object::Dictionary(resolved)
            }
            other => other,
        })
    }

    /// A reader for one page, with a decoding budget of its own that no other reader shares.
    pub(crate) fn page_reader(&self) -> PageReader<'_> {
        self.reader_with_budget(MAX_PAGE_DECODE)
    }

    fn reader_with_budget(&self, budget: usize) -> PageReader<'_> {
        PageReader {
            store: self,
            remaining: Cell::new(budget),
        }
    }

    fn held(&self, number: u32) -> Option<Arc<[u8]>> {
        self.decoded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(number)
    }

    fn hold(&self, number: u32, data: &Arc<[u8]>) {
        self.decoded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keep(number, data);
    }

    /// The merged trailer dictionary.
    pub(crate) fn trailer(&self) -> &Dictionary {
        self.xref.trailer()
    }

    /// The object a reference names, exactly as stored, or `Null` for a free or missing one.
    pub(crate) fn object(&self, reference: ObjRef) -> Result<Object> {
        let object = self.object_unweighed(reference)?;
        work::add_with(|| object.weight().saturating_add(1));
        Ok((*object).clone())
    }

    /// The object a reference names, followed through any chain of references, and kept in the
    /// cache only when it was there already.
    ///
    /// Nothing is copied and nothing is kept, so the work it counts does not grow with the size
    /// of the object and a walk over many objects leaves the cache as it was.
    pub(crate) fn peek(&self, reference: ObjRef) -> Result<Arc<Object>> {
        let mut current = self.peek_one(reference)?;
        for _ in 1..MAX_REFERENCE_CHAIN {
            let Object::Reference(next) = *current else {
                return Ok(current);
            };
            current = self.peek_one(next)?;
        }
        match *current {
            Object::Reference(_) => Err(Error::damaged("reference chain is too long or loops")),
            _ => Ok(current),
        }
    }

    /// The object a reference names, followed through any chain of references, shared with the
    /// cache and kept there.
    ///
    /// Nothing is copied, so the work it counts is the parse of an object not yet cached and
    /// nothing after that, however large the object is or however often it is asked for.
    pub(crate) fn shared(&self, reference: ObjRef) -> Result<Arc<Object>> {
        let mut current = self.object_unweighed(reference)?;
        for _ in 1..MAX_REFERENCE_CHAIN {
            let Object::Reference(next) = *current else {
                return Ok(current);
            };
            current = self.object_unweighed(next)?;
        }
        match *current {
            Object::Reference(_) => Err(Error::damaged("reference chain is too long or loops")),
            _ => Ok(current),
        }
    }

    fn peek_one(&self, reference: ObjRef) -> Result<Arc<Object>> {
        let number = reference.number;
        let cached = {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            match cache.failure(number) {
                Some(error) => return Err(error),
                None => cache.get(number),
            }
        };
        match cached {
            Some(object) => Ok(object),
            None => self.load_remembering(number).map(Arc::new),
        }
    }

    fn object_unweighed(&self, reference: ObjRef) -> Result<Arc<Object>> {
        let number = reference.number;
        let cached = {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            match cache.failure(number) {
                Some(error) => return Err(error),
                None => cache.get(number),
            }
        };
        if let Some(object) = cached {
            return Ok(object);
        }
        let object = Arc::new(self.load_remembering(number)?);
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(number, Arc::clone(&object));
        Ok(object)
    }

    /// The dictionaries of the objects whose `/Type` is `/Page`, in object number order, at most
    /// `limit` of them.
    ///
    /// It looks through the file's own index first, and through a rebuilt one when that holds
    /// no page, so a file whose page tree is gone still gives the pages it holds.
    pub(crate) fn page_dictionaries(&self, limit: usize) -> Vec<Dictionary> {
        let found = self.pages_in(&self.xref, limit);
        if !found.is_empty() || self.xref.is_scanned() {
            return found;
        }
        match self.rebuilt.get_or_init(|| Xref::rebuild(&self.bytes).ok()) {
            Some(rebuilt) => self.pages_in(rebuilt, limit),
            None => Vec::new(),
        }
    }

    fn pages_in(&self, xref: &Xref, limit: usize) -> Vec<Dictionary> {
        xref.numbers()
            .into_iter()
            .filter_map(|number| match self.load_with(xref, number) {
                Ok(Object::Dictionary(dict)) => Some(dict),
                _ => None,
            })
            .filter(|dict| {
                dict.get("Type")
                    .and_then(Object::as_name)
                    .is_some_and(|name| name.is("Page"))
            })
            .take(limit)
            .collect()
    }

    fn load_remembering(&self, number: u32) -> Result<Object> {
        let loaded = self.load(number);
        if let Err(error) = &loaded {
            self.cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert_failure(number, error.clone());
        }
        loaded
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
        Ok(match &self.security {
            Some((security, encrypt)) if *encrypt != number => decrypt(security, header, object),
            _ => object,
        })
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
        let Some(Entry::InFile { offset, .. }) = xref.entry(number) else {
            return Err(Error::damaged("object stream is not a plain object"));
        };
        let at = (number, offset);
        let cached = self
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(at);
        if let Some(found) = cached {
            return found;
        }
        let opened = self.open_object_stream(number, offset).map(Arc::new);
        self.streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(at, opened.clone());
        opened
    }

    fn open_object_stream(&self, number: u32, offset: usize) -> Result<ObjectStream> {
        let Object::Stream(stream) = self.parse_at(number, offset)? else {
            return Err(Error::damaged("object stream is not a stream"));
        };
        let count = integer_entry(&stream.dict, "N")?;
        let first = integer_entry(&stream.dict, "First")?;
        let data = filter::decode(&stream.raw, &stream.dict, MAX_DECODED_STREAM)?;
        let offsets = object_stream_offsets(&data, count, first)?;
        Ok(ObjectStream { data, offsets })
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

fn decrypt(security: &Security, at: ObjRef, object: Object) -> Object {
    match object {
        Object::String(data) => {
            Object::String(security.decrypt_string(at.number, at.generation, &data))
        }
        Object::Array(items) => Object::Array(
            items
                .into_iter()
                .map(|item| decrypt(security, at, item))
                .collect(),
        ),
        Object::Dictionary(dict) => {
            Object::Dictionary(dict.map_values(|value| decrypt(security, at, value)))
        }
        Object::Stream(stream) => {
            let kind = stream.dict.get("Type").and_then(Object::as_name);
            let plain = kind.is_some_and(|kind| kind.is("XRef"))
                || (kind.is_some_and(|kind| kind.is("Metadata")) && !security.encrypts_metadata());
            let raw = if plain {
                stream.raw
            } else {
                let named = own_crypt_filter(&stream.dict);
                security
                    .decrypt_stream(at.number, at.generation, &stream.raw, named.as_deref())
                    .into()
            };
            Object::Stream(Stream {
                dict: stream.dict.map_values(|value| decrypt(security, at, value)),
                raw,
            })
        }
        other => other,
    }
}

fn own_crypt_filter(dict: &Dictionary) -> Option<Vec<u8>> {
    let filters = match dict.get("Filter")? {
        Object::Array(filters) => filters.as_slice(),
        single => std::slice::from_ref(single),
    };
    let index = filters
        .iter()
        .position(|filter| filter.as_name().is_some_and(|name| name.is("Crypt")))?;
    let params = match dict.get("DecodeParms") {
        Some(Object::Array(params)) => params.get(index),
        Some(single) if index == 0 => Some(single),
        _ => None,
    };
    let name = params
        .and_then(Object::as_dictionary)
        .and_then(|params| params.get("Name"))
        .and_then(Object::as_name)
        .map_or(b"Identity".as_slice(), |name| name.as_bytes());
    Some(name.to_vec())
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

    fn peek_object(&self, object: &Object) -> Result<Arc<Object>> {
        match object {
            Object::Reference(reference) => self.peek(*reference),
            direct => Ok(Arc::new(direct.clone())),
        }
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        self.decode_within(stream, MAX_DECODED_STREAM)
    }

    fn decode_prefix(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        filter::decode_prefix(&stream.raw, &self.direct_filters(stream)?, limit)
    }
}

impl Store {
    fn decode_within(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        let dict = self.direct_filters(stream)?;
        filter::decode(&stream.raw, &dict, limit.min(MAX_DECODED_STREAM))
    }

    fn direct_filters(&self, stream: &Stream) -> Result<Dictionary> {
        let mut dict = Dictionary::new();
        for (key, value) in stream.dict.iter() {
            let value = if key.is("Filter") || key.is("DecodeParms") {
                self.resolve_each(value)?
            } else {
                value.clone()
            };
            dict.insert(key.clone(), value);
        }
        Ok(dict)
    }

    fn font_cache(&self) -> Option<&FontCache> {
        Some(&self.fonts)
    }
}

/// Reads the objects of one page, spending that page's decoding budget.
///
/// A stream that is still cached from an earlier read costs nothing, so a form drawn many
/// times is paid for once.
#[derive(Debug)]
pub(crate) struct PageReader<'a> {
    store: &'a Store,
    remaining: Cell<usize>,
}

impl PageReader<'_> {
    fn spend(&self, bytes: usize) -> Result<()> {
        let remaining =
            self.remaining.get().checked_sub(bytes).ok_or_else(|| {
                Error::limit("the page decodes more stream data than pdfleaf allows")
            })?;
        self.remaining.set(remaining);
        Ok(())
    }

    fn decode_within(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        let data = self
            .store
            .decode_within(stream, limit.min(self.remaining.get()))?;
        self.spend(data.len())?;
        Ok(data)
    }

    /// Decodes the stream an object names, keeping a copy for the next read, within `limit`
    /// bytes. A copy kept from an earlier read is refused when it is longer than `limit`.
    pub(crate) fn decode_shared_within(&self, object: &Object, limit: usize) -> Result<Arc<[u8]>> {
        let Some(reference) = object.as_reference() else {
            return match self.resolve(object)? {
                Object::Stream(stream) => self.decode_within(&stream, limit).map(Arc::from),
                _ => Ok(Arc::from(Vec::new())),
            };
        };
        if let Some(held) = self.store.held(reference.number) {
            return if held.len() > limit {
                Err(Self::over(limit))
            } else {
                Ok(held)
            };
        }
        let Object::Stream(stream) = self.resolve(object)? else {
            return Ok(Arc::from(Vec::new()));
        };
        let data: Arc<[u8]> = Arc::from(self.decode_within(&stream, limit)?);
        self.store.hold(reference.number, &data);
        Ok(data)
    }

    /// The bytes of an image stream after every filter but a last image filter, and that
    /// filter, spending the page's decoding budget.
    #[cfg(feature = "ocr")]
    pub(crate) fn decode_image(
        &self,
        stream: &Stream,
        limit: usize,
    ) -> Result<(Vec<u8>, filter::Tail)> {
        let dict = self.store.direct_filters(stream)?;
        let limit = limit.min(MAX_DECODED_STREAM).min(self.remaining.get());
        let (data, parms) = filter::decode_image(&stream.raw, &dict, limit)?;
        self.spend(data.len())?;
        Ok((data, parms))
    }

    fn over(limit: usize) -> Error {
        Error::limit(format!(
            "a stream decodes to more than the {limit} bytes allowed"
        ))
    }

    #[cfg(test)]
    pub(crate) fn spent(&self, budget: usize) -> usize {
        budget - self.remaining.get()
    }
}

impl Resolve for PageReader<'_> {
    fn resolve(&self, object: &Object) -> Result<Object> {
        self.store.resolve(object)
    }

    fn font_cache(&self) -> Option<&FontCache> {
        self.store.font_cache()
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        self.decode_within(stream, usize::MAX)
    }

    fn decode_prefix(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        let data = Resolve::decode_prefix(self.store, stream, limit.min(self.remaining.get()))?;
        self.spend(data.len())?;
        Ok(data)
    }

    fn decode_shared(&self, object: &Object) -> Result<Arc<[u8]>> {
        self.decode_shared_within(object, usize::MAX)
    }
}

#[cfg(test)]
#[path = "store.test.rs"]
mod tests;
