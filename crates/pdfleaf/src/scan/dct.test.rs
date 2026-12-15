use super::encoder::Layout;
use super::encoder::Spec;
use super::encoder::Style;
use super::encoder::encode;
use super::*;
use crate::ErrorKind;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

fn picture(width: usize, height: usize, which: usize) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let ramp =
                (x * 255 / width.max(1) + y * 97 / height.max(1) * (which + 1)) / (which + 2);
            let stripe = if (x / 6 + y / 5 + which).is_multiple_of(4) {
                60
            } else {
                0
            };
            pixels.push((ramp + stripe).min(255) as u8);
        }
    }
    pixels
}

fn planes(spec: &Spec) -> Vec<Vec<u8>> {
    (0..spec.samplings.len())
        .map(|which| picture(spec.width, spec.height, which))
        .collect()
}

fn decode(data: &[u8], keep: Keep) -> Result<Vec<Vec<u8>>> {
    let mut rows = Vec::new();
    Decoder::new(data)?.decode(keep, |row| {
        rows.push(row.to_vec());
        Ok(())
    })?;
    Ok(rows)
}

fn zune(data: &[u8], space: ColorSpace) -> Option<Vec<u8>> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(space);
    std::panic::catch_unwind(|| {
        JpegDecoder::new_with_options(ZCursor::new(data), options)
            .decode()
            .ok()
    })
    .ok()
    .flatten()
}

