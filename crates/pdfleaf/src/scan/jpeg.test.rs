//! The samples are the files `tests/fixtures/jpeg-samples.py` writes, 16 pixels wide and 8 high,
//! with black ink on the left half and white paper on the right.

use super::*;
use crate::ErrorKind;
use crate::scan::MAX_PAGE_PIXELS;
use crate::scan::tests::Recorder;
use crate::scan::tests::allowed;
use zune_core::colorspace::ColorSpace;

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

pub(in crate::scan) fn empty_scans(data: &[u8], extra: usize) -> Vec<u8> {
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

mod matrix {
    use super::*;
    use zune_core::bytestream::ZCursor;

    use zune_core::options::DecoderOptions;
    use zune_jpeg::JpegDecoder;

    pub(super) struct Case {
        pub(super) name: String,
        pub(super) kind: String,
        pub(super) label: String,
        pub(super) coding: String,
        pub(super) restart: usize,
        pub(super) width: usize,
        pub(super) height: usize,
        pub(super) data: Vec<u8>,
    }

    pub(super) fn cases() -> Vec<Case> {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jpeg-matrix");
        let manifest = std::fs::read_to_string(folder.join("manifest.tsv")).unwrap();
        manifest
            .lines()
            .map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                Case {
                    name: fields[0].to_string(),
                    kind: fields[1].to_string(),
                    label: fields[2].to_string(),
                    coding: fields[3].to_string(),
                    restart: fields[4].parse().unwrap(),
                    width: fields[6].parse().unwrap(),
                    height: fields[7].parse().unwrap(),
                    data: std::fs::read(folder.join(fields[0])).unwrap(),
                }
            })
            .collect()
    }

    pub(super) fn oracle(data: &[u8], space: ColorSpace) -> Option<Vec<u8>> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(space);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), options);
        decoder.decode().ok()
    }

    pub(super) fn ours(data: &[u8], keep: Keep) -> Result<Vec<u8>> {
        let mut samples = Vec::new();
        let decoder = Decoder::new(data)?;
        decoder.decode(keep, |row| {
            samples.extend_from_slice(row);
            Ok(())
        })?;
        Ok(samples)
    }

    pub(super) struct Gap {
        pub(super) max: u8,
        pub(super) mean: f64,
    }

    pub(super) fn gap(ours: &[u8], theirs: &[u8]) -> Gap {
        assert_eq!(ours.len(), theirs.len());
        let mut max = 0;
        let mut sum = 0u64;
        for (a, b) in ours.iter().zip(theirs) {
            let diff = a.abs_diff(*b);
            max = max.max(diff);
            sum += u64::from(diff);
        }
        Gap {
            max,
            mean: sum as f64 / ours.len().max(1) as f64,
        }
    }

    pub(super) fn space_of_kind(kind: &str) -> (ColorSpace, Keep) {
        match kind {
            "gray" => (ColorSpace::Luma, Keep::First),
            "rgb" => (ColorSpace::RGB, Keep::All),
            "cmyk" => (ColorSpace::CMYK, Keep::All),
            _ => (ColorSpace::YCCK, Keep::All),
        }
    }
}

struct Bound {
    max: u8,
    mean: f64,
}

fn bound_of(case: &matrix::Case) -> Bound {
    let max = match (case.kind.as_str(), case.label.as_str()) {
        ("rgb", "444") => 2,
        ("rgb", "422") => 16,
        ("rgb", _) => 20,
        _ => 1,
    };
    Bound { max, mean: 0.2 }
}

#[test]
fn every_picture_of_the_matrix_decodes_within_a_few_levels_of_the_oracle() {
    let cases = matrix::cases();
    assert!(cases.len() > 250);
    let mut worst_max = 0;
    let mut worst_mean = 0.0f64;
    for case in &cases {
        let (space, keep) = matrix::space_of_kind(&case.kind);
        let theirs = matrix::oracle(&case.data, space).unwrap();
        let mut ours = matrix::ours(&case.data, keep).unwrap();
        if case.kind == "rgb" {
            ycc_to_rgb(&mut ours);
        }
        let gap = matrix::gap(&ours, &theirs);
        let bound = bound_of(case);
        assert!(gap.max <= bound.max, "{} max {}", case.name, gap.max);
        assert!(gap.mean <= bound.mean, "{} mean {}", case.name, gap.mean);
        worst_max = worst_max.max(gap.max);
        worst_mean = worst_mean.max(gap.mean);
    }
    assert!(worst_max >= 1 && worst_mean > 0.0);
}

