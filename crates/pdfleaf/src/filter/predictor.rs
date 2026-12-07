use super::parm_integer;
use crate::error::Error;
use crate::error::Result;
use crate::syntax::object::Dictionary;

const MAX_COLORS: i64 = 255;
const MAX_COLUMNS: i64 = 1 << 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Tiff,
    Png,
}

#[derive(Clone, Copy, Debug)]
struct Layout {
    colors: usize,
    bits: usize,
    row_bytes: usize,
}

pub(super) fn undo(data: Vec<u8>, parms: Option<&Dictionary>) -> Result<Vec<u8>> {
    let kind = match parm_integer(parms, "Predictor", 1)? {
        1 => return Ok(data),
        2 => Kind::Tiff,
        10..=15 => Kind::Png,
        other => return Err(Error::damaged(format!("unknown predictor {other}"))),
    };
    let layout = layout(parms)?;
    Ok(match kind {
        Kind::Tiff => undo_tiff(data, layout),
        Kind::Png => undo_png(&data, layout),
    })
}

fn layout(parms: Option<&Dictionary>) -> Result<Layout> {
    let colors = parm_integer(parms, "Colors", 1)?;
    let bits = parm_integer(parms, "BitsPerComponent", 8)?;
    let columns = parm_integer(parms, "Columns", 1)?;
    if !(1..=MAX_COLORS).contains(&colors) {
        return Err(Error::damaged("predictor /Colors is out of range"));
    }
    if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
        return Err(Error::damaged("predictor /BitsPerComponent is not valid"));
    }
    if !(1..=MAX_COLUMNS).contains(&columns) {
        return Err(Error::damaged("predictor /Columns is out of range"));
    }
    let (colors, bits, columns) = (colors as usize, bits as usize, columns as usize);
    Ok(Layout {
        colors,
        bits,
        row_bytes: (colors * bits * columns).div_ceil(8),
    })
}

fn at(row: &[u8], index: usize) -> u8 {
    row.get(index).copied().unwrap_or(0)
}

fn set(row: &mut [u8], index: usize, value: u8) {
    if let Some(slot) = row.get_mut(index) {
        *slot = value;
    }
}

fn undo_tiff(mut data: Vec<u8>, layout: Layout) -> Vec<u8> {
    for row in data.chunks_mut(layout.row_bytes) {
        match layout.bits {
            8 => undo_tiff_bytes(row, layout.colors),
            16 => undo_tiff_words(row, layout.colors),
            bits => undo_tiff_samples(row, layout.colors, bits),
        }
    }
    data
}

fn undo_tiff_bytes(row: &mut [u8], colors: usize) {
    for index in colors..row.len() {
        let sum = at(row, index).wrapping_add(at(row, index - colors));
        set(row, index, sum);
    }
}

fn undo_tiff_words(row: &mut [u8], colors: usize) {
    let stride = colors * 2;
    let mut index = stride;
    while index + 1 < row.len() {
        let left = u16::from_be_bytes([at(row, index - stride), at(row, index - stride + 1)]);
        let current = u16::from_be_bytes([at(row, index), at(row, index + 1)]);
        let [high, low] = current.wrapping_add(left).to_be_bytes();
        set(row, index, high);
        set(row, index + 1, low);
        index += 2;
    }
}

fn undo_tiff_samples(row: &mut [u8], colors: usize, bits: usize) {
    let sample_count = row.len() * 8 / bits;
    for index in colors..sample_count {
        let sum = sample(row, index, bits) + sample(row, index - colors, bits);
        set_sample(row, index, bits, sum);
    }
}

fn sample(row: &[u8], index: usize, bits: usize) -> u8 {
    let bit = index * bits;
    let shift = 8 - bits - bit % 8;
    (at(row, bit / 8) >> shift) & sample_mask(bits)
}

fn set_sample(row: &mut [u8], index: usize, bits: usize, value: u8) {
    let bit = index * bits;
    let shift = 8 - bits - bit % 8;
    let mask = sample_mask(bits);
    let kept = at(row, bit / 8) & !(mask << shift);
    set(row, bit / 8, kept | (value & mask) << shift);
}

fn sample_mask(bits: usize) -> u8 {
    ((1u16 << bits) - 1) as u8
}

fn undo_png(data: &[u8], layout: Layout) -> Vec<u8> {
    let pixel_bytes = (layout.colors * layout.bits).div_ceil(8);
    let mut output = Vec::with_capacity(data.len());
    let mut above = vec![0u8; layout.row_bytes.min(data.len())];
    for chunk in data.chunks(layout.row_bytes + 1) {
        let (&filter, encoded) = match chunk.split_first() {
            Some(split) => split,
            None => break,
        };
        let mut row: Vec<u8> = Vec::with_capacity(encoded.len());
        for (index, &byte) in encoded.iter().enumerate() {
            let left = index
                .checked_sub(pixel_bytes)
                .map_or(0, |at_left| at(&row, at_left));
            let up = at(&above, index);
            let up_left = index
                .checked_sub(pixel_bytes)
                .map_or(0, |at_left| at(&above, at_left));
            let predicted = match filter {
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, up_left),
                _ => 0,
            };
            row.push(byte.wrapping_add(predicted));
        }
        output.extend_from_slice(&row);
        above = row;
    }
    output
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let estimate = i32::from(left) + i32::from(up) - i32::from(up_left);
    let from_left = (estimate - i32::from(left)).abs();
    let from_up = (estimate - i32::from(up)).abs();
    let from_up_left = (estimate - i32::from(up_left)).abs();
    if from_left <= from_up && from_left <= from_up_left {
        left
    } else if from_up <= from_up_left {
        up
    } else {
        up_left
    }
}

#[cfg(test)]
#[path = "predictor.test.rs"]
mod tests;
