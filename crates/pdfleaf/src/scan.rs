//! Reads the text of the images a page shows.
//!
//! A scanned page is an image, so its content shows no glyph. With the `ocr` feature the images
//! the page shows are read with ocrleaf, and the words found join the page's glyphs, as
//! annotation glyphs, where the image lies on the page. A word that lies over text the page
//! draws itself is left out. What an image object read is kept for the whole document, and a
//! document reads only as many pixels as its size allows. Inline images are read the same way for
//! the page that draws them and kept nowhere, and inline strips that make up one image are read
//! as one.

mod dct;
mod fax;
mod inline;
mod jbig2;
mod jpeg;
mod jpx;
mod mirror;
mod overlap;
mod place;
mod raster;
mod strips;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use crate::error::Error;
use crate::error::Result;
use crate::filter::Tail;
use crate::scan::mirror::Mirror;
use crate::scan::mirror::mirrors;
use crate::scan::overlap::Cover;
use crate::scan::place::Found;
use crate::scan::place::Frame;
use crate::scan::strips::Joined;
use crate::scan::strips::Strip;
use crate::store::PageReader;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::text::PageContent;
use crate::text::ScanImage;
use crate::work;

pub(crate) use inline::resource_space as inline_resource_space;
pub(crate) use inline::stream as inline_stream;

const MAX_READ_IMAGES: usize = 8;
const MAX_PAGE_PIXELS: u64 = 60_000_000;
const BASE_DOCUMENT_PIXELS: u64 = 60_000_000;
pub(crate) const PIXELS_PER_FILE_BYTE: u64 = 1000;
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

#[derive(Debug)]
struct Recognized {
    found: Found,
    width: f64,
    height: f64,
}

#[derive(Debug)]
struct Memory {
    #[cfg(test)]
    budget: u64,
    read: HashMap<(ObjRef, bool), Option<Arc<Recognized>>>,
    globals: HashMap<ObjRef, Arc<OnceLock<jbig2::Loaded>>>,
    pixels_left: u64,
}

/// What a document has read of its images so far: the words found in each image object, as the
/// page shows it plain or mirrored, or that the image cannot be read, and how many pixels the document may still read.
#[derive(Debug)]
pub(crate) struct Scans {
    memory: Mutex<Memory>,
}

impl Scans {
    /// The reads of a document held in `file_bytes` bytes, which may read a fixed number of pixels
    /// and a fixed number more for each byte of the file.
    pub(crate) fn new(file_bytes: usize) -> Scans {
        let budget = BASE_DOCUMENT_PIXELS
            .saturating_add(PIXELS_PER_FILE_BYTE.saturating_mul(file_bytes as u64));
        Scans {
            memory: Mutex::new(Memory {
                #[cfg(test)]
                budget,
                read: HashMap::new(),
                globals: HashMap::new(),
                pixels_left: budget,
            }),
        }
    }

    /// How many pixels have been read so far.
    #[cfg(test)]
    pub(crate) fn spent(&self) -> u64 {
        let memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.budget - memory.pixels_left
    }

    fn lookup(&self, key: (ObjRef, bool)) -> Option<Option<Arc<Recognized>>> {
        let memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.read.get(&key).cloned()
    }

    fn remember(&self, key: (ObjRef, bool), read: Option<Arc<Recognized>>) {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.read.insert(key, read);
    }

    fn globals_cell(&self, key: ObjRef) -> Arc<OnceLock<jbig2::Loaded>> {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(memory.globals.entry(key).or_default())
    }

    fn spend_document(&self, pixels: u64) -> bool {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        match memory.pixels_left.checked_sub(pixels) {
            Some(document) => {
                memory.pixels_left = document;
                true
            }
            None => false,
        }
    }

    fn spend(&self, pixels: u64, page_left: &mut u64) -> bool {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        match (
            page_left.checked_sub(pixels),
            memory.pixels_left.checked_sub(pixels),
        ) {
            (Some(page), Some(document)) => {
                *page_left = page;
                memory.pixels_left = document;
                true
            }
            _ => false,
        }
    }
}

/// The pixels a page and its document may still read, which a decoder spends for every pass it
/// makes over an image beyond the first and for the shared data it decodes.
pub(crate) struct Allowance<'a> {
    scans: &'a Scans,
    page_left: &'a mut u64,
}

