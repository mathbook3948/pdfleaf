//! The structure of one tile, from its tile-components down to code-blocks, and the reading of
//! its packets, which fills that structure with the compressed bytes of every code-block.

use super::marker::Codestream;
use super::marker::Progression;
use super::marker::TileParams;
use super::marker::TilePart;
use super::marker::ceil_div;
use super::marker::ceil_shift;
use super::marker::damaged;
use super::t1::Orient;
use super::t1::Style;
use crate::error::Error;
use crate::error::Result;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::collections::HashMap;
use std::ops::Range;

#[cfg(test)]
thread_local! {
    static PACKET_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static STATE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static HEADER_WORK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static INDEXED: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// Runs `run` and returns its value with how many code-blocks and how many compressed pieces
/// the index of the calling thread took in while it ran.
#[cfg(test)]
pub(super) fn measure_index<T>(run: impl FnOnce() -> T) -> (T, (u64, u64)) {
    let before = INDEXED.with(std::cell::Cell::get);
    let value = run();
    let after = INDEXED.with(std::cell::Cell::get);
    (value, (after.0 - before.0, after.1 - before.1))
}

/// Runs `run` and returns its value with the most bytes of code-block state, tag trees, and
/// precinct tables a tile of the calling thread held once its packets were read.
#[cfg(test)]
pub(super) fn measure_state<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = STATE.with(|peak| peak.replace(0));
    let value = run();
    (value, STATE.with(|peak| peak.replace(before)))
}

/// Runs `run` and returns its value with how many packets the progressions visited on the
/// calling thread while it ran, those read and those skipped.
#[cfg(test)]
pub(super) fn measure_packet_visits<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = PACKET_VISITS.with(std::cell::Cell::get);
    let value = run();
    (value, PACKET_VISITS.with(std::cell::Cell::get) - before)
}

/// Runs `run` and returns its value with how many tag-tree nodes and already included
/// code-blocks the packet headers of the calling thread visited while it ran.
#[cfg(test)]
pub(super) fn measure_header_work<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = HEADER_WORK.with(std::cell::Cell::get);
    let value = run();
    (value, HEADER_WORK.with(std::cell::Cell::get) - before)
}

const NONE: u32 = u32::MAX;
const SOP: [u8; 2] = [0xFF, 0x91];
const EPH: [u8; 2] = [0xFF, 0x92];
const SOP_LENGTH: usize = 6;
const MAX_LENGTH_BITS: u32 = 32;
const MAX_ZERO_PLANES: u32 = 255;

/// One code-block of a subband, with what the packet headers said about it.
#[derive(Clone, Debug)]
pub(super) struct Block {
    first: u32,
    last: u32,
    segment: u16,
    segment_passes: u16,
    zero_planes: u8,
    length_bits: u8,
}

impl Block {
    fn new(zero_planes: u8) -> Block {
        Block {
            first: NONE,
            last: NONE,
            segment: 0,
            segment_passes: 0,
            zero_planes,
            length_bits: 3,
        }
    }

    pub(super) fn zero_planes(&self) -> u32 {
        u32::from(self.zero_planes)
    }

    pub(super) fn has_data(&self) -> bool {
        self.first != NONE
    }
}

/// A run of bytes of one codeword segment of a code-block, as a range of the codestream.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    pub(super) start: u32,
    pub(super) len: u32,
    next: u32,
    pub(super) passes: u16,
    pub(super) segment: u16,
}

/// One subband of a resolution, with its grid of code-blocks.
#[derive(Debug)]
pub(super) struct Band {
    pub(super) orient: Orient,
    pub(super) x0: u32,
    pub(super) y0: u32,
    pub(super) x1: u32,
    pub(super) y1: u32,
    pub(super) xcb: u32,
    pub(super) ycb: u32,
    pub(super) grid_x0: u32,
    pub(super) grid_y0: u32,
    pub(super) grid_width: usize,
    blocks: Vec<Block>,
    slots: Vec<u32>,
    members: Vec<Vec<(u32, u32)>>,
    bits_x: u32,
    bits_y: u32,
    first_x: u64,
    first_y: u64,
    across: usize,
    pub(super) pieces: Vec<Piece>,
    pub(super) planes: u32,
    pub(super) delta: f32,
    pub(super) roi: u32,
    pub(super) style: Style,
    record: bool,
}

impl Band {
    pub(super) fn width(&self) -> usize {
        (self.x1 - self.x0) as usize
    }

    pub(super) fn height(&self) -> usize {
        (self.y1 - self.y0) as usize
    }

    fn chunk(&self, px: usize, py: usize) -> (usize, usize, usize, usize) {
        let (first, second) = (self.first_x + px as u64, self.first_y + py as u64);
        let left = (first << self.bits_x).max(u64::from(self.x0));
        let right = ((first + 1) << self.bits_x).min(u64::from(self.x1));
        let top = (second << self.bits_y).max(u64::from(self.y0));
        let bottom = ((second + 1) << self.bits_y).min(u64::from(self.y1));
        if right > left && bottom > top {
            let cx0 = left >> self.xcb;
            let cy0 = top >> self.ycb;
            (
                (cx0 - u64::from(self.grid_x0)) as usize,
                (cy0 - u64::from(self.grid_y0)) as usize,
                (ceil_shift(right, self.xcb) - cx0) as usize,
                (ceil_shift(bottom, self.ycb) - cy0) as usize,
            )
        } else {
            (0, 0, 0, 0)
        }
    }

