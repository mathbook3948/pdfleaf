//! Reverses the pixels within each row of an image that the page draws mirrored.

use crate::error::Result;
use crate::scan::RowSink;
use crate::work;

/// Whether a matrix, as `a b c d e f`, draws an image as a mirror of its stored pixels.
pub(crate) fn mirrors(ctm: &[f64; 6]) -> bool {
    let [a, b, c, d, ..] = ctm;
    a * d - b * c < 0.0
}

/// A sink that hands each row on with its pixels in reverse order, or as it is when `on` is false.
pub(crate) struct Mirror<'a, S: RowSink> {
    inner: &'a mut S,
    on: bool,
    width: usize,
    gray: Vec<u8>,
    bits: Vec<u8>,
}

impl<'a, S: RowSink> Mirror<'a, S> {
    /// A sink over `inner` for rows of `width` pixels.
    pub(crate) fn new(inner: &'a mut S, width: usize, on: bool) -> Self {
        Mirror {
            inner,
            on,
            width,
            gray: Vec::new(),
            bits: Vec::new(),
        }
    }
}

impl<S: RowSink> RowSink for Mirror<'_, S> {
    fn push_gray(&mut self, row: &[u8]) -> Result<()> {
        if !self.on {
            return self.inner.push_gray(row);
        }
        work::add(row.len());
        self.gray.clear();
        self.gray.extend(row.iter().rev());
        self.inner.push_gray(&self.gray)
    }

    fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        if !self.on {
            return self.inner.push_bits(row);
        }
        work::add(self.width);
        let pixel = |at: usize| {
            row.get(at >> 3)
                .is_some_and(|byte| byte & (0x80 >> (at & 7)) != 0)
        };
        self.bits.clear();
        self.bits.resize(self.width.div_ceil(8), 0xFF);
        for at in 0..self.width {
            if !pixel(self.width - 1 - at) {
                self.bits[at >> 3] &= !(0x80 >> (at & 7));
            }
        }
        self.inner.push_bits(&self.bits)
    }
}

#[cfg(test)]
#[path = "mirror.test.rs"]
mod tests;
