//! The samples are the files `tests/fixtures/jbig2-samples.py` writes, 32 pixels wide and 16
//! high, with a black block on the left half and white paper on the right.

use super::*;
use crate::ErrorKind;
use crate::scan::MAX_PAGE_PIXELS;
use crate::scan::raster;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::tests::Recorder;
use crate::scan::tests::allowed;
use crate::scan::tests::dict;
use crate::syntax::object::Stream;
use std::sync::Arc;

const GENERIC: &[u8] = include_bytes!("../../tests/fixtures/jbig2-generic.jb2");
const SYMBOLS: &[u8] = include_bytes!("../../tests/fixtures/jbig2-symbols.jb2");
const GLOBALS: &[u8] = include_bytes!("../../tests/fixtures/jbig2-globals.jb2");

struct Pool(Option<Object>);

impl Resolve for Pool {
    fn resolve(&self, object: &Object) -> Result<Object> {
        match object {
            Object::Reference(_) => Ok(self.0.clone().unwrap_or(Object::Null)),
            other => Ok(other.clone()),
        }
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }
}

fn stream_of(bytes: &[u8]) -> Object {
    Object::Stream(Stream {
        dict: Dictionary::new(),
        raw: Arc::from(bytes),
    })
}

fn header(colors: Colors, decode: Option<&[f64]>) -> Header {
    Header {
        width: 32,
        height: 16,
        bits: 1,
        colors,
        decode: decode.map(<[f64]>::to_vec),
    }
}

fn plain() -> Header {
    header(Colors::Plain(Base::Gray), None)
}

fn globals_parms() -> Dictionary {
    dict(&[(
        "JBIG2Globals",
        Object::Reference(crate::syntax::object::ObjRef {
            number: 9,
            generation: 0,
        }),
    )])
}

fn read(pool: &Pool, header: &Header, data: &[u8], parms: &Dictionary) -> Result<Recorder> {
    let mut recorder = Recorder::default();
    allowed(MAX_PAGE_PIXELS, |allowance| {
        feed(pool, allowance, header, data, parms, &mut recorder)
    })
    .0
    .map(|()| recorder)
}

fn black_block_then_paper() -> Vec<Vec<u8>> {
    vec![vec![0x00, 0x00, 0xFF, 0xFF]; 16]
}

fn paper_then_black_block() -> Vec<Vec<u8>> {
    vec![vec![0xFF, 0xFF, 0x00, 0x00]; 16]
}

#[test]
fn a_decoded_black_pixel_is_ink_under_the_default_decode() {
    let recorded = read(&Pool(None), &plain(), GENERIC, &Dictionary::new()).unwrap();
    assert_eq!(recorded.bits, black_block_then_paper());
    assert!(recorded.gray.is_empty());
}

#[test]
fn decode_swaps_the_polarity_of_a_jbig2_image() {
    let swapped = header(Colors::Plain(Base::Gray), Some(&[1.0, 0.0]));
    let recorded = read(&Pool(None), &swapped, GENERIC, &Dictionary::new()).unwrap();
    assert_eq!(recorded.bits, paper_then_black_block());
}

#[test]
fn a_stencil_mask_reads_like_a_gray_jbig2_image() {
    let mask = header(Colors::Mask, None);
    let recorded = read(&Pool(None), &mask, GENERIC, &Dictionary::new()).unwrap();
    assert_eq!(recorded.bits, black_block_then_paper());
    let swapped = header(Colors::Mask, Some(&[1.0, 0.0]));
    let recorded = read(&Pool(None), &swapped, GENERIC, &Dictionary::new()).unwrap();
    assert_eq!(recorded.bits, paper_then_black_block());
}

#[test]
fn the_global_segments_complete_a_page_that_draws_their_symbols() {
    let pool = Pool(Some(stream_of(GLOBALS)));
    let recorded = read(&pool, &plain(), SYMBOLS, &globals_parms()).unwrap();
    assert_eq!(recorded.bits, black_block_then_paper());
}

fn blank() -> Vec<Vec<u8>> {
    vec![vec![0xFF; 4]; 16]
}

#[test]
fn a_page_whose_symbols_are_missing_reads_as_blank_paper() {
    let without = read(&Pool(None), &plain(), SYMBOLS, &Dictionary::new());
    assert_eq!(without.unwrap().bits, blank());
    let unresolved = read(&Pool(None), &plain(), SYMBOLS, &globals_parms());
    assert_eq!(unresolved.unwrap().bits, blank());
    let other = Pool(Some(stream_of(GENERIC)));
    let wrong = read(&other, &plain(), SYMBOLS, &globals_parms());
    assert_eq!(wrong.unwrap().bits, blank());
}