#[test]
fn the_luma_of_every_color_picture_is_within_one_level_of_the_oracle() {
    for case in matrix::cases().iter().filter(|case| case.kind == "rgb") {
        let theirs = matrix::oracle(&case.data, ColorSpace::Luma).unwrap();
        let ours = matrix::ours(&case.data, Keep::First).unwrap();
        let gap = matrix::gap(&ours, &theirs);
        assert!(gap.max <= 1, "{} max {}", case.name, gap.max);
    }
}

#[test]
fn the_manifest_describes_its_files() {
    for case in matrix::cases() {
        let has = |marker: u8| case.data.windows(2).any(|pair| pair == [0xFF, marker]);
        assert_eq!(has(0xDD), case.restart > 0, "{}", case.name);
        assert_eq!(has(0xC2), case.coding == "progressive", "{}", case.name);
        assert_eq!(has(0xC0), case.coding != "progressive", "{}", case.name);
        let info = Decoder::new(&case.data).unwrap().info();
        assert_eq!((info.width, info.height), (case.width, case.height));
        assert_eq!(
            info.ids.len(),
            if case.kind == "gray" {
                1
            } else if case.kind == "rgb" {
                3
            } else {
                4
            }
        );
    }
}

#[test]
fn every_picture_of_the_matrix_reads_through_feed_as_the_rows_of_its_size() {
    for case in matrix::cases() {
        let colors = match case.kind.as_str() {
            "gray" => gray(),
            "rgb" => rgb(),
            _ => cmyk(),
        };
        let sized = Header {
            width: case.width,
            height: case.height,
            ..header(colors, None)
        };
        let recorded = read(&sized, &case.data).unwrap();
        assert_eq!(recorded.gray.len(), case.height, "{}", case.name);
        assert!(recorded.gray.iter().all(|row| row.len() == case.width));
    }
}

#[test]
fn a_picture_cut_at_every_seventh_byte_reads_without_a_panic_and_in_bounded_work() {
    for case in matrix::cases().iter().filter(|case| case.width < 100) {
        let colors = match case.kind.as_str() {
            "gray" => gray(),
            "rgb" => rgb(),
            _ => cmyk(),
        };
        let sized = Header {
            width: case.width,
            height: case.height,
            ..header(colors, None)
        };
        let pixel_bytes = 2 * 4 * case.width * case.height;
        for cut in (0..case.data.len()).step_by(7) {
            let data = &case.data[..cut];
            let (outcome, work) = work::measure(|| read(&sized, data));
            if let Ok(recorded) = outcome {
                assert_eq!(recorded.gray.len(), case.height);
            }
            assert!(
                work <= (cut + pixel_bytes + 4096 * scan_count(data)) as u64,
                "{} {cut} {work}",
                case.name
            );
        }
    }
}

#[test]
fn a_cut_gray_picture_keeps_the_rows_it_decoded_and_reads_white_below_them() {
    let case = matrix::cases()
        .into_iter()
        .find(|case| {
            case.name == "gray---baseline-r0-q95-1000x3.jpg"
                || case.name == "gray---baseline-r0-q95-40x24.jpg"
        })
        .unwrap();
    let sized = Header {
        width: case.width,
        height: case.height,
        ..header(gray(), None)
    };
    let full = read(&sized, &case.data).unwrap();
    let mut shorter = 0;
    for cut in (case.data.len() / 2..case.data.len()).step_by(3) {
        let Ok(recorded) = read(&sized, &case.data[..cut]) else {
            continue;
        };
        assert_eq!(recorded.gray.len(), case.height);
        let kept = recorded
            .gray
            .iter()
            .zip(&full.gray)
            .take_while(|(row, original)| row == original)
            .count();
        assert!(
            recorded.gray[kept..]
                .iter()
                .all(|row| row.iter().all(|pixel| *pixel == 255)),
            "{cut}"
        );
        shorter += usize::from(kept < case.height);
    }
    assert!(shorter > 0);
}

