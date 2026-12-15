//! The rows of one tile, pulled through the wavelet levels of its components, joined by the
//! component transform, shifted to unsigned samples, and written as 8-bit channels.

use super::jp2::Channel;
use super::jp2::Layout;
use super::marker::Siz;
use super::marker::ceil_shift;
use super::tile::Tile;
use super::tile::TileComp;
use super::wavelet::BandReader;
use super::wavelet::Context;
use super::wavelet::Irreversible;
use super::wavelet::Kernel;
use super::wavelet::Reversible;
use super::wavelet::Shape;
use super::wavelet::Source;
use super::wavelet::Synth;

fn build_chain<K: Kernel>(comp: TileComp, last: usize) -> Box<dyn Source<K::S>> {
    let levels = u32::from(comp.levels);
    let (cx0, cy0, cx1, cy1) = (
        u64::from(comp.x0),
        u64::from(comp.y0),
        u64::from(comp.x1),
        u64::from(comp.y1),
    );
    let mut resolutions = comp.resolutions.into_iter();
    let mut first = resolutions.next().into_iter().flat_map(|res| res.bands);
    let mut chain: Box<dyn Source<K::S>> = match first.next() {
        Some(band) => Box::new(BandReader::<K>::new(band)),
        None => return Box::new(Empty),
    };
    for resolution in 1..=last {
        let Some(res) = resolutions.next() else {
            break;
        };
        let shift = levels - resolution as u32;
        let width_at = |shift: u32| (ceil_shift(cx1, shift) - ceil_shift(cx0, shift)) as usize;
        let shape = Shape {
            x0: ceil_shift(cx0, shift) as usize,
            y0: ceil_shift(cy0, shift) as usize,
            width: width_at(shift),
            height: (ceil_shift(cy1, shift) - ceil_shift(cy0, shift)) as usize,
            low_width: width_at(shift + 1),
        };
        let mut bands = res.bands.into_iter();
        let mut next = || -> Box<dyn Source<K::S>> {
            match bands.next() {
                Some(band) => Box::new(BandReader::<K>::new(band)),
                None => Box::new(Empty),
            }
        };
        let triple = [next(), next(), next()];
        chain = Box::new(Synth::<K>::new(shape, chain, triple));
    }
    chain
}

struct Empty;

impl<S: Copy + Default> Source<S> for Empty {
    fn row(&mut self, _context: &mut Context<'_>, out: &mut [S]) {
        out.fill(S::default());
    }

    fn bytes(&self) -> usize {
        0
    }
}

enum Rows {
    Whole(Box<dyn Source<i32>>, Vec<i32>),
    Real(Box<dyn Source<f32>>, Vec<f32>),
}

struct CompStream {
    rows: Rows,
    width: usize,
    height: usize,
    pulled: usize,
    values: Vec<i32>,
    shift: i32,
    max: i32,
    depth: u8,
    step: (usize, usize),
    origin: (usize, usize),
    columns: Option<Vec<u32>>,
}

impl CompStream {
    fn pull(&mut self, context: &mut Context<'_>) {
        match &mut self.rows {
            Rows::Whole(source, row) => source.row(context, row),
            Rows::Real(source, row) => source.row(context, row),
        }
        self.pulled += 1;
    }

    fn settle(&mut self, shift_and_clamp: bool) {
        let (shift, max) = (self.shift, self.max);
        self.values.clear();
        match &self.rows {
            Rows::Whole(_, row) => self.values.extend(row.iter().copied()),
            Rows::Real(_, row) => self
                .values
                .extend(row.iter().map(|value| (value + 0.5).floor() as i32)),
        }
        if shift_and_clamp {
            for value in &mut self.values {
                *value = value.wrapping_add(shift).clamp(0, max);
            }
        }
    }
}

/// The 8-bit rows of one tile.
pub(super) struct TileStream<'a> {
    context: Context<'a>,
    comps: Vec<CompStream>,
    used: Vec<usize>,
    transform: bool,
    layout: Layout,
    indexed: bool,
    width: usize,
    y_origin: usize,
}

fn scale_of(value: i32, depth: u8, indexed: bool) -> u8 {
    if indexed {
        return value.clamp(0, 255) as u8;
    }
    let max = (1u64 << depth.min(63)) - 1;
    let value = u64::try_from(value.max(0)).unwrap_or(0).min(max);
    ((value * 255 * 2 + max) / (2 * max)).min(255) as u8
}

