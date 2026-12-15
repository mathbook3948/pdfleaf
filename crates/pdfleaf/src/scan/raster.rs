//! The samples of an image XObject, turned into the rows of 8-bit gray or packed 1-bit pixels
//! that the OCR reader takes.

use crate::error::Error;
use crate::error::Result;
use crate::scan::RowSink;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

pub(crate) const MAX_SIDE: usize = 65_535;
pub(crate) const MAX_PIXELS: u64 = 40_000_000;
const WHITE: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Base {
    Gray,
    Rgb,
    Cmyk,
}

impl Base {
    fn components(self) -> usize {
        match self {
            Base::Gray => 1,
            Base::Rgb => 3,
            Base::Cmyk => 4,
        }
    }

    fn of_components(count: i64) -> Result<Base> {
        match count {
            1 => Ok(Base::Gray),
            3 => Ok(Base::Rgb),
            4 => Ok(Base::Cmyk),
            _ => Err(Error::unsupported(
                "an ICC profile has an odd component count",
            )),
        }
    }

    pub(crate) fn gray(self, values: &[f64]) -> u8 {
        let luma = |red: f64, green: f64, blue: f64| 0.299 * red + 0.587 * green + 0.114 * blue;
        let unit = match (self, values) {
            (Base::Gray, [gray]) => *gray,
            (Base::Rgb, [red, green, blue]) => luma(*red, *green, *blue),
            (Base::Cmyk, [cyan, magenta, yellow, black]) => {
                let rest = 1.0 - black.clamp(0.0, 1.0);
                let channel = |ink: &f64| (1.0 - ink.clamp(0.0, 1.0)) * rest;
                luma(channel(cyan), channel(magenta), channel(yellow))
            }
            _ => 1.0,
        };
        (unit.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Colors {
    Mask,
    Codestream,
    Plain(Base),
    Indexed {
        base: Base,
        hival: usize,
        table: Vec<u8>,
    },
}

impl Colors {
    fn components(&self) -> usize {
        match self {
            Colors::Mask => 1,
            Colors::Codestream => Base::Cmyk.components(),
            Colors::Plain(base) => base.components(),
            Colors::Indexed { .. } => 1,
        }
    }

    pub(crate) fn is_bilevel(&self) -> bool {
        matches!(self, Colors::Mask | Colors::Plain(Base::Gray))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Header {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) bits: usize,
    pub(crate) colors: Colors,
    pub(crate) decode: Option<Vec<f64>>,
}

fn entry(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Object {
    dict.get(key)
        .and_then(|value| resolver.resolve(value).ok())
        .unwrap_or(Object::Null)
}

/// Whether the last filter of an image dictionary is `JPXDecode`.
pub(crate) fn is_jpx(resolver: &dyn Resolve, dict: &Dictionary) -> bool {
    let last = match entry(resolver, dict, "Filter") {
        Object::Array(items) => items
            .last()
            .and_then(|item| resolver.resolve(item).ok())
            .unwrap_or(Object::Null),
        other => other,
    };
    last.as_name().is_some_and(|name| name.is("JPXDecode"))
}

fn side(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Result<usize> {
    let value = entry(resolver, dict, key)
        .as_integer()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| (1..=MAX_SIDE).contains(value))
        .ok_or_else(|| Error::damaged(format!("an image /{key} is out of range")))?;
    Ok(value)
}

impl Header {
    pub(crate) fn read(resolver: &dyn Resolve, dict: &Dictionary) -> Result<Header> {
        let width = side(resolver, dict, "Width")?;
        let height = side(resolver, dict, "Height")?;
        if (width as u64) * (height as u64) > MAX_PIXELS {
            return Err(Error::limit("an image has more pixels than pdfleaf reads"));
        }
        let mask = entry(resolver, dict, "ImageMask") == Object::Boolean(true);
        let jpx = is_jpx(resolver, dict);
        let (bits, colors) = if mask {
            (1, Colors::Mask)
        } else {
            let bits = match entry(resolver, dict, "BitsPerComponent").as_integer() {
                Some(bits @ (1 | 2 | 4 | 8 | 16)) => bits as usize,
                _ if jpx => 8,
                _ => return Err(Error::damaged("an image has no usable /BitsPerComponent")),
            };
            let colors = match dict.get("ColorSpace") {
                Some(space) => colors_of(resolver, space)?,
                None if jpx => Colors::Codestream,
                None => return Err(Error::damaged("an image has no /ColorSpace")),
            };
            (bits, colors)
        };
        if matches!(colors, Colors::Indexed { .. }) && bits > 8 {
            return Err(Error::damaged("an indexed image has more than 8 bits"));
        }
        let wanted = 2 * colors.components();
        let decode = match entry(resolver, dict, "Decode") {
            Object::Array(items) if items.len() == wanted => items
                .iter()
                .map(|item| resolver.resolve(item).ok()?.as_number())
                .collect::<Option<Vec<f64>>>()
                .filter(|numbers| numbers.iter().all(|number| number.is_finite())),
            _ => None,
        };
        Ok(Header {
            width,
            height,
            bits,
            colors,
            decode,
        })
    }

    pub(crate) fn components(&self) -> usize {
        self.colors.components()
    }

    pub(crate) fn row_bytes(&self) -> usize {
        (self.width * self.components() * self.bits).div_ceil(8)
    }

    pub(crate) fn decode_limit(&self) -> usize {
        let samples = self.row_bytes().saturating_mul(self.height);
        let packed = (self.width * self.height) / 4;
        samples.max(packed).saturating_add(4096)
    }

    pub(crate) fn inverted(&self) -> bool {
        matches!(self.decode.as_deref(), Some([first, second, ..]) if first > second)
    }
}

fn colors_of(resolver: &dyn Resolve, space: &Object) -> Result<Colors> {
    match resolver.resolve(space)? {
        Object::Name(name) => plain_colors(name.as_bytes()).map(Colors::Plain),
        Object::Array(items) => match items.first().map(|first| resolver.resolve(first)) {
            Some(Ok(Object::Name(name))) => array_colors(resolver, name.as_bytes(), &items),
            _ => Err(Error::unsupported("an image colour space is not named")),
        },
        _ => Err(Error::unsupported("an image colour space is not usable")),
    }
}

fn plain_colors(name: &[u8]) -> Result<Base> {
    match name {
        b"DeviceGray" | b"G" | b"CalGray" => Ok(Base::Gray),
        b"DeviceRGB" | b"RGB" | b"CalRGB" => Ok(Base::Rgb),
        b"DeviceCMYK" | b"CMYK" => Ok(Base::Cmyk),
        _ => Err(Error::unsupported(format!(
            "image colour space {} is not read",
            String::from_utf8_lossy(name)
        ))),
    }
}

fn array_colors(resolver: &dyn Resolve, name: &[u8], items: &[Object]) -> Result<Colors> {
    match name {
        b"ICCBased" => {
            let profile = items
                .get(1)
                .map(|profile| resolver.resolve(profile))
                .transpose()?;
            let Some(Object::Stream(profile)) = profile else {
                return Err(Error::damaged("an ICC profile is not a stream"));
            };
            let count = entry(resolver, &profile.dict, "N")
                .as_integer()
                .unwrap_or(0);
            Base::of_components(count).map(Colors::Plain)
        }
        b"Indexed" | b"I" => {
            let [_, base, hival, lookup] = items else {
                return Err(Error::damaged("an indexed colour space is cut short"));
            };
            let Colors::Plain(base) = colors_of(resolver, base)? else {
                return Err(Error::unsupported(
                    "an indexed colour space has no plain base",
                ));
            };
            let hival = resolver
                .resolve(hival)?
                .as_integer()
                .and_then(|hival| usize::try_from(hival).ok())
                .filter(|hival| *hival <= 255)
                .ok_or_else(|| Error::damaged("an indexed colour space has no usable hival"))?;
            let mut table = match resolver.resolve(lookup)? {
                Object::String(bytes) => bytes,
                Object::Stream(stream) => resolver.decode(&stream)?,
                _ => return Err(Error::damaged("an indexed lookup table is not usable")),
            };
            table.truncate((hival + 1) * base.components());
            Ok(Colors::Indexed { base, hival, table })
        }
        other => plain_colors(other).map(Colors::Plain),
    }
}

fn sample(row: &[u8], index: usize, bits: usize) -> usize {
    match bits {
        8 => usize::from(row[index]),
        16 => usize::from(row[2 * index]),
        _ => {
            let at = index * bits;
            let shift = 8 - bits - (at & 7);
            usize::from(row[at >> 3] >> shift) & ((1 << bits) - 1)
        }
    }
}

fn levels(header: &Header, component: usize) -> Vec<f64> {
    let kept = header.bits.min(8);
    let top = ((1usize << kept) - 1) as f64;
    let (low, high) = match (&header.colors, header.decode.as_deref()) {
        (_, Some(decode)) => (decode[2 * component], decode[2 * component + 1]),
        (Colors::Indexed { .. }, None) => (0.0, top),
        _ => (0.0, 1.0),
    };
    (0..=(1usize << kept) - 1)
        .map(|value| low + value as f64 * (high - low) / top)
        .collect()
}

fn palette(header: &Header) -> Vec<u8> {
    let levels = levels(header, 0);
    match &header.colors {
        Colors::Indexed { base, hival, table } => levels
            .iter()
            .map(|level| {
                let at = (level.round().max(0.0) as usize).min(*hival);
                let width = base.components();
                let entry: Vec<f64> = (0..width)
                    .map(|part| {
                        f64::from(table.get(at * width + part).copied().unwrap_or(0)) / 255.0
                    })
                    .collect();
                base.gray(&entry)
            })
            .collect(),
        _ => levels
            .iter()
            .map(|level| Base::Gray.gray(&[*level]))
            .collect(),
    }
}

enum Rows {
    Bits { invert: bool },
    Gray { palette: Vec<u8> },
    Color { base: Base, levels: Vec<Vec<f64>> },
}

fn plan(header: &Header) -> Rows {
    match &header.colors {
        Colors::Plain(base @ (Base::Rgb | Base::Cmyk)) => Rows::Color {
            base: *base,
            levels: (0..base.components())
                .map(|component| levels(header, component))
                .collect(),
        },
        Colors::Indexed { .. } => Rows::Gray {
            palette: palette(header),
        },
        _ if header.bits == 1 => Rows::Bits {
            invert: header.inverted(),
        },
        _ => Rows::Gray {
            palette: palette(header),
        },
    }
}

fn gray_row(header: &Header, rows: &Rows, row: &[u8], out: &mut [u8]) {
    match rows {
        Rows::Gray { palette } => {
            for (at, pixel) in out.iter_mut().enumerate() {
                *pixel = palette[sample(row, at, header.bits)];
            }
        }
        Rows::Color { base, levels } => {
            let count = base.components();
            let mut values = [0.0; 4];
            for (at, pixel) in out.iter_mut().enumerate() {
                for (part, value) in values.iter_mut().take(count).enumerate() {
                    *value = levels[part][sample(row, at * count + part, header.bits)];
                }
                *pixel = base.gray(&values[..count]);
            }
        }
        Rows::Bits { .. } => {}
    }
}

/// Hands every row of `data` to `sink`, and white rows for the rows `data` is too short to
/// hold. Data that holds fewer than half the rows of the image is an error.
pub(crate) fn feed(header: &Header, data: &[u8], sink: &mut impl RowSink) -> Result<()> {
    let row_bytes = header.row_bytes();
    let held = (data.len() / row_bytes).min(header.height);
    if held * 2 < header.height {
        return Err(Error::damaged(
            "an image data holds fewer than half its rows",
        ));
    }
    let rows = plan(header);
    let mut gray = vec![WHITE; header.width];
    let mut packed = vec![0xFF; header.width.div_ceil(8)];
    for row in data.chunks_exact(row_bytes).take(held) {
        work::add(row_bytes);
        match &rows {
            Rows::Bits { invert } => {
                let kept = &row[..packed.len()];
                if *invert {
                    for (out, byte) in packed.iter_mut().zip(kept) {
                        *out = !byte;
                    }
                    sink.push_bits(&packed)?;
                } else {
                    sink.push_bits(kept)?;
                }
            }
            _ => {
                gray_row(header, &rows, row, &mut gray);
                sink.push_gray(&gray)?;
            }
        }
    }
    let blank_bits = vec![0xFF; header.width.div_ceil(8)];
    let blank_gray = vec![WHITE; header.width];
    for _ in held..header.height {
        work::add(row_bytes.min(blank_bits.len()));
        match rows {
            Rows::Bits { .. } => sink.push_bits(&blank_bits)?,
            _ => sink.push_gray(&blank_gray)?,
        }
    }
    Ok(())
}

/// Hands rows of 8-bit samples to a sink one at a time, as [`feed`] hands the rows of a whole
/// image.
pub(crate) struct Feeder {
    header: Header,
    rows: Rows,
    gray: Vec<u8>,
}

impl Feeder {
    /// A feeder of rows of the samples `header` describes, which must be 8 bits per component and
    /// not a stencil mask.
    pub(crate) fn new(header: &Header) -> Feeder {
        Feeder {
            rows: plan(header),
            gray: vec![WHITE; header.width],
            header: header.clone(),
        }
    }

    /// Hands the pixels of one row, as the samples of each pixel in turn, to `sink`.
    pub(crate) fn push(&mut self, row: &[u8], sink: &mut impl RowSink) -> Result<()> {
        work::add(row.len());
        gray_row(&self.header, &self.rows, row, &mut self.gray);
        sink.push_gray(&self.gray)
    }

    /// Hands one row of white paper to `sink`.
    pub(crate) fn white(&mut self, sink: &mut impl RowSink) -> Result<()> {
        work::add(self.gray.len());
        self.gray.fill(WHITE);
        sink.push_gray(&self.gray)
    }
}

#[cfg(test)]
#[path = "raster.test.rs"]
mod tests;