impl<'a> Allowance<'a> {
    /// The allowance of a page with `page_left` pixels left in a document that `scans` tracks.
    pub(crate) fn new(scans: &'a Scans, page_left: &'a mut u64) -> Self {
        Allowance { scans, page_left }
    }

    /// Spends `pixels` from the page and the document, or spends nothing and refuses.
    pub(crate) fn pixels(&mut self, pixels: u64) -> Result<()> {
        if self.scans.spend(pixels, self.page_left) {
            Ok(())
        } else {
            Err(Error::limit("an image needs more pixels than are left"))
        }
    }

    /// Spends `pixels` from the document alone, or spends nothing and refuses.
    pub(crate) fn document_pixels(&self, pixels: u64) -> Result<()> {
        if self.scans.spend_document(pixels) {
            Ok(())
        } else {
            Err(Error::limit("a document needs more pixels than are left"))
        }
    }

    fn globals_cell(&self, key: ObjRef) -> Arc<OnceLock<jbig2::Loaded>> {
        self.scans.globals_cell(key)
    }
}

fn prepare(reader: &PageReader<'_>, scan: &ScanImage) -> Result<(Stream, raster::Header)> {
    let Object::Stream(stream) = reader.resolve(&scan.entry)? else {
        return Err(Error::damaged("an image is not a stream"));
    };
    let header = raster::Header::read(reader, &stream.dict)?;
    Ok((stream, header))
}

