use super::output::limit_error;
use crate::error::Result;
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::DecompressorOxide;
use miniz_oxide::inflate::core::decompress;
use miniz_oxide::inflate::core::inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER;
use miniz_oxide::inflate::core::inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;

const FIRST_BUFFER_LEN: usize = 4096;

pub(super) fn decode(raw: &[u8], limit: usize) -> Result<Vec<u8>> {
    inflate(raw, limit, false)
}

pub(super) fn prefix(raw: &[u8], limit: usize) -> (Vec<u8>, bool) {
    let bytes = inflate(raw, limit, true).unwrap_or_default();
    let clipped = bytes.len() >= limit;
    (bytes, clipped)
}

fn inflate(raw: &[u8], limit: usize, clip: bool) -> Result<Vec<u8>> {
    let header_flag = if has_zlib_header(raw) {
        TINFL_FLAG_PARSE_ZLIB_HEADER
    } else {
        0
    };
    let flags = header_flag | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let capacity = limit.saturating_add(1);
    let mut buffer = vec![
        0u8;
        raw.len()
            .saturating_mul(2)
            .max(FIRST_BUFFER_LEN)
            .min(capacity)
    ];
    let mut state = Box::<DecompressorOxide>::default();
    let mut input = raw;
    let mut written = 0;
    loop {
        let (status, consumed, produced) =
            decompress(&mut state, input, &mut buffer, written, flags);
        input = input.get(consumed..).unwrap_or(&[]);
        written = (written + produced).min(buffer.len());
        if status != TINFLStatus::HasMoreOutput {
            break;
        }
        if buffer.len() >= capacity {
            break;
        }
        let grown = buffer.len().saturating_mul(2).min(capacity);
        buffer.resize(grown, 0);
    }
    if written > limit {
        if !clip {
            return Err(limit_error());
        }
        written = limit;
    }
    buffer.truncate(written);
    Ok(buffer)
}

fn has_zlib_header(raw: &[u8]) -> bool {
    match raw {
        [method, flags, ..] => {
            method & 0x0F == 8
                && method >> 4 <= 7
                && (u16::from(*method) << 8 | u16::from(*flags)) % 31 == 0
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "flate.test.rs"]
mod tests;
