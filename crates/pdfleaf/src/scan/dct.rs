//! A JPEG decoder that reads baseline, extended sequential, and progressive Huffman-coded images
//! of 8 bits per sample, one band of block rows at a time.
//!
//! A sequential image whose first scan holds every component that is kept is decoded as that scan
//! is read, and holds a few bands of rows. Any other image keeps the coefficients of the
//! components that are kept, two bytes each, until its scans end.

mod bits;
mod blocks;
mod coder;
#[cfg(test)]
mod encoder;
mod huffman;
mod idct;
mod rows;

use crate::error::Error;
use crate::error::Result;
use crate::scan::dct::bits::Bits;
use crate::scan::dct::blocks::Band;
use crate::scan::dct::blocks::ZIGZAG;
use crate::scan::dct::coder::Coder;
use crate::scan::dct::coder::Geometry;
use crate::scan::dct::coder::Kind;
use crate::scan::dct::coder::Planes;
use crate::scan::dct::coder::Target;
use crate::scan::dct::huffman::Table;
use crate::scan::dct::rows::Pipeline;
use crate::scan::dct::rows::Shape;
use crate::scan::raster;
use crate::work;

pub(super) const MAX_SCANS: usize = 100;
const MAX_COEFFICIENTS: u64 = 2 * raster::MAX_PIXELS;
const MAX_SHIFT: u32 = 13;

const SOS: u8 = 0xDA;
const EOI: u8 = 0xD9;
const DHT: u8 = 0xC4;
const DQT: u8 = 0xDB;
const DRI: u8 = 0xDD;
const APP0: u8 = 0xE0;
const APP14: u8 = 0xEE;
const SOF_SEQUENTIAL: u8 = 0xC0;
const SOF_EXTENDED: u8 = 0xC1;
const SOF_PROGRESSIVE: u8 = 0xC2;

/// Which components of an image are decoded to samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keep {
    /// The first component alone, one byte per pixel.
    First,
    /// Every component, interleaved in the order of the frame header.
    All,
}

/// What the headers of an image say before its first scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Info {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) ids: Vec<u8>,
    pub(super) adobe_transform: Option<u8>,
    pub(super) jfif: bool,
}

#[derive(Clone, Debug)]
struct Component {
    id: u8,
    h: usize,
    v: usize,
    quant: usize,
}

#[derive(Clone, Debug)]
struct Frame {
    progressive: bool,
    width: usize,
    height: usize,
    components: Vec<Component>,
    finest: (usize, usize),
    mcus: (usize, usize),
}

#[derive(Clone, Debug)]
struct ScanComponent {
    index: usize,
    dc: usize,
    ac: usize,
}

#[derive(Clone, Debug)]
struct ScanHeader {
    components: Vec<ScanComponent>,
    first: usize,
    last: usize,
    previous: u32,
    shift: u32,
}

fn table_of(tables: &[Option<Table>; 4], slot: usize) -> Option<&Table> {
    tables.get(slot).and_then(Option::as_ref)
}

fn damaged(what: &str) -> Error {
    Error::damaged(format!("a JPEG image {what}"))
}

#[derive(Debug)]
struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
    frame: Option<Frame>,
    quant: [Option<[u16; 64]>; 4],
    dc: [Option<Table>; 4],
    ac: [Option<Table>; 4],
    restart: usize,
    adobe_transform: Option<u8>,
    jfif: bool,
}

impl<'a> Parser<'a> {
    fn marker(&mut self) -> Option<u8> {
        loop {
            let offset = self
                .data
                .get(self.pos..)?
                .iter()
                .position(|byte| *byte == 0xFF)?;
            self.pos += offset;
            match self.data.get(self.pos + 1) {
                None => {
                    self.pos = self.data.len();
                    return None;
                }
                Some(0xFF) => self.pos += 1,
                Some(0x00) => self.pos += 2,
                Some(&marker) => {
                    self.pos += 2;
                    return Some(marker);
                }
            }
        }
    }

    fn segment(&mut self) -> Result<&'a [u8]> {
        let length = self
            .data
            .get(self.pos..self.pos + 2)
            .map(|bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
            .filter(|length| *length >= 2)
            .ok_or_else(|| damaged("has a cut segment"))?;
        let payload = self
            .data
            .get(self.pos + 2..self.pos + length)
            .ok_or_else(|| damaged("has a cut segment"))?;
        self.pos += length;
        Ok(payload)
    }

