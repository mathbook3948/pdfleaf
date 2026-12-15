//! The inverse wavelet transform, done a strip of rows at a time, and the readers that turn the
//! code-blocks of a subband into the rows it feeds the transform.
//!
//! A resolution level pulls the rows of the level below and of its three subbands one by one,
//! joins them into rows of its own width, and lifts them vertically over a strip of rows with a
//! margin on each side that the next strip takes over. So only a strip of every level is held,
//! with the rows of the code-blocks that one row of code-blocks decodes to.

use super::t1::Job;
use super::t1::Segment;
use super::t1::Tier1;
use super::tile::Band;

const STRIP: usize = 64;

/// The working memory the readers of one tile share.
#[derive(Debug)]
pub(super) struct Context<'a> {
    pub(super) data: &'a [u8],
    pub(super) tier1: Tier1,
    gathered: Vec<u8>,
    segments: Vec<Segment>,
}

impl<'a> Context<'a> {
    pub(super) fn new(data: &'a [u8]) -> Context<'a> {
        Context {
            data,
            tier1: Tier1::new(),
            gathered: Vec::new(),
            segments: Vec::new(),
        }
    }

    pub(super) fn bytes(&self) -> usize {
        self.tier1.bytes() + self.gathered.capacity() + self.segments.capacity() * 24
    }
}

/// Something that gives the rows of a band of samples one after the other.
pub(super) trait Source<S> {
    /// Writes the next row into `out`, which has the width of the rows.
    fn row(&mut self, context: &mut Context<'_>, out: &mut [S]);

    /// How many bytes the source holds apart from the code-blocks.
    fn bytes(&self) -> usize;
}

/// A lifting kernel and the type of sample it works on.
pub(super) trait Kernel: 'static {
    type S: Copy + Default + std::fmt::Debug + 'static;

    const MARGIN: usize;

    /// Lifts the `rows` of `width` samples in place, the first of which has the parity `parity`
    /// on the grid, so that the rows at least `MARGIN` from either end come out right.
    fn lift(rows: &mut [Self::S], width: usize, parity: usize);

    /// The sample that stands alone at a place with the given parity.
    fn single(value: Self::S, odd: bool) -> Self::S;

    /// A coefficient of doubled magnitude `magnitude` and sign `negative`.
    fn dequantize(magnitude: u32, negative: bool, delta: f32) -> Self::S;
}

fn lift_step<T: Copy>(
    rows: &mut [T],
    width: usize,
    parity: usize,
    target: usize,
    update: impl Fn(T, T, T) -> T,
) {
    let count = rows.len() / width.max(1);
    for at in 1..count.saturating_sub(1) {
        if (at + parity) & 1 != target {
            continue;
        }
        let (before, rest) = rows.split_at_mut(at * width);
        let (current, after) = rest.split_at_mut(width);
        let previous = &before[(at - 1) * width..];
        let next = &after[..width];
        for x in 0..width {
            current[x] = update(current[x], previous[x], next[x]);
        }
    }
}

/// The reversible 5/3 transform on integers.
#[derive(Debug)]
pub(super) struct Reversible;

impl Kernel for Reversible {
    type S = i32;

    const MARGIN: usize = 2;

    fn lift(rows: &mut [i32], width: usize, parity: usize) {
        lift_step(rows, width, parity, 0, |current, previous, next| {
            current.wrapping_sub(previous.wrapping_add(next).wrapping_add(2) >> 2)
        });
        lift_step(rows, width, parity, 1, |current, previous, next| {
            current.wrapping_add(previous.wrapping_add(next) >> 1)
        });
    }

    fn single(value: i32, odd: bool) -> i32 {
        if odd { value / 2 } else { value }
    }