fn worst(ours: &[u8], theirs: &[u8]) -> u8 {
    assert_eq!(ours.len(), theirs.len());
    ours.iter()
        .zip(theirs)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

const SAMPLINGS: [&[(usize, usize)]; 9] = [
    &[(1, 1), (1, 1), (1, 1)],
    &[(2, 1), (1, 1), (1, 1)],
    &[(1, 2), (1, 1), (1, 1)],
    &[(2, 2), (1, 1), (1, 1)],
    &[(4, 1), (1, 1), (1, 1)],
    &[(1, 4), (1, 1), (1, 1)],
    &[(4, 2), (1, 1), (1, 1)],
    &[(2, 2), (2, 1), (1, 2)],
    &[(2, 2), (1, 1), (2, 2)],
];

const SIZES: [(usize, usize); 6] = [(1, 1), (7, 9), (17, 33), (40, 24), (65, 3), (3, 70)];

fn specs() -> Vec<Spec> {
    let mut specs = Vec::new();
    for samplings in SAMPLINGS {
        for (width, height) in SIZES {
            for layout in [Layout::Interleaved, Layout::PerComponent] {
                for restart in [0, 1, 5] {
                    let mut spec = Spec::new(width, height, samplings);
                    spec.layout = layout;
                    spec.restart = restart;
                    spec.style = if restart == 1 {
                        Style::Uniform
                    } else {
                        Style::Unary
                    };
                    spec.step = 1;
                    specs.push(spec);
                }
            }
        }
    }
    specs
}

#[test]
fn the_first_component_reads_back_for_every_sampling_layout_and_restart_interval() {
    for spec in specs() {
        let data = encode(&spec, &planes(&spec));
        let rows = decode(&data, Keep::First).unwrap();
        assert_eq!(rows.len(), spec.height, "{spec:?}");
        let source = picture(spec.width, spec.height, 0);
        let flat: Vec<u8> = rows.concat();
        assert_eq!(flat.len(), source.len());
        let gap = worst(&flat, &source);
        assert!(gap <= 6, "{gap} {spec:?}");
    }
}

fn oracle_reads(spec: &Spec) -> bool {
    spec.layout == Layout::Interleaved && !spec.samplings.contains(&(4, 2))
}

#[test]
fn every_component_matches_the_oracle_for_interleaved_scans() {
    let mut compared = 0;
    for spec in specs().iter().filter(|spec| oracle_reads(spec)) {
        let data = encode(spec, &planes(spec));
        let rows = decode(&data, Keep::All).unwrap();
        assert_eq!(rows.len(), spec.height, "{spec:?}");
        let theirs = zune(&data, ColorSpace::YCbCr).unwrap();
        compared += 1;
        let gap = worst(&rows.concat(), &theirs);
        assert!(gap <= 3, "{gap} {spec:?}");
    }
    assert!(compared > 100, "{compared}");
}

#[test]
fn the_first_component_matches_the_oracle_for_interleaved_scans() {
    for spec in specs().iter().filter(|spec| oracle_reads(spec)) {
        let data = encode(spec, &planes(spec));
        let theirs = zune(&data, ColorSpace::Luma).unwrap();
        let rows = decode(&data, Keep::First).unwrap();
        let gap = worst(&rows.concat(), &theirs);
        assert!(gap <= 2, "{gap} {spec:?}");
    }
}

#[test]
fn scans_per_component_and_restart_intervals_decode_the_same_pixels_as_one_interleaved_scan() {
    for spec in specs() {
        let mut plain = spec.clone();
        plain.layout = Layout::Interleaved;
        plain.restart = 0;
        let source = planes(&spec);
        let expected = decode(&encode(&plain, &source), Keep::All).unwrap();
        let rows = decode(&encode(&spec, &source), Keep::All).unwrap();
        assert_eq!(rows, expected, "{spec:?}");
        let first = decode(&encode(&spec, &source), Keep::First).unwrap();
        let luma: Vec<Vec<u8>> = expected
            .iter()
            .map(|row| row.iter().step_by(3).copied().collect())
            .collect();
        assert_eq!(first, luma, "{spec:?}");
    }
}

#[test]
fn a_one_component_image_with_any_sampling_reads_back() {
    for sampling in [(1, 1), (2, 2), (3, 1), (1, 4), (4, 4)] {
        for (width, height) in SIZES {
            for restart in [0, 2] {
                let mut spec = Spec::new(width, height, &[sampling]);
                spec.restart = restart;
                spec.step = 1;
                let data = encode(&spec, &planes(&spec));
                let rows = decode(&data, Keep::All).unwrap();
                assert_eq!(rows.len(), height);
                let gap = worst(&rows.concat(), &picture(width, height, 0));
                assert!(gap <= 6, "{gap} {spec:?}");
            }
        }
    }
}

#[test]
fn extended_sequential_frames_read_like_baseline_ones() {
    let mut spec = Spec::new(33, 17, &[(2, 2), (1, 1), (1, 1)]);
    let source = planes(&spec);
    let baseline = decode(&encode(&spec, &source), Keep::All).unwrap();
    spec.extended = true;
    assert_eq!(
        decode(&encode(&spec, &source), Keep::All).unwrap(),
        baseline
    );
}

#[test]
fn a_streamed_image_holds_the_same_bytes_whatever_its_height() {
    let held = |height: usize| {
        let spec = Spec::new(64, height, &[(2, 2), (1, 1), (1, 1)]);
        let data = encode(&spec, &planes(&spec));
        let (rows, held) = work::measure_held(|| decode(&data, Keep::All).unwrap());
        assert_eq!(rows.len(), height);
        held
    };
    let short = held(16);
    assert!(short > 0);
    assert_eq!(held(16 * 20), short);
    let wide = {
        let spec = Spec::new(128, 16, &[(2, 2), (1, 1), (1, 1)]);
        let data = encode(&spec, &planes(&spec));
        work::measure_held(|| decode(&data, Keep::All).unwrap()).1
    };
    assert!(wide > short && wide <= 2 * short, "{short} {wide}");
}

#[test]
fn luma_only_decoding_never_transforms_the_chroma_blocks() {
    let spec = Spec::new(64, 64, &[(2, 2), (1, 1), (1, 1)]);
    let data = encode(&spec, &planes(&spec));
    let (_, luma) = work::measure_held(|| decode(&data, Keep::First).unwrap());
    let (_, all) = work::measure_held(|| decode(&data, Keep::All).unwrap());
    assert!(luma < all, "{luma} {all}");
}

fn first_error(data: &[u8]) -> Error {
    match Decoder::new(data) {
        Err(error) => error,
        Ok(decoder) => decoder.decode(Keep::All, |_| Ok(())).unwrap_err(),
    }
}

fn with_marker_patched(data: &[u8], marker: u8, to: u8) -> Vec<u8> {
    let mut data = data.to_vec();
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, marker])
        .unwrap();
    data[at + 1] = to;
    data
}

