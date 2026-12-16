//! The samples of a DCTDecode image, decoded to one byte per pixel where the colors allow it and
//! then read like any other raster.
//!
//! The Y, Cb, Cr, and K samples of an Adobe YCCK image become C, M, Y, and K as C = 255 - R,
//! M = 255 - G, and Y = 255 - B of the JFIF conversion, and K stays. A luma of RGB channels that
//! a shared `/Decode` pair maps alike is the same map of the luma, so such an image decodes
//! straight to luma.

use crate::error::Error;
use crate::error::Result;
use crate::scan::Allowance;
use crate::scan::RowSink;
use crate::scan::dct::Decoder;
use crate::scan::dct::Info;
use crate::scan::dct::Keep;
use crate::scan::raster;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::raster::Feeder;
use crate::scan::raster::Header;
use crate::work;

const MAX_DECODED_BYTES: u64 = raster::MAX_PIXELS;

const SOS: u8 = 0xDA;
const EOI: u8 = 0xD9;

fn stands_alone(marker: u8) -> bool {
    marker == 0x01 || (0xD0..=0xD8).contains(&marker)
}

pub(super) fn scan_count(data: &[u8]) -> usize {
    let mut scans = 0;
    let mut at = 0;
    while let Some(offset) = data
        .get(at..)
        .and_then(|rest| rest.iter().position(|byte| *byte == 0xFF))
    {
        at += offset + 1;
        let Some(&marker) = data.get(at) else { break };
        at += 1;
        match marker {
            0x00 | 0xFF => at -= usize::from(marker == 0xFF),
            EOI => break,
            marker if stands_alone(marker) => {}
            marker => {
                let Some(length) = data.get(at..at + 2) else {
                    break;
                };
                at += usize::from(u16::from_be_bytes([length[0], length[1]]));
                scans += usize::from(marker == SOS);
            }
        }
    }
    scans
}

