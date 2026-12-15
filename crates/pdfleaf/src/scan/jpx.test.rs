//! The samples are the files `tests/fixtures/jpx-samples.py` writes: 64 by 32 pixels, or 256 by
//! 128 for the large one, with black ink on the left half and white paper on the right, and four
//! resolution levels each.

use super::*;
use crate::ErrorKind;
use crate::scan::tests::Recorder;

const GRAY: &[u8] = include_bytes!("../../tests/fixtures/jpx-gray.jp2");
const CODESTREAM: &[u8] = include_bytes!("../../tests/fixtures/jpx-gray.j2k");
const LARGE: &[u8] = include_bytes!("../../tests/fixtures/jpx-gray-large.jp2");
const RGB: &[u8] = include_bytes!("../../tests/fixtures/jpx-rgb.jp2");
const ALPHA: &[u8] = include_bytes!("../../tests/fixtures/jpx-gray-alpha.jp2");
const PALETTE: &[u8] = include_bytes!("../../tests/fixtures/jpx-palette.jp2");

const LEVELS: u32 = 4;
const LOW_RESOLUTION: u32 = 72;

fn header(width: usize, height: usize, colors: Colors) -> Header {
    Header {
        width,
        height,
        bits: 8,
        colors,
        decode: None,
    }
}

fn small(colors: Colors) -> Header {
    header(64, 32, colors)
}

fn gray() -> Colors {
    Colors::Plain(Base::Gray)
}

fn rgb() -> Colors {
    Colors::Plain(Base::Rgb)
}

fn read_at(header: &Header, data: &[u8], dpi: u32) -> Result<(Recorder, (usize, usize))> {
    let plan = plan(header, data, dpi)?;
    let mut recorder = Recorder::default();
    feed(&plan, &mut recorder)?;
    Ok((recorder, (plan.width, plan.height)))
}

fn read(header: &Header, data: &[u8]) -> Result<Recorder> {
    read_at(header, data, LOW_RESOLUTION).map(|(recorder, _)| recorder)
}

fn halves(recorded: &Recorder, size: (usize, usize)) -> (Vec<u8>, Vec<u8>) {
    let (width, height) = size;
    assert_eq!(recorded.gray.len(), height);
    assert!(recorded.bits.is_empty());
    let mut left = Vec::new();
    let mut right = Vec::new();
    for row in &recorded.gray {
        assert_eq!(row.len(), width);
        left.extend_from_slice(&row[..width / 2]);
        right.extend_from_slice(&row[width / 2..]);
    }
    (left, right)
}

fn black_then_white(recorded: &Recorder, size: (usize, usize)) {
    let (left, right) = halves(recorded, size);
    assert!(left.iter().all(|pixel| *pixel < 128));
    assert!(right.iter().all(|pixel| *pixel >= 128));
}

fn white_then_black(recorded: &Recorder, size: (usize, usize)) {
    let (left, right) = halves(recorded, size);
    assert!(left.iter().all(|pixel| *pixel >= 128));
    assert!(right.iter().all(|pixel| *pixel < 128));
}

#[test]
fn a_gray_file_and_its_bare_codestream_read_black_where_the_samples_are_zero() {
    for data in [GRAY, CODESTREAM] {
        black_then_white(&read(&small(Colors::Codestream), data).unwrap(), (64, 32));
        black_then_white(&read(&small(gray()), data).unwrap(), (64, 32));
    }
}

#[test]
fn the_decode_array_of_the_dictionary_is_not_read() {
    let swapped = Header {
        decode: Some(vec![1.0, 0.0]),
        ..small(gray())
    };
    black_then_white(&read(&swapped, GRAY).unwrap(), (64, 32));
}

#[test]
fn the_color_space_comes_from_the_codestream_when_the_dictionary_gives_none() {
    let plan = plan(&small(Colors::Codestream), RGB, LOW_RESOLUTION).unwrap();
    assert_eq!(plan.rows.colors, rgb());
    let plan = super::plan(&small(Colors::Codestream), GRAY, LOW_RESOLUTION).unwrap();
    assert_eq!(plan.rows.colors, gray());
    black_then_white(&read(&small(Colors::Codestream), RGB).unwrap(), (64, 32));
    black_then_white(&read(&small(rgb()), RGB).unwrap(), (64, 32));
}

#[test]
fn a_color_space_of_the_dictionary_must_have_the_components_of_the_codestream() {
    for (colors, data) in [
        (rgb(), GRAY),
        (gray(), RGB),
        (Colors::Plain(Base::Cmyk), RGB),
        (
            Colors::Indexed {
                base: Base::Gray,
                hival: 1,
                table: vec![0, 255],
            },
            RGB,
        ),
    ] {
        let error = read(&small(colors), data).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::Damaged);
    }
}