    fn read_frame(&mut self, marker: u8) -> Result<()> {
        let payload = self.segment()?;
        if self.frame.is_some() {
            return Err(damaged("has two frames"));
        }
        let progressive = match marker {
            SOF_SEQUENTIAL | SOF_EXTENDED => false,
            SOF_PROGRESSIVE => true,
            _ => return Err(Error::unsupported("a JPEG image is not Huffman coded DCT")),
        };
        let [
            precision,
            height_high,
            height_low,
            width_high,
            width_low,
            count,
            rest @ ..,
        ] = payload
        else {
            return Err(damaged("has a cut frame header"));
        };
        if *precision != 8 {
            return Err(Error::unsupported(
                "a JPEG image is not 8 bits per component",
            ));
        }
        let width = usize::from(u16::from_be_bytes([*width_high, *width_low]));
        let height = usize::from(u16::from_be_bytes([*height_high, *height_low]));
        if height == 0 {
            return Err(Error::unsupported("a JPEG image defines its height later"));
        }
        let count = usize::from(*count);
        if width == 0 || !(1..=4).contains(&count) || rest.len() < 3 * count {
            return Err(damaged("has a bad frame header"));
        }
        let mut components = Vec::new();
        for entry in rest.as_chunks::<3>().0.iter().take(count) {
            let (h, v) = (usize::from(entry[1] >> 4), usize::from(entry[1] & 15));
            let quant = usize::from(entry[2]);
            if !(1..=4).contains(&h)
                || !(1..=4).contains(&v)
                || quant > 3
                || components
                    .iter()
                    .any(|seen: &Component| seen.id == entry[0])
            {
                return Err(damaged("has a bad component"));
            }
            components.push(Component {
                id: entry[0],
                h,
                v,
                quant,
            });
        }
        let finest = (
            components.iter().map(|c| c.h).max().unwrap_or(1),
            components.iter().map(|c| c.v).max().unwrap_or(1),
        );
        self.frame = Some(Frame {
            progressive,
            width,
            height,
            finest,
            mcus: (width.div_ceil(8 * finest.0), height.div_ceil(8 * finest.1)),
            components,
        });
        Ok(())
    }

    fn read_tables(&mut self) -> Result<()> {
        let mut rest = self.segment()?;
        while let [info, tail @ ..] = rest {
            let (class, slot) = (usize::from(info >> 4), usize::from(info & 15));
            let Some((counts, tail)) = tail.split_first_chunk::<16>() else {
                return Err(damaged("has a cut Huffman table"));
            };
            let total: usize = counts.iter().map(|count| usize::from(*count)).sum();
            if class > 1 || slot > 3 || tail.len() < total {
                return Err(damaged("has a bad Huffman table"));
            }
            let table = Table::new(counts, &tail[..total])
                .ok_or_else(|| damaged("has a bad Huffman table"))?;
            if class == 0 {
                self.dc[slot] = Some(table);
            } else {
                self.ac[slot] = Some(table);
            }
            rest = &tail[total..];
        }
        Ok(())
    }

    fn read_quant(&mut self) -> Result<()> {
        let mut rest = self.segment()?;
        while let [info, tail @ ..] = rest {
            let (wide, slot) = (info >> 4, usize::from(info & 15));
            let bytes = 64 * (1 + usize::from(wide));
            if wide > 1 || slot > 3 || tail.len() < bytes {
                return Err(damaged("has a bad quantization table"));
            }
            let mut table = [0u16; 64];
            for (at, entry) in tail[..bytes]
                .chunks_exact(1 + usize::from(wide))
                .enumerate()
            {
                table[usize::from(ZIGZAG[at])] = match entry {
                    [low] => u16::from(*low),
                    [high, low] => u16::from_be_bytes([*high, *low]),
                    _ => 0,
                };
            }
            self.quant[slot] = Some(table);
            rest = &tail[bytes..];
        }
        Ok(())
    }

    fn read_scan(&mut self) -> Result<ScanHeader> {
        let payload = self.segment()?;
        let frame = self
            .frame
            .as_ref()
            .ok_or_else(|| damaged("has a scan before its frame"))?;
        let [count, rest @ ..] = payload else {
            return Err(damaged("has a cut scan header"));
        };
        let count = usize::from(*count);
        if !(1..=4).contains(&count) || rest.len() < 2 * count + 3 {
            return Err(damaged("has a bad scan header"));
        }
        let mut components: Vec<ScanComponent> = Vec::new();
        for entry in rest.as_chunks::<2>().0.iter().take(count) {
            let index = frame
                .components
                .iter()
                .position(|component| component.id == entry[0])
                .ok_or_else(|| damaged("has a scan of an unknown component"))?;
            if components.iter().any(|seen| seen.index == index) {
                return Err(damaged("has a scan that repeats a component"));
            }
            components.push(ScanComponent {
                index,
                dc: usize::from(entry[1] >> 4),
                ac: usize::from(entry[1] & 15),
            });
        }
        let tail = &rest[2 * count..];
        Ok(ScanHeader {
            components,
            first: usize::from(tail[0]),
            last: usize::from(tail[1]),
            previous: u32::from(tail[2] >> 4),
            shift: u32::from(tail[2] & 15),
        })
    }

