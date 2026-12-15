//! The marker segments of a JPEG 2000 codestream: the main header, the coding parameters a tile
//! takes from it and from its own header, and the index of the tile-parts.

use super::t1::Style;
use crate::error::Error;
use crate::error::Result;

pub(super) const SOC: u8 = 0x4F;
pub(super) const SIZ: u8 = 0x51;
const COD: u8 = 0x52;
const COC: u8 = 0x53;
const RGN: u8 = 0x5E;
const QCD: u8 = 0x5C;
const QCC: u8 = 0x5D;
const POC: u8 = 0x5F;
const PPM: u8 = 0x60;
const PPT: u8 = 0x61;
const SOT: u8 = 0x90;
const SOD: u8 = 0x93;
const EOC: u8 = 0xD9;

const MAX_TILES: u64 = 65_535;
const MAX_COMPONENTS: usize = 16_384;
const MAX_LEVELS: u8 = 32;
const MAX_PRECISION: u8 = 38;
const BIG_COMPONENT_INDEX: usize = 257;

pub(super) fn damaged(what: &str) -> Error {
    Error::damaged(format!("a JPEG 2000 image is damaged: {what}"))
}

fn unsupported(what: &str) -> Error {
    Error::unsupported(format!("a JPEG 2000 image uses {what}"))
}

fn be16(bytes: &[u8], at: usize) -> Result<usize> {
    let pair: [u8; 2] = bytes
        .get(at..at + 2)
        .and_then(|slice| slice.try_into().ok())
        .ok_or_else(|| damaged("a marker segment is cut short"))?;
    Ok(usize::from(u16::from_be_bytes(pair)))
}

fn be32(bytes: &[u8], at: usize) -> Result<u32> {
    let quad: [u8; 4] = bytes
        .get(at..at + 4)
        .and_then(|slice| slice.try_into().ok())
        .ok_or_else(|| damaged("a marker segment is cut short"))?;
    Ok(u32::from_be_bytes(quad))
}

fn byte(bytes: &[u8], at: usize) -> Result<u8> {
    bytes
        .get(at)
        .copied()
        .ok_or_else(|| damaged("a marker segment is cut short"))
}

pub(super) fn ceil_div(value: u64, by: u64) -> u64 {
    value.div_ceil(by)
}

pub(super) fn ceil_shift(value: u64, bits: u32) -> u64 {
    if bits >= 64 {
        u64::from(value > 0)
    } else {
        (value + (1u64 << bits) - 1) >> bits
    }
}

/// One component of the SIZ marker.
#[derive(Clone, Copy, Debug)]
pub(super) struct ComponentSiz {
    pub(super) precision: u8,
    pub(super) dx: u32,
    pub(super) dy: u32,
}

/// The SIZ marker: the reference grid, the tiling, and the components.
#[derive(Clone, Debug)]
pub(super) struct Siz {
    pub(super) x1: u32,
    pub(super) y1: u32,
    pub(super) x0: u32,
    pub(super) y0: u32,
    pub(super) tile_width: u32,
    pub(super) tile_height: u32,
    pub(super) tile_x0: u32,
    pub(super) tile_y0: u32,
    pub(super) components: Vec<ComponentSiz>,
}

impl Siz {
    pub(super) fn width(&self) -> u32 {
        self.x1 - self.x0
    }

    pub(super) fn height(&self) -> u32 {
        self.y1 - self.y0
    }

    pub(super) fn tiles_across(&self) -> usize {
        ceil_div(
            u64::from(self.x1 - self.tile_x0),
            u64::from(self.tile_width),
        ) as usize
    }

    pub(super) fn tiles_down(&self) -> usize {
        ceil_div(
            u64::from(self.y1 - self.tile_y0),
            u64::from(self.tile_height),
        ) as usize
    }