fn clamp(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

fn ycck_to_cmyk(samples: &mut [u8]) {
    for pixel in samples.as_chunks_mut::<4>().0 {
        let luma = i32::from(pixel[0]) << 16;
        let blue = i32::from(pixel[1]) - 128;
        let red = i32::from(pixel[2]) - 128;
        let r = clamp((luma + 91_881 * red + 32_768) >> 16);
        let g = clamp((luma - 22_554 * blue - 46_802 * red + 32_768) >> 16);
        let b = clamp((luma + 116_130 * blue + 32_768) >> 16);
        pixel[0] = 255 - r;
        pixel[1] = 255 - g;
        pixel[2] = 255 - b;
    }
}

fn shared_pair(decode: Option<&[f64]>) -> Option<Option<Vec<f64>>> {
    match decode {
        None => Some(None),
        Some(pairs) => {
            let first = pairs.get(..2)?;
            pairs
                .as_chunks::<2>()
                .0
                .iter()
                .all(|pair| pair == first)
                .then(|| Some(first.to_vec()))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Space {
    Luma,
    YCbCr,
    Rgb,
    Cmyk,
    Ycck,
}

fn space_of(info: &Info) -> Result<Space> {
    match info.ids.len() {
        1 => Ok(Space::Luma),
        3 => Ok(match info.adobe_transform {
            Some(0) => Space::Rgb,
            Some(_) => Space::YCbCr,
            None if info.jfif => Space::YCbCr,
            None if info.ids == *b"RGB" => Space::Rgb,
            None => Space::YCbCr,
        }),
        4 => Ok(match info.adobe_transform {
            Some(2) => Space::Ycck,
            _ => Space::Cmyk,
        }),
        _ => Err(Error::unsupported(
            "a JPEG image has a number of components that is not read",
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    Luma,
    Rgb,
    Ycc,
    Cmyk,
    Ycck,
}

impl Out {
    fn components(self) -> usize {
        match self {
            Out::Luma => 1,
            Out::Rgb | Out::Ycc => 3,
            Out::Cmyk | Out::Ycck => 4,
        }
    }
}

struct Plan {
    out: Out,
    header: Header,
}

fn plan_of(header: &Header, input: Space, components: usize) -> Result<Plan> {
    if components != header.components() {
        return Err(Error::damaged(
            "a JPEG image holds another number of components than its color space",
        ));
    }
    let gray_header = |decode| Header {
        colors: Colors::Plain(Base::Gray),
        decode,
        ..header.clone()
    };
    let (out, header) = match (input, &header.colors) {
        (Space::Luma, _) => (Out::Luma, header.clone()),
        (Space::YCbCr, Colors::Plain(Base::Rgb)) => match shared_pair(header.decode.as_deref()) {
            Some(decode) => (Out::Luma, gray_header(decode)),
            None => (Out::Ycc, header.clone()),
        },
        (Space::Rgb, Colors::Plain(Base::Rgb)) => (Out::Rgb, header.clone()),
        (Space::Cmyk, Colors::Plain(Base::Cmyk)) => (Out::Cmyk, header.clone()),
        (Space::Ycck, Colors::Plain(Base::Cmyk)) => (Out::Ycck, header.clone()),
        _ => {
            return Err(Error::unsupported(
                "a JPEG image has a color layout that is not read",
            ));
        }
    };
    Ok(Plan { out, header })
}

fn ycc_to_rgb(samples: &mut [u8]) {
    for pixel in samples.as_chunks_mut::<3>().0 {
        let luma = i32::from(pixel[0]) << 16;
        let blue = i32::from(pixel[1]) - 128;
        let red = i32::from(pixel[2]) - 128;
        pixel[0] = clamp((luma + 91_881 * red + 32_768) >> 16);
        pixel[1] = clamp((luma - 22_554 * blue - 46_802 * red + 32_768) >> 16);
        pixel[2] = clamp((luma + 116_130 * blue + 32_768) >> 16);
    }
}

/// Decodes `data` as the JPEG image `header` describes and hands every row to `sink` as 8-bit
/// gray.
///
/// The decoder reads the JPEG header first, and the image is refused unless its size is the size
/// the dictionary gives and its decoded bytes fit the pixel cap. YCbCr and RGB images that map
/// all channels alike decode straight to luma. The samples of a CMYK or YCCK image are the
/// stored ink values, and only the image's `/Decode` array inverts them. Every scan beyond the
/// first, counted from the markers before decoding, spends the pixels of the image again from
/// `allowance`. Rows are handed on as they are decoded. An image that ends early keeps the rows
/// it decoded and reads white below them, unless they are fewer than half the rows.
pub(crate) fn feed(
    allowance: &mut Allowance<'_>,
    header: &Header,
    data: &[u8],
    sink: &mut impl RowSink,
) -> Result<()> {
    if header.bits != 8 || matches!(header.colors, Colors::Mask) {
        return Err(Error::unsupported(
            "a JPEG image is not 8 bits per component",
        ));
    }
    work::add(data.len());
    let decoder = Decoder::new(data)?;
    let info = decoder.info();
    if (info.width, info.height) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JPEG image has another size than its dictionary",
        ));
    }
    let plan = plan_of(header, space_of(&info)?, info.ids.len())?;
    let pixels = (header.width * header.height) as u64;
    if pixels * plan.out.components() as u64 > MAX_DECODED_BYTES {
        return Err(Error::limit("a JPEG image decodes to too many bytes"));
    }
    let extra = (scan_count(data).saturating_sub(1) as u64).saturating_mul(pixels);
    allowance.pixels(extra)?;
    work::add(usize::try_from(extra).unwrap_or(usize::MAX));
    let mut feeder = Feeder::new(&plan.header);
    let keep = if plan.out == Out::Luma {
        Keep::First
    } else {
        Keep::All
    };
    let rows = decoder.decode(keep, |row| {
        match plan.out {
            Out::Ycc => ycc_to_rgb(row),
            Out::Ycck => ycck_to_cmyk(row),
            Out::Luma | Out::Rgb | Out::Cmyk => {}
        }
        feeder.push(row, sink)
    })?;
    if rows * 2 < header.height {
        return Err(Error::damaged(
            "a JPEG image holds fewer than half its rows",
        ));
    }
    for _ in rows..header.height {
        feeder.white(sink)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "jpeg.test.rs"]
pub(super) mod tests;
