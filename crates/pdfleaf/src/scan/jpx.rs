//! The samples of a JPXDecode image, decoded at the smallest resolution the recognizer can use
//! and then read like any other raster.
//!
//! A JPEG 2000 codestream holds its image as wavelet resolution levels, and the decoder can leave
//! the finest levels out, which halves each side of the picture for every level left out. The
//! decoder is written for this crate and holds a strip of every wavelet level instead of the
//! image: tile by tile, it reads every packet header first, which leaves the compressed bytes of
//! each code-block as ranges of the input, and then pulls rows through the levels, decoding a row
//! of code-blocks only when its rows are asked for. The `/Decode` array and the `/SMaskInData`
//! entry are not read, and a colour space the dictionary gives replaces the one the codestream
//! names.

mod jp2;
mod marker;
mod stream;
mod t1;
mod tile;
mod wavelet;

use self::jp2::Layout;
use self::marker::Codestream;
use self::marker::TilePart;
use self::marker::ceil_shift;
use self::stream::Output;
use self::stream::TileStream;
use self::tile::Tile;
use self::tile::Wanted;
use crate::error::Error;
use crate::error::Result;
use crate::scan::RowSink;
use crate::scan::raster;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::raster::Header;
use crate::work;
use std::collections::HashMap;

const WORKING_DPI: u32 = 300;
const MAX_COMPONENTS: usize = 5;
const MAX_PRECISION: u8 = 30;
const MAX_SAMPLES: u64 = raster::MAX_PIXELS;
const SIZ_MARKER: [u8; 4] = [0xFF, 0x4F, 0xFF, 0x51];
const COMPONENT_COUNT_AT: usize = 40;
const CODESTREAM_BOX: &[u8; 4] = b"jp2c";
const FILE_SIGNATURE: [u8; 8] = [0, 0, 0, 12, b'j', b'P', b' ', b' '];

fn codestreams(data: &[u8]) -> Vec<&[u8]> {
    if !data.starts_with(&FILE_SIGNATURE) {
        return vec![data];
    }
    jp2::boxes(data)
        .into_iter()
        .filter_map(|(kind, body)| (&kind == CODESTREAM_BOX).then_some(body))
        .collect()
}

fn component_count(data: &[u8]) -> Option<usize> {
    codestreams(data)
        .into_iter()
        .filter(|codestream| codestream.starts_with(&SIZ_MARKER))
        .filter_map(|codestream| codestream.get(COMPONENT_COUNT_AT..COMPONENT_COUNT_AT + 2))
        .map(|count| usize::from(u16::from_be_bytes([count[0], count[1]])))
        .max()
}

fn levels_to_skip(dpi: u32) -> u32 {
    (dpi / WORKING_DPI).checked_ilog2().unwrap_or(0)
}

fn base_of(channels: u8) -> Result<Base> {
    match channels {
        1 => Ok(Base::Gray),
        3 => Ok(Base::Rgb),
        4 => Ok(Base::Cmyk),
        _ => Err(Error::unsupported(
            "a JPEG 2000 image has a color layout that is not read",
        )),
    }
}

/// A JPEG 2000 image ready to decode, with the size it decodes to.
pub(crate) struct Plan<'a> {
    stream: Codestream<'a>,
    layout: Layout,
    rows: Header,
    pub(crate) width: usize,
    pub(crate) height: usize,
    components: usize,
    skip: u32,
    wanted: Vec<bool>,
    indexed: bool,
}

impl Plan<'_> {
    /// How many samples decoding the image produces.
    pub(crate) fn samples(&self) -> u64 {
        (self.width * self.height) as u64 * self.components as u64
    }
}

fn reduced(extent: u32, origin: u32, skip: u32) -> usize {
    (ceil_shift(u64::from(extent), skip) - ceil_shift(u64::from(origin), skip)) as usize
}

fn first_codestream(data: &[u8]) -> Option<&[u8]> {
    codestreams(data)
        .into_iter()
        .find(|codestream| codestream.starts_with(&SIZ_MARKER))
}

fn header_box(data: &[u8]) -> Option<&[u8]> {
    if !data.starts_with(&FILE_SIGNATURE) {
        return None;
    }
    jp2::boxes(data)
        .into_iter()
        .find_map(|(kind, body)| (&kind == b"jp2h").then_some(body))
}