#[test]
fn a_stencil_mask_is_never_a_jpeg_2000_image() {
    let error = read(&small(Colors::Mask), GRAY).err().unwrap();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
}

#[test]
fn an_alpha_channel_is_dropped() {
    black_then_white(&read(&small(Colors::Codestream), ALPHA).unwrap(), (64, 32));
    black_then_white(&read(&small(gray()), ALPHA).unwrap(), (64, 32));
}

#[test]
fn a_palette_of_the_file_is_resolved_to_its_colors() {
    let plan = plan(&small(Colors::Codestream), PALETTE, LOW_RESOLUTION).unwrap();
    assert_eq!(plan.rows.colors, rgb());
    white_then_black(
        &read(&small(Colors::Codestream), PALETTE).unwrap(),
        (64, 32),
    );
}

#[test]
fn an_indexed_color_space_of_the_dictionary_reads_the_samples_as_indices() {
    let table = |first: u8, second: u8| Colors::Indexed {
        base: Base::Gray,
        hival: 1,
        table: vec![first, second],
    };
    black_then_white(&read(&small(table(0, 255)), PALETTE).unwrap(), (64, 32));
    white_then_black(&read(&small(table(255, 0)), PALETTE).unwrap(), (64, 32));
    let identity = Colors::Indexed {
        base: Base::Gray,
        hival: 255,
        table: (0..=255).collect(),
    };
    black_then_white(&read(&small(identity), GRAY).unwrap(), (64, 32));
}

#[test]
fn a_file_that_does_not_match_its_dictionary_is_refused() {
    for (width, height) in [(63, 32), (64, 31), (32, 64), (256, 128)] {
        let error = read(&header(width, height, gray()), GRAY).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::Damaged, "{width} by {height}");
    }
}

#[test]
fn the_levels_to_skip_keep_the_picture_at_the_working_resolution() {
    let skipped = [
        (0, 0),
        (WORKING_DPI - 1, 0),
        (WORKING_DPI, 0),
        (2 * WORKING_DPI - 1, 0),
        (2 * WORKING_DPI, 1),
        (4 * WORKING_DPI - 1, 1),
        (4 * WORKING_DPI, 2),
        (8 * WORKING_DPI, 3),
        (u32::MAX, (u32::MAX / WORKING_DPI).ilog2()),
    ];
    for (dpi, levels) in skipped {
        assert_eq!(levels_to_skip(dpi), levels, "{dpi}");
        assert!(levels == 0 || dpi >> levels >= WORKING_DPI, "{dpi}");
        assert!(dpi >> (levels + 1) < WORKING_DPI, "{dpi}");
    }
}

#[test]
fn a_picture_decodes_at_the_smallest_level_that_keeps_the_working_resolution() {
    let large = header(256, 128, gray());
    for (dpi, size) in [
        (LOW_RESOLUTION, (256, 128)),
        (2 * WORKING_DPI - 1, (256, 128)),
        (2 * WORKING_DPI, (128, 64)),
        (4 * WORKING_DPI, (64, 32)),
        (8 * WORKING_DPI, (32, 16)),
        (u32::MAX, (32, 16)),
    ] {
        let (recorded, found) = read_at(&large, LARGE, dpi).unwrap();
        assert_eq!(found, size, "{dpi}");
        black_then_white(&recorded, size);
    }
}

#[test]
fn a_reduced_decode_spends_the_samples_of_the_reduced_size() {
    let large = header(256, 128, gray());
    let full = plan(&large, LARGE, LOW_RESOLUTION).unwrap();
    assert_eq!(full.samples(), 256 * 128);
    let reduced = plan(&large, LARGE, 4 * WORKING_DPI).unwrap();
    assert_eq!(reduced.samples(), 64 * 32);
    let plan = plan(&small(rgb()), RGB, LOW_RESOLUTION).unwrap();
    assert_eq!(plan.samples(), 3 * 64 * 32);
}

#[test]
fn levels_that_the_file_does_not_hold_are_not_skipped() {
    let (_, size) = read_at(&small(gray()), GRAY, u32::MAX).unwrap();
    assert_eq!(size, (64 >> (LEVELS - 1), 32 >> (LEVELS - 1)));
}

fn claiming(data: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut data = data.to_vec();
    let at = data
        .windows(4)
        .position(|marker| marker == [0xFF, 0x4F, 0xFF, 0x51])
        .unwrap()
        + 8;
    data[at..at + 4].copy_from_slice(&width.to_be_bytes());
    data[at + 4..at + 8].copy_from_slice(&height.to_be_bytes());
    data
}

fn with_components(data: &[u8], count: u16) -> Vec<u8> {
    let mut data = data.to_vec();
    let at = data
        .windows(4)
        .position(|marker| marker == [0xFF, 0x4F, 0xFF, 0x51])
        .unwrap()
        + COMPONENT_COUNT_AT;
    data[at..at + 2].copy_from_slice(&count.to_be_bytes());
    data
}

