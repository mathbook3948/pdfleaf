//! The samples are the files `tests/fixtures/jpeg-samples.py` writes, 16 pixels wide and 8 high,
//! with black ink on the left half and white paper on the right.

use super::*;
use crate::ErrorKind;
use crate::scan::MAX_PAGE_PIXELS;
use crate::scan::tests::Recorder;
use crate::scan::tests::allowed;

const GRAY: &[u8] = include_bytes!("../../tests/fixtures/jpeg-gray.jpg");
const GRAY_WIDE: &[u8] = include_bytes!("../../tests/fixtures/jpeg-gray-wide.jpg");
const PROGRESSIVE: &[u8] = include_bytes!("../../tests/fixtures/jpeg-gray-progressive.jpg");
const RGB: &[u8] = include_bytes!("../../tests/fixtures/jpeg-rgb.jpg");
const CMYK: &[u8] = include_bytes!("../../tests/fixtures/jpeg-cmyk-adobe.jpg");
const YCCK: &[u8] = include_bytes!("../../tests/fixtures/jpeg-ycck-adobe.jpg");

fn header(colors: Colors, decode: Option<&[f64]>) -> Header {
    Header {
        width: 16,
        height: 8,
        bits: 8,
        colors,
        decode: decode.map(<[f64]>::to_vec),
    }
}

fn read(header: &Header, data: &[u8]) -> Result<Recorder> {
    let mut recorder = Recorder::default();
    allowed(MAX_PAGE_PIXELS, |allowance| {
        feed(allowance, header, data, &mut recorder)
    })
    .0
    .map(|()| recorder)
}

fn halves(recorded: &Recorder) -> (Vec<u8>, Vec<u8>) {
    assert_eq!(recorded.gray.len(), 8);
    assert!(recorded.bits.is_empty());
    let mut left = Vec::new();
    let mut right = Vec::new();
    for row in &recorded.gray {
        assert_eq!(row.len(), 16);
        left.extend_from_slice(&row[..8]);
        right.extend_from_slice(&row[8..]);
    }
    (left, right)
}

fn black_then_white(recorded: &Recorder) {
    let (left, right) = halves(recorded);
    assert!(left.iter().all(|pixel| *pixel < 128), "{left:?}");
    assert!(right.iter().all(|pixel| *pixel >= 128), "{right:?}");
}

fn white_then_black(recorded: &Recorder) {
    let (left, right) = halves(recorded);
    assert!(left.iter().all(|pixel| *pixel >= 128), "{left:?}");
    assert!(right.iter().all(|pixel| *pixel < 128), "{right:?}");
}

fn black_everywhere(recorded: &Recorder) {
    let (left, right) = halves(recorded);
    assert!(left.iter().chain(&right).all(|pixel| *pixel < 128));
}

fn gray() -> Colors {
    Colors::Plain(Base::Gray)
}

fn rgb() -> Colors {
    Colors::Plain(Base::Rgb)
}

fn cmyk() -> Colors {
    Colors::Plain(Base::Cmyk)
}

const INVERT_CMYK: [f64; 8] = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0];

#[test]
fn a_gray_jpeg_reads_black_where_its_samples_are_zero() {
    black_then_white(&read(&header(gray(), None), GRAY).unwrap());
}

#[test]
fn decode_swaps_the_samples_of_a_gray_jpeg() {
    let swapped = header(gray(), Some(&[1.0, 0.0]));
    white_then_black(&read(&swapped, GRAY).unwrap());
}

#[test]
fn an_indexed_gray_jpeg_reads_its_samples_through_the_table() {
    let mut table = vec![255; 256];
    table[0] = 0;
    let indexed = Colors::Indexed {
        base: Base::Gray,
        hival: 255,
        table,
    };
    black_then_white(&read(&header(indexed, None), GRAY).unwrap());
}

#[test]
fn an_rgb_jpeg_decodes_straight_to_luma() {
    black_then_white(&read(&header(rgb(), None), RGB).unwrap());
    let alike = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0];
    white_then_black(&read(&header(rgb(), Some(&alike)), RGB).unwrap());
}

