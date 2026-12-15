//! The rows of a JBIG2Decode image, turned into packed 1-bit rows.

use hayro_jbig2::DecodeSettings;
use hayro_jbig2::Globals;
use hayro_jbig2::Page;

use crate::error::Error;
use crate::error::Result;
use crate::scan::RowSink;
use crate::scan::raster::Header;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const MEMORY_LIMIT: usize = 1 << 27;

fn jbig2_error(error: impl std::fmt::Debug) -> Error {
    Error::damaged(format!("a JBIG2 image cannot be decoded: {error:?}"))
}

fn globals_of(resolver: &impl Resolve, parms: &Dictionary) -> Result<Option<Vec<u8>>> {
    let Some(entry) = parms.get("JBIG2Globals") else {
        return Ok(None);
    };
    match resolver.resolve(entry)? {
        Object::Stream(stream) => resolver.decode(&stream).map(Some),
        Object::Null => Ok(None),
        _ => Err(Error::damaged("/JBIG2Globals is not a stream")),
    }
}

/// Decodes `data`, an embedded JBIG2 page with the global segments of `/JBIG2Globals` in
/// `parms`, as the image `header` describes, and hands every row to `sink`.
///
/// A decoded 1 is black, and the image holds the opposite as its sample, so black is ink unless
/// the image's `/Decode` array swaps the samples. The page must have the size the dictionary
/// gives.
pub(crate) fn feed(
    resolver: &impl Resolve,
    header: &Header,
    data: &[u8],
    parms: &Dictionary,
    sink: &mut impl RowSink,
) -> Result<()> {
    if !header.colors.is_bilevel() {
        return Err(Error::unsupported(
            "a JBIG2 image is neither gray nor a stencil mask",
        ));
    }
    let settings = DecodeSettings {
        strict: false,
        memory_limit: Some(MEMORY_LIMIT),
        cancel: None,
    };
    let global_data = globals_of(resolver, parms)?;
    work::add(data.len() + global_data.as_ref().map_or(0, Vec::len));
    let globals = global_data
        .as_deref()
        .map(|bytes| Globals::new(bytes, &settings))
        .transpose()
        .map_err(jbig2_error)?;
    let page = Page::new_embedded(data, globals.as_ref(), &settings).map_err(jbig2_error)?;
    if (page.width() as usize, page.height() as usize) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JBIG2 image has another size than its dictionary",
        ));
    }
    let bitmap = page.decode().map_err(jbig2_error)?;
    let ink_is_set = !header.inverted();
    let mut packed = vec![0u8; header.width.div_ceil(8)];
    for row in bitmap.rows().take(header.height) {
        work::add(packed.len());
        let bytes = row.iter().flat_map(|word| word.to_be_bytes());
        for (out, byte) in packed.iter_mut().zip(bytes) {
            *out = if ink_is_set { !byte } else { byte };
        }
        sink.push_bits(&packed)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "jbig2.test.rs"]
mod tests;