#[test]
fn other_codings_are_refused_as_unsupported() {
    let spec = Spec::new(16, 16, &[(1, 1)]);
    let data = encode(&spec, &planes(&spec));
    for frame in [0xC3, 0xC5, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCF] {
        let patched = with_marker_patched(&data, 0xC0, frame);
        assert_eq!(
            first_error(&patched).kind(),
            ErrorKind::Unsupported,
            "{frame:x}"
        );
    }
    let mut twelve = data.clone();
    let at = twelve
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .unwrap();
    twelve[at + 4] = 12;
    assert_eq!(first_error(&twelve).kind(), ErrorKind::Unsupported);
    let mut later = data.clone();
    twelve.clear();
    later[at + 5] = 0;
    later[at + 6] = 0;
    assert_eq!(first_error(&later).kind(), ErrorKind::Unsupported);
}

#[test]
fn headers_that_do_not_make_an_image_are_refused_as_damaged() {
    let spec = Spec::new(16, 16, &[(1, 1), (1, 1), (1, 1)]);
    let data = encode(&spec, &planes(&spec));
    assert_eq!(first_error(&[]).kind(), ErrorKind::Damaged);
    assert_eq!(first_error(&[0xFF, 0xD8]).kind(), ErrorKind::Damaged);
    assert_eq!(first_error(&data[2..]).kind(), ErrorKind::Damaged);
    assert_eq!(
        first_error(&[0xFF, 0xD8, 0xFF, 0xD9]).kind(),
        ErrorKind::Damaged
    );
    let no_frame = with_marker_patched(&data, 0xC0, 0x01);
    assert_eq!(first_error(&no_frame).kind(), ErrorKind::Damaged);
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .unwrap();
    for (offset, value) in [(9, 0u8), (9, 5), (10, 0), (10, 0x50), (11, 0x05), (6, 0)] {
        let mut broken = data.clone();
        broken[at + offset] = value;
        let kind = first_error(&broken).kind();
        assert!(
            matches!(kind, ErrorKind::Damaged | ErrorKind::Unsupported),
            "{offset} {value}"
        );
    }
    let mut repeated = data.clone();
    repeated[at + 13] = repeated[at + 10];
    assert_eq!(first_error(&repeated).kind(), ErrorKind::Damaged);
    let sos = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xDA])
        .unwrap();
    let mut unknown = data.clone();
    unknown[sos + 5] = 99;
    assert_eq!(first_error(&unknown).kind(), ErrorKind::Damaged);
    let mut cut = data[..sos + 6].to_vec();
    assert_eq!(first_error(&cut).kind(), ErrorKind::Damaged);
    cut.clear();
}

fn rows_and_work(data: &[u8], keep: Keep) -> (Result<Vec<Vec<u8>>>, u64) {
    work::measure(|| decode(data, keep))
}

#[test]
fn data_cut_anywhere_gives_the_rows_before_the_cut_and_never_panics() {
    for samplings in [
        &[(1, 1)][..],
        &[(2, 2), (1, 1), (1, 1)],
        &[(1, 1), (1, 1), (1, 1)],
    ] {
        for restart in [0, 2] {
            let mut spec = Spec::new(40, 40, samplings);
            spec.restart = restart;
            let source = planes(&spec);
            let data = encode(&spec, &source);
            let full = decode(&data, Keep::All).unwrap();
            let mut previous = 0;
            for cut in (0..data.len()).step_by(7) {
                let (outcome, _) = rows_and_work(&data[..cut], Keep::All);
                let Ok(rows) = outcome else { continue };
                assert!(rows.len() <= full.len());
                assert!(rows.len() >= previous, "{cut}");
                previous = rows.len();
                let held = rows.len().saturating_sub(1);
                assert_eq!(rows[..held], full[..held], "{cut}");
            }
        }
    }
}

#[test]
fn the_work_of_cut_or_garbled_data_is_bounded_by_its_bytes_and_pixels() {
    let spec = Spec::new(48, 48, &[(2, 2), (1, 1), (1, 1)]);
    let data = encode(&spec, &planes(&spec));
    let mut inputs = vec![data.clone()];
    for cut in (0..data.len()).step_by(7) {
        inputs.push(data[..cut].to_vec());
    }
    let mut state = 12345u32;
    for _ in 0..40 {
        let mut garbled = data.clone();
        for _ in 0..8 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = 2 + (state >> 8) as usize % (garbled.len() - 2);
            garbled[at] = (state >> 24) as u8;
        }
        inputs.push(garbled);
    }
    for data in inputs {
        let (_, work) = rows_and_work(&data, Keep::All);
        assert!(work <= (data.len() + 3 * 48 * 48 * 2) as u64, "{work}");
    }
}