/// What a tile decodes at, apart from the tile itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Output<'l> {
    pub(super) layout: &'l Layout,
    pub(super) indexed: bool,
    pub(super) skip: u32,
}

impl<'a> TileStream<'a> {
    pub(super) fn new(
        data: &'a [u8],
        siz: &Siz,
        tile: Tile,
        wanted: &[bool],
        output: Output<'_>,
    ) -> TileStream<'a> {
        let skip = output.skip;
        let (tx0, ty0, tx1) = (tile.x0, tile.y0, tile.x1);
        let transform = tile.transform;
        let mut comps = Vec::new();
        let mut used = Vec::new();
        for (index, comp) in tile.comps.into_iter().enumerate() {
            if !wanted[index] {
                continue;
            }
            let levels = u32::from(comp.levels);
            let last = levels.saturating_sub(skip) as usize;
            let shift = levels - last as u32;
            let (x0, y0) = (
                ceil_shift(u64::from(comp.x0), shift),
                ceil_shift(u64::from(comp.y0), shift),
            );
            let width = (ceil_shift(u64::from(comp.x1), shift) - x0) as usize;
            let height = (ceil_shift(u64::from(comp.y1), shift) - y0) as usize;
            let precision = siz.components[index].precision;
            let reversible = comp.reversible;
            let rows = if reversible {
                Rows::Whole(build_chain::<Reversible>(comp, last), vec![0; width])
            } else {
                Rows::Real(build_chain::<Irreversible>(comp, last), vec![0.0; width])
            };
            let step = (
                siz.components[index].dx as usize,
                siz.components[index].dy as usize,
            );
            comps.push(CompStream {
                rows,
                width,
                height,
                pulled: 0,
                values: Vec::new(),
                shift: 1 << (precision - 1),
                max: ((1u64 << precision) - 1) as i32,
                depth: precision,
                step,
                origin: (x0 as usize, y0 as usize),
                columns: None,
            });
            used.push(index);
        }
        let x_origin = ceil_shift(u64::from(tx0), skip) as usize;
        let y_origin = ceil_shift(u64::from(ty0), skip) as usize;
        let width = (ceil_shift(u64::from(tx1), skip) as usize).saturating_sub(x_origin);
        for comp in &mut comps {
            if comp.width == width && comp.step == (1, 1) {
                continue;
            }
            let columns = (0..width)
                .map(|x| {
                    let at = (x_origin + x) / comp.step.0;
                    at.saturating_sub(comp.origin.0)
                        .min(comp.width.saturating_sub(1)) as u32
                })
                .collect();
            comp.columns = Some(columns);
        }
        TileStream {
            context: Context::new(data),
            comps,
            used,
            transform,
            layout: output.layout.clone(),
            indexed: output.indexed,
            width,
            y_origin,
        }
    }

    /// How many bytes the stream holds.
    pub(super) fn bytes(&self) -> usize {
        self.context.bytes()
            + self
                .comps
                .iter()
                .map(|comp| {
                    comp.values.capacity() * 4
                        + match &comp.rows {
                            Rows::Whole(source, row) => source.bytes() + row.capacity() * 4,
                            Rows::Real(source, row) => source.bytes() + row.capacity() * 4,
                        }
                })
                .sum::<usize>()
    }

    fn component_of(&self, index: usize) -> Option<usize> {
        self.used.iter().position(|used| *used == index)
    }

    fn row_of(comp: &CompStream, y_origin: usize, y: usize) -> usize {
        let at = (y_origin + y) / comp.step.1;
        at.saturating_sub(comp.origin.1)
            .min(comp.height.saturating_sub(1))
    }

    fn bring_up(&mut self, y: usize) {
        let y_origin = self.y_origin;
        let joined = self.transform
            && self.used.len() >= 3
            && self.used[..3] == [0, 1, 2]
            && self.comps[..3].iter().all(|comp| {
                comp.width == self.comps[0].width
                    && comp.height == self.comps[0].height
                    && comp.step == (1, 1)
            })
            && matches!(
                (
                    &self.comps[0].rows,
                    &self.comps[1].rows,
                    &self.comps[2].rows
                ),
                (Rows::Whole(..), Rows::Whole(..), Rows::Whole(..))
                    | (Rows::Real(..), Rows::Real(..), Rows::Real(..))
            );
        for at in 0..self.comps.len() {
            let wanted = Self::row_of(&self.comps[at], y_origin, y);
            let comp = &mut self.comps[at];
            let mut fresh = false;
            while comp.pulled <= wanted {
                comp.pull(&mut self.context);
                fresh = true;
            }
            if fresh {
                comp.settle(!(joined && at < 3));
            }
        }
        if joined {
            let (head, rest) = self.comps.split_at_mut(1);
            let (second, third) = rest.split_at_mut(1);
            let (first, second, third) = (&mut head[0], &mut second[0], &mut third[0]);
            match (&first.rows, &second.rows, &third.rows) {
                (Rows::Whole(_, a), Rows::Whole(_, b), Rows::Whole(_, c)) => {
                    for x in 0..first.width {
                        let green = a[x].wrapping_sub(c[x].wrapping_add(b[x]) >> 2);
                        let red = c[x].wrapping_add(green);
                        let blue = b[x].wrapping_add(green);
                        first.values[x] = red;
                        second.values[x] = green;
                        third.values[x] = blue;
                    }
                }
                (Rows::Real(_, a), Rows::Real(_, b), Rows::Real(_, c)) => {
                    for x in 0..first.width {
                        let red = a[x] + 1.402 * c[x];
                        let green = a[x] - 0.344_13 * b[x] - 0.714_14 * c[x];
                        let blue = a[x] + 1.772 * b[x];
                        first.values[x] = (red + 0.5).floor() as i32;
                        second.values[x] = (green + 0.5).floor() as i32;
                        third.values[x] = (blue + 0.5).floor() as i32;
                    }
                }
                _ => {}
            }
            for comp in [first, second, third] {
                let (shift, max) = (comp.shift, comp.max);
                for value in &mut comp.values {
                    *value = value.wrapping_add(shift).clamp(0, max);
                }
            }
        }
    }

    /// Writes row `y` of the tile into `out`, as interleaved 8-bit channels.
    pub(super) fn write_row(&mut self, y: usize, out: &mut [u8]) {
        self.bring_up(y);
        let channels = self.layout.colors.len();
        for (at, channel) in self.layout.colors.iter().enumerate() {
            let component = match channel {
                Channel::Component(component) | Channel::Column { component, .. } => *component,
            };
            let Some(index) = self.component_of(component) else {
                continue;
            };
            let comp = &self.comps[index];
            for x in 0..self.width {
                let source = comp
                    .columns
                    .as_ref()
                    .map_or(x, |columns| columns[x] as usize);
                let value = comp.values.get(source).copied().unwrap_or(0);
                out[x * channels + at] =
                    channel_byte(&self.layout, channel, value, comp.depth, self.indexed);
            }
        }
        if self.layout.ycc && channels == 3 {
            out.as_chunks_mut::<3>().0.iter_mut().for_each(ycc_to_rgb);
        }
    }
}