    /// The code-block at column `x` and row `y` of the grid, if a packet header included it.
    pub(super) fn block(&self, x: usize, y: usize) -> Option<(&Block, usize)> {
        let cell_x = u64::from(self.grid_x0) + x as u64;
        let cell_y = u64::from(self.grid_y0) + y as u64;
        let px = ((cell_x << self.xcb) >> self.bits_x).checked_sub(self.first_x)? as usize;
        let py = ((cell_y << self.ycb) >> self.bits_y).checked_sub(self.first_y)? as usize;
        let base = *self.slots.get(py * self.across + px)?;
        if base == NONE {
            return None;
        }
        let (cx, cy, width, _) = self.chunk(px, py);
        let key = u32::try_from((y - cy) * width + (x - cx)).ok()?;
        let members = self.members.get(base as usize)?;
        let index = members[members.binary_search_by_key(&key, |member| member.0).ok()?].1 as usize;
        Some((self.blocks.get(index)?, index))
    }

    /// The pieces of `block` in the order its packets gave them.
    pub(super) fn pieces_of(&self, block: &Block) -> impl Iterator<Item = &Piece> {
        let mut next = block.first;
        std::iter::from_fn(move || {
            let piece = self.pieces.get(next as usize)?;
            next = piece.next;
            Some(piece)
        })
    }

    pub(super) fn bytes(&self) -> usize {
        self.blocks.capacity() * std::mem::size_of::<Block>()
            + self.slots.capacity() * std::mem::size_of::<u32>()
            + self.members.capacity() * std::mem::size_of::<Vec<(u32, u32)>>()
            + self
                .members
                .iter()
                .map(|members| members.capacity() * std::mem::size_of::<(u32, u32)>())
                .sum::<usize>()
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
    }
}

struct TagTree {
    levels: Vec<(usize, usize)>,
    nodes: HashMap<(u8, u32, u32), (u32, u32)>,
}

impl TagTree {
    fn new(width: usize, height: usize) -> TagTree {
        let mut levels = Vec::new();
        let (mut w, mut h) = (width, height);
        loop {
            levels.push((w, h));
            if w <= 1 && h <= 1 {
                break;
            }
            w = w.div_ceil(2);
            h = h.div_ceil(2);
        }
        TagTree {
            levels,
            nodes: HashMap::new(),
        }
    }

    fn settle(
        &mut self,
        at: (usize, usize, usize),
        low: u32,
        threshold: u32,
        bits: &mut Bits<'_>,
    ) -> Option<(u32, u32)> {
        let (level, x, y) = at;
        let node = self
            .nodes
            .entry((level as u8, x as u32, y as u32))
            .or_insert((NONE, 0));
        let mut low = low;
        if low > node.1 {
            node.1 = low;
        } else {
            low = node.1;
        }
        while low < threshold && low < node.0 {
            if bits.bit()? == 1 {
                node.0 = low;
            } else {
                low += 1;
            }
        }
        node.1 = low;
        Some(*node)
    }

    fn decode(&mut self, x: usize, y: usize, threshold: u32, bits: &mut Bits<'_>) -> Option<bool> {
        let mut low = 0;
        let mut value = NONE;
        for level in (0..self.levels.len()).rev() {
            (value, low) = self.settle((level, x >> level, y >> level), low, threshold, bits)?;
        }
        Some(value < threshold)
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.nodes.capacity() * (std::mem::size_of::<((u8, u32, u32), (u32, u32))>() + 1)
            + self.levels.capacity() * std::mem::size_of::<(usize, usize)>()
    }
}

struct PrecinctBand {
    width: usize,
    height: usize,
    slot: usize,
    inclusion: TagTree,
    zero_planes: TagTree,
}

struct Precinct {
    layers_seen: u32,
    bands: Vec<PrecinctBand>,
}

/// One resolution level of a tile-component.
pub(super) struct Resolution {
    pub(super) bands: Vec<Band>,
    precincts: Vec<Option<Box<Precinct>>>,
}

impl Resolution {
    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.precincts.capacity() * std::mem::size_of::<Option<Box<Precinct>>>()
            + self
                .precincts
                .iter()
                .flatten()
                .map(|precinct| {
                    std::mem::size_of::<Precinct>()
                        + precinct.bands.capacity() * std::mem::size_of::<PrecinctBand>()
                        + precinct
                            .bands
                            .iter()
                            .map(|band| band.inclusion.bytes() + band.zero_planes.bytes())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
}

impl std::fmt::Debug for Resolution {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Resolution")
            .field("bands", &self.bands.len())
            .field("precincts", &self.precincts.len())
            .finish()
    }
}

/// One component of a tile.
#[derive(Debug)]
pub(super) struct TileComp {
    pub(super) x0: u32,
    pub(super) y0: u32,
    pub(super) x1: u32,
    pub(super) y1: u32,
    pub(super) levels: u8,
    pub(super) reversible: bool,
    pub(super) resolutions: Vec<Resolution>,
}

#[derive(Clone, Copy, Debug)]
struct ResGrid {
    x0: u64,
    y0: u64,
    ppx: u32,
    ppy: u32,
    pw: usize,
    ph: usize,
}

#[derive(Clone, Debug)]
struct CompGrid {
    dx: u64,
    dy: u64,
    levels: usize,
    res: Vec<ResGrid>,
}

/// A tile read from its packets.
#[derive(Debug)]
pub(super) struct Tile {
    pub(super) comps: Vec<TileComp>,
    pub(super) x0: u32,
    pub(super) y0: u32,
    pub(super) x1: u32,
    pub(super) y1: u32,
    pub(super) transform: bool,
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    byte: u8,
    left: u32,
    after_ff: bool,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Bits<'a> {
        Bits {
            data,
            at: 0,
            byte: 0,
            left: 0,
            after_ff: false,
        }
    }