#[test]
fn restart_markers_out_of_order_end_the_scan_without_a_panic() {
    let mut spec = Spec::new(48, 48, &[(1, 1), (1, 1), (1, 1)]);
    spec.restart = 3;
    let data = encode(&spec, &planes(&spec));
    let full = decode(&data, Keep::All).unwrap();
    let first = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xD0])
        .unwrap();
    let mut swapped = data.clone();
    swapped[first + 1] = 0xD3;
    let rows = decode(&swapped, Keep::All).unwrap();
    assert!(rows.len() < full.len());
    let mut missing = data.clone();
    missing.drain(first..first + 2);
    let rows = decode(&missing, Keep::All).unwrap();
    assert!(rows.len() < full.len());
}

#[test]
fn a_huffman_table_no_code_of_which_matches_ends_the_scan() {
    let spec = Spec::new(16, 16, &[(1, 1)]);
    let data = encode(&spec, &planes(&spec));
    let dht = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC4])
        .unwrap();
    let mut broken = data.clone();
    let length = usize::from(u16::from_be_bytes([broken[dht + 2], broken[dht + 3]]));
    for byte in &mut broken[dht + 5..dht + 2 + length] {
        *byte = 0;
    }
    let (outcome, work) = rows_and_work(&broken, Keep::All);
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::Damaged);
    assert!(work <= broken.len() as u64 * 4);
    let mut endless = data.clone();
    for byte in &mut endless[dht + 5..dht + 21] {
        *byte = 0;
    }
    endless[dht + 5] = 2;
    let (outcome, work) = rows_and_work(&endless, Keep::All);
    let _ = outcome;
    assert!(work <= endless.len() as u64 * 4, "{work}");
}

#[test]
fn a_frame_that_claims_the_whole_picture_plane_is_not_allocated_before_its_data_is_read() {
    let spec = Spec::new(16, 16, &[(1, 1), (1, 1), (1, 1)]);
    let mut data = encode(&spec, &planes(&spec));
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .unwrap();
    data[at + 5..at + 9].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
    let (outcome, work) = work::measure(|| decode(&data, Keep::First));
    let _ = outcome;
    assert!(work <= 4 * data.len() as u64 + 1_000_000, "{work}");
}

#[test]
fn coefficients_that_do_not_fit_are_refused_before_they_are_allocated() {
    let mut spec = Spec::new(16, 16, &[(1, 1), (1, 1), (1, 1)]);
    spec.layout = Layout::PerComponent;
    let mut data = encode(&spec, &planes(&spec));
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .unwrap();
    data[at + 5..at + 9].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
    let (outcome, work) = work::measure(|| decode(&data, Keep::All));
    assert_eq!(outcome.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert!(work <= data.len() as u64, "{work}");
}

fn fixture(folder: &str, name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(folder)
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?} {error}"))
}