    fn read(segment: &[u8]) -> Result<Siz> {
        let rsiz = be16(segment, 0)?;
        if rsiz & 0x8000 != 0 {
            return Err(unsupported("extensions of the second part of the standard"));
        }
        let count = be16(segment, 34)?;
        if count == 0 || count > MAX_COMPONENTS {
            return Err(damaged("the component count is out of range"));
        }
        let mut components = Vec::with_capacity(count.min(segment.len() / 3));
        for at in 0..count {
            let base = 36 + 3 * at;
            let precision = (byte(segment, base)? & 0x7F) + 1;
            let (dx, dy) = (byte(segment, base + 1)?, byte(segment, base + 2)?);
            if precision > MAX_PRECISION || dx == 0 || dy == 0 {
                return Err(damaged(
                    "a component has a precision or spacing out of range",
                ));
            }
            components.push(ComponentSiz {
                precision,
                dx: u32::from(dx),
                dy: u32::from(dy),
            });
        }
        let siz = Siz {
            x1: be32(segment, 2)?,
            y1: be32(segment, 6)?,
            x0: be32(segment, 10)?,
            y0: be32(segment, 14)?,
            tile_width: be32(segment, 18)?,
            tile_height: be32(segment, 22)?,
            tile_x0: be32(segment, 26)?,
            tile_y0: be32(segment, 30)?,
            components,
        };
        let sound = siz.x1 > siz.x0
            && siz.y1 > siz.y0
            && siz.tile_width > 0
            && siz.tile_height > 0
            && siz.tile_x0 <= siz.x0
            && siz.tile_y0 <= siz.y0
            && u64::from(siz.tile_x0) + u64::from(siz.tile_width) > u64::from(siz.x0)
            && u64::from(siz.tile_y0) + u64::from(siz.tile_height) > u64::from(siz.y0);
        if !sound {
            return Err(damaged("the image area or its tiles are empty"));
        }
        Ok(siz)
    }
}

/// How the coefficients of one component are coded, from a COD or COC marker.
#[derive(Clone, Debug)]
pub(super) struct CodingStyle {
    pub(super) levels: u8,
    pub(super) xcb: u8,
    pub(super) ycb: u8,
    pub(super) style: Style,
    pub(super) reversible: bool,
    pub(super) precincts: Vec<(u8, u8)>,
}

impl CodingStyle {
    fn read(segment: &[u8], at: usize, defined: bool) -> Result<CodingStyle> {
        let levels = byte(segment, at)?;
        let xcb = (byte(segment, at + 1)? & 0xF) + 2;
        let ycb = (byte(segment, at + 2)? & 0xF) + 2;
        let style = Style::from_bits(byte(segment, at + 3)?);
        let reversible = match byte(segment, at + 4)? {
            0 => false,
            1 => true,
            _ => return Err(unsupported("a wavelet transform of the second part")),
        };
        if levels > MAX_LEVELS || xcb > 10 || ycb > 10 || xcb + ycb > 12 {
            return Err(damaged("a coding style is out of range"));
        }
        let mut precincts = Vec::with_capacity(usize::from(levels) + 1);
        for level in 0..=usize::from(levels) {
            precincts.push(if defined {
                let size = byte(segment, at + 5 + level)?;
                (size & 0xF, size >> 4)
            } else {
                (15, 15)
            });
        }
        Ok(CodingStyle {
            levels,
            xcb,
            ycb,
            style,
            reversible,
            precincts,
        })
    }
}

/// The settings a COD marker gives to every component and to the tile as a whole.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cod {
    pub(super) sop: bool,
    pub(super) eph: bool,
    pub(super) order: u8,
    pub(super) layers: u16,
    pub(super) transform: bool,
}

/// The quantization of one component, from a QCD or QCC marker.
#[derive(Clone, Debug)]
pub(super) struct Quantization {
    pub(super) style: u8,
    pub(super) guard: u8,
    steps: Vec<(u8, u16)>,
}

impl Quantization {
    fn read(segment: &[u8], at: usize) -> Result<Quantization> {
        let first = byte(segment, at)?;
        let style = first & 0x1F;
        let guard = first >> 5;
        let mut steps = Vec::new();
        let mut cursor = at + 1;
        match style {
            0 => {
                while let Some(value) = segment.get(cursor) {
                    steps.push((value >> 3, 0));
                    cursor += 1;
                }
            }
            1 | 2 => {
                while cursor + 2 <= segment.len() {
                    let value = be16(segment, cursor)?;
                    steps.push(((value >> 11) as u8, (value & 0x7FF) as u16));
                    cursor += 2;
                }
            }
            _ => return Err(damaged("a quantization style is unknown")),
        }
        if steps.is_empty() {
            return Err(damaged("a quantization marker holds no step"));
        }
        Ok(Quantization {
            style,
            guard,
            steps,
        })
    }

    /// The exponent and mantissa of the band `index`, where the bands count the lowest one first
    /// and then three per resolution.
    pub(super) fn step(&self, index: usize) -> Result<(u8, u16)> {
        if self.style == 1 {
            let (exponent, mantissa) = self.steps[0];
            let resolution = if index == 0 { 0 } else { (index - 1) / 3 + 1 };
            let drop = if resolution == 0 { 0 } else { resolution - 1 };
            let exponent = usize::from(exponent).saturating_sub(drop);
            Ok((exponent as u8, mantissa))
        } else {
            self.steps
                .get(index)
                .copied()
                .ok_or_else(|| damaged("a quantization marker holds too few steps"))
        }
    }
}