    fn dequantize(magnitude: u32, negative: bool, _delta: f32) -> i32 {
        let value = (magnitude >> 1) as i32;
        if negative { -value } else { value }
    }
}

const ALPHA: f32 = -1.586_134_3;
const BETA: f32 = -0.052_980_117;
const GAMMA: f32 = 0.882_911_1;
const DELTA: f32 = 0.443_506_85;
const K: f32 = 1.230_174_1;

/// The irreversible 9/7 transform on floating point samples.
#[derive(Debug)]
pub(super) struct Irreversible;

impl Kernel for Irreversible {
    type S = f32;

    const MARGIN: usize = 4;

    fn lift(rows: &mut [f32], width: usize, parity: usize) {
        let count = rows.len() / width.max(1);
        for at in 0..count {
            let scale = if (at + parity) & 1 == 0 { K } else { 1.0 / K };
            rows[at * width..(at + 1) * width]
                .iter_mut()
                .for_each(|sample| *sample *= scale);
        }
        lift_step(rows, width, parity, 0, |c, p, n| c - DELTA * (p + n));
        lift_step(rows, width, parity, 1, |c, p, n| c - GAMMA * (p + n));
        lift_step(rows, width, parity, 0, |c, p, n| c - BETA * (p + n));
        lift_step(rows, width, parity, 1, |c, p, n| c - ALPHA * (p + n));
    }

    fn single(value: f32, odd: bool) -> f32 {
        if odd { value * 0.5 } else { value }
    }

    fn dequantize(magnitude: u32, negative: bool, delta: f32) -> f32 {
        let value = magnitude as f32 * 0.5 * delta;
        if negative { -value } else { value }
    }
}

fn reflect(index: isize, count: usize) -> usize {
    if count <= 1 {
        return 0;
    }
    let period = 2 * (count as isize - 1);
    let folded = index.rem_euclid(period);
    if folded >= count as isize {
        (period - folded) as usize
    } else {
        folded as usize
    }
}

fn join_row<K: Kernel>(
    low: &[K::S],
    high: &[K::S],
    parity: usize,
    padded: &mut Vec<K::S>,
    out: &mut [K::S],
) {
    let count = low.len() + high.len();
    match count {
        0 => return,
        1 => {
            out[0] = if parity == 0 {
                low[0]
            } else {
                K::single(high[0], true)
            };
            return;
        }
        _ => {}
    }
    let margin = K::MARGIN;
    padded.clear();
    padded.resize(count + 2 * margin, K::S::default());
    let (mut next_low, mut next_high) = (low.iter(), high.iter());
    for at in 0..count {
        let source = if (at + parity) & 1 == 0 {
            next_low.next()
        } else {
            next_high.next()
        };
        padded[margin + at] = source.copied().unwrap_or_default();
    }
    for step in 1..=margin {
        padded[margin - step] = padded[margin + reflect(-(step as isize), count)];
        padded[margin + count - 1 + step] =
            padded[margin + reflect((count - 1 + step) as isize, count)];
    }
    K::lift(padded, 1, parity);
    out.copy_from_slice(&padded[margin..margin + count]);
}

/// Reads the code-blocks of one subband, a row of code-blocks at a time.
pub(super) struct BandReader<K: Kernel> {
    band: Band,
    strip: Vec<K::S>,
    strip_start: usize,
    strip_rows: usize,
    next: usize,
}

impl<K: Kernel> BandReader<K> {
    pub(super) fn new(band: Band) -> BandReader<K> {
        BandReader {
            band,
            strip: Vec::new(),
            strip_start: 0,
            strip_rows: 0,
            next: 0,
        }
    }