#[test]
fn an_rgb_jpeg_whose_channels_map_differently_keeps_its_colors() {
    let red_only = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0];
    let (left, right) = halves(&read(&header(rgb(), Some(&red_only)), RGB).unwrap());
    let red = Base::Rgb.gray(&[1.0, 0.0, 0.0]);
    let others = Base::Rgb.gray(&[0.0, 1.0, 1.0]);
    assert!(
        left.iter().all(|pixel| pixel.abs_diff(red) <= 2),
        "{left:?}"
    );
    assert!(
        right.iter().all(|pixel| pixel.abs_diff(others) <= 2),
        "{right:?}"
    );
}

#[test]
fn stored_cmyk_samples_are_ink_until_decode_inverts_them() {
    black_everywhere(&read(&header(cmyk(), None), CMYK).unwrap());
    let inverted = header(cmyk(), Some(&INVERT_CMYK));
    black_then_white(&read(&inverted, CMYK).unwrap());
}

#[test]
fn an_adobe_ycck_jpeg_becomes_cmyk_before_decode_applies() {
    black_everywhere(&read(&header(cmyk(), None), YCCK).unwrap());
    let inverted = header(cmyk(), Some(&INVERT_CMYK));
    black_then_white(&read(&inverted, YCCK).unwrap());
}

#[test]
fn the_ycck_conversion_of_a_neutral_sample_is_its_luma_inverted() {
    let mut samples = [100, 128, 128, 7, 0, 128, 128, 255, 255, 128, 128, 0];
    ycck_to_cmyk(&mut samples);
    assert_eq!(samples, [155, 155, 155, 7, 255, 255, 255, 255, 0, 0, 0, 0]);
}

#[test]
fn a_jpeg_that_does_not_match_its_dictionary_is_refused() {
    let wrong_size = Header {
        width: 8,
        ..header(gray(), None)
    };
    assert_eq!(
        read(&wrong_size, GRAY).unwrap_err().kind(),
        ErrorKind::Damaged
    );
    for (colors, data) in [(rgb(), GRAY), (gray(), RGB), (cmyk(), RGB), (rgb(), CMYK)] {
        let error = read(&header(colors, None), data).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Damaged);
    }
    let sixteen = Header {
        bits: 16,
        ..header(gray(), None)
    };
    assert_eq!(
        read(&sixteen, GRAY).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
    let mask = header(Colors::Mask, None);
    assert_eq!(
        read(&mask, GRAY).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
}

fn claiming(data: &[u8], width: u16, height: u16) -> Vec<u8> {
    let mut data = data.to_vec();
    let at = data
        .windows(2)
        .position(|marker| marker == [0xFF, 0xC0] || marker == [0xFF, 0xC2])
        .unwrap();
    data[at + 5..at + 7].copy_from_slice(&height.to_be_bytes());
    data[at + 7..at + 9].copy_from_slice(&width.to_be_bytes());
    data
}

#[test]
fn a_jpeg_header_that_claims_a_huge_size_is_refused_before_decoding() {
    let huge = claiming(GRAY, u16::MAX, u16::MAX);
    let (outcome, work) = work::measure(|| read(&header(gray(), None), &huge));
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::Damaged);
    assert!(work <= huge.len() as u64, "{work}");
    let claimed = Header {
        width: usize::from(u16::MAX),
        height: usize::from(u16::MAX),
        ..header(gray(), None)
    };
    let (outcome, work) = work::measure(|| read(&claimed, &huge));
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert!(work <= huge.len() as u64, "{work}");
}