    fn bit(&mut self) -> Option<u32> {
        if self.left == 0 {
            let next = *self.data.get(self.at)?;
            self.at += 1;
            self.left = if self.after_ff { 7 } else { 8 };
            self.after_ff = next == 0xFF;
            self.byte = next;
        }
        self.left -= 1;
        Some(u32::from((self.byte >> self.left) & 1))
    }

    fn bits(&mut self, count: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            value = value.checked_mul(2)? | self.bit()?;
        }
        Some(value)
    }

    fn finish(self) -> usize {
        self.at + usize::from(self.after_ff)
    }
}

fn read_passes(bits: &mut Bits<'_>) -> Option<u32> {
    if bits.bit()? == 0 {
        return Some(1);
    }
    if bits.bit()? == 0 {
        return Some(2);
    }
    let two = bits.bits(2)?;
    if two != 3 {
        return Some(3 + two);
    }
    let five = bits.bits(5)?;
    if five != 31 {
        return Some(6 + five);
    }
    Some(37 + bits.bits(7)?)
}

fn floor_log2(value: u32) -> u32 {
    value.checked_ilog2().unwrap_or(0)
}

struct Packets<'a> {
    data: &'a [u8],
    bodies: Vec<Range<usize>>,
    body: usize,
    at: usize,
    headers: Option<(Vec<u8>, usize)>,
    sop: bool,
    eph: bool,
}

impl Packets<'_> {
    fn body_range(&mut self) -> Range<usize> {
        while let Some(range) = self.bodies.get(self.body) {
            if self.at < range.end {
                return self.at..range.end;
            }
            self.body += 1;
            self.at = self.bodies.get(self.body).map_or(0, |next| next.start);
        }
        0..0
    }

    fn body_rest(&mut self) -> &[u8] {
        let range = self.body_range();
        &self.data[range]
    }

    fn advance(&mut self, count: usize) {
        self.at += count;
    }
}

struct Contribution {
    band: usize,
    block: usize,
    segment: u16,
    passes: u16,
    len: u32,
}

enum Flow {
    Read,
    Skipped,
    Stop,
}

fn precinct_at(
    grid: &CompGrid,
    tile: (u64, u64),
    resolution: usize,
    x: u64,
    y: u64,
) -> Option<usize> {
    let res = grid.res.get(resolution)?;
    if res.pw == 0 || res.ph == 0 {
        return None;
    }
    let shift = (grid.levels - resolution) as u32;
    let size_x = grid.dx << (res.ppx + shift);
    let size_y = grid.dy << (res.ppy + shift);
    let off_grid = |origin: u64, bits: u32| !(origin << shift).is_multiple_of(1u64 << bits);
    let aligned_y = y.is_multiple_of(size_y) || (y == tile.1 && off_grid(res.y0, res.ppy + shift));
    let aligned_x = x.is_multiple_of(size_x) || (x == tile.0 && off_grid(res.x0, res.ppx + shift));
    if !aligned_x || !aligned_y {
        return None;
    }
    let px = (ceil_div(x, grid.dx << shift) >> res.ppx).checked_sub(res.x0 >> res.ppx)? as usize;
    let py = (ceil_div(y, grid.dy << shift) >> res.ppy).checked_sub(res.y0 >> res.ppy)? as usize;
    (px < res.pw && py < res.ph).then_some(py * res.pw + px)
}

fn step_of(grid: &CompGrid, resolution: usize) -> (u64, u64) {
    let res = &grid.res[resolution];
    let shift = (grid.levels - resolution) as u32;
    (grid.dx << (res.ppx + shift), grid.dy << (res.ppy + shift))
}

struct Walk<'g> {
    grids: &'g [CompGrid],
    tile: (u64, u64, u64, u64),
    layers: u32,
    positions_left: u64,
}

