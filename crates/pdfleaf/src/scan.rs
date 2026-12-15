//! Reads the text of the images of a page that draws no text of its own.
//!
//! A scanned page is an image, so its content shows no glyph. With the `ocr` feature the images
//! the page shows are read with ocrleaf, and the words found join the page's glyphs as if the
//! page had drawn them, where the image lies on the page.

mod fax;
mod place;
mod raster;

use crate::error::Error;
use crate::error::Result;
use crate::scan::place::Found;
use crate::scan::place::Frame;
use crate::store::PageReader;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::PageContent;
use crate::text::ScanImage;
use crate::work;

const MAX_READ_IMAGES: usize = 8;
const MAX_PAGE_PIXELS: u64 = 60_000_000;
const MAX_DPI: f64 = 100_000.0;

/// Where the rows of an image go.
pub(crate) trait RowSink {
    /// The next row of 8-bit gray, 0 black and 255 white.
    fn push_gray(&mut self, row: &[u8]) -> Result<()>;

    /// The next row of packed 1-bit pixels, 0 black and 1 white, first pixel in the high bit.
    fn push_bits(&mut self, row: &[u8]) -> Result<()>;
}

fn ocr_error(error: &ocrleaf::Error) -> Error {
    Error::damaged(format!("the image cannot be read as text: {error}"))
}

struct Recognizer {
    reader: ocrleaf::Reader,
    gray: Vec<u8>,
}

impl RowSink for Recognizer {
    fn push_gray(&mut self, row: &[u8]) -> Result<()> {
        self.reader.push_row(row).map_err(|error| ocr_error(&error))
    }

    fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        for (at, pixel) in self.gray.iter_mut().enumerate() {
            let white = row
                .get(at >> 3)
                .is_some_and(|byte| byte & (0x80 >> (at & 7)) != 0);
            *pixel = if white { u8::MAX } else { 0 };
        }
        work::add(self.gray.len());
        self.reader
            .push_row(&self.gray)
            .map_err(|error| ocr_error(&error))
    }
}

fn dpi(width: usize, ctm: &[f64; 6]) -> u32 {
    let inches = ctm[0].hypot(ctm[1]) / 72.0;
    let dots = (width as f64 / inches).round();
    if dots.is_finite() {
        dots.clamp(1.0, MAX_DPI) as u32
    } else {
        1
    }
}

fn read_image(
    reader: &PageReader<'_>,
    scan: &ScanImage,
    pixels_left: &mut u64,
) -> Result<(Found, Frame)> {
    let Object::Stream(stream) = reader.resolve(&scan.entry)? else {
        return Err(Error::damaged("an image is not a stream"));
    };
    let header = raster::Header::read(reader, &stream.dict)?;
    let pixels = (header.width * header.height) as u64;
    *pixels_left = pixels_left
        .checked_sub(pixels)
        .ok_or_else(|| Error::limit("the page shows more image pixels than pdfleaf reads"))?;
    let (data, parms) = reader.decode_image(&stream, header.decode_limit())?;
    let reader = ocrleaf::Reader::new(
        header.width,
        header.height,
        Some(dpi(header.width, &scan.ctm)),
        &ocrleaf::Options::default(),
    )
    .map_err(|error| ocr_error(&error))?;
    let mut text_reader = Recognizer {
        reader,
        gray: vec![u8::MAX; header.width],
    };
    match &parms {
        Some(parms) => fax::feed(&header, &data, parms, &mut text_reader)?,
        None => raster::feed(&header, &data, &mut text_reader)?,
    }
    let text = text_reader
        .reader
        .finish()
        .map_err(|error| ocr_error(&error))?;
    let found = Found::of(&text);
    let frame = Frame {
        ctm: scan.ctm,
        width: header.width as f64,
        height: header.height as f64,
    };
    Ok((found, frame))
}

fn has_text(content: &PageContent) -> bool {
    content
        .chars
        .iter()
        .any(|glyph| glyph.text.chars().any(|letter| !letter.is_whitespace()))
}

fn area(scan: &ScanImage) -> f64 {
    let [a, b, c, d, ..] = scan.ctm;
    (a * d - b * c).abs()
}

/// Reads the images of a page whose content shows no text and adds the words found to its
/// glyphs and the rules found to its rulings. An image that cannot be read is skipped.
///
/// `displayed` is the size of the displayed page, and words that lie wholly outside it are left
/// out.
pub(crate) fn read_scans(
    reader: &PageReader<'_>,
    content: &mut PageContent,
    displayed: (f64, f64),
) {
    if content.scans.is_empty() || has_text(content) {
        return;
    }
    let mut scans = std::mem::take(&mut content.scans);
    scans.sort_by(|first, second| area(second).total_cmp(&area(first)));
    let mut pixels_left = MAX_PAGE_PIXELS;
    let mut run = content
        .chars
        .iter()
        .map(|glyph| glyph.run)
        .max()
        .map_or(0, |last| last + 1);
    for scan in scans.iter().take(MAX_READ_IMAGES) {
        if let Ok((found, frame)) = read_image(reader, scan, &mut pixels_left) {
            place::place(&found, &frame, displayed, &mut run, content);
        }
    }
}

#[cfg(test)]
#[path = "scan.test.rs"]
mod tests;