#[test]
fn a_four_component_jpeg_is_held_to_the_byte_cap_not_the_pixel_cap() {
    let pixels = raster::MAX_PIXELS / 2;
    let side = (pixels as f64).sqrt() as u16;
    let big = claiming(CMYK, side, side);
    let claimed = Header {
        width: usize::from(side),
        height: usize::from(side),
        ..header(cmyk(), None)
    };
    let error = read(&claimed, &big).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn truncated_or_garbled_jpeg_data_ends_without_a_panic_and_in_bounded_work() {
    let mut garbled = GRAY.to_vec();
    for (at, byte) in garbled.iter_mut().enumerate().skip(160) {
        *byte = (at * 31 + 7) as u8;
    }
    let mut inputs = vec![garbled, Vec::new(), vec![0xFF, 0xD8], vec![0xFF; 400]];
    for source in [GRAY, RGB, CMYK, YCCK] {
        for cut in (0..source.len()).step_by(7) {
            inputs.push(source[..cut].to_vec());
        }
    }
    for data in inputs {
        for colors in [gray(), rgb(), cmyk()] {
            let (outcome, work) = work::measure(|| read(&header(colors, None), &data));
            let _ = outcome;
            let pixel_bytes = 2 * 4 * 16 * 8;
            assert!(work <= (data.len() + pixel_bytes) as u64, "{work}");
        }
    }
}

#[test]
fn the_work_to_read_a_jpeg_grows_in_step_with_its_pixels() {
    let wide = Header {
        width: 64,
        ..header(gray(), None)
    };
    let (_, small) = work::measure(|| read(&header(gray(), None), GRAY).unwrap());
    let (_, large) = work::measure(|| read(&wide, GRAY_WIDE).unwrap());
    assert!(large <= 5 * small + 4_096, "{small} then {large}");
}

fn empty_scans(data: &[u8], extra: usize) -> Vec<u8> {
    let at = data
        .windows(2)
        .position(|marker| marker == [0xFF, 0xDA])
        .unwrap();
    let length = usize::from(u16::from_be_bytes([data[at + 2], data[at + 3]]));
    let scan = data[at..at + 2 + length].to_vec();
    let mut out = data[..at].to_vec();
    for _ in 0..extra {
        out.extend_from_slice(&scan);
    }
    out.extend_from_slice(&data[at..]);
    out
}

#[test]
fn the_scans_of_a_jpeg_are_counted_from_its_markers() {
    assert_eq!(scan_count(GRAY), 1);
    assert!(scan_count(PROGRESSIVE) > 1);
    let stuffed = [
        0xFF, 0xD8, 0xFF, 0xDA, 0, 4, 0, 0, 0xFF, 0x00, 0xFF, 0xD0, 0xFF, 0xFF, 0xDA,
    ];
    assert_eq!(scan_count(&stuffed), 1);
    assert_eq!(scan_count(&[0xFF, 0xDA, 0xFF]), 0);
    assert_eq!(scan_count(&[0xFF, 0xDA, 0xFF, 0xFF]), 1);
    assert_eq!(
        scan_count(&empty_scans(PROGRESSIVE, 5)),
        scan_count(PROGRESSIVE) + 5
    );
}

#[test]
fn a_progressive_jpeg_spends_its_pixels_once_for_every_scan() {
    let scans = scan_count(PROGRESSIVE) as u64;
    let (outcome, spent) = allowed(MAX_PAGE_PIXELS, |allowance| {
        feed(
            allowance,
            &header(gray(), None),
            PROGRESSIVE,
            &mut Recorder::default(),
        )
    });
    outcome.unwrap();
    assert_eq!(spent, (scans - 1) * 16 * 8);
    let mut recorded = Recorder::default();
    allowed(MAX_PAGE_PIXELS, |allowance| {
        feed(allowance, &header(gray(), None), PROGRESSIVE, &mut recorded)
    })
    .0
    .unwrap();
    black_then_white(&recorded);
}

#[test]
fn many_empty_scans_are_refused_when_their_passes_do_not_fit() {
    let hostile = empty_scans(PROGRESSIVE, 90);
    let passes = (scan_count(&hostile) as u64 - 1) * 16 * 8;
    let page_short = allowed(passes - 1, |allowance| {
        feed(
            allowance,
            &header(gray(), None),
            &hostile,
            &mut Recorder::default(),
        )
    });
    assert_eq!(page_short.0.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert_eq!(page_short.1, 0);
    let (outcome, spent) = allowed(passes, |allowance| {
        feed(
            allowance,
            &header(gray(), None),
            &hostile,
            &mut Recorder::default(),
        )
    });
    let _ = outcome;
    assert_eq!(spent, passes);
}

#[test]
fn the_work_of_empty_scans_grows_in_step_with_their_number() {
    let work_of = |extra: usize| {
        let data = empty_scans(PROGRESSIVE, extra);
        work::measure(|| {
            let _ = read(&header(gray(), None), &data);
        })
        .1
    };
    let small = work_of(20);
    let large = work_of(80);
    assert!(large <= 5 * small + 4_096, "{small} then {large}");
}
