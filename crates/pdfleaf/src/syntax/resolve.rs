use std::sync::Arc;

use crate::error::Result;
use crate::font::cache::FontCache;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::work;

/// What the layers above the object store need from it.
pub(crate) trait Resolve {
    /// The object a reference names, followed until it is not a reference, or the object
    /// itself when it is direct. A reference to a missing or free object resolves to `Null`.
    fn resolve(&self, object: &Object) -> Result<Object>;

    /// The object a reference names, shared and not kept by a reader that caches, for a walk over
    /// many objects that leaves its cache as it was. A reader that keeps nothing resolves it.
    fn peek_object(&self, object: &Object) -> Result<Arc<Object>> {
        self.resolve(object).map(Arc::new)
    }

    /// The decoded data of a stream, with every filter applied.
    fn decode(&self, stream: &Stream) -> Result<Vec<u8>>;

    /// The first `limit` bytes of the decoded data of a stream, or all of it when that is
    /// shorter, at a cost that does not grow with the length of the stream.
    fn decode_prefix(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        let mut data = self.decode(stream)?;
        data.truncate(limit);
        Ok(data)
    }

    /// The decoded data of the stream `object` names, shared and kept while it is worth
    /// keeping, so a form drawn many times on one page decodes once.
    fn decode_shared(&self, object: &Object) -> Result<Arc<[u8]>> {
        match self.resolve(object)? {
            Object::Stream(stream) => self.decode(&stream).map(Arc::from),
            _ => Ok(Arc::from(Vec::new())),
        }
    }

    /// The fonts shared by every page of the file, or `None` when this reader keeps none.
    fn font_cache(&self) -> Option<&FontCache> {
        None
    }
}

/// The object `object` names, or `Null` when it cannot be read, with the work of reading it
/// counted.
pub(crate) fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    let value = resolver.resolve(object).unwrap_or(Object::Null);
    work::add_with(|| value.weight());
    value
}

/// The dictionary under `key` in `dict`, through [`resolved`].
pub(crate) fn dictionary_of(
    resolver: &dyn Resolve,
    dict: &Dictionary,
    key: &str,
) -> Option<Dictionary> {
    resolved(resolver, dict.get(key)?).as_dictionary().cloned()
}