/// One progression of a POC marker.
#[derive(Clone, Copy, Debug)]
pub(super) struct Progression {
    pub(super) resolution_start: u32,
    pub(super) component_start: usize,
    pub(super) layer_end: u32,
    pub(super) resolution_end: u32,
    pub(super) component_end: usize,
    pub(super) order: u8,
}

#[derive(Clone, Debug)]
struct Layered<T> {
    main_default: Option<T>,
    main: Vec<Option<T>>,
    tile_default: Option<T>,
    tile: Vec<Option<T>>,
}

impl<T: Clone> Layered<T> {
    fn new(components: usize) -> Layered<T> {
        Layered {
            main_default: None,
            main: vec![None; components],
            tile_default: None,
            tile: vec![None; components],
        }
    }

    fn get(&self, component: usize) -> Option<&T> {
        self.tile[component]
            .as_ref()
            .or(self.tile_default.as_ref())
            .or(self.main[component].as_ref())
            .or(self.main_default.as_ref())
    }

    fn set_default(&mut self, value: T, in_tile: bool) {
        if in_tile {
            self.tile_default = Some(value);
        } else {
            self.main_default = Some(value);
        }
    }

    fn set(&mut self, component: usize, value: T, in_tile: bool) {
        let slot = if in_tile {
            &mut self.tile[component]
        } else {
            &mut self.main[component]
        };
        *slot = Some(value);
    }

    fn start_tile(&mut self) {
        self.tile_default = None;
        self.tile.iter_mut().for_each(|slot| *slot = None);
    }
}

/// The coding parameters in force for the tile being read: the main header with the headers of
/// the tile-parts laid over it.
#[derive(Clone, Debug)]
pub(super) struct Params {
    cod: Option<Cod>,
    tile_cod: Option<Cod>,
    style: Layered<CodingStyle>,
    quantization: Layered<Quantization>,
    roi: Layered<u8>,
    poc: Vec<Progression>,
    tile_poc: Vec<Progression>,
    components: usize,
}

/// The coding parameters of the tile with every component settled.
#[derive(Clone, Debug)]
pub(super) struct TileParams {
    pub(super) cod: Cod,
    pub(super) styles: Vec<CodingStyle>,
    pub(super) quantizations: Vec<Quantization>,
    pub(super) roi: Vec<u8>,
    pub(super) progressions: Vec<Progression>,
}

impl Params {
    fn new(components: usize) -> Params {
        Params {
            cod: None,
            tile_cod: None,
            style: Layered::new(components),
            quantization: Layered::new(components),
            roi: Layered::new(components),
            poc: Vec::new(),
            tile_poc: Vec::new(),
            components,
        }
    }

    pub(super) fn start_tile(&mut self) {
        self.tile_cod = None;
        self.style.start_tile();
        self.quantization.start_tile();
        self.roi.start_tile();
        self.tile_poc.clear();
    }

    pub(super) fn first_levels(&self, component: usize) -> Option<u8> {
        self.style.get(component).map(|style| style.levels)
    }

    fn component_index(&self, segment: &[u8], at: usize) -> Result<(usize, usize)> {
        let (index, size) = if self.components < BIG_COMPONENT_INDEX {
            (usize::from(byte(segment, at)?), 1)
        } else {
            (be16(segment, at)?, 2)
        };
        if index >= self.components {
            return Err(damaged("a marker names a component that is not there"));
        }
        Ok((index, at + size))
    }