fn ppm_samples(file: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut fields = Vec::new();
    let mut at = 0;
    while fields.len() < 4 {
        while file[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !file[at].is_ascii_whitespace() {
            at += 1;
        }
        fields.push(String::from_utf8_lossy(&file[start..at]).into_owned());
    }
    (
        fields[1].parse().unwrap(),
        fields[2].parse().unwrap(),
        file[at + 1..].to_vec(),
    )
}

fn edge_names() -> Vec<String> {
    let mut names = Vec::new();
    for size in ["37x21", "100x9", "17x35", "9x100"] {
        for sampling in [
            "2x1-1x1-1x1",
            "1x2-1x1-1x1",
            "2x2-1x1-1x1",
            "1x1-2x1-2x1",
            "1x1-1x2-1x2",
            "1x1-2x2-2x2",
        ] {
            names.push(format!("{sampling}-{size}"));
        }
    }
    names
}

fn edge_gap(folder: &str, name: &str, keep: Keep) -> (u8, u8) {
    let data = fixture(folder, &format!("{name}.jpg"));
    let (width, height, expected) = ppm_samples(&fixture(folder, &format!("{name}.ppm")));
    let rows = decode(&data, keep).unwrap();
    assert_eq!(rows.len(), height, "{name}");
    let step = rows[0].len() / width;
    let mut edge = 0;
    let mut inner = 0;
    for (y, row) in rows.iter().enumerate() {
        for x in 0..width {
            for channel in 0..step {
                let theirs = expected[(y * width + x) * 3 + channel];
                let gap = row[x * step + channel].abs_diff(theirs);
                if x + 2 >= width || y + 2 >= height {
                    edge = edge.max(gap);
                } else {
                    inner = inner.max(gap);
                }
            }
        }
    }
    (edge, inner)
}

#[test]
fn every_component_matches_djpeg_up_to_the_last_row_and_column() {
    for name in edge_names() {
        let (edge, inner) = edge_gap("jpeg-edges", &name, Keep::All);
        assert!(edge <= 1 && inner <= 1, "{name} {edge} {inner}");
    }
}

#[test]
fn the_first_component_matches_djpeg_up_to_the_last_row_and_column() {
    for name in edge_names() {
        let (edge, inner) = edge_gap("jpeg-edges", &name, Keep::First);
        assert!(edge <= 1 && inner <= 1, "{name} {edge} {inner}");
    }
}

#[test]
fn padding_blocks_of_any_content_leave_the_edge_pixels_as_they_are() {
    let mut checked = 0;
    for samplings in [
        &[(2, 1), (1, 1), (1, 1)][..],
        &[(1, 2), (1, 1), (1, 1)],
        &[(2, 2), (1, 1), (1, 1)],
        &[(1, 1), (2, 1), (2, 1)],
        &[(1, 1), (2, 2), (2, 2)],
        &[(2, 2), (2, 1), (1, 2)],
    ] {
        for (width, height) in [(100, 9), (9, 100), (37, 21), (17, 35)] {
            let mut spec = Spec::new(width, height, samplings);
            spec.flat = true;
            let source = planes(&spec);
            let plain = decode(&encode(&spec, &source), Keep::All).unwrap();
            for padding in [0, 255] {
                spec.padding = Some(padding);
                let rows = decode(&encode(&spec, &source), Keep::All).unwrap();
                let gap = worst(&rows.concat(), &plain.concat());
                assert!(gap <= 2, "{gap} {padding} {spec:?}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 48);
}

fn progressive_names() -> Vec<String> {
    let mut names = Vec::new();
    for scans in ["dc-per-component", "successive", "refine-bands"] {
        for shape in [
            "2x1-1x1-1x1-37x21",
            "2x2-1x1-1x1-40x24",
            "1x1-1x1-1x1-33x17",
        ] {
            names.push(format!("{scans}-{shape}"));
        }
    }
    names
}

fn scans_of(data: &[u8]) -> usize {
    data.windows(2).filter(|pair| *pair == [0xFF, 0xDA]).count()
}

#[test]
fn progressive_scans_of_every_kind_match_djpeg() {
    for name in progressive_names() {
        let data = fixture("jpeg-progressive", &format!("{name}.jpg"));
        assert!(data.len() < 5_000, "{name}");
        assert!(data.windows(2).any(|pair| pair == [0xFF, 0xC2]), "{name}");
        assert!(scans_of(&data) >= 6, "{name}");
        for keep in [Keep::All, Keep::First] {
            let (edge, inner) = edge_gap("jpeg-progressive", &name, keep);
            assert!(edge <= 1 && inner <= 1, "{name} {edge} {inner}");
        }
    }
}

#[test]
fn a_progressive_image_cut_or_garbled_ends_in_bounded_work_in_both_keep_modes() {
    let mut state = 777u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize
    };
    for name in progressive_names() {
        let data = fixture("jpeg-progressive", &format!("{name}.jpg"));
        let (width, height, _) = ppm_samples(&fixture("jpeg-progressive", &format!("{name}.ppm")));
        let full = decode(&data, Keep::All).unwrap();
        assert_eq!(full.len(), height);
        for keep in [Keep::All, Keep::First] {
            let mut inputs: Vec<Vec<u8>> = (0..data.len())
                .step_by(7)
                .map(|cut| data[..cut].to_vec())
                .collect();
            for _ in 0..30 {
                let mut garbled = data.clone();
                for _ in 0..1 + next() % 6 {
                    let at = next() % garbled.len();
                    garbled[at] = next() as u8;
                }
                inputs.push(garbled);
            }
            for input in inputs {
                let (outcome, work) = rows_and_work(&input, keep);
                let (across, down) = Decoder::new(&input)
                    .map(|decoder| (decoder.info().width, decoder.info().height))
                    .unwrap_or((width, height));
                if let Ok(rows) = outcome {
                    assert!(rows.len() <= down, "{name}");
                }
                let bound = input.len() + across * down * scans_of(&input).max(1);
                assert!(work <= bound as u64, "{name} {work} {bound}");
            }
        }
    }
}