    fn load_strip(&mut self, context: &mut Context<'_>) {
        let band = &self.band;
        let (width, y0) = (band.width(), band.y0 as usize);
        let cell_row = ((y0 + self.next) >> band.ycb) as u32;
        let top = (cell_row << band.ycb).max(band.y0);
        let bottom = ((cell_row + 1) << band.ycb).min(band.y1);
        self.strip_start = (top - band.y0) as usize;
        self.strip_rows = (bottom - top) as usize;
        self.strip.clear();
        self.strip.resize(self.strip_rows * width, K::S::default());
        let grid_y = (cell_row - band.grid_y0) as usize;
        for grid_x in 0..band.grid_width {
            let Some((block, _)) = band
                .block(grid_x, grid_y)
                .filter(|(block, _)| block.has_data())
            else {
                continue;
            };
            let cell_x = band.grid_x0 + grid_x as u32;
            let left = (cell_x << band.xcb).max(band.x0);
            let right = ((cell_x + 1) << band.xcb).min(band.x1);
            let planes = (band.planes).saturating_sub(block.zero_planes());
            if planes == 0 {
                continue;
            }
            context.gathered.clear();
            context.segments.clear();
            let mut current = None;
            for piece in band.pieces_of(block) {
                let start = piece.start as usize;
                let range = start..start + piece.len as usize;
                let Some(bytes) = context.data.get(range) else {
                    continue;
                };
                if current != Some(piece.segment) {
                    context.segments.push(Segment {
                        passes: 0,
                        start: context.gathered.len(),
                        end: context.gathered.len(),
                    });
                    current = Some(piece.segment);
                }
                context.gathered.extend_from_slice(bytes);
                if let Some(segment) = context.segments.last_mut() {
                    segment.passes += usize::from(piece.passes);
                    segment.end = context.gathered.len();
                }
            }
            let (block_width, block_height) = ((right - left) as usize, (bottom - top) as usize);
            let job = Job {
                width: block_width,
                height: block_height,
                orient: band.orient,
                style: band.style,
                planes: planes.min(31),
            };
            context
                .tier1
                .decode(&job, &context.gathered, &context.segments);
            let offset = (left - band.x0) as usize;
            for y in 0..block_height {
                let row = &mut self.strip[y * width + offset..y * width + offset + block_width];
                for (x, slot) in row.iter_mut().enumerate() {
                    let (magnitude, negative) = context.tier1.coefficient(x, y);
                    let magnitude = if band.roi > 0 && magnitude >= 2u32 << band.roi.min(30) {
                        magnitude >> band.roi.min(31)
                    } else {
                        magnitude
                    };
                    *slot = K::dequantize(magnitude, negative, band.delta);
                }
            }
        }
    }
}

impl<K: Kernel> Source<K::S> for BandReader<K> {
    fn row(&mut self, context: &mut Context<'_>, out: &mut [K::S]) {
        let width = self.band.width();
        if width == 0 || self.band.height() == 0 || out.len() != width {
            out.fill(K::S::default());
            return;
        }
        if self.next >= self.strip_start + self.strip_rows {
            self.load_strip(context);
        }
        let at = self.next - self.strip_start;
        out.copy_from_slice(&self.strip[at * width..(at + 1) * width]);
        self.next = (self.next + 1).min(self.band.height());
    }

    fn bytes(&self) -> usize {
        self.strip.capacity() * std::mem::size_of::<K::S>() + self.band.bytes()
    }
}

/// One resolution level, made from the level below and the three subbands that join it.
pub(super) struct Synth<K: Kernel> {
    below: Box<dyn Source<K::S>>,
    bands: [Box<dyn Source<K::S>>; 3],
    x_parity: usize,
    y0: usize,
    width: usize,
    height: usize,
    window: Vec<K::S>,
    low: Vec<K::S>,
    high: Vec<K::S>,
    padded: Vec<K::S>,
    tail: Vec<K::S>,
    fetched: usize,
    emitted: usize,
    chunk_start: usize,
    chunk_end: usize,
}

/// The shape of a resolution level.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub(super) x0: usize,
    pub(super) y0: usize,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) low_width: usize,
}

