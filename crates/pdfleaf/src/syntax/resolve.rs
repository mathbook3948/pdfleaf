use crate::error::Result;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;

/// What the layers above the object store need from it.
pub(crate) trait Resolve {
    /// The object a reference names, followed until it is not a reference, or the object
    /// itself when it is direct. A reference to a missing or free object resolves to `Null`.
    fn resolve(&self, object: &Object) -> Result<Object>;

    /// The decoded data of a stream, with every filter applied.
    fn decode(&self, stream: &Stream) -> Result<Vec<u8>>;
}
