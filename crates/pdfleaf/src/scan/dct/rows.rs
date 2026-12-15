//! The pixels of a frame, kept one band of block rows at a time per component and handed on as
//! image rows once a band and the band after it are complete.
//!
//! A component sampled at half the resolution of the finest one along an axis is upsampled
//! along that axis with a triangle filter that weights the two nearest samples 3 to 1, down the
//! rows first and then across, each pass rounded to a whole sample. The neighbour of a sample at
//! the right or bottom edge of the image is clamped to the real extent of the component, never
//! read from the blocks that pad it. Any other ratio repeats the nearest sample.

use super::blocks::Block;
use super::idct::Idct;
use crate::error::Result;
use crate::work;

const BANDS_KEPT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ratio {
    Same,
    Double,
    Nearest,
}

impl Ratio {
    fn of(own: usize, finest: usize) -> Ratio {
        if own == finest {
            Ratio::Same
        } else if own * 2 == finest {
            Ratio::Double
        } else {
            Ratio::Nearest
        }
    }
}

#[derive(Debug)]
pub(super) struct Shape {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) finest: (usize, usize),
    pub(super) samplings: Vec<(usize, usize)>,
    pub(super) used: Vec<bool>,
}

#[derive(Debug)]
struct Plane {
    sampling: (usize, usize),
    horizontal: Ratio,
    vertical: Ratio,
    stride: usize,
    columns: usize,
    extent: usize,
    available: usize,
    data: Vec<u8>,
}

impl Plane {
    fn band_rows(&self) -> usize {
        self.sampling.1 * 8
    }

    fn row(&self, wanted: usize) -> &[u8] {
        let at = wanted
            .min(self.available.saturating_sub(1))
            .min(self.extent.saturating_sub(1));
        let band_rows = self.band_rows();
        let start = ((at / band_rows) % BANDS_KEPT * band_rows + at % band_rows) * self.stride;
        &self.data[start..start + self.stride]
    }

    fn line(&self, y: usize, finest: (usize, usize), scratch: &mut Vec<u16>, out: &mut [u8]) {
        scratch.clear();
        match self.vertical {
            Ratio::Same => scratch.extend(self.row(y).iter().map(|v| u16::from(*v))),
            Ratio::Nearest => scratch.extend(
                self.row(y * self.sampling.1 / finest.1)
                    .iter()
                    .map(|v| u16::from(*v)),
            ),
            Ratio::Double => {
                let near = y / 2;
                let far = if y.is_multiple_of(2) {
                    near.saturating_sub(1)
                } else {
                    near + 1
                };
                scratch.extend(
                    self.row(near)
                        .iter()
                        .zip(self.row(far))
                        .map(|(near, far)| (3 * u16::from(*near) + u16::from(*far) + 2) >> 2),
                );
            }
        }
        match self.horizontal {
            Ratio::Same => {
                for (pixel, value) in out.iter_mut().zip(scratch.iter()) {
                    *pixel = *value as u8;
                }
            }
            Ratio::Double => {
                let last = self.columns.saturating_sub(1);
                for (x, pixel) in out.iter_mut().enumerate() {
                    let source = x / 2;
                    let other = if x % 2 == 0 {
                        source.saturating_sub(1)
                    } else {
                        (source + 1).min(last)
                    };
                    *pixel = ((3 * scratch[source] + scratch[other] + 2) >> 2) as u8;
                }
            }
            Ratio::Nearest => {
                for (x, pixel) in out.iter_mut().enumerate() {
                    *pixel = scratch[x * self.sampling.0 / finest.0] as u8;
                }
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Pipeline {
    height: usize,
    finest: (usize, usize),
    planes: Vec<Option<Plane>>,
    idct: Idct,
    scratch: Vec<u16>,
    lines: Vec<Vec<u8>>,
    row: Vec<u8>,
    done: usize,
    next: usize,
    emitted: usize,
}

impl Pipeline {
    pub(super) fn new(shape: &Shape) -> Pipeline {
        let (finest_h, finest_v) = shape.finest;
        let mut planes = Vec::new();
        let mut bytes = 0usize;
        for (sampling, used) in shape.samplings.iter().zip(&shape.used) {
            if !*used {
                planes.push(None);
                continue;
            }
            let (h, v) = *sampling;
            let mcus_across = shape.width.div_ceil(8 * finest_h);
            let stride = mcus_across * h * 8;
            let plane = Plane {
                sampling: *sampling,
                horizontal: Ratio::of(h, finest_h),
                vertical: Ratio::of(v, finest_v),
                stride,
                columns: (shape.width * h).div_ceil(finest_h),
                extent: (shape.height * v).div_ceil(finest_v),
                available: 0,
                data: vec![0; BANDS_KEPT * v * 8 * stride],
            };
            bytes += plane.data.len();
            planes.push(Some(plane));
        }
        let used = shape.used.iter().filter(|used| **used).count();
        work::held(|| bytes);
        Pipeline {
            height: shape.height,
            finest: shape.finest,
            planes,
            idct: Idct::new(),
            scratch: Vec::new(),
            lines: vec![vec![0; shape.width]; used],
            row: vec![0; shape.width * used],
            done: 0,
            next: 0,
            emitted: 0,
        }
    }

    pub(super) fn rows(&self) -> usize {
        self.emitted
    }

    pub(super) fn put(
        &mut self,
        component: usize,
        x: usize,
        y: usize,
        block: &Block,
        quant: &[f32; 64],
    ) {
        let Some(Some(plane)) = self.planes.get_mut(component) else {
            return;
        };
        let (_, v) = plane.sampling;
        let slot = (y / v) % BANDS_KEPT;
        let start = (slot * v * 8 + (y % v) * 8) * plane.stride + x * 8;
        if x * 8 + 8 > plane.stride {
            return;
        }
        self.idct
            .block(block, quant, &mut plane.data[start..], plane.stride);
    }

    pub(super) fn band_done(
        &mut self,
        band: usize,
        push: &mut impl FnMut(&mut [u8]) -> Result<()>,
    ) -> Result<()> {
        for plane in self.planes.iter_mut().flatten() {
            plane.available = (band + 1) * plane.band_rows();
        }
        self.done = band + 1;
        while self.next + 1 < self.done {
            self.emit(self.next, push)?;
            self.next += 1;
        }
        Ok(())
    }

    pub(super) fn finish(&mut self, push: &mut impl FnMut(&mut [u8]) -> Result<()>) -> Result<()> {
        while self.next < self.done {
            self.emit(self.next, push)?;
            self.next += 1;
        }
        Ok(())
    }

    fn emit(&mut self, band: usize, push: &mut impl FnMut(&mut [u8]) -> Result<()>) -> Result<()> {
        let band_height = self.finest.1 * 8;
        let end = ((band + 1) * band_height).min(self.height);
        let used = self.lines.len();
        for y in band * band_height..end {
            for (plane, line) in self.planes.iter().flatten().zip(&mut self.lines) {
                plane.line(y, self.finest, &mut self.scratch, line);
            }
            for (at, line) in self.lines.iter().enumerate() {
                for (pixel, value) in self.row.iter_mut().skip(at).step_by(used).zip(line) {
                    *pixel = *value;
                }
            }
            push(&mut self.row)?;
            self.emitted += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "rows.test.rs"]
mod tests;
