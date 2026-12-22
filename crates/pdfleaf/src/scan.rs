//! Reads the text of the images a page shows.
//!
//! A scanned page is an image, so its content shows no glyph. With the `ocr` feature the images
//! the page shows are read with ocrleaf, and the words found join the page's glyphs, as
//! annotation glyphs, where the image lies on the page. A word that lies over text the page
//! draws itself is left out. What an image object read is kept for the whole document, and each
//! call that lays out pages reads only as many pixels as the size of the document allows. Inline
//! images are read the same way for the page that draws them and kept nowhere, and images that
//! make up one page as strips are read as one.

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

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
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
}

impl RowSink for Recognizer {
    fn push_gray(&mut self, row: &[u8]) -> Result<()> {
        self.reader.push_row(row).map_err(|error| ocr_error(&error))
    }

    fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        self.reader
            .push_bits(row)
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

type Key = Vec<(ObjRef, bool)>;

#[derive(Debug, Default)]
struct Memory {
    read: HashMap<Key, Option<Arc<Recognized>>>,
    globals: HashMap<ObjRef, Arc<Mutex<Option<jbig2::Loaded>>>>,
    #[cfg(test)]
    spent: u64,
}

/// What a document has read of its images so far: the words found in each image object, or in
/// each ordered run of image objects read as one, as the page shows it plain or mirrored, or that
/// the image cannot be read.
#[derive(Debug)]
pub(crate) struct Scans {
    budget: u64,
    memory: Mutex<Memory>,
}

impl Scans {
    /// The reads of a document held in `file_bytes` bytes. Each call may read a fixed number of
    /// pixels and a fixed number more for each byte of the file.
    pub(crate) fn new(file_bytes: usize) -> Scans {
        Scans {
            budget: BASE_DOCUMENT_PIXELS
                .saturating_add(PIXELS_PER_FILE_BYTE.saturating_mul(file_bytes as u64)),
            memory: Mutex::default(),
        }
    }

    /// Starts a call that lays out pages, with every pixel one call may read.
    pub(crate) fn call(&self) -> Call<'_> {
        Call {
            scans: self,
            pixels_left: Cell::new(self.budget),
            unpaid: RefCell::default(),
            unpaid_globals: RefCell::default(),
        }
    }

    /// How many pixels have been read so far.
    #[cfg(test)]
    pub(crate) fn spent(&self) -> u64 {
        self.memory().spent
    }

    /// Lets each call from the next on read `budget` pixels.
    #[cfg(test)]
    pub(crate) fn set_budget(&mut self, budget: u64) {
        self.budget = budget;
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One call that lays out pages: how many pixels it may still read, and the images and shared
/// data it left unread because it had none left, which the next call may read.
#[derive(Debug)]
pub(crate) struct Call<'a> {
    scans: &'a Scans,
    pixels_left: Cell<u64>,
    unpaid: RefCell<HashSet<Key>>,
    unpaid_globals: RefCell<HashSet<ObjRef>>,
}

impl Call<'_> {
    fn lookup(&self, key: &[(ObjRef, bool)]) -> Option<Option<Arc<Recognized>>> {
        if self.unpaid.borrow().contains(key) {
            return Some(None);
        }
        self.scans.memory().read.get(key).cloned()
    }

    fn remember(&self, key: Key, read: Option<Arc<Recognized>>) {
        self.scans.memory().read.insert(key, read);
    }

    fn remember_unpaid(&self, key: Key) {
        self.unpaid.borrow_mut().insert(key);
    }

    fn spend_call(&self, pixels: u64) -> std::result::Result<(), Refusal> {
        let left = self.pixels_left.get().checked_sub(pixels);
        self.pixels_left.set(left.ok_or(Refusal::Call)?);
        #[cfg(test)]
        {
            self.scans.memory().spent += pixels;
        }
        Ok(())
    }

    fn spend(&self, pixels: u64, page_left: &mut u64) -> std::result::Result<(), Refusal> {
        if pixels > self.pixels_left.get() {
            return Err(Refusal::Call);
        }
        *page_left = page_left.checked_sub(pixels).ok_or(Refusal::Page)?;
        self.spend_call(pixels)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    Page,
    Call,
}

/// The pixels a page and the call that reads it may still read, which a decoder spends for every
/// pass it makes over an image beyond the first and for the shared data it decodes.
pub(crate) struct Allowance<'a> {
    call: &'a Call<'a>,
    page_left: &'a mut u64,
    refused: Cell<Option<(Refusal, u64)>>,
}

impl<'a> Allowance<'a> {
    /// The allowance of a page with `page_left` pixels left in `call`.
    pub(crate) fn new(call: &'a Call<'a>, page_left: &'a mut u64) -> Self {
        Allowance {
            call,
            page_left,
            refused: Cell::new(None),
        }
    }

    /// Spends `pixels` from the page and the call, or spends nothing and refuses.
    pub(crate) fn pixels(&mut self, pixels: u64) -> Result<()> {
        self.call.spend(pixels, self.page_left).map_err(|refusal| {
            self.refused.set(Some((refusal, pixels)));
            Error::limit("an image needs more pixels than are left")
        })
    }

    /// Spends `pixels` from the call alone, or spends nothing and refuses.
    pub(crate) fn call_pixels(&self, pixels: u64) -> Result<()> {
        self.call.spend_call(pixels).map_err(|refusal| {
            self.refused.set(Some((refusal, pixels)));
            Error::limit("a call needs more pixels than are left")
        })
    }

    fn refused(&self) -> Option<(Refusal, u64)> {
        self.refused.get()
    }

    fn unpaid(&self) -> bool {
        matches!(self.refused(), Some((Refusal::Call, _)))
    }