#[test]
fn the_component_count_is_read_from_the_codestream_of_a_file() {
    assert_eq!(component_count(CODESTREAM), Some(1));
    assert_eq!(component_count(GRAY), Some(1));
    assert_eq!(component_count(RGB), Some(3));
    assert_eq!(component_count(ALPHA), Some(2));
    assert_eq!(component_count(PALETTE), Some(1));
    assert_eq!(component_count(&with_components(GRAY, 9)), Some(9));
    assert_eq!(component_count(&[]), None);
    assert_eq!(component_count(&GRAY[..20]), None);
    assert_eq!(component_count(&GRAY[..GRAY.len() - 1]), Some(1));
    assert_eq!(component_count(&[0xFF, 0x4F, 0xFF]), None);
}

#[test]
fn a_file_with_a_box_of_a_wild_length_has_no_codestream_beyond_it() {
    let mut data = GRAY.to_vec();
    data.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, b'x', b'y', b'z', b'w', 1, 2, 3]);
    assert_eq!(component_count(&data), Some(1));
    let mut long = GRAY.to_vec();
    long.extend_from_slice(&[0, 0, 0, 1, b'x', b'y', b'z', b'w']);
    long.extend_from_slice(&u64::MAX.to_be_bytes());
    assert_eq!(component_count(&long), Some(1));
    let mut cut = GRAY.to_vec();
    cut.extend_from_slice(&[0, 0, 0, 1, b'x', b'y', b'z', b'w', 0, 0]);
    assert_eq!(component_count(&cut), Some(1));
}

#[test]
fn a_header_that_claims_a_huge_size_is_refused_before_decoding() {
    let huge = claiming(CODESTREAM, u32::MAX, u32::MAX);
    let (outcome, work) = work::measure(|| read(&small(gray()), &huge));
    assert_eq!(outcome.err().unwrap().kind(), ErrorKind::Damaged);
    assert!(work <= huge.len() as u64, "{work}");
    let claimed = header(65_535, 65_535, gray());
    let huge = claiming(CODESTREAM, 65_535, 65_535);
    let (outcome, work) = work::measure(|| read(&claimed, &huge));
    assert_eq!(outcome.err().unwrap().kind(), ErrorKind::LimitExceeded);
    assert!(work <= huge.len() as u64, "{work}");
}

#[test]
fn a_header_that_claims_far_more_samples_than_the_cap_is_refused_before_decoding() {
    let side = (raster::MAX_PIXELS as f64).sqrt() as u32;
    let fits = claiming(CODESTREAM, side, side);
    let claimed = header(side as usize, side as usize, gray());
    assert!(plan(&claimed, &fits, LOW_RESOLUTION).is_ok());
    let over = claiming(CODESTREAM, side + 1, side + 1);
    let claimed = header(side as usize + 1, side as usize + 1, gray());
    let (outcome, work) = work::measure(|| read(&claimed, &over));
    assert_eq!(outcome.err().unwrap().kind(), ErrorKind::LimitExceeded);
    assert!(work <= over.len() as u64, "{work}");
}

#[test]
fn the_samples_of_every_component_count_against_the_cap() {
    let side = (raster::MAX_PIXELS as f64 / 3.0).sqrt() as u32;
    let wide = claiming(RGB, side, side);
    let claimed = header(side as usize, side as usize, rgb());
    assert!(plan(&claimed, &wide, LOW_RESOLUTION).is_ok());
    let over = claiming(RGB, side + 1, side + 1);
    let claimed = header(side as usize + 1, side as usize + 1, rgb());
    let (outcome, work) = work::measure(|| read(&claimed, &over));
    assert_eq!(outcome.err().unwrap().kind(), ErrorKind::LimitExceeded);
    assert!(work <= over.len() as u64, "{work}");
}

#[test]
fn a_header_that_claims_many_components_is_refused_before_decoding() {
    for count in [0, MAX_COMPONENTS as u16 + 1, 255, 256, 16_384, u16::MAX] {
        for source in [CODESTREAM, GRAY, PALETTE] {
            let many = with_components(source, count);
            let (outcome, work) = work::measure(|| read(&small(Colors::Codestream), &many));
            let kind = outcome.err().unwrap().kind();
            assert_eq!(kind, ErrorKind::LimitExceeded, "{count}");
            assert!(work <= many.len() as u64, "{work}");
        }
    }
}

