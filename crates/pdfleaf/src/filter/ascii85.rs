use super::output::Output;
use crate::error::Result;

const GROUP_LEN: usize = 5;
const FIRST_DIGIT: u8 = b'!';
const LAST_DIGIT: u8 = b'u';
const ZERO_GROUP: u8 = b'z';
const END_MARKER: u8 = b'~';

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
    let mut group = [0u8; GROUP_LEN];
    let mut filled = 0;
    for &byte in without_start_marker(raw) {
        match byte {
            END_MARKER => break,
            ZERO_GROUP if filled == 0 => output.extend(&[0; 4])?,
            FIRST_DIGIT..=LAST_DIGIT => {
                if let Some(slot) = group.get_mut(filled) {
                    *slot = byte - FIRST_DIGIT;
                }
                filled += 1;
                if filled == GROUP_LEN {
                    output.extend(&group_value(&group).to_be_bytes())?;
                    filled = 0;
                }
            }
            _ => {}
        }
    }
    if filled >= 2 {
        for slot in group.iter_mut().skip(filled) {
            *slot = LAST_DIGIT - FIRST_DIGIT;
        }
        let bytes = group_value(&group).to_be_bytes();
        output.extend(bytes.get(..filled - 1).unwrap_or(&[]))?;
    }
    Ok(())
}

fn without_start_marker(raw: &[u8]) -> &[u8] {
    let start = raw
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(raw.len());
    match raw.get(start..) {
        Some(rest) if rest.starts_with(b"<~") => rest.get(2..).unwrap_or(&[]),
        Some(rest) => rest,
        None => &[],
    }
}

fn group_value(group: &[u8; GROUP_LEN]) -> u32 {
    group
        .iter()
        .fold(0u64, |value, &digit| value * 85 + u64::from(digit)) as u32
}

#[cfg(test)]
#[path = "ascii85.test.rs"]
mod tests;