impl<K: Kernel> Synth<K> {
    pub(super) fn new(
        shape: Shape,
        below: Box<dyn Source<K::S>>,
        bands: [Box<dyn Source<K::S>>; 3],
    ) -> Synth<K> {
        Synth {
            below,
            bands,
            x_parity: shape.x0 & 1,
            y0: shape.y0,
            width: shape.width,
            height: shape.height,
            window: Vec::new(),
            low: vec![K::S::default(); shape.low_width],
            high: vec![K::S::default(); shape.width - shape.low_width],
            padded: Vec::new(),
            tail: Vec::new(),
            fetched: 0,
            emitted: 0,
            chunk_start: 0,
            chunk_end: 0,
        }
    }

    fn fetch(&mut self, context: &mut Context<'_>, window_row: usize) {
        let odd = (self.y0 + self.fetched) & 1 == 1;
        if odd {
            self.bands[1].row(context, &mut self.low);
            self.bands[2].row(context, &mut self.high);
        } else {
            self.below.row(context, &mut self.low);
            self.bands[0].row(context, &mut self.high);
        }
        let width = self.width;
        let out = &mut self.window[window_row * width..(window_row + 1) * width];
        join_row::<K>(&self.low, &self.high, self.x_parity, &mut self.padded, out);
    }

    fn compute_chunk(&mut self, context: &mut Context<'_>) {
        let (width, height, margin) = (self.width, self.height, K::MARGIN);
        let start = self.emitted;
        let end = (start + STRIP).min(height);
        if self.window.is_empty() {
            self.window = vec![K::S::default(); (STRIP + 2 * margin) * width];
        }
        if height == 1 {
            self.fetch(context, margin);
            self.fetched = 1;
            let at = margin * width;
            if (self.y0 & 1) == 1 {
                for sample in &mut self.window[at..at + width] {
                    *sample = K::single(*sample, true);
                }
            }
            self.chunk_start = 0;
            self.chunk_end = 1;
            return;
        }
        if start > 0 {
            self.window[..2 * margin * width].copy_from_slice(&self.tail);
        }
        let want = (end + margin).min(height);
        while self.fetched < want {
            let window_row = self.fetched + margin - start;
            self.fetch(context, window_row);
            self.fetched += 1;
        }
        let copy_row = |window: &mut Vec<K::S>, from: usize, to: usize| {
            window.copy_within(from * width..(from + 1) * width, to * width);
        };
        if start == 0 {
            for step in 1..=margin {
                let source = reflect(-(step as isize), height);
                copy_row(&mut self.window, source + margin, margin - step);
            }
        }
        for relative in height..end + margin {
            let source = reflect(relative as isize, height);
            copy_row(
                &mut self.window,
                source + margin - start,
                relative + margin - start,
            );
        }
        let rows = end - start + 2 * margin;
        self.tail.clear();
        if end < height {
            let from = (end - start) * width;
            self.tail
                .extend_from_slice(&self.window[from..from + 2 * margin * width]);
        }
        K::lift(
            &mut self.window[..rows * width],
            width,
            (self.y0 + start) & 1,
        );
        self.chunk_start = start;
        self.chunk_end = end;
    }
}

impl<K: Kernel> Source<K::S> for Synth<K> {
    fn row(&mut self, context: &mut Context<'_>, out: &mut [K::S]) {
        if self.emitted >= self.height || out.len() != self.width {
            out.fill(K::S::default());
            return;
        }
        if self.emitted == self.chunk_end {
            self.compute_chunk(context);
        }
        let at = self.emitted - self.chunk_start + K::MARGIN;
        out.copy_from_slice(&self.window[at * self.width..(at + 1) * self.width]);
        self.emitted += 1;
    }

    fn bytes(&self) -> usize {
        let size = std::mem::size_of::<K::S>();
        (self.window.capacity()
            + self.low.capacity()
            + self.high.capacity()
            + self.padded.capacity()
            + self.tail.capacity())
            * size
            + self.below.bytes()
            + self.bands.iter().map(|band| band.bytes()).sum::<usize>()
    }
}