    fn read_segment(&mut self, marker: u8, segment: &[u8], in_tile: bool) -> Result<()> {
        match marker {
            COD => {
                let scod = byte(segment, 0)?;
                let cod = Cod {
                    sop: scod & 2 != 0,
                    eph: scod & 4 != 0,
                    order: byte(segment, 1)?,
                    layers: be16(segment, 2)? as u16,
                    transform: byte(segment, 4)? != 0,
                };
                if cod.order > 4 || cod.layers == 0 {
                    return Err(damaged(
                        "a progression order or layer count is out of range",
                    ));
                }
                let style = CodingStyle::read(segment, 5, scod & 1 != 0)?;
                if in_tile {
                    self.tile_cod = Some(cod);
                } else {
                    self.cod = Some(cod);
                }
                self.style.set_default(style, in_tile);
            }
            COC => {
                let (index, at) = self.component_index(segment, 0)?;
                let scoc = byte(segment, at)?;
                let style = CodingStyle::read(segment, at + 1, scoc & 1 != 0)?;
                self.style.set(index, style, in_tile);
            }
            QCD => {
                let quantization = Quantization::read(segment, 0)?;
                self.quantization.set_default(quantization, in_tile);
            }
            QCC => {
                let (index, at) = self.component_index(segment, 0)?;
                let quantization = Quantization::read(segment, at)?;
                self.quantization.set(index, quantization, in_tile);
            }
            RGN => {
                let (index, at) = self.component_index(segment, 0)?;
                if byte(segment, at)? != 0 {
                    return Err(unsupported(
                        "a region of interest style that is not max-shift",
                    ));
                }
                let shift = byte(segment, at + 1)?;
                self.roi.set(index, shift, in_tile);
            }
            POC => {
                let wide = self.components >= BIG_COMPONENT_INDEX;
                let size = if wide { 9 } else { 7 };
                let target = if in_tile {
                    &mut self.tile_poc
                } else {
                    &mut self.poc
                };
                for entry in segment.chunks_exact(size) {
                    let (start, end, order) = if wide {
                        (be16(entry, 1)?, be16(entry, 6)?, entry[8])
                    } else {
                        (usize::from(entry[1]), usize::from(entry[5]), entry[6])
                    };
                    let (layer_at, resolution_end_at) = if wide { (3, 5) } else { (2, 4) };
                    let end = if end == 0 { MAX_COMPONENTS } else { end };
                    if order > 4 {
                        return Err(damaged("a progression order is out of range"));
                    }
                    target.push(Progression {
                        resolution_start: u32::from(entry[0]),
                        component_start: start,
                        layer_end: be16(entry, layer_at)? as u32,
                        resolution_end: u32::from(entry[resolution_end_at]),
                        component_end: end,
                        order,
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Settles the parameters of every component of the tile read so far.
    pub(super) fn settle(&self) -> Result<TileParams> {
        let cod = self
            .tile_cod
            .or(self.cod)
            .ok_or_else(|| damaged("a coding style marker is missing"))?;
        let mut styles = Vec::with_capacity(self.components);
        let mut quantizations = Vec::with_capacity(self.components);
        let mut roi = Vec::with_capacity(self.components);
        for component in 0..self.components {
            styles.push(
                self.style
                    .get(component)
                    .ok_or_else(|| damaged("a coding style marker is missing"))?
                    .clone(),
            );
            quantizations.push(
                self.quantization
                    .get(component)
                    .ok_or_else(|| damaged("a quantization marker is missing"))?
                    .clone(),
            );
            roi.push(self.roi.get(component).copied().unwrap_or(0));
        }
        let progressions = if self.tile_poc.is_empty() {
            self.poc.clone()
        } else {
            self.tile_poc.clone()
        };
        Ok(TileParams {
            cod,
            styles,
            quantizations,
            roi,
            progressions,
        })
    }
}

/// One tile-part: where its header markers and its packet bytes lie in the codestream.
#[derive(Clone, Debug)]
pub(super) struct TilePart {
    pub(super) tile: usize,
    pub(super) sequence: usize,
    pub(super) header: std::ops::Range<usize>,
    pub(super) body: std::ops::Range<usize>,
}

/// A codestream read as far as its main header and the tile-parts it holds.
#[derive(Debug)]
pub(super) struct Codestream<'a> {
    pub(super) data: &'a [u8],
    pub(super) siz: Siz,
    pub(super) params: Params,
    pub(super) parts: Vec<TilePart>,
    pub(super) ppm: Vec<u8>,
    pub(super) ppm_chunks: Vec<std::ops::Range<usize>>,
}

fn marker_at(data: &[u8], at: usize) -> Option<u8> {
    match data.get(at..at + 2)? {
        [0xFF, marker] => Some(*marker),
        _ => None,
    }
}

fn is_bare(marker: u8) -> bool {
    matches!(marker, SOC | SOD | EOC | 0x92 | 0x30..=0x3F)
}

fn read_segments(
    data: &[u8],
    mut at: usize,
    end: usize,
    stop: &[u8],
    mut handle: impl FnMut(u8, std::ops::Range<usize>) -> Result<()>,
) -> Result<usize> {
    while at + 2 <= end {
        let Some(marker) = marker_at(data, at) else {
            return Err(damaged("a marker is expected"));
        };
        if stop.contains(&marker) {
            return Ok(at);
        }
        if is_bare(marker) {
            at += 2;
            continue;
        }
        let length = be16(data, at + 2)?;
        if length < 2 || at + 2 + length > end {
            return Err(damaged("a marker segment is cut short"));
        }
        handle(marker, at + 4..at + 2 + length)?;
        at += 2 + length;
    }
    Err(damaged("the header ends without its last marker"))
}

impl<'a> Codestream<'a> {
    /// Reads the size marker only, which is all the planning of a decode needs first.
    pub(super) fn read_siz(data: &'a [u8]) -> Result<Siz> {
        if marker_at(data, 0) != Some(SOC) || marker_at(data, 2) != Some(SIZ) {
            return Err(damaged(
                "the codestream does not start with its size marker",
            ));
        }
        let length = be16(data, 4)?;
        let segment = data
            .get(6..4 + length)
            .ok_or_else(|| damaged("the size marker is cut short"))?;
        Siz::read(segment)
    }

    /// Reads the main header and indexes the tile-parts of `data`.
    pub(super) fn read(data: &'a [u8]) -> Result<Codestream<'a>> {
        let siz = Codestream::read_siz(data)?;
        let tiles = siz.tiles_across() as u64 * siz.tiles_down() as u64;
        if tiles > MAX_TILES {
            return Err(damaged("the image has too many tiles"));
        }
        let components = siz.components.len();
        let mut params = Params::new(components);
        let mut ppm_segments: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
        let length = be16(data, 4)?;
        let first = read_segments(data, 4 + length, data.len(), &[SOT], |marker, body| {
            match marker {
                PPM => {
                    let index = usize::from(byte(data, body.start)?);
                    ppm_segments.push((index, body.start + 1..body.end));
                }
                _ => params.read_segment(marker, &data[body], false)?,
            }
            Ok(())
        })?;
        let mut parts = Vec::new();
        let mut at = first;
        while marker_at(data, at) == Some(SOT) && at + 12 <= data.len() {
            let tile = be16(data, at + 4)?;
            let size = be32(data, at + 6)? as usize;
            let end = match size {
                0 => data.len().saturating_sub(
                    if marker_at(data, data.len().saturating_sub(2)) == Some(EOC) {
                        2
                    } else {
                        0
                    },
                ),
                _ => (at + size).min(data.len()),
            };
            if end < at + 12 {
                break;
            }
            let mut sod = None;
            let mut cursor = at + 12;
            while cursor + 2 <= end {
                match marker_at(data, cursor) {
                    Some(SOD) => {
                        sod = Some(cursor);
                        break;
                    }
                    Some(marker) if !is_bare(marker) => {
                        let Ok(length) = be16(data, cursor + 2) else {
                            break;
                        };
                        if length < 2 {
                            break;
                        }
                        cursor += 2 + length;
                    }
                    _ => break,
                }
            }
            let Some(sod) = sod else {
                break;
            };
            if tile < tiles as usize {
                parts.push(TilePart {
                    tile,
                    sequence: parts.len(),
                    header: at + 12..sod,
                    body: sod + 2..end,
                });
            }
            at = end;
        }
        ppm_segments.sort_by_key(|(index, _)| *index);
        let mut ppm = Vec::new();
        for (_, range) in &ppm_segments {
            ppm.extend_from_slice(&data[range.clone()]);
        }
        let mut ppm_chunks = Vec::new();
        let mut cursor = 0;
        while cursor + 4 <= ppm.len() {
            let size = be32(&ppm, cursor)? as usize;
            let end = (cursor + 4).saturating_add(size).min(ppm.len());
            ppm_chunks.push(cursor + 4..end);
            cursor = end;
        }
        Ok(Codestream {
            data,
            siz,
            params,
            parts,
            ppm,
            ppm_chunks,
        })
    }

    /// The main header parameters with the headers of the tile-parts `parts` laid over them, and
    /// the packed packet header markers of each tile-part.
    pub(super) fn tile_params(
        &self,
        parts: &[&TilePart],
    ) -> Result<(TileParams, Vec<Vec<std::ops::Range<usize>>>)> {
        let mut params = self.params.clone();
        params.start_tile();
        let mut packed = Vec::with_capacity(parts.len());
        for part in parts {
            let mut segments: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
            read_segments(
                self.data,
                part.header.start,
                part.header.end + 2,
                &[SOD],
                |marker, body| {
                    match marker {
                        PPT => {
                            let index = usize::from(byte(self.data, body.start)?);
                            segments.push((index, body.start + 1..body.end));
                        }
                        _ => params.read_segment(marker, &self.data[body], true)?,
                    }
                    Ok(())
                },
            )?;
            segments.sort_by_key(|(index, _)| *index);
            packed.push(segments.into_iter().map(|(_, range)| range).collect());
        }
        Ok((params.settle()?, packed))
    }
}
