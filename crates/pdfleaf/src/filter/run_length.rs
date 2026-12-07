use super::output::Output;
use crate::error::Result;

const END_OF_DATA: u8 = 128;

pub(super) fn decode(raw: &[u8], limit: usize) -> Result<Vec<u8>> {
    let mut output = Output::new(limit);
    let mut position = 0;
    while let Some(&length) = raw.get(position) {
        position += 1;
        if length == END_OF_DATA {
            break;
        }
        if length < END_OF_DATA {
            let count = usize::from(length) + 1;
            let end = position.saturating_add(count).min(raw.len());
            output.extend(raw.get(position..end).unwrap_or(&[]))?;
            position = end;
        } else {
            let Some(&byte) = raw.get(position) else {
                break;
            };
            position += 1;
            output.repeat(byte, 257 - usize::from(length))?;
        }
    }
    Ok(output.into_vec())
}

#[cfg(test)]
#[path = "run_length.test.rs"]
mod tests;
