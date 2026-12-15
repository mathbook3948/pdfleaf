//! The samples of a DCTDecode image, decoded to one byte per pixel where the colors allow it and
//! then read like any other raster.
//!
//! The Y, Cb, Cr, and K samples of an Adobe YCCK image become C, M, Y, and K as C = 255 - R,
//! M = 255 - G, and Y = 255 - B of the JFIF conversion, and K stays. A luma of RGB channels that
//! a shared `/Decode` pair maps alike is the same map of the luma, so such an image decodes
//! straight to luma.

use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::error::Error;
use crate::error::Result;
use crate::scan::Allowance;
use crate::scan::RowSink;
use crate::scan::raster;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::raster::Header;
use crate::work;

const MAX_DECODED_BYTES: u64 = raster::MAX_PIXELS;
const MAX_SCANS: usize = 100;

const SOS: u8 = 0xDA;
const EOI: u8 = 0xD9;

fn stands_alone(marker: u8) -> bool {
    marker == 0x01 || (0xD0..=0xD8).contains(&marker)
}

fn scan_count(data: &[u8]) -> usize {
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

fn jpeg_error(error: impl std::fmt::Debug) -> Error {
    Error::damaged(format!("a JPEG image cannot be decoded: {error:?}"))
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

struct Plan {
    out: ColorSpace,
    header: Header,
    ycck: bool,
}

fn plan_of(header: &Header, input: ColorSpace, components: usize) -> Result<Plan> {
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
    let (out, header, ycck) = match (input, &header.colors) {
        (ColorSpace::Luma, _) => (ColorSpace::Luma, header.clone(), false),
        (ColorSpace::YCbCr, Colors::Plain(Base::Rgb)) => {
            match shared_pair(header.decode.as_deref()) {
                Some(decode) => (ColorSpace::Luma, gray_header(decode), false),
                None => (ColorSpace::RGB, header.clone(), false),
            }
        }
        (ColorSpace::RGB, Colors::Plain(Base::Rgb)) => (ColorSpace::RGB, header.clone(), false),
        (ColorSpace::CMYK, Colors::Plain(Base::Cmyk)) => (ColorSpace::CMYK, header.clone(), false),
        (ColorSpace::YCCK, Colors::Plain(Base::Cmyk)) => (ColorSpace::YCCK, header.clone(), true),
        _ => {
            return Err(Error::unsupported(
                "a JPEG image has a color layout that is not read",
            ));
        }
    };
    Ok(Plan { out, header, ycck })
}

/// Decodes `data` as the JPEG image `header` describes and hands every row to `sink` as 8-bit
/// gray.
///
/// The decoder reads the JPEG header first, and the image is refused unless its size is the size
/// the dictionary gives and its decoded bytes fit the pixel cap. YCbCr and RGB images that map
/// all channels alike decode straight to luma. The samples of a CMYK or YCCK image are the
/// stored ink values, and only the image's `/Decode` array inverts them. Every scan beyond the
/// first, counted from the markers before decoding, spends the pixels of the image again from
/// `allowance`.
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
    let options = DecoderOptions::default()
        .set_max_width(raster::MAX_SIDE)
        .set_max_height(raster::MAX_SIDE)
        .jpeg_set_max_scans(MAX_SCANS);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), options);
    decoder.decode_headers().map_err(jpeg_error)?;
    let info = decoder
        .info()
        .ok_or_else(|| Error::damaged("a JPEG image has no header"))?;
    if (usize::from(info.width), usize::from(info.height)) != (header.width, header.height) {
        return Err(Error::damaged(
            "a JPEG image has another size than its dictionary",
        ));
    }
    let input = decoder
        .input_colorspace()
        .ok_or_else(|| Error::damaged("a JPEG image has no color space"))?;
    let plan = plan_of(header, input, usize::from(info.components))?;
    let pixels = (header.width * header.height) as u64;
    if pixels * plan.out.num_components() as u64 > MAX_DECODED_BYTES {
        return Err(Error::limit("a JPEG image decodes to too many bytes"));
    }
    let extra = (scan_count(data).saturating_sub(1) as u64).saturating_mul(pixels);
    allowance.pixels(extra)?;
    work::add(usize::try_from(extra).unwrap_or(usize::MAX));
    decoder.set_options(options.jpeg_set_out_colorspace(plan.out));
    let mut samples = vec![0; pixels as usize * plan.out.num_components()];
    decoder.decode_into(&mut samples).map_err(jpeg_error)?;
    work::add(samples.len());
    if plan.ycck {
        ycck_to_cmyk(&mut samples);
    }
    raster::feed(&plan.header, &samples, sink)
}

#[cfg(test)]
#[path = "jpeg.test.rs"]
mod tests;
