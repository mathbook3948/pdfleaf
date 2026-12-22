//! The rows of a JBIG2Decode image, turned into packed 1-bit rows.

use std::sync::Arc;
use std::sync::PoisonError;

use hayro_jbig2::DecodeSettings;
use hayro_jbig2::Globals;
use hayro_jbig2::Page;

use crate::error::Error;
use crate::error::Result;
use crate::scan::Allowance;
use crate::scan::PIXELS_PER_FILE_BYTE;
use crate::scan::RowSink;
use crate::scan::raster::Header;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const PAGES_HELD: u64 = 3;
const BITS_PER_BYTE: u64 = 8;
const WORD_BYTES: u64 = 4;

/// The globals of a document that the decoder has read once: none, the decoded segments, or the
/// failure to decode them.
#[derive(Clone)]
pub(super) enum Loaded {
    Absent,
    Ready(Arc<Globals>),
    Failed,
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Loaded::Absent => "Absent",
            Loaded::Ready(_) => "Ready",
            Loaded::Failed => "Failed",
        })
    }
}

fn jbig2_error(error: impl std::fmt::Debug) -> Error {
    Error::damaged(format!("a JBIG2 image cannot be decoded: {error:?}"))
}

fn input_pixels(bytes: usize) -> u64 {
    (bytes as u64).saturating_mul(PIXELS_PER_FILE_BYTE)
}

fn settings_for(bytes: u64) -> DecodeSettings {
    DecodeSettings {
        strict: false,
        memory_limit: Some(usize::try_from(bytes).unwrap_or(usize::MAX)),
        cancel: None,
    }
}

fn globals_stream(resolver: &impl Resolve, entry: &Object) -> Result<Option<Vec<u8>>> {
    match resolver.resolve(entry)? {
        Object::Stream(stream) => resolver.decode(&stream).map(Some),
        Object::Null => Ok(None),
        _ => Err(Error::damaged("/JBIG2Globals is not a stream")),
    }
}

fn decode_globals(
    resolver: &impl Resolve,
    entry: &Object,
    charge: impl FnOnce(u64) -> Result<()>,
) -> Result<Option<Arc<Globals>>> {
    let Some(bytes) = globals_stream(resolver, entry)? else {
        return Ok(None);
    };
    let grant = input_pixels(bytes.len());
    charge(grant)?;
    let limit = grant / BITS_PER_BYTE;
    work::add(bytes.len());
    work::add(usize::try_from(limit).unwrap_or(usize::MAX));
    Globals::new(&bytes, &settings_for(limit))
        .map(|globals| Some(Arc::new(globals)))
        .map_err(jbig2_error)
}

fn globals_of(
    resolver: &impl Resolve,
    allowance: &mut Allowance<'_>,
    parms: &Dictionary,
) -> Result<Option<Arc<Globals>>> {
    let Some(entry) = parms.get("JBIG2Globals") else {
        return Ok(None);
    };
    let Some(key) = entry.as_reference() else {
        return decode_globals(resolver, entry, |pixels| allowance.pixels(pixels));
    };
    if allowance.unpaid_globals(key) {
        return Err(allowance.refuse_globals(key));
    }
    let cell = allowance.globals_cell(key);
    let mut loaded = cell.lock().unwrap_or_else(PoisonError::into_inner);
    if loaded.is_none() {
        let decoded = decode_globals(resolver, entry, |pixels| allowance.call_pixels(pixels));
        *loaded = Some(match decoded {
            Ok(None) => Loaded::Absent,
            Ok(Some(globals)) => Loaded::Ready(globals),
            Err(_) if allowance.unpaid() => return Err(allowance.refuse_globals(key)),
            Err(_) => Loaded::Failed,
        });
    }
    match loaded.as_ref() {
        None | Some(Loaded::Absent) => Ok(None),
        Some(Loaded::Ready(globals)) => Ok(Some(Arc::clone(globals))),
        Some(Loaded::Failed) => Err(Error::damaged("the JBIG2 globals cannot be decoded")),
    }
}

fn page_limit(header: &Header, data: &[u8]) -> u64 {
    let row_bytes = (header.width as u64).div_ceil(32) * WORD_BYTES;
    let page_bytes = row_bytes.saturating_mul(header.height as u64);
    page_bytes
        .saturating_mul(PAGES_HELD)
        .saturating_add(input_pixels(data.len()) / BITS_PER_BYTE)
}

/// Decodes `data`, an embedded JBIG2 page with the global segments of `/JBIG2Globals` in
/// `parms`, as the image `header` describes, and hands every row to `sink`.
///
/// A decoded 1 is black, and the image holds the opposite as its sample, so black is ink unless
/// the image's `/Decode` array swaps the samples. The page must have the size the dictionary
/// gives.
pub(crate) fn feed(
    resolver: &impl Resolve,
    allowance: &mut Allowance<'_>,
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
    let globals = globals_of(resolver, allowance, parms)?;
    work::add(data.len());
    let limit = page_limit(header, data);
    let settings = settings_for(limit);
    let page = Page::new_embedded(data, globals.as_deref(), &settings).map_err(jbig2_error)?;
    if (page.width() as usize, page.height() as usize) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JBIG2 image has another size than its dictionary",
        ));
    }
    work::add(usize::try_from(limit).unwrap_or(usize::MAX));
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