fn read_with(
    size: (usize, usize),
    dpi: u32,
    mirrored: bool,
    feed: impl FnOnce(&mut Mirror<'_, Recognizer>) -> Result<()>,
) -> Result<Recognized> {
    let (width, height) = size;
    let ocr = ocrleaf::Reader::new(width, height, Some(dpi), &ocrleaf::Options::default())
        .map_err(|error| ocr_error(&error))?;
    let mut text_reader = Recognizer {
        reader: ocr,
        gray: vec![u8::MAX; width],
    };
    feed(&mut Mirror::new(&mut text_reader, width, mirrored))?;
    let text = text_reader
        .reader
        .finish()
        .map_err(|error| ocr_error(&error))?;
    Ok(Recognized {
        found: Found::of(&text),
        width: width as f64,
        height: height as f64,
    })
}

fn recognize(
    reader: &PageReader<'_>,
    parts: &[(&Stream, &raster::Header)],
    size: (usize, usize),
    dpi: u32,
    mirrored: bool,
    allowance: &mut Allowance<'_>,
) -> Result<Recognized> {
    read_with(size, dpi, mirrored, |sink| {
        for (stream, header) in parts {
            let (data, tail) = reader.decode_image(stream, header.decode_limit())?;
            match &tail {
                Tail::Samples => raster::feed(header, &data, sink)?,
                Tail::Ccitt(parms) => fax::feed(header, &data, parms, sink)?,
                Tail::Jbig2(parms) => jbig2::feed(reader, allowance, header, &data, parms, sink)?,
                Tail::Dct => jpeg::feed(allowance, header, &data, sink)?,
                Tail::Jpx => {
                    return Err(Error::unsupported("a JPEG 2000 image is not a strip"));
                }
            }
        }
        Ok(())
    })
}

fn read_jpx(
    reader: &PageReader<'_>,
    scans: &Scans,
    stream: &Stream,
    header: &raster::Header,
    ctm: &[f64; 6],
    page_left: &mut u64,
) -> Result<Option<Recognized>> {
    let (data, tail) = reader.decode_image(stream, header.decode_limit())?;
    if tail != Tail::Jpx {
        return Err(Error::unsupported("an image does not end in JPXDecode"));
    }
    let plan = jpx::plan(header, &data, dpi(header.width, ctm))?;
    if !scans.spend(plan.samples(), page_left) {
        return Ok(None);
    }
    let size = (plan.width, plan.height);
    read_with(size, dpi(plan.width, ctm), mirrors(ctm), |sink| {
        jpx::feed(&plan, sink)
    })
    .map(Some)
}

fn read_object(
    reader: &PageReader<'_>,
    scans: &Scans,
    scan: &ScanImage,
    page_left: &mut u64,
) -> Option<Arc<Recognized>> {
    let mirrored = mirrors(&scan.ctm);
    let key = scan.entry.as_reference().map(|key| (key, mirrored));
    if let Some(known) = key.and_then(|key| scans.lookup(key)) {
        return known;
    }
    let read = match prepare(reader, scan) {
        Ok((stream, header)) if raster::is_jpx(reader, &stream.dict) => {
            match read_jpx(reader, scans, &stream, &header, &scan.ctm, page_left) {
                Ok(None) => return None,
                Ok(Some(found)) => Some(Arc::new(found)),
                Err(_) => None,
            }
        }
        Ok((stream, header)) => {
            let pixels = (header.width * header.height) as u64;
            if !scans.spend(pixels, page_left) {
                return None;
            }
            let dpi = dpi(header.width, &scan.ctm);
            let mut allowance = Allowance::new(scans, page_left);
            let size = (header.width, header.height);
            recognize(
                reader,
                &[(&stream, &header)],
                size,
                dpi,
                mirrored,
                &mut allowance,
            )
            .ok()
            .map(Arc::new)
        }
        Err(_) => None,
    };
    if let Some(key) = key {
        scans.remember(key, read.clone());
    }
    read
}

fn read_strips(
    reader: &PageReader<'_>,
    scans: &Scans,
    joined: &Joined,
    page_left: &mut u64,
) -> Option<Arc<Recognized>> {
    let pixels = (joined.width * joined.height) as u64;
    if !scans.spend(pixels, page_left) {
        return None;
    }
    let dpi = dpi(joined.width, &joined.ctm);
    let mut allowance = Allowance::new(scans, page_left);
    let parts: Vec<(&Stream, &raster::Header)> = joined
        .parts
        .iter()
        .map(|strip| (&strip.stream, &strip.header))
        .collect();
    let size = (joined.width, joined.height);
    recognize(
        reader,
        &parts,
        size,
        dpi,
        mirrors(&joined.ctm),
        &mut allowance,
    )
    .ok()
    .map(Arc::new)
}

enum Shown {
    Object(ScanImage),
    Strips(Joined),
}

impl Shown {
    fn ctm(&self) -> &[f64; 6] {
        match self {
            Shown::Object(scan) => &scan.ctm,
            Shown::Strips(joined) => &joined.ctm,
        }
    }
}

fn shown_images(reader: &PageReader<'_>, scans: Vec<ScanImage>) -> Vec<Shown> {
    let mut shown = Vec::new();
    let mut strips = Vec::new();
    for scan in scans {
        if matches!(scan.entry, Object::Stream(_)) {
            if let Ok((stream, header)) = prepare(reader, &scan) {
                strips.push(Strip {
                    stream,
                    header,
                    ctm: scan.ctm,
                });
            }
        } else {
            shown.push(Shown::Object(scan));
        }
    }
    shown.extend(strips::join(strips).into_iter().map(Shown::Strips));
    shown
}

fn area(shown: &Shown) -> f64 {
    let [a, b, c, d, ..] = shown.ctm();
    (a * d - b * c).abs()
}

/// Reads the images a page shows and adds the words found to its glyphs and the rules found to
/// its rulings. An image that cannot be read, or that the document has no pixels left for, is
/// skipped.
///
/// A word that lies over a glyph the page drew itself is left out, so a page that has text of
/// its own, or a text layer over its scan, keeps its own text. `displayed` is the size of the
/// displayed page, and words that lie wholly outside it are left out.
pub(crate) fn read_scans(
    reader: &PageReader<'_>,
    scans: &Scans,
    content: &mut PageContent,
    displayed: (f64, f64),
) {
    if content.scans.is_empty() {
        return;
    }
    let cover = Cover::of(&content.chars);
    let mut shown = shown_images(reader, std::mem::take(&mut content.scans));
    shown.sort_by(|first, second| area(second).total_cmp(&area(first)));
    let mut page_left = MAX_PAGE_PIXELS;
    let mut run = content
        .chars
        .iter()
        .map(|glyph| glyph.run)
        .max()
        .map_or(0, |last| last + 1);
    for image in shown.iter().take(MAX_READ_IMAGES) {
        let read = match image {
            Shown::Object(scan) => read_object(reader, scans, scan, &mut page_left),
            Shown::Strips(joined) => read_strips(reader, scans, joined, &mut page_left),
        };
        if let Some(read) = read {
            let frame = Frame {
                ctm: *image.ctm(),
                width: read.width,
                height: read.height,
            };
            place::place(&read.found, &frame, displayed, &cover, &mut run, content);
        }
    }
}

#[cfg(test)]
#[path = "scan.test.rs"]
mod tests;