impl Walk<'_> {
    fn each_position(
        &mut self,
        step: (u64, u64),
        mut visit: impl FnMut(&mut Self, u64, u64) -> Result<bool>,
    ) -> Result<bool> {
        let (x0, y0, x1, y1) = self.tile;
        let mut y = y0;
        while y < y1 {
            let mut x = x0;
            while x < x1 {
                if self.positions_left == 0 {
                    return Ok(false);
                }
                self.positions_left -= 1;
                if !visit(self, x, y)? {
                    return Ok(false);
                }
                x = (x / step.0 + 1) * step.0;
            }
            y = (y / step.1 + 1) * step.1;
        }
        Ok(true)
    }

    fn precinct_layers(
        &self,
        end: u32,
        component: usize,
        resolution: usize,
        precinct: usize,
        visit: &mut impl FnMut(usize, usize, usize, u32) -> Result<bool>,
    ) -> Result<bool> {
        for layer in 0..end.min(self.layers) {
            if !visit(component, resolution, precinct, layer)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn run(
        &mut self,
        progression: &Progression,
        visit: &mut impl FnMut(usize, usize, usize, u32) -> Result<bool>,
    ) -> Result<bool> {
        let comps = self.grids.len();
        let components = progression.component_start..progression.component_end.min(comps);
        let max_levels = self.grids.iter().map(|grid| grid.levels).max().unwrap_or(0);
        let resolutions = progression.resolution_start as usize
            ..(progression.resolution_end as usize).min(max_levels + 1);
        let layers = progression.layer_end;
        let step_over = |walk: &Walk<'_>, picks: &[(usize, usize)]| -> (u64, u64) {
            let mut step = (u64::MAX, u64::MAX);
            for (component, resolution) in picks {
                let (sx, sy) = step_of(&walk.grids[*component], *resolution);
                step = (step.0.min(sx), step.1.min(sy));
            }
            step
        };
        let has = |walk: &Walk<'_>, component: usize, resolution: usize| {
            resolution <= walk.grids[component].levels
        };
        match progression.order {
            0 => {
                for layer in 0..layers.min(self.layers) {
                    for resolution in resolutions.clone() {
                        for component in components.clone() {
                            if !has(self, component, resolution) {
                                continue;
                            }
                            let count = {
                                let res = &self.grids[component].res[resolution];
                                res.pw * res.ph
                            };
                            for precinct in 0..count {
                                if !visit(component, resolution, precinct, layer)? {
                                    return Ok(false);
                                }
                            }
                        }
                    }
                }
            }
            1 => {
                for resolution in resolutions.clone() {
                    for layer in 0..layers.min(self.layers) {
                        for component in components.clone() {
                            if !has(self, component, resolution) {
                                continue;
                            }
                            let count = {
                                let res = &self.grids[component].res[resolution];
                                res.pw * res.ph
                            };
                            for precinct in 0..count {
                                if !visit(component, resolution, precinct, layer)? {
                                    return Ok(false);
                                }
                            }
                        }
                    }
                }
            }
            2 => {
                for resolution in resolutions.clone() {
                    let picks: Vec<(usize, usize)> = components
                        .clone()
                        .filter(|component| has(self, *component, resolution))
                        .map(|component| (component, resolution))
                        .collect();
                    if picks.is_empty() {
                        continue;
                    }
                    let step = step_over(self, &picks);
                    let tile = (self.tile.0, self.tile.1);
                    let proceed = self.each_position(step, |walk, x, y| {
                        for (component, resolution) in &picks {
                            let grid = &walk.grids[*component];
                            if let Some(precinct) = precinct_at(grid, tile, *resolution, x, y)
                                && !walk.precinct_layers(
                                    layers,
                                    *component,
                                    *resolution,
                                    precinct,
                                    visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    })?;
                    if !proceed {
                        return Ok(false);
                    }
                }
            }
            3 => {
                let picks: Vec<(usize, usize)> = components
                    .clone()
                    .flat_map(|component| {
                        resolutions
                            .clone()
                            .filter(move |resolution| *resolution <= max_levels)
                            .map(move |resolution| (component, resolution))
                    })
                    .filter(|(component, resolution)| has(self, *component, *resolution))
                    .collect();
                if picks.is_empty() {
                    return Ok(true);
                }
                let step = step_over(self, &picks);
                let tile = (self.tile.0, self.tile.1);
                let proceed = self.each_position(step, |walk, x, y| {
                    for component in components.clone() {
                        for resolution in resolutions.clone() {
                            if !has(walk, component, resolution) {
                                continue;
                            }
                            let grid = &walk.grids[component];
                            if let Some(precinct) = precinct_at(grid, tile, resolution, x, y)
                                && !walk.precinct_layers(
                                    layers, component, resolution, precinct, visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                    }
                    Ok(true)
                })?;
                if !proceed {
                    return Ok(false);
                }
            }
            _ => {
                for component in components.clone() {
                    let picks: Vec<(usize, usize)> = resolutions
                        .clone()
                        .filter(|resolution| has(self, component, *resolution))
                        .map(|resolution| (component, resolution))
                        .collect();
                    if picks.is_empty() {
                        continue;
                    }
                    let step = step_over(self, &picks);
                    let tile = (self.tile.0, self.tile.1);
                    let proceed = self.each_position(step, |walk, x, y| {
                        for resolution in resolutions.clone() {
                            if !has(walk, component, resolution) {
                                continue;
                            }
                            let grid = &walk.grids[component];
                            if let Some(precinct) = precinct_at(grid, tile, resolution, x, y)
                                && !walk.precinct_layers(
                                    layers, component, resolution, precinct, visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    })?;
                    if !proceed {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
}

fn shift_ceil_signed(value: i64, bits: u32) -> u64 {
    ((value + (1i64 << bits) - 1) >> bits) as u64
}

/// What a tile needs from the codestream: which components to decode and how many resolution
/// levels to leave out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wanted<'a> {
    pub(super) components: &'a [bool],
    pub(super) skip: u8,
}

/// Where the tile with index `index` lies on the reference grid.
pub(super) fn tile_area(siz: &super::marker::Siz, index: usize) -> (u32, u32, u32, u32) {
    let across = siz.tiles_across();
    let (column, row) = ((index % across) as u64, (index / across) as u64);
    let x0 = u64::from(siz.tile_x0) + column * u64::from(siz.tile_width);
    let y0 = u64::from(siz.tile_y0) + row * u64::from(siz.tile_height);
    let x1 = (x0 + u64::from(siz.tile_width)).min(u64::from(siz.x1));
    let y1 = (y0 + u64::from(siz.tile_height)).min(u64::from(siz.y1));
    (
        x0.max(u64::from(siz.x0)) as u32,
        y0.max(u64::from(siz.y0)) as u32,
        x1 as u32,
        y1 as u32,
    )
}

impl Precinct {
    fn populate(&mut self, bands: &mut [Band], index: usize) -> Result<()> {
        let too_many = || Error::limit("a JPEG 2000 precinct has too many code-blocks");
        let (px, py) = (index % bands[0].across, index / bands[0].across);
        for band in bands.iter_mut() {
            let (_, _, width, height) = band.chunk(px, py);
            u32::try_from(width as u64 * height as u64).map_err(|_| too_many())?;
            let slot = u32::try_from(band.members.len()).map_err(|_| too_many())?;
            if slot == NONE {
                return Err(too_many());
            }
            band.slots[index] = slot;
            band.members.push(Vec::new());
            self.bands.push(PrecinctBand {
                width,
                height,
                slot: slot as usize,
                inclusion: TagTree::new(width, height),
                zero_planes: TagTree::new(width, height),
            });
        }
        Ok(())
    }
}

fn read_header(
    bits: &mut Bits<'_>,
    bands: &mut [Band],
    precinct: &mut Precinct,
    layer: u32,
    out: &mut Vec<Contribution>,
) -> Option<()> {
    out.clear();
    if bits.bit()? == 0 {
        return Some(());
    }
    for (at, (band, inside)) in bands.iter_mut().zip(precinct.bands.iter_mut()).enumerate() {
        if inside.width > 0 && inside.height > 0 {
            let before = std::mem::take(&mut band.members[inside.slot]);
            let mut after = Vec::with_capacity(before.len());
            let mut next = 0;
            let layout = Layout {
                at,
                layer,
                before: &before,
            };
            let read = read_band(bits, band, inside, &layout, &mut next, &mut after, out);
            after.extend_from_slice(&before[next..]);
            band.members[inside.slot] = after;
            read?;
        }
    }
    Some(())
}

struct Layout<'a> {
    at: usize,
    layer: u32,
    before: &'a [(u32, u32)],
}

fn read_band(
    bits: &mut Bits<'_>,
    band: &mut Band,
    inside: &mut PrecinctBand,
    layout: &Layout<'_>,
    next: &mut usize,
    after: &mut Vec<(u32, u32)>,
    out: &mut Vec<Contribution>,
) -> Option<()> {
    let threshold = layout.layer + 1;
    let width = inside.width as u64;
    let top = inside.inclusion.levels.len() - 1;
    let mut queue = BinaryHeap::new();
    queue.push(Reverse((0u64, 0usize, 0usize, 0usize, 0u32)));
    loop {
        let included = layout.before.get(*next).copied();
        let node_first = queue.peek().map(|Reverse(node)| node.0);
        if let Some((key, index)) = included
            && node_first.is_none_or(|first| u64::from(key) < first)
        {
            #[cfg(test)]
            HEADER_WORK.with(|work| work.set(work.get() + 1));
            *next += 1;
            after.push((key, index));
            if bits.bit()? == 1 {
                read_block(bits, band, layout.at, index as usize, out)?;
            }
            continue;
        }
        let Some(Reverse((first, depth, x, y, low))) = queue.pop() else {
            return Some(());
        };
        #[cfg(test)]
        HEADER_WORK.with(|work| work.set(work.get() + 1));
        let level = top - depth;
        if level == 0 && included.is_some_and(|(key, _)| u64::from(key) == first) {
            continue;
        }
        let (value, low) = inside
            .inclusion
            .settle((level, x, y), low, threshold, bits)?;
        if value >= threshold {
            continue;
        }
        if level > 0 {
            let (across, down) = inside.inclusion.levels[level - 1];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (cx, cy) = (2 * x + dx, 2 * y + dy);
                if cx < across && cy < down {
                    let (left, upper) = ((cx as u64) << (level - 1), (cy as u64) << (level - 1));
                    queue.push(Reverse((upper * width + left, depth + 1, cx, cy, low)));
                }
            }
            continue;
        }
        let mut threshold = 1;
        while !inside.zero_planes.decode(x, y, threshold, bits)? {
            threshold += 1;
            if threshold > MAX_ZERO_PLANES {
                return None;
            }
        }
        let index = u32::try_from(band.blocks.len()).ok()?;
        band.blocks.push(Block::new((threshold - 1) as u8));
        #[cfg(test)]
        INDEXED.with(|total| total.set((total.get().0 + 1, total.get().1)));
        after.push((first as u32, index));
        read_block(bits, band, layout.at, index as usize, out)?;
    }
}

fn read_block(
    bits: &mut Bits<'_>,
    band: &mut Band,
    at: usize,
    index: usize,
    out: &mut Vec<Contribution>,
) -> Option<()> {
    let style = band.style;
    let block = &mut band.blocks[index];
    let mut passes = read_passes(bits)?;
    while bits.bit()? == 1 {
        block.length_bits = block.length_bits.saturating_add(1);
        if u32::from(block.length_bits) > MAX_LENGTH_BITS {
            return None;
        }
    }
    while passes > 0 {
        let limit = style.segment_limit(usize::from(block.segment));
        let room = limit
            .saturating_sub(usize::from(block.segment_passes))
            .max(1);
        let take = (passes as usize).min(room) as u32;
        let width = u32::from(block.length_bits) + floor_log2(take);
        if width > MAX_LENGTH_BITS {
            return None;
        }
        let len = bits.bits(width)?;
        out.push(Contribution {
            band: at,
            block: index,
            segment: block.segment,
            passes: take as u16,
            len,
        });
        block.segment_passes = block.segment_passes.saturating_add(take as u16);
        if usize::from(block.segment_passes) >= limit {
            block.segment = block.segment.saturating_add(1);
            block.segment_passes = 0;
        }
        passes -= take;
    }
    Some(())
}

impl Tile {
    /// Builds the structure of the tile `index` from the tile-parts `parts` of `stream`, and
    /// reads every packet that is there.
    pub(super) fn read(
        stream: &Codestream<'_>,
        index: usize,
        parts: &[&TilePart],
        wanted: Wanted<'_>,
    ) -> Result<Tile> {
        let (params, packed) = stream.tile_params(parts)?;
        let area = tile_area(&stream.siz, index);
        let (mut tile, grids) = Tile::build(stream, &params, area, wanted)?;
        let filled = tile.fill(stream, &params, parts, &packed, &grids);
        #[cfg(test)]
        STATE.with(|peak| peak.set(peak.get().max(tile.state_bytes())));
        filled?;
        for band in tile
            .comps
            .iter_mut()
            .flat_map(|comp| comp.resolutions.iter_mut())
            .flat_map(|resolution| resolution.bands.iter_mut())
        {
            band.pieces.shrink_to_fit();
            band.blocks.shrink_to_fit();
            band.members.iter_mut().for_each(Vec::shrink_to_fit);
            band.members.shrink_to_fit();
        }
        Ok(tile)
    }

    #[cfg(test)]
    fn state_bytes(&self) -> usize {
        self.comps
            .iter()
            .flat_map(|comp| comp.resolutions.iter())
            .map(|resolution| {
                resolution.bands.iter().map(Band::bytes).sum::<usize>() + resolution.bytes()
            })
            .sum()
    }

    fn build(
        stream: &Codestream<'_>,
        params: &TileParams,
        area: (u32, u32, u32, u32),
        wanted: Wanted<'_>,
    ) -> Result<(Tile, Vec<CompGrid>)> {
        let (x0, y0, x1, y1) = area;
        let siz = &stream.siz;
        let mut rects = Vec::with_capacity(siz.components.len());
        for component in &siz.components {
            let (dx, dy) = (u64::from(component.dx), u64::from(component.dy));
            let rect = (
                ceil_div(u64::from(x0), dx),
                ceil_div(u64::from(y0), dy),
                ceil_div(u64::from(x1), dx),
                ceil_div(u64::from(y1), dy),
            );
            rects.push(rect);
        }
        let mut comps = Vec::with_capacity(rects.len());
        let mut grids = Vec::with_capacity(rects.len());
        for (index, component) in siz.components.iter().enumerate() {
            let style = &params.styles[index];
            let quantization = &params.quantizations[index];
            let levels = u32::from(style.levels);
            let (tcx0, tcy0, tcx1, tcy1) = rects[index];
            if u32::from(wanted.skip) > levels && wanted.components[index] {
                return Err(damaged(
                    "a tile has fewer resolution levels than the decode drops",
                ));
            }
            let last = levels.saturating_sub(u32::from(wanted.skip));
            let roi = u32::from(params.roi[index]);
            let mut resolutions = Vec::with_capacity(levels as usize + 1);
            let mut grid = CompGrid {
                dx: u64::from(component.dx),
                dy: u64::from(component.dy),
                levels: levels as usize,
                res: Vec::with_capacity(levels as usize + 1),
            };
            for resolution in 0..=levels {
                let shift = levels - resolution;
                let (rx0, ry0) = (ceil_shift(tcx0, shift), ceil_shift(tcy0, shift));
                let (rx1, ry1) = (ceil_shift(tcx1, shift), ceil_shift(tcy1, shift));
                let (ppx, ppy) = style.precincts[resolution as usize];
                let (ppx, ppy) = (u32::from(ppx), u32::from(ppy));
                if resolution > 0 && (ppx == 0 || ppy == 0) {
                    return Err(damaged("a precinct is too small to hold subbands"));
                }
                let (pw, ph) = if rx1 > rx0 && ry1 > ry0 {
                    (
                        (ceil_shift(rx1, ppx) - (rx0 >> ppx)) as usize,
                        (ceil_shift(ry1, ppy) - (ry0 >> ppy)) as usize,
                    )
                } else {
                    (0, 0)
                };
                grid.res.push(ResGrid {
                    x0: rx0,
                    y0: ry0,
                    ppx,
                    ppy,
                    pw,
                    ph,
                });
                let halve = u32::from(resolution > 0);
                let xcb = u32::from(style.xcb).min(ppx - halve);
                let ycb = u32::from(style.ycb).min(ppy - halve);
                if pw as u64 * ph as u64 > stream.data.len() as u64 {
                    return Err(Error::limit("a JPEG 2000 tile has too many precincts"));
                }
                let orients: &[Orient] = if resolution == 0 {
                    &[Orient::Ll]
                } else {
                    &[Orient::Hl, Orient::Lh, Orient::Hh]
                };
                let mut bands = Vec::with_capacity(orients.len());
                for (at, orient) in orients.iter().enumerate() {
                    let level = if resolution == 0 {
                        levels
                    } else {
                        levels - resolution + 1
                    };
                    let (xo, yo) = match orient {
                        Orient::Ll => (0, 0),
                        Orient::Hl => (1, 0),
                        Orient::Lh => (0, 1),
                        Orient::Hh => (1, 1),
                    };
                    let half = if level == 0 { 0 } else { 1i64 << (level - 1) };
                    let bx0 = shift_ceil_signed(tcx0 as i64 - xo * half, level);
                    let by0 = shift_ceil_signed(tcy0 as i64 - yo * half, level);
                    let bx1 = shift_ceil_signed(tcx1 as i64 - xo * half, level);
                    let by1 = shift_ceil_signed(tcy1 as i64 - yo * half, level);
                    let band_index = if resolution == 0 {
                        0
                    } else {
                        3 * (resolution as usize - 1) + 1 + at
                    };
                    let (exponent, mantissa) = quantization.step(band_index)?;
                    let gain = match orient {
                        Orient::Ll => 0,
                        Orient::Hh => 2,
                        _ => 1,
                    };
                    let planes = (u32::from(quantization.guard) + u32::from(exponent))
                        .saturating_sub(1)
                        + roi;
                    let delta = if style.reversible || quantization.style == 0 {
                        1.0
                    } else {
                        let range = i32::from(component.precision) + gain - i32::from(exponent);
                        (2f64.powi(range) * (1.0 + f64::from(mantissa) / 2048.0)) as f32
                    };
                    let (gx0, gy0) = (bx0 >> xcb, by0 >> ycb);
                    let (gx1, gy1) = if bx1 > bx0 && by1 > by0 {
                        (ceil_shift(bx1, xcb), ceil_shift(by1, ycb))
                    } else {
                        (gx0, gy0)
                    };
                    let (grid_width, grid_height) = ((gx1 - gx0) as usize, (gy1 - gy0) as usize);
                    if grid_width as u64 * grid_height as u64
                        > bx1.saturating_sub(bx0) * by1.saturating_sub(by0)
                    {
                        return Err(Error::limit("a JPEG 2000 tile has too many code-blocks"));
                    }
                    bands.push(Band {
                        orient: *orient,
                        x0: bx0 as u32,
                        y0: by0 as u32,
                        x1: bx1 as u32,
                        y1: by1 as u32,
                        xcb,
                        ycb,
                        grid_x0: gx0 as u32,
                        grid_y0: gy0 as u32,
                        grid_width,
                        blocks: Vec::new(),
                        slots: vec![NONE; pw * ph],
                        members: Vec::new(),
                        bits_x: ppx - u32::from(resolution > 0),
                        bits_y: ppy - u32::from(resolution > 0),
                        first_x: rx0 >> ppx,
                        first_y: ry0 >> ppy,
                        across: pw,
                        pieces: Vec::new(),
                        planes,
                        delta,
                        roi,
                        style: style.style,
                        record: wanted.components[index] && resolution <= last,
                    });
                }
                let mut precincts = Vec::new();
                precincts.resize_with(pw * ph, || None);
                resolutions.push(Resolution { bands, precincts });
            }
            comps.push(TileComp {
                x0: tcx0 as u32,
                y0: tcy0 as u32,
                x1: tcx1 as u32,
                y1: tcy1 as u32,
                levels: style.levels,
                reversible: style.reversible,
                resolutions,
            });
            grids.push(grid);
        }
        let tile = Tile {
            comps,
            x0,
            y0,
            x1,
            y1,
            transform: params.cod.transform,
        };
        Ok((tile, grids))
    }

    fn fill(
        &mut self,
        stream: &Codestream<'_>,
        params: &TileParams,
        parts: &[&TilePart],
        packed: &[Vec<Range<usize>>],
        grids: &[CompGrid],
    ) -> Result<()> {
        let mut headers = Vec::new();
        let mut any_packed = false;
        for (at, part) in parts.iter().enumerate() {
            if let Some(chunk) = stream.ppm_chunks.get(part.sequence) {
                headers.extend_from_slice(&stream.ppm[chunk.clone()]);
                any_packed = true;
            } else if !stream.ppm_chunks.is_empty() {
                any_packed = true;
            }
            for range in &packed[at] {
                headers.extend_from_slice(&stream.data[range.clone()]);
                any_packed = true;
            }
        }
        let mut packets = Packets {
            data: stream.data,
            bodies: parts.iter().map(|part| part.body.clone()).collect(),
            body: 0,
            at: parts.first().map_or(0, |part| part.body.start),
            headers: any_packed.then_some((headers, 0)),
            sop: params.cod.sop,
            eph: params.cod.eph,
        };
        let layers = u32::from(params.cod.layers);
        let default = Progression {
            resolution_start: 0,
            component_start: 0,
            layer_end: layers,
            resolution_end: u32::MAX,
            component_end: usize::MAX,
            order: params.cod.order,
        };
        let progressions = if params.progressions.is_empty() {
            vec![default]
        } else {
            params.progressions.clone()
        };
        let total_precincts: u64 = grids
            .iter()
            .flat_map(|grid| grid.res.iter())
            .map(|res| res.pw as u64 * res.ph as u64)
            .sum();
        let mut scratch = Vec::new();
        let (mut read, mut skipped) = (0u64, 0u64);
        for progression in &progressions {
            let mut walk = Walk {
                grids,
                tile: (
                    u64::from(self.x0),
                    u64::from(self.y0),
                    u64::from(self.x1),
                    u64::from(self.y1),
                ),
                layers,
                positions_left: 4 * total_precincts + 16,
            };
            let mut visit = |component: usize, resolution: usize, precinct: usize, layer: u32| {
                #[cfg(test)]
                PACKET_VISITS.with(|visits| visits.set(visits.get() + 1));
                let at = (component, resolution, precinct);
                match self.packet(&mut packets, &mut scratch, at, layer)? {
                    Flow::Read => {
                        read += 1;
                        Ok(true)
                    }
                    Flow::Skipped => {
                        skipped += 1;
                        Ok(skipped <= read + progressions.len() as u64)
                    }
                    Flow::Stop => Ok(false),
                }
            };
            if !walk.run(progression, &mut visit)? {
                break;
            }
        }
        Ok(())
    }

    fn packet(
        &mut self,
        packets: &mut Packets<'_>,
        scratch: &mut Vec<Contribution>,
        at: (usize, usize, usize),
        layer: u32,
    ) -> Result<Flow> {
        let (component, resolution_at, precinct_at) = at;
        let resolution = &mut self.comps[component].resolutions[resolution_at];
        if resolution.precincts[precinct_at].is_none() {
            resolution.precincts[precinct_at] = Some(Box::new(Precinct {
                layers_seen: 0,
                bands: Vec::new(),
            }));
        }
        let Resolution {
            bands, precincts, ..
        } = resolution;
        let Some(precinct) = precincts[precinct_at].as_mut() else {
            return Ok(Flow::Stop);
        };
        if layer < precinct.layers_seen {
            return Ok(Flow::Skipped);
        }
        precinct.layers_seen = layer + 1;
        let data = packets.data;
        let sop = packets.sop;
        let rest = packets.body_rest();
        if sop && rest.starts_with(&SOP) && rest.len() >= SOP_LENGTH {
            packets.advance(SOP_LENGTH);
        }
        let consumed = {
            let slice: &[u8] = match &packets.headers {
                Some((buffer, at)) => &buffer[*at..],
                None => {
                    let range = packets.body_range();
                    &data[range]
                }
            };
            if slice.is_empty() {
                return Ok(Flow::Stop);
            }
            if slice[0] & 0x80 != 0 && precinct.bands.is_empty() {
                precinct.populate(bands, precinct_at)?;
            }
            let mut bits = Bits::new(slice);
            if read_header(&mut bits, bands, precinct, layer, scratch).is_none() {
                return Ok(Flow::Stop);
            }
            bits.finish()
        };
        match &mut packets.headers {
            Some((buffer, at)) => {
                *at = (*at + consumed).min(buffer.len());
                if packets.eph && buffer[*at..].starts_with(&EPH) {
                    *at += EPH.len();
                }
            }
            None => {
                packets.advance(consumed);
                let eph = packets.eph;
                if eph && packets.body_rest().starts_with(&EPH) {
                    packets.advance(EPH.len());
                }
            }
        }
        for contribution in scratch.iter() {
            let range = packets.body_range();
            let len = (contribution.len as usize).min(range.len());
            let band = &mut bands[contribution.band];
            if band.record {
                let block = &mut band.blocks[contribution.block];
                let continues = len == 0
                    && band
                        .pieces
                        .get(block.last as usize)
                        .is_some_and(|piece| piece.segment == contribution.segment);
                if continues {
                    let piece = &mut band.pieces[block.last as usize];
                    piece.passes = piece.passes.saturating_add(contribution.passes);
                } else {
                    let too_far = || Error::limit("a JPEG 2000 codestream is too long to index");
                    let index = u32::try_from(band.pieces.len()).map_err(|_| too_far())?;
                    if index == NONE {
                        return Err(too_far());
                    }
                    #[cfg(test)]
                    INDEXED.with(|count| count.set((count.get().0, count.get().1 + 1)));
                    band.pieces.push(Piece {
                        start: u32::try_from(range.start).map_err(|_| too_far())?,
                        len: len as u32,
                        next: NONE,
                        passes: contribution.passes,
                        segment: contribution.segment,
                    });
                    if block.first == NONE {
                        block.first = index;
                    } else {
                        band.pieces[block.last as usize].next = index;
                    }
                    block.last = index;
                }
            }
            packets.advance(len);
            if len < contribution.len as usize {
                return Ok(Flow::Stop);
            }
        }
        Ok(Flow::Read)
    }
}
