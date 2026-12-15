//! The inverse discrete cosine transform of one 8 by 8 block, in single precision.

use std::f64::consts::PI;

const LEVEL_SHIFT: f32 = 128.0;

#[derive(Debug)]
pub(super) struct Idct {
    basis: [[f32; 4]; 8],
}

type Grid = [[f32; 8]; 8];

fn transpose(grid: &Grid) -> Grid {
    let mut out = [[0.0; 8]; 8];
    for (row, line) in grid.iter().enumerate() {
        for (column, value) in line.iter().enumerate() {
            out[column][row] = *value;
        }
    }
    out
}

fn sample(value: f32) -> u8 {
    (value + LEVEL_SHIFT + 0.5).clamp(0.0, 255.0) as u8
}

impl Idct {
    pub(super) fn new() -> Self {
        let mut basis = [[0.0; 4]; 8];
        for (frequency, line) in basis.iter_mut().enumerate() {
            let scale = if frequency == 0 {
                0.5 * std::f64::consts::FRAC_1_SQRT_2
            } else {
                0.5
            };
            for (position, weight) in line.iter_mut().enumerate() {
                let angle = (2 * position + 1) as f64 * frequency as f64 * PI / 16.0;
                *weight = (scale * angle.cos()) as f32;
            }
        }
        Idct { basis }
    }

    fn pass(&self, input: &Grid) -> Grid {
        let mut out = [[0.0; 8]; 8];
        for position in 0..4 {
            let mut even = [0.0f32; 8];
            let mut odd = [0.0f32; 8];
            for frequency in (0..8).step_by(2) {
                let weight = self.basis[frequency][position];
                for (sum, value) in even.iter_mut().zip(&input[frequency]) {
                    *sum += weight * value;
                }
            }
            for frequency in (1..8).step_by(2) {
                let weight = self.basis[frequency][position];
                for (sum, value) in odd.iter_mut().zip(&input[frequency]) {
                    *sum += weight * value;
                }
            }
            for column in 0..8 {
                out[position][column] = even[column] + odd[column];
                out[7 - position][column] = even[column] - odd[column];
            }
        }
        out
    }

    pub(super) fn block(
        &self,
        coefficients: &[i16; 64],
        quant: &[f32; 64],
        out: &mut [u8],
        stride: usize,
    ) {
        if coefficients[1..]
            .iter()
            .all(|coefficient| *coefficient == 0)
        {
            let flat = sample(f32::from(coefficients[0]) * quant[0] / 8.0);
            for row in 0..8 {
                out[row * stride..row * stride + 8].fill(flat);
            }
            return;
        }
        let mut scaled = [[0.0f32; 8]; 8];
        for (at, value) in scaled.iter_mut().flatten().enumerate() {
            *value = f32::from(coefficients[at]) * quant[at];
        }
        let columns = self.pass(&scaled);
        let rows = self.pass(&transpose(&columns));
        for row in 0..8 {
            for column in 0..8 {
                out[row * stride + column] = sample(rows[column][row]);
            }
        }
    }
}

#[cfg(test)]
#[path = "idct.test.rs"]
mod tests;