    fn unpaid_globals(&self, key: ObjRef) -> bool {
        self.call.unpaid_globals.borrow().contains(&key)
    }

    fn refuse_globals(&self, key: ObjRef) -> Error {
        self.call.unpaid_globals.borrow_mut().insert(key);
        self.refused.set(Some((Refusal::Call, 0)));
        Error::limit("the JBIG2 globals need more pixels than are left")
    }

    fn globals_cell(&self, key: ObjRef) -> Arc<Mutex<Option<jbig2::Loaded>>> {
        let mut memory = self.call.scans.memory();
        Arc::clone(memory.globals.entry(key).or_default())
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
    let mut text_reader = Recognizer { reader: ocr };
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
    call: &Call<'_>,
    stream: &Stream,
    header: &raster::Header,
    ctm: &[f64; 6],
    page_left: &mut u64,
) -> Result<std::result::Result<Recognized, Refusal>> {
    let (data, tail) = reader.decode_image(stream, header.decode_limit())?;
    if tail != Tail::Jpx {
        return Err(Error::unsupported("an image does not end in JPXDecode"));
    }
    let plan = jpx::plan(header, &data, dpi(header.width, ctm))?;
    if let Err(refusal) = call.spend(plan.samples(), page_left) {
        return Ok(Err(refusal));
    }
    let size = (plan.width, plan.height);
    read_with(size, dpi(plan.width, ctm), mirrors(ctm), |sink| {
        jpx::feed(&plan, sink)
    })
    .map(Ok)
}

fn read_jpx_object(
    reader: &PageReader<'_>,
    call: &Call<'_>,
    scan: &ScanImage,
    page_left: &mut u64,
) -> Option<Arc<Recognized>> {
    let mirrored = mirrors(&scan.ctm);
    let key = scan.entry.as_reference().map(|key| vec![(key, mirrored)]);
    if let Some(known) = key.as_deref().and_then(|key| call.lookup(key)) {
        return known;
    }
    let read = match prepare(reader, scan) {
        Ok((stream, header)) => {
            match read_jpx(reader, call, &stream, &header, &scan.ctm, page_left) {
                Ok(Err(Refusal::Page)) => return None,
                Ok(Err(Refusal::Call)) => {
                    call.remember_unpaid(key?);
                    return None;
                }
                Err(_) => None,
                Ok(Ok(found)) => Some(Arc::new(found)),
            }
        }
        Err(_) => None,
    };
    if let Some(key) = key {
        call.remember(key, read.clone());
    }
    read
}

fn read_strips(
    reader: &PageReader<'_>,
    call: &Call<'_>,
    joined: &Joined,
    page_left: &mut u64,
) -> Option<Arc<Recognized>> {
    let mirrored = mirrors(&joined.ctm);
    let key = joined.keys().map(|keys| {
        keys.into_iter()
            .map(|key| (key, mirrored))
            .collect::<Vec<_>>()
    });
    if let Some(known) = key.as_deref().and_then(|key| call.lookup(key)) {
        return known;
    }
    let pixels = (joined.width * joined.height) as u64;
    if let Err(refusal) = call.spend(pixels, page_left) {
        if refusal == Refusal::Call {
            call.remember_unpaid(key?);
        }
        return None;
    }
    let dpi = dpi(joined.width, &joined.ctm);
    let mut allowance = Allowance::new(call, page_left);
    let parts: Vec<(&Stream, &raster::Header)> = joined
        .parts
        .iter()
        .map(|strip| (&strip.stream, &strip.header))
        .collect();
    let size = (joined.width, joined.height);
    let read = recognize(reader, &parts, size, dpi, mirrored, &mut allowance);
    let page_could_pay = |(refusal, asked): (Refusal, u64)| {
        refusal == Refusal::Page && pixels.saturating_add(asked) <= MAX_PAGE_PIXELS
    };
    if read.is_err() && allowance.refused().is_some_and(page_could_pay) {
        return None;
    }
    if read.is_err() && allowance.unpaid() {
        call.remember_unpaid(key?);
        return None;
    }
    let read = read.ok().map(Arc::new);
    if let Some(key) = key {
        call.remember(key, read.clone());
    }
    read
}

enum Shown {
    Jpx(ScanImage),
    Strips(Joined),
}

impl Shown {
    fn ctm(&self) -> &[f64; 6] {
        match self {
            Shown::Jpx(scan) => &scan.ctm,
            Shown::Strips(joined) => &joined.ctm,
        }
    }
}

fn shown_images(reader: &PageReader<'_>, scans: Vec<ScanImage>) -> Vec<Shown> {
    let mut shown = Vec::new();
    let mut strips = Vec::new();
    for scan in scans {
        let Ok((stream, header)) = prepare(reader, &scan) else {
            continue;
        };
        if raster::is_jpx(reader, &stream.dict) {
            shown.push(Shown::Jpx(scan));
        } else {
            strips.push(Strip {
                key: scan.entry.as_reference(),
                stream,
                header,
                ctm: scan.ctm,
            });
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
/// its rulings. An image that cannot be read, or that the call has no pixels left for, is
/// skipped.
///
/// A word that lies over a glyph the page drew itself is left out, so a page that has text of
/// its own, or a text layer over its scan, keeps its own text. `displayed` is the size of the
/// displayed page, and words that lie wholly outside it are left out.
pub(crate) fn read_scans(
    reader: &PageReader<'_>,
    call: &Call<'_>,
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
            Shown::Jpx(scan) => read_jpx_object(reader, call, scan, &mut page_left),
            Shown::Strips(joined) => read_strips(reader, call, joined, &mut page_left),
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