    fn advance(&mut self) -> Result<Option<ScanHeader>> {
        loop {
            let Some(marker) = self.marker() else {
                return Ok(None);
            };
            match marker {
                EOI => return Ok(None),
                0x01 | 0xD0..=0xD8 => {}
                0xC0..=0xCF if !matches!(marker, DHT | 0xC8 | 0xCC) => self.read_frame(marker)?,
                DHT => self.read_tables()?,
                DQT => self.read_quant()?,
                DRI => {
                    let payload = self.segment()?;
                    self.restart = match payload {
                        [high, low, ..] => usize::from(u16::from_be_bytes([*high, *low])),
                        _ => return Err(damaged("has a cut restart interval")),
                    };
                }
                APP0 => self.jfif = self.segment()?.starts_with(b"JFIF\0"),
                APP14 => {
                    let payload = self.segment()?;
                    if payload.starts_with(b"Adobe") && payload.len() >= 12 {
                        self.adobe_transform = Some(payload[11]);
                    }
                }
                SOS => return self.read_scan().map(Some),
                _ => {
                    self.segment()?;
                }
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Decoder<'a> {
    parser: Parser<'a>,
    frame: Frame,
    first: ScanHeader,
}

impl<'a> Decoder<'a> {
    pub(super) fn new(data: &'a [u8]) -> Result<Decoder<'a>> {
        if !data.starts_with(&[0xFF, 0xD8]) {
            return Err(damaged("does not start with a JPEG marker"));
        }
        let mut parser = Parser {
            data,
            pos: 2,
            frame: None,
            quant: [None; 4],
            dc: [None, None, None, None],
            ac: [None, None, None, None],
            restart: 0,
            adobe_transform: None,
            jfif: false,
        };
        let first = parser.advance()?.ok_or_else(|| damaged("holds no scan"))?;
        let frame = parser
            .frame
            .clone()
            .ok_or_else(|| damaged("has no frame"))?;
        Ok(Decoder {
            parser,
            frame,
            first,
        })
    }

    pub(super) fn info(&self) -> Info {
        Info {
            width: self.frame.width,
            height: self.frame.height,
            ids: self.frame.components.iter().map(|c| c.id).collect(),
            adobe_transform: self.parser.adobe_transform,
            jfif: self.parser.jfif,
        }
    }
}

impl Decoder<'_> {
    fn geometry(&self, scan: &ScanHeader) -> Geometry {
        let frame = &self.frame;
        match scan.components.as_slice() {
            [only] => {
                let component = &frame.components[only.index];
                let columns = (frame.width * component.h).div_ceil(frame.finest.0);
                let lines = (frame.height * component.v).div_ceil(frame.finest.1);
                Geometry {
                    mcus: (columns.div_ceil(8), lines.div_ceil(8)),
                    blocks: vec![(1, 1)],
                    alone: Some(component.v),
                }
            }
            many => Geometry {
                mcus: frame.mcus,
                blocks: many
                    .iter()
                    .map(|c| (frame.components[c.index].h, frame.components[c.index].v))
                    .collect(),
                alone: None,
            },
        }
    }

    fn kind(&self, scan: &ScanHeader) -> Option<Kind> {
        if !self.frame.progressive {
            return Some(Kind::Sequential);
        }
        let ((first, last), refining) = ((scan.first, scan.last), scan.previous != 0);
        if scan.shift > MAX_SHIFT || last > 63 || first > last {
            return None;
        }
        match (first, refining) {
            (0, _) if last != 0 => None,
            (0, false) => Some(Kind::DcFirst),
            (0, true) => Some(Kind::DcRefine),
            _ if scan.components.len() != 1 => None,
            (_, false) => Some(Kind::AcFirst),
            (_, true) => Some(Kind::AcRefine),
        }
    }

    fn snapshot(&self, scan: &ScanHeader, used: &[bool], quant: &mut [Option<[f32; 64]>]) -> bool {
        for component in &scan.components {
            if !used[component.index] || quant[component.index].is_some() {
                continue;
            }
            let slot = self.frame.components[component.index].quant;
            let Some(table) = &self.parser.quant[slot] else {
                return false;
            };
            quant[component.index] = Some(table.map(f32::from));
        }
        true
    }

    fn planes(&self, used: &[bool]) -> Result<Planes> {
        let mut planes = Planes {
            across: Vec::new(),
            down: Vec::new(),
            data: Vec::new(),
        };
        let mut total = 0u64;
        for (component, used) in self.frame.components.iter().zip(used) {
            let (across, down) = if *used {
                (
                    self.frame.mcus.0 * component.h,
                    self.frame.mcus.1 * component.v,
                )
            } else {
                (0, 0)
            };
            total = total.saturating_add((across as u64).saturating_mul(down as u64) * 64);
            planes.across.push(across);
            planes.down.push(down);
        }
        if total > MAX_COEFFICIENTS {
            return Err(Error::limit("a JPEG image keeps too many coefficients"));
        }
        work::held(|| 2 * total as usize);
        for (across, down) in planes.across.iter().zip(&planes.down) {
            planes.data.push(vec![0; across * down * 64]);
        }
        Ok(planes)
    }

    fn flush(
        &self,
        planes: &Planes,
        quant: &[Option<[f32; 64]>],
        pipeline: &mut Pipeline,
        push: &mut impl FnMut(&mut [u8]) -> Result<()>,
    ) -> Result<()> {
        let flat = [1.0f32; 64];
        for band in 0..self.frame.mcus.1 {
            for (index, component) in self.frame.components.iter().enumerate() {
                let table = quant[index].as_ref().unwrap_or(&flat);
                for j in 0..component.v {
                    let y = band * component.v + j;
                    for x in 0..planes.across[index] {
                        if let Some(block) = planes.get(index, x, y) {
                            pipeline.put(index, x, y, block, table);
                        }
                    }
                }
            }
            pipeline.band_done(band, push)?;
        }
        pipeline.finish(push)
    }

    fn run_scan(
        &self,
        scan: &ScanHeader,
        used: &[bool],
        bits: &mut Bits<'_>,
        target: Target<'_>,
        push: &mut impl FnMut(&mut [u8]) -> Result<()>,
    ) -> Result<usize> {
        let Some(kind) = self.kind(scan) else {
            return Ok(0);
        };
        let mut coder = Coder {
            kind,
            tables: scan
                .components
                .iter()
                .map(|c| {
                    (
                        table_of(&self.parser.dc, c.dc),
                        table_of(&self.parser.ac, c.ac),
                    )
                })
                .collect(),
            components: scan.components.iter().map(|c| c.index).collect(),
            kept: scan.components.iter().map(|c| used[c.index]).collect(),
            band: Band {
                first: scan.first,
                last: scan.last,
                shift: scan.shift,
            },
            shift: scan.shift,
            geometry: self.geometry(scan),
            target,
            push,
            preds: [0; 4],
            run: 0,
            scratch: [0; 64],
        };
        let (_, blocks) = coder.run(bits, self.parser.restart)?;
        Ok(blocks)
    }

    pub(super) fn decode(
        mut self,
        keep: Keep,
        mut push: impl FnMut(&mut [u8]) -> Result<()>,
    ) -> Result<usize> {
        let frame = self.frame.clone();
        let used: Vec<bool> = (0..frame.components.len())
            .map(|index| keep == Keep::All || index == 0)
            .collect();
        let mut pipeline = Pipeline::new(&Shape {
            width: frame.width,
            height: frame.height,
            finest: frame.finest,
            samplings: frame.components.iter().map(|c| (c.h, c.v)).collect(),
            used: used.clone(),
        });
        let mut quant: Vec<Option<[f32; 64]>> = vec![None; frame.components.len()];
        let first = self.first.clone();
        let streaming = !frame.progressive
            && used
                .iter()
                .enumerate()
                .all(|(index, used)| !used || first.components.iter().any(|c| c.index == index));
        let mut planes = if streaming {
            None
        } else {
            Some(self.planes(&used)?)
        };
        let mut scan = Some(first);
        let mut count = 0;
        let mut any = false;
        while let Some(current) = scan.take() {
            count += 1;
            if count > MAX_SCANS {
                break;
            }
            let mut bits = Bits::new(self.parser.data, self.parser.pos);
            if current.components.iter().any(|c| used[c.index])
                && self.snapshot(&current, &used, &mut quant)
            {
                let blocks = match planes.as_mut() {
                    None => {
                        let target = Target::Rows {
                            pipeline: &mut pipeline,
                            quant: &quant,
                        };
                        self.run_scan(&current, &used, &mut bits, target, &mut push)?
                    }
                    Some(planes) => {
                        let target = Target::Planes(planes);
                        self.run_scan(&current, &used, &mut bits, target, &mut push)?
                    }
                };
                any |= blocks > 0;
            }
            if streaming {
                break;
            }
            bits.find_marker();
            self.parser.pos = bits.position();
            scan = self.parser.advance().unwrap_or(None);
        }
        match &planes {
            None => pipeline.finish(&mut push)?,
            Some(planes) if any => self.flush(planes, &quant, &mut pipeline, &mut push)?,
            Some(_) => {}
        }
        Ok(pipeline.rows())
    }
}

#[cfg(test)]
#[path = "dct.test.rs"]
mod tests;