#[test]
fn a_jpeg_of_which_fewer_than_half_the_rows_decode_is_skipped() {
    let case = matrix::cases()
        .into_iter()
        .find(|case| case.name == "gray---baseline-r0-q95-40x24.jpg")
        .unwrap();
    let sized = Header {
        width: case.width,
        height: case.height,
        ..header(gray(), None)
    };
    let sos = case
        .data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xDA])
        .unwrap();
    let error = read(&sized, &case.data[..sos + 14]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_progressive_picture_cut_after_its_first_scans_reads_as_a_blurred_picture() {
    let case = matrix::cases()
        .into_iter()
        .find(|case| case.name == "gray---progressive-r0-q95-40x24.jpg")
        .unwrap();
    let theirs = matrix::oracle(&case.data, ColorSpace::Luma).unwrap();
    let scans: Vec<usize> = case
        .data
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == [0xFF, 0xDA])
        .map(|(at, _)| at)
        .collect();
    assert!(scans.len() > 3);
    let mut previous = u64::MAX;
    for scan in &scans[1..] {
        let mut cut = case.data[..*scan].to_vec();
        cut.extend_from_slice(&[0xFF, 0xD9]);
        let ours = matrix::ours(&cut, Keep::First).unwrap();
        let error: u64 = ours
            .iter()
            .zip(&theirs)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        assert!(error <= previous, "{error} {previous}");
        previous = error;
    }
}

#[test]
fn a_progressive_picture_keeps_coefficients_only_for_the_components_it_reads() {
    let case = matrix::cases()
        .into_iter()
        .find(|case| case.name == "rgb-420-progressive-r0-q95-40x24.jpg")
        .unwrap();
    let held = |keep| work::measure_held(|| matrix::ours(&case.data, keep).unwrap()).1;
    let first = held(Keep::First);
    let all = held(Keep::All);
    let luma_blocks = 6 * 4;
    let chroma_blocks = 2 * 3 * 2;
    assert!(first >= 2 * 64 * luma_blocks, "{first}");
    assert!(all >= 2 * 64 * (luma_blocks + chroma_blocks), "{all}");
    assert!(all - first >= 2 * 64 * chroma_blocks, "{first} {all}");
}

#[test]
fn a_sequential_picture_holds_bands_and_not_coefficients() {
    let case = matrix::cases()
        .into_iter()
        .find(|case| case.name == "rgb-420-baseline-r0-q95-40x24.jpg")
        .unwrap();
    let held = work::measure_held(|| matrix::ours(&case.data, Keep::All).unwrap()).1;
    assert!(held < 2 * 64 * (6 * 4 + 12), "{held}");
}

#[test]
fn pictures_with_flipped_bytes_read_without_a_panic_and_in_bounded_work() {
    let mut state = 20_240_601u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize
    };
    for case in matrix::cases().iter().filter(|case| case.width < 100) {
        let colors = match case.kind.as_str() {
            "gray" => gray(),
            "rgb" => rgb(),
            _ => cmyk(),
        };
        let sized = Header {
            width: case.width,
            height: case.height,
            ..header(colors, None)
        };
        for _ in 0..12 {
            let mut data = case.data.clone();
            for _ in 0..1 + next() % 6 {
                let at = next() % data.len();
                data[at] = next() as u8;
            }
            let (_, work) = work::measure(|| read(&sized, &data));
            let blocks_per_scan = (case.width + 31) * (case.height + 31) / 64 * 4;
            let passes = scan_count(&data).saturating_sub(1) * case.width * case.height;
            let visits = scan_count(&data) * blocks_per_scan;
            let bound = data.len() + 2 * 4 * case.width * case.height + passes + visits;
            assert!(work <= bound as u64, "{} {work}", case.name);
        }
    }
}