/// Reads the header of `data`, a JPEG 2000 image the dictionary `header` describes, and picks the
/// resolution it decodes at.
///
/// The image must have the size the dictionary gives and no more components than a CMYK image
/// with an alpha channel. A picture whose `dpi` is at least twice the working resolution of the
/// recognizer is decoded with the finest levels left out while it stays at or above that
/// resolution. An image the dictionary gives an indexed color space keeps its sample values as
/// indices, and one that gives no color space takes the one of the codestream.
pub(crate) fn plan<'a>(header: &Header, data: &'a [u8], dpi: u32) -> Result<Plan<'a>> {
    work::add(data.len());
    let indexed = matches!(header.colors, Colors::Indexed { .. });
    if matches!(header.colors, Colors::Mask) {
        return Err(Error::unsupported("a JPEG 2000 image is a stencil mask"));
    }
    let components = component_count(data)
        .ok_or_else(|| Error::damaged("a JPEG 2000 image has no readable size marker"))?;
    if !(1..=MAX_COMPONENTS).contains(&components) {
        return Err(Error::limit(
            "a JPEG 2000 image has more components than a color and an alpha channel",
        ));
    }
    let codestream = first_codestream(data)
        .ok_or_else(|| Error::damaged("a JPEG 2000 image has no readable size marker"))?;
    let siz = Codestream::read_siz(codestream)?;
    if (siz.width() as usize, siz.height() as usize) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JPEG 2000 image has another size than its dictionary",
        ));
    }
    let wanted_skip = levels_to_skip(dpi);
    let cap = |skip: u32| {
        let (width, height) = (reduced(siz.x1, siz.x0, skip), reduced(siz.y1, siz.y0, skip));
        (width * height) as u64 * components as u64
    };
    if cap(wanted_skip) > MAX_SAMPLES {
        return Err(Error::limit(
            "a JPEG 2000 image decodes to too many samples",
        ));
    }
    if siz
        .components
        .iter()
        .any(|component| component.precision > MAX_PRECISION)
    {
        return Err(Error::unsupported(
            "a JPEG 2000 image has samples of more than 30 bits",
        ));
    }
    let stream = Codestream::read(codestream)?;
    let layout = Layout::read(header_box(data), &siz.components, !indexed);
    let base = base_of(layout.colors.len() as u8)?;
    let colors = match &header.colors {
        Colors::Codestream => Colors::Plain(base),
        Colors::Plain(own) if *own == base => header.colors.clone(),
        Colors::Indexed { .. } if base == Base::Gray => header.colors.clone(),
        _ => {
            return Err(Error::damaged(
                "a JPEG 2000 image holds another number of components than its color space",
            ));
        }
    };
    let mut wanted = vec![false; siz.components.len()];
    for channel in &layout.colors {
        match channel {
            jp2::Channel::Component(component) | jp2::Channel::Column { component, .. } => {
                wanted[*component] = true;
            }
        }
    }
    if wanted.len() >= 3 && wanted[..3].iter().any(|wanted| *wanted) {
        wanted[..3].fill(true);
    }
    let mut skip = wanted_skip;
    for (index, component) in wanted.iter().enumerate() {
        if *component {
            let levels = stream.params.first_levels(index).map(u32::from);
            skip = skip.min(levels.ok_or_else(|| {
                Error::damaged("a JPEG 2000 image has no coding style for a component")
            })?);
        }
    }
    if cap(skip) > MAX_SAMPLES {
        return Err(Error::limit(
            "a JPEG 2000 image decodes to too many samples",
        ));
    }
    let (width, height) = (reduced(siz.x1, siz.x0, skip), reduced(siz.y1, siz.y0, skip));
    Ok(Plan {
        rows: Header {
            width,
            height: 1,
            bits: 8,
            colors,
            decode: None,
        },
        stream,
        layout,
        width,
        height,
        components,
        skip,
        wanted,
        indexed,
    })
}

/// Decodes the image `plan` describes and hands every row to `sink` as 8-bit gray.
///
/// Sample values are scaled to 8 bits, except for the indices of an indexed color space, and an
/// alpha channel is dropped.
pub(crate) fn feed(plan: &Plan<'_>, sink: &mut impl RowSink) -> Result<()> {
    rows(plan, |row| raster::feed(&plan.rows, row, sink))
}

fn rows(plan: &Plan<'_>, mut emit: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let channels = plan.layout.colors.len();
    let stream = &plan.stream;
    let siz = &stream.siz;
    work::add(plan.width * plan.height * channels);
    let mut by_tile: HashMap<usize, Vec<&TilePart>> = HashMap::new();
    for part in &stream.parts {
        by_tile.entry(part.tile).or_default().push(part);
    }
    let output = Output {
        layout: &plan.layout,
        indexed: plan.indexed,
        skip: plan.skip,
    };
    let origin = (
        ceil_shift(u64::from(siz.x0), plan.skip) as usize,
        ceil_shift(u64::from(siz.y0), plan.skip) as usize,
    );
    let blank = stream::blank_pixel(siz, output);
    let mut row = vec![0u8; plan.width * channels];
    let across = siz.tiles_across();
    for tile_row in 0..siz.tiles_down() {
        let (_, top, _, bottom) = tile::tile_area(siz, tile_row * across);
        let mut streams = Vec::with_capacity(across);
        for column in 0..across {
            let index = tile_row * across + column;
            let (left, _, right, _) = tile::tile_area(siz, index);
            let x0 = ceil_shift(u64::from(left), plan.skip) as usize - origin.0;
            let x1 = ceil_shift(u64::from(right), plan.skip) as usize - origin.0;
            let tile_stream = match by_tile.get(&index) {
                Some(parts) => {
                    let wanted = Wanted {
                        components: &plan.wanted,
                        skip: plan.skip as u8,
                    };
                    let tile = Tile::read(stream, index, parts, wanted)?;
                    Some(TileStream::new(
                        stream.data,
                        siz,
                        tile,
                        &plan.wanted,
                        output,
                    ))
                }
                None => None,
            };
            streams.push((x0, x1, tile_stream));
        }
        let first = ceil_shift(u64::from(top), plan.skip) as usize - origin.1;
        let last = ceil_shift(u64::from(bottom), plan.skip) as usize - origin.1;
        for y in 0..last - first {
            for (x0, x1, tile_stream) in &mut streams {
                let part = &mut row[*x0 * channels..*x1 * channels];
                match tile_stream {
                    Some(tile_stream) => tile_stream.write_row(y, part),
                    None => part
                        .chunks_exact_mut(channels)
                        .for_each(|pixel| pixel.copy_from_slice(&blank)),
                }
            }
            work::held(|| {
                row.capacity()
                    + streams
                        .iter()
                        .filter_map(|(_, _, stream)| stream.as_ref())
                        .map(TileStream::bytes)
                        .sum::<usize>()
            });
            emit(&row)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "jpx.test.rs"]
mod tests;

#[cfg(test)]
#[path = "jpx/oracle.test.rs"]
mod oracle;

#[cfg(test)]
#[path = "jpx/hostile.test.rs"]
mod hostile;

#[cfg(test)]
#[path = "jpx/memory.test.rs"]
mod memory;