#[test]
fn garbage_and_truncated_files_end_without_a_panic_and_in_bounded_work() {
    let mut garbled = GRAY.to_vec();
    for (at, byte) in garbled.iter_mut().enumerate().skip(120) {
        *byte = (at * 31 + 7) as u8;
    }
    let mut inputs = vec![garbled, Vec::new(), vec![0xFF, 0x4F], vec![0xFF; 400]];
    inputs.push((0..4000u32).map(|at| (at * 7 + 3) as u8).collect());
    for source in [GRAY, CODESTREAM, RGB, ALPHA, PALETTE] {
        for cut in (0..source.len()).step_by(5) {
            inputs.push(source[..cut].to_vec());
        }
    }
    for data in inputs {
        for colors in [Colors::Codestream, gray(), rgb()] {
            let (outcome, work) = work::measure(|| read(&small(colors), &data));
            let _ = outcome;
            let sample_bytes = 2 * 3 * 64 * 32;
            assert!(work <= (data.len() + sample_bytes) as u64, "{work}");
        }
    }
}

#[test]
fn the_work_to_read_a_jpeg_2000_image_grows_in_step_with_its_pixels() {
    let (_, one) = work::measure(|| read(&small(gray()), GRAY).unwrap());
    let (_, many) = work::measure(|| read(&header(256, 128, gray()), LARGE).unwrap());
    let times = (256 * 128 / (64 * 32)) as u64;
    assert!(
        many <= times * one + LARGE.len() as u64,
        "{one} then {many}"
    );
}

#[test]
fn the_work_to_read_a_reduced_decode_follows_the_reduced_size() {
    let large = header(256, 128, gray());
    let (_, full) = work::measure(|| read_at(&large, LARGE, LOW_RESOLUTION).unwrap());
    let (_, reduced) = work::measure(|| read_at(&large, LARGE, 4 * WORKING_DPI).unwrap());
    let (_, small_image) = work::measure(|| read(&small(gray()), GRAY).unwrap());
    assert!(reduced < full, "{reduced} then {full}");
    assert!(reduced <= 2 * small_image + LARGE.len() as u64, "{reduced}");
}

fn grown(data: &[u8], count: u16) -> Vec<u8> {
    let siz = data.windows(4).position(|m| m == SIZ_MARKER).unwrap();
    let entries = siz + 40;
    let first = data[entries + 2..entries + 5].to_vec();
    let old = usize::from(u16::from_be_bytes([data[entries], data[entries + 1]]));
    let mut out = data[..entries].to_vec();
    out.extend_from_slice(&count.to_be_bytes());
    for _ in 0..count {
        out.extend_from_slice(&first);
    }
    out.extend_from_slice(&data[entries + 2 + 3 * old..]);
    let size = 38 + 3 * usize::from(count);
    out[siz + 4..siz + 6].copy_from_slice(&(size as u16).to_be_bytes());
    let start = out.windows(4).position(|m| m == b"jp2c").unwrap() - 4;
    let length = (out.len() - start) as u32;
    out[start..start + 4].copy_from_slice(&length.to_be_bytes());
    out
}

fn with_codestream(mut data: Vec<u8>, gap: &[u8], codestream: &[u8]) -> Vec<u8> {
    data.extend_from_slice(gap);
    data.extend_from_slice(&((codestream.len() + 8) as u32).to_be_bytes());
    data.extend_from_slice(b"jp2c");
    data.extend_from_slice(codestream);
    data
}

#[test]
fn a_codestream_the_decoder_may_take_is_counted_beyond_a_box_it_stops_at() {
    let identity = Colors::Indexed {
        base: Base::Gray,
        hival: 255,
        table: (0..=255).collect(),
    };
    for gap in [[0, 0, 0, 4], [0, 0, 0, 1], [0, 0, 0, 7]] {
        let mut stop = gap.to_vec();
        stop.extend_from_slice(b"free");
        for count in [6u16, 200, 2000] {
            let data = with_codestream(grown(PALETTE, count), &stop, CODESTREAM);
            assert_eq!(component_count(&data), Some(usize::from(count)));
            let (outcome, work) = work::measure(|| read(&small(identity.clone()), &data));
            assert_eq!(outcome.err().unwrap().kind(), ErrorKind::LimitExceeded);
            assert!(work <= data.len() as u64, "{work}");
        }
    }
}

#[test]
fn the_largest_component_count_of_several_codestreams_counts_whichever_comes_first() {
    let alpha = &ALPHA[ALPHA.windows(4).position(|m| m == SIZ_MARKER).unwrap()..];
    let two = with_codestream(GRAY.to_vec(), &[], alpha);
    assert_eq!(component_count(&two), Some(2));
    let reversed = with_codestream(ALPHA.to_vec(), &[], CODESTREAM);
    assert_eq!(component_count(&reversed), Some(2));
    let many = with_codestream(GRAY.to_vec(), &[], &with_components(CODESTREAM, 9));
    let (outcome, _) = work::measure(|| read(&small(gray()), &many));
    assert_eq!(outcome.err().unwrap().kind(), ErrorKind::LimitExceeded);
}
