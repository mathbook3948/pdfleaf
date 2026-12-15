//! The samples of a JPXDecode image, decoded at the smallest resolution the recognizer can use
//! and then read like any other raster.
//!
//! A JPEG 2000 codestream holds its image as wavelet resolution levels, and the decoder can leave
//! the finest levels out, which halves each side of the picture for every level left out. The
//! `/Decode` array and the `/SMaskInData` entry are not read, and a colour space the dictionary
//! gives replaces the one the codestream names.

use hayro_jpeg2000::DecodeSettings;
use hayro_jpeg2000::DecoderContext;
use hayro_jpeg2000::Image;

use crate::error::Error;
use crate::error::Result;
use crate::scan::RowSink;
use crate::scan::raster;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::raster::Header;
use crate::work;

const WORKING_DPI: u32 = 300;
const MAX_COMPONENTS: usize = 5;
const MAX_SAMPLES: u64 = raster::MAX_PIXELS;
const SIZ_MARKER: [u8; 4] = [0xFF, 0x4F, 0xFF, 0x51];
const COMPONENT_COUNT_AT: usize = 40;
const CODESTREAM_BOX: &[u8; 4] = b"jp2c";
const FILE_SIGNATURE: [u8; 8] = [0, 0, 0, 12, b'j', b'P', b' ', b' '];
const BOX_HEADER: usize = 8;
const LONG_BOX_HEADER: usize = 16;

fn jpx_error(error: impl std::fmt::Debug) -> Error {
    Error::damaged(format!("a JPEG 2000 image cannot be decoded: {error:?}"))
}

fn be32(bytes: &[u8]) -> Option<usize> {
    let array: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(array)).ok()
}

fn box_length(rest: &[u8]) -> Option<usize> {
    match be32(rest)? {
        0 => Some(rest.len()),
        1 => {
            let long: [u8; 8] = rest.get(8..LONG_BOX_HEADER)?.try_into().ok()?;
            usize::try_from(u64::from_be_bytes(long)).ok()
        }
        length => Some(length),
    }
}

fn codestreams(data: &[u8]) -> Vec<&[u8]> {
    if !data.starts_with(&FILE_SIGNATURE) {
        return vec![data];
    }
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rest) = data.get(at..).filter(|rest| rest.len() >= BOX_HEADER) {
        let long = be32(rest) == Some(1);
        let header = if long { LONG_BOX_HEADER } else { BOX_HEADER };
        let Some(length) = box_length(rest) else {
            break;
        };
        let length = length.max(header).min(rest.len());
        if rest.get(4..8) == Some(CODESTREAM_BOX) {
            found.extend(rest.get(header..length));
        }
        at += length;
    }
    found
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
    image: Image<'a>,
    rows: Header,
    pub(crate) width: usize,
    pub(crate) height: usize,
    components: usize,
}

impl Plan<'_> {
    /// How many samples decoding the image produces.
    pub(crate) fn samples(&self) -> u64 {
        (self.width * self.height) as u64 * self.components as u64
    }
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
    let settings = DecodeSettings {
        resolve_palette_indices: !indexed,
        strict: false,
        target_resolution: None,
        cancel: None,
    };
    let full = Image::new(data, &settings).map_err(jpx_error)?;
    if (full.width() as usize, full.height() as usize) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JPEG 2000 image has another size than its dictionary",
        ));
    }
    let skip = levels_to_skip(dpi);
    let image = if skip == 0 {
        full
    } else {
        let side = |pixels: usize| u32::try_from(pixels >> skip).unwrap_or(u32::MAX).max(1);
        let reduced = DecodeSettings {
            target_resolution: Some((side(header.width), side(header.height))),
            ..settings
        };
        Image::new(data, &reduced).map_err(jpx_error)?
    };
    let base = base_of(image.color_space().num_channels())?;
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
    let (width, height) = (image.width() as usize, image.height() as usize);
    let plan = Plan {
        rows: Header {
            width,
            height: 1,
            bits: 8,
            colors,
            decode: None,
        },
        image,
        width,
        height,
        components,
    };
    if plan.samples() > MAX_SAMPLES {
        return Err(Error::limit(
            "a JPEG 2000 image decodes to too many samples",
        ));
    }
    Ok(plan)
}

fn scale_of(bit_depth: u8, indexed: bool) -> f32 {
    if indexed {
        1.0
    } else {
        255.0 / ((1u64 << bit_depth.min(63)) - 1) as f32
    }
}

/// Decodes the image `plan` describes and hands every row to `sink` as 8-bit gray.
///
/// Sample values are scaled to 8 bits, except for the indices of an indexed color space, and an
/// alpha channel is dropped.
pub(crate) fn feed(plan: &Plan<'_>, sink: &mut impl RowSink) -> Result<()> {
    let indexed = matches!(plan.rows.colors, Colors::Indexed { .. });
    let channels = plan.rows.components();
    let mut context = DecoderContext::default();
    let decoded = plan.image.decode(&mut context).map_err(jpx_error)?;
    let planes = decoded.components();
    let held = planes.get(..channels).ok_or_else(|| {
        Error::damaged("a JPEG 2000 image holds fewer components than its color space")
    })?;
    let pixels = plan.width * plan.height;
    if held
        .iter()
        .any(|component| component.samples().len() < pixels)
    {
        return Err(Error::damaged(
            "a JPEG 2000 component is shorter than its image",
        ));
    }
    work::add(pixels * channels);
    let mut row = vec![0u8; plan.width * channels];
    for y in 0..plan.height {
        for (at, component) in held.iter().enumerate() {
            let scale = scale_of(component.bit_depth(), indexed);
            let samples = &component.samples()[y * plan.width..(y + 1) * plan.width];
            for (x, sample) in samples.iter().enumerate() {
                row[x * channels + at] = (sample * scale + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
        raster::feed(&plan.rows, &row, sink)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "jpx.test.rs"]
mod tests;