fn channel_byte(layout: &Layout, channel: &Channel, value: i32, depth: u8, indexed: bool) -> u8 {
    match (channel, &layout.palette) {
        (Channel::Column { column, .. }, Some(palette)) => {
            let table = &palette.columns[*column];
            let entry = table
                .get(usize::try_from(value.max(0)).unwrap_or(0))
                .or(table.last())
                .copied()
                .unwrap_or(0);
            scale_of(
                entry.min(i32::MAX as u32) as i32,
                palette.depths[*column],
                false,
            )
        }
        _ => scale_of(value, depth, indexed),
    }
}

fn ycc_to_rgb(pixel: &mut [u8; 3]) {
    let (luma, blue, red) = (
        f32::from(pixel[0]),
        f32::from(pixel[1]) - 128.0,
        f32::from(pixel[2]) - 128.0,
    );
    let convert = |value: f32| (value + 0.5).clamp(0.0, 255.0) as u8;
    pixel[0] = convert(luma + 1.402 * red);
    pixel[1] = convert(luma - 0.344_13 * blue - 0.714_14 * red);
    pixel[2] = convert(luma + 1.772 * blue);
}

/// The pixel a tile without any data decodes to, which is the middle of every channel.
pub(super) fn blank_pixel(siz: &Siz, output: Output<'_>) -> Vec<u8> {
    let layout = output.layout;
    let mut pixel: Vec<u8> = layout
        .colors
        .iter()
        .map(|channel| {
            let component = match channel {
                Channel::Component(component) | Channel::Column { component, .. } => *component,
            };
            let depth = siz.components[component].precision;
            channel_byte(layout, channel, 1 << (depth - 1), depth, output.indexed)
        })
        .collect();
    if let (true, Ok(triple)) = (layout.ycc, <&mut [u8; 3]>::try_from(pixel.as_mut_slice())) {
        ycc_to_rgb(triple);
    }
    pixel
}