#[test]
fn damaged_global_segments_leave_the_symbols_of_the_page_undrawn() {
    for bytes in [
        &GLOBALS[..GLOBALS.len() / 2],
        &GLOBALS[..1],
        &[0xFF; 64][..],
        &[][..],
    ] {
        let pool = Pool(Some(stream_of(bytes)));
        let outcome = read(&pool, &plain(), SYMBOLS, &globals_parms());
        assert_eq!(outcome.unwrap().bits, blank());
    }
    let not_a_stream = dict(&[("JBIG2Globals", Object::Integer(4))]);
    let outcome = read(&Pool(None), &plain(), GENERIC, &not_a_stream);
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::Damaged);
}

#[test]
fn a_page_of_another_size_than_its_dictionary_is_refused() {
    let wide = Header {
        width: 64,
        ..plain()
    };
    let outcome = read(&Pool(None), &wide, GENERIC, &Dictionary::new());
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::Damaged);
    let color = header(Colors::Plain(Base::Rgb), None);
    let outcome = read(&Pool(None), &color, GENERIC, &Dictionary::new());
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::Unsupported);
}

fn claiming(width: u32, height: u32) -> Vec<u8> {
    let mut data = GENERIC.to_vec();
    data[11..15].copy_from_slice(&width.to_be_bytes());
    data[15..19].copy_from_slice(&height.to_be_bytes());
    data
}

#[test]
fn a_page_that_claims_a_huge_size_ends_in_an_error_and_bounded_work() {
    for (width, height) in [
        (u32::MAX, u32::MAX),
        (100_000, 100_000),
        (40_000, 30_000),
        (1, u32::MAX),
        (6_000, 6_000),
    ] {
        let data = claiming(width, height);
        let mut headers = vec![plain()];
        let (side_w, side_h) = (width as usize, height as usize);
        if side_w <= raster::MAX_SIDE
            && side_h <= raster::MAX_SIDE
            && (side_w * side_h) as u64 <= raster::MAX_PIXELS
        {
            headers.push(Header {
                width: side_w,
                height: side_h,
                ..plain()
            });
        }
        for header in headers {
            let (outcome, work) =
                work::measure(|| read(&Pool(None), &header, &data, &Dictionary::new()));
            let bound = data.len() as u64 + 2 * page_limit(&header, &data);
            assert!(work <= bound, "{width} by {height}: {work}");
            if header.width == 32 {
                assert!(outcome.is_err(), "{width} by {height}");
            }
        }
    }
}

#[test]
fn garbage_and_truncated_jbig2_data_ends_without_a_panic_and_in_bounded_work() {
    let noise: Vec<u8> = (0..600u32).map(|at| (at * 37 + 11) as u8).collect();
    let mut inputs = vec![noise, Vec::new(), vec![0xFF; 300], vec![0; 300]];
    for source in [GENERIC, SYMBOLS] {
        for cut in 0..source.len() {
            inputs.push(source[..cut].to_vec());
        }
        let mut flipped = source.to_vec();
        for at in (12..flipped.len()).step_by(3) {
            flipped[at] ^= 0x5A;
        }
        inputs.push(flipped);
    }
    let pool = Pool(Some(stream_of(GLOBALS)));
    for data in inputs {
        let (outcome, work) = work::measure(|| read(&pool, &plain(), &data, &globals_parms()));
        let _ = outcome;
        let bound = 2 * page_limit(&plain(), &data)
            + (2 * GLOBALS.len() + data.len() + 4 * 16 + 16) as u64
            + input_pixels(GLOBALS.len()) / 4;
        assert!(work <= bound, "{work} over {bound} for {}", data.len());
    }
}

#[test]
fn the_work_to_read_a_jbig2_page_grows_in_step_with_its_rows() {
    let page = |height: u32| {
        let mut data = GENERIC.to_vec();
        data[15..19].copy_from_slice(&height.to_be_bytes());
        let header = Header {
            height: height as usize,
            ..plain()
        };
        work::measure(|| read(&Pool(None), &header, &data, &Dictionary::new()).map(|_| ())).1
    };
    let small = page(16);
    let large = page(64);
    assert!(large <= 5 * small + 4_096, "{small} then {large}");
}
