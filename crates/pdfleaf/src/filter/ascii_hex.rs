use super::output::Output;
use crate::error::Result;

const END_MARKER: u8 = b'>';

pub(super) fn decode(raw: &[u8], limit: usize) -> Result<Vec<u8>> {
    let mut output = Output::new(limit);
    fill(raw, &mut output)?;
    Ok(output.into_vec())
}

pub(super) fn prefix(raw: &[u8], limit: usize) -> (Vec<u8>, bool) {
    let mut output = Output::clipping(limit);
    let _ = fill(raw, &mut output);
    output.into_clipped()
}

fn fill(raw: &[u8], output: &mut Output) -> Result<()> {
    let mut pending_high: Option<u8> = None;
    for &byte in raw {
        if byte == END_MARKER {
            break;
        }
        let Some(digit) = hex_value(byte) else {
            continue;
        };
        match pending_high.take() {
            Some(high) => output.push(high << 4 | digit)?,
            None => pending_high = Some(digit),
        }
    }
    if let Some(high) = pending_high {
        output.push(high << 4)?;
    }
    Ok(())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
#[path = "ascii_hex.test.rs"]
mod tests;
