//! The blocks of one scan, read in the order the scan codes them and handed to where they are
//! kept.

use super::bits::Bits;
use super::blocks;
use super::blocks::Band;
use super::blocks::Block;
use super::huffman::Table;
use super::rows::Pipeline;
use crate::error::Result;
use crate::work;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Sequential,
    DcFirst,
    DcRefine,
    AcFirst,
    AcRefine,
}

#[derive(Clone, Debug)]
pub(super) struct Geometry {
    pub(super) mcus: (usize, usize),
    pub(super) blocks: Vec<(usize, usize)>,
    pub(super) alone: Option<usize>,
}

impl Geometry {
    fn closes(&self, row: usize) -> Option<usize> {
        match self.alone {
            None => Some(row),
            Some(v) => ((row + 1).is_multiple_of(v) || row + 1 == self.mcus.1).then_some(row / v),
        }
    }
}

#[derive(Debug)]
pub(super) struct Planes {
    pub(super) across: Vec<usize>,
    pub(super) down: Vec<usize>,
    pub(super) data: Vec<Vec<i16>>,
}

impl Planes {
    pub(super) fn block(&mut self, component: usize, x: usize, y: usize) -> Option<&mut Block> {
        if x >= *self.across.get(component)? || y >= *self.down.get(component)? {
            return None;
        }
        let at = (y * self.across[component] + x) * 64;
        self.data
            .get_mut(component)?
            .get_mut(at..at + 64)?
            .try_into()
            .ok()
    }

    pub(super) fn get(&self, component: usize, x: usize, y: usize) -> Option<&Block> {
        let at = (y * self.across.get(component)? + x) * 64;
        self.data.get(component)?.get(at..at + 64)?.try_into().ok()
    }
}

pub(super) enum Target<'a> {
    Rows {
        pipeline: &'a mut Pipeline,
        quant: &'a [Option<[f32; 64]>],
    },
    Planes(&'a mut Planes),
}

pub(super) struct Coder<'a, F: FnMut(&mut [u8]) -> Result<()>> {
    pub(super) kind: Kind,
    pub(super) tables: Vec<(Option<&'a Table>, Option<&'a Table>)>,
    pub(super) components: Vec<usize>,
    pub(super) kept: Vec<bool>,
    pub(super) band: Band,
    pub(super) shift: u32,
    pub(super) geometry: Geometry,
    pub(super) target: Target<'a>,
    pub(super) push: &'a mut F,
    pub(super) preds: [i32; 4],
    pub(super) run: u32,
    pub(super) scratch: Block,
}

impl<F: FnMut(&mut [u8]) -> Result<()>> Coder<'_, F> {
    fn block(&mut self, bits: &mut Bits<'_>, at: usize, x: usize, y: usize) -> Option<()> {
        let component = self.components[at];
        let (dc, ac) = self.tables[at];
        let kept = self.kept[at];
        let dest: &mut Block = match &mut self.target {
            Target::Planes(planes) if kept => planes.block(component, x, y)?,
            _ => &mut self.scratch,
        };
        match self.kind {
            Kind::Sequential => blocks::sequential(bits, dc?, ac?, &mut self.preds[at], dest)?,
            Kind::DcFirst => blocks::dc_first(bits, dc?, self.shift, &mut self.preds[at], dest)?,
            Kind::DcRefine => blocks::dc_refine(bits, self.shift, dest)?,
            Kind::AcFirst => blocks::ac_first(bits, ac?, &self.band, &mut self.run, dest)?,
            Kind::AcRefine => blocks::ac_refine(bits, ac?, &self.band, &mut self.run, dest)?,
        }
        if let Target::Rows { pipeline, quant } = &mut self.target
            && kept
        {
            pipeline.put(component, x, y, &self.scratch, &quant[component]?);
        }
        Some(())
    }

    fn reset(&mut self) {
        self.preds = [0; 4];
        self.run = 0;
    }

    fn row_done(&mut self, row: usize) -> Result<()> {
        if let Target::Rows { pipeline, .. } = &mut self.target
            && let Some(band) = self.geometry.closes(row)
        {
            pipeline.band_done(band, self.push)?;
        }
        Ok(())
    }

    pub(super) fn run(&mut self, bits: &mut Bits<'_>, restart: usize) -> Result<(bool, usize)> {
        let (across, down) = self.geometry.mcus;
        let per_mcu: usize = self.geometry.blocks.iter().map(|(h, v)| h * v).sum();
        let mut index = 0usize;
        let mut expected = 0u8;
        for row in 0..down {
            for column in 0..across {
                if restart > 0 && index > 0 && index.is_multiple_of(restart) {
                    if !bits.restart(expected) {
                        return Ok((false, index));
                    }
                    expected = (expected + 1) & 7;
                    self.reset();
                }
                work::add(per_mcu);
                for at in 0..self.geometry.blocks.len() {
                    let (h, v) = self.geometry.blocks[at];
                    for j in 0..v {
                        for i in 0..h {
                            if self.block(bits, at, column * h + i, row * v + j).is_none() {
                                return Ok((false, index));
                            }
                        }
                    }
                }
                index += 1;
            }
            self.row_done(row)?;
        }
        Ok((true, index))
    }
}
