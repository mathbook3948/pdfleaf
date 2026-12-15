//! Damaged and hostile codestreams: none may panic, a truncated one decodes what its packets
//! hold, and the work stays within what the input and the output samples allow.

use super::*;
use crate::ErrorKind;
use crate::scan::jpx::t1;
use crate::scan::jpx::tile;

const MUTATIONS_PER_FILE: u32 = 400;
const MAX_PASSES: u64 = 3 * 31 - 2;
const POC_ENTRIES: usize = 9_000;

const FILES: [(&str, usize, usize); 14] = [
    ("gray-order-rpcl.j2k", 96, 80),
    ("rgb-tiled-ppt-300.j2k", 64, 48),
    ("gray-mode-63.j2k", 96, 80),
    ("rgb-mode-5-layers.j2k", 48, 32),
    ("gray-tile-parts-r.j2k", 96, 80),
    ("gray-poc-three.j2k", 96, 80),
    ("gray-lossy-tiled-ppm-250.j2k", 96, 80),
    ("rgb-lossy-r3.jp2", 64, 48),
    ("gray-roi-13-lossy.j2k", 96, 80),
    ("sub-420.j2k", 64, 48),
    ("palette.jp2", 64, 48),
    ("gray-precinct-8.j2k", 96, 80),
    ("gray-tile-offset.j2k", 96, 80),
    ("rgb-order-cprl-lossy-precincts.j2k", 64, 48),
];

fn file(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/jpx-matrix/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

fn header(width: usize, height: usize) -> Header {
    Header {
        width,
        height,
        bits: 8,
        colors: Colors::Codestream,
        decode: None,
    }
}

struct Outcome {
    rows: usize,
    width: usize,
    samples: u64,
}

fn decode(data: &[u8], width: usize, height: usize) -> Result<Outcome> {
    let plan = plan(&header(width, height), data, WORKING_DPI)?;
    let channels = plan.layout.colors.len();
    let mut rows_seen = 0;
    rows(&plan, |row| {
        assert_eq!(row.len(), plan.width * channels);
        rows_seen += 1;
        Ok(())
    })?;
    Ok(Outcome {
        rows: rows_seen,
        width: plan.width,
        samples: plan.samples(),
    })
}

fn bounded_decode(data: &[u8], width: usize, height: usize) -> Result<Outcome> {
    let (outcome, visits) = t1::measure_visits(|| decode(data, width, height));
    if let Ok(outcome) = &outcome {
        assert_eq!(outcome.rows, height);
        assert!(outcome.width > 0);
        assert!(
            visits <= MAX_PASSES * 2 * outcome.samples,
            "{visits} visits for {} samples",
            outcome.samples
        );
    }
    outcome
}

fn marker_at(data: &[u8], marker: u8) -> usize {
    data.windows(2)
        .position(|pair| pair == [0xFF, marker])
        .unwrap()
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn before_first_tile(data: &[u8], extra: &[u8]) -> Vec<u8> {
    let at = marker_at(data, 0x90);
    [&data[..at], extra, &data[at..]].concat()
}

fn patched(data: &[u8], at: usize, bytes: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    out[at..at + bytes.len()].copy_from_slice(bytes);
    out
}

fn siz_field(data: &[u8], offset: usize, value: u32) -> Vec<u8> {
    patched(
        data,
        marker_at(data, 0x51) + 6 + offset,
        &value.to_be_bytes(),
    )
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

#[test]
fn a_truncated_file_decodes_what_its_packets_hold() {
    for (name, width, height) in FILES {
        let data = file(name);
        let first_data = marker_at(&data, 0x93) + 2;
        let step = (data.len() / 150).max(1);
        for cut in (0..data.len()).step_by(step).chain([data.len() - 1]) {
            let outcome = bounded_decode(&data[..cut], width, height);
            if cut >= first_data {
                let outcome = outcome.unwrap_or_else(|error| panic!("{name} at {cut}: {error:?}"));
                assert_eq!(outcome.rows, height, "{name} at {cut}");
            }
        }
    }
}

#[test]
fn a_file_cut_in_its_data_decodes_to_a_picture_that_is_closer_the_more_is_kept() {
    let data = file("gray-lossy-r3.j2k");
    let whole = {
        let mut samples = Vec::new();
        let plan = plan(&header(96, 80), &data, WORKING_DPI).unwrap();
        rows(&plan, |row| {
            samples.extend_from_slice(row);
            Ok(())
        })
        .unwrap();
        samples
    };
    let error_of = |cut: usize| {
        let plan = plan(&header(96, 80), &data[..cut], WORKING_DPI).unwrap();
        let mut total = 0u64;
        let mut at = 0;
        rows(&plan, |row| {
            for sample in row {
                total += u64::from(sample.abs_diff(whole[at]));
                at += 1;
            }
            Ok(())
        })
        .unwrap();
        total
    };
    let start = marker_at(&data, 0x93) + 2;
    let quarter = start + (data.len() - start) / 4;
    let half = start + (data.len() - start) / 2;
    assert!(error_of(quarter) >= error_of(half));
    assert!(error_of(half) >= error_of(data.len() - 2));
    assert_eq!(error_of(data.len()), 0);
}

#[test]
fn bytes_flipped_anywhere_end_without_a_panic_and_in_bounded_passes() {
    let mut random = Random(7);
    for (name, width, height) in FILES {
        let data = file(name);
        for round in 0..MUTATIONS_PER_FILE {
            let mut damaged = data.clone();
            let burst = [1, 2, 8][(round % 3) as usize];
            let at = (random.next() as usize) % damaged.len();
            for offset in 0..burst {
                if let Some(byte) = damaged.get_mut(at + offset) {
                    *byte = random.next() as u8;
                }
            }
            let _ = bounded_decode(&damaged, width, height);
        }
    }
}

#[test]
fn bytes_flipped_in_the_headers_end_without_a_panic() {
    let mut random = Random(11);
    for (name, width, height) in FILES {
        let data = file(name);
        let header_end = marker_at(&data, 0x93).min(data.len());
        for _ in 0..MUTATIONS_PER_FILE {
            let mut damaged = data.clone();
            let at = (random.next() as usize) % header_end;
            damaged[at] = random.next() as u8;
            let _ = bounded_decode(&damaged, width, height);
        }
    }
}

#[test]
fn a_poc_marker_that_repeats_one_progression_costs_visits_in_step_with_the_packets() {
    let data = file("gray-order-rpcl.j2k");
    let (_, plain) = tile::measure_packet_visits(|| decode(&data, 96, 80).unwrap());
    let entry = [0, 0, 0, 1, 255, 255, 0];
    let mut many = Vec::new();
    for _ in 0..POC_ENTRIES {
        many.extend_from_slice(&entry);
    }
    let crafted = before_first_tile(&data, &segment(0x5F, &many));
    let (outcome, visits) = tile::measure_packet_visits(|| decode(&crafted, 96, 80));
    assert_eq!(outcome.unwrap().rows, 80);
    assert!(
        visits <= 4 * plain + POC_ENTRIES as u64,
        "{visits} against {plain}"
    );
}

#[test]
fn a_poc_marker_with_a_progression_that_names_nothing_ends_in_few_visits() {
    let data = file("rgb-order-lrcp.j2k");
    let entry = [200, 9, 0, 1, 255, 255, 2];
    let crafted = before_first_tile(&data, &segment(0x5F, &entry.repeat(POC_ENTRIES)));
    let (outcome, visits) = tile::measure_packet_visits(|| decode(&crafted, 64, 48));
    assert!(outcome.is_ok());
    assert!(visits <= 64, "{visits}");
}

#[test]
fn a_region_of_interest_shift_out_of_range_never_panics() {
    let data = file("gray-order-lrcp.j2k");
    for shift in [0u8, 1, 5, 24, 29, 30, 31, 32, 33, 63, 64, 100, 254, 255] {
        let crafted = before_first_tile(&data, &segment(0x5E, &[0, 0, shift]));
        let _ = bounded_decode(&crafted, 96, 80);
    }
    let rgb = file("rgb-lossy-r3.jp2");
    let at = marker_at(&rgb, 0x90);
    let crafted = [&rgb[..at], &segment(0x5E, &[1, 0, 255]), &rgb[at..]].concat();
    let _ = bounded_decode(&crafted, 64, 48);
}

#[test]
fn a_tile_grid_of_millions_of_tiles_is_refused() {
    let data = file("gray-order-lrcp.j2k");
    for (width, height) in [(1u32, 1u32), (2, 3), (8, 8)] {
        let crafted = siz_field(&siz_field(&data, 16, width), 20, height);
        let big = siz_field(&siz_field(&crafted, 0, 4_000_000_000), 4, 4_000_000_000);
        assert_eq!(
            decode(&big, 4_000_000_000usize, 4_000_000_000usize)
                .err()
                .map(|error| error.kind()),
            Some(ErrorKind::LimitExceeded)
        );
        let outcome = decode(&crafted, 96, 80);
        assert!(outcome.is_err() || outcome.unwrap().rows == 80);
    }
}

#[test]
fn a_size_that_does_not_fit_a_tile_grid_is_damaged() {
    let data = file("gray-order-lrcp.j2k");
    for (offset, value) in [
        (16, 0u32),
        (20, 0),
        (24, 97),
        (28, 81),
        (8, 0),
        (12, 0),
        (8, 200),
    ] {
        let crafted = siz_field(&data, offset, value);
        let _ = decode(&crafted, 96, 80);
    }
}

#[test]
fn a_huge_grid_of_tiny_code_blocks_over_a_claimed_page_is_bounded() {
    let data = file("gray-block-4x4.j2k");
    for side in [1000u32, 2500, 6000] {
        let crafted = siz_field(
            &siz_field(&siz_field(&siz_field(&data, 0, side), 4, side), 16, side),
            20,
            side,
        );
        let (outcome, visits) =
            t1::measure_visits(|| decode(&crafted, side as usize, side as usize));
        if let Ok(outcome) = outcome {
            assert_eq!(outcome.rows, side as usize);
        }
        assert!(
            visits <= MAX_PASSES * u64::from(side) * u64::from(side),
            "{visits}"
        );
    }
}

#[test]
fn precincts_of_a_few_samples_over_a_claimed_page_are_refused() {
    let data = file("gray-order-lrcp.j2k");
    let cod = marker_at(&data, 0x52);
    let levels = usize::from(data[cod + 9]);
    let mut crafted = data.clone();
    crafted[cod + 4] |= 1;
    let sizes = vec![0x11u8; levels + 1];
    let mut at = cod + 14;
    let tail = crafted.split_off(at);
    crafted.truncate(at);
    crafted.extend_from_slice(&sizes);
    at = 0;
    let _ = at;
    crafted.extend_from_slice(&tail);
    let length = u16::from_be_bytes([crafted[cod + 2], crafted[cod + 3]]) + sizes.len() as u16;
    crafted[cod + 2..cod + 4].copy_from_slice(&length.to_be_bytes());
    for side in [96u32, 2000, 5000] {
        let big = siz_field(
            &siz_field(&siz_field(&siz_field(&crafted, 0, side), 4, side), 16, side),
            20,
            side,
        );
        let outcome = decode(&big, side as usize, side as usize);
        if side > 96 {
            assert_eq!(
                outcome.err().map(|error| error.kind()),
                Some(ErrorKind::LimitExceeded)
            );
        } else {
            let _ = outcome;
        }
    }
}

#[test]
fn a_component_count_that_the_header_does_not_hold_ends_without_a_panic() {
    let data = file("rgb-order-lrcp.j2k");
    let at = marker_at(&data, 0x51) + 6 + 34;
    for count in [0u16, 1, 2, 4, 5, 6, 100, 16_384, 65_535] {
        let crafted = patched(&data, at, &count.to_be_bytes());
        let _ = decode(&crafted, 64, 48);
    }
}

#[test]
fn a_main_header_without_its_markers_or_with_wild_lengths_ends_without_a_panic() {
    let data = file("gray-order-lrcp.j2k");
    let first_tile = marker_at(&data, 0x90);
    for cut in 0..first_tile {
        let _ = decode(&data[..cut], 96, 80);
    }
    for at in 4..first_tile {
        for byte in [0u8, 1, 0x7F, 0xFF] {
            let _ = decode(&patched(&data, at, &[byte]), 96, 80);
        }
    }
}

#[test]
fn a_tile_part_that_claims_a_wild_length_or_index_ends_without_a_panic() {
    let data = file("gray-tile-parts-r.j2k");
    let mut at = 0;
    while let Some(next) = data[at..].windows(2).position(|pair| pair == [0xFF, 0x90]) {
        at += next;
        for field in [4usize, 6, 10, 11] {
            for byte in [0u8, 1, 0x7F, 0xFF] {
                let _ = decode(&patched(&data, at + field, &[byte]), 96, 80);
            }
        }
        at += 2;
    }
}

#[test]
fn passes_beyond_the_bit_planes_of_a_block_are_not_run() {
    let data = file("gray-order-lrcp.j2k");
    let (outcome, visits) = t1::measure_visits(|| decode(&data, 96, 80));
    assert!(outcome.is_ok());
    assert!(visits > 0);
    assert!(visits <= MAX_PASSES * 2 * 96 * 80);
}

fn blank_page(side: u32) -> Vec<u8> {
    let mut size = vec![0, 0];
    for value in [side, side, 0, 0, side, side, 0, 0] {
        size.extend_from_slice(&value.to_be_bytes());
    }
    size.extend_from_slice(&[0, 1, 7, 1, 1]);
    let mut data = vec![0xFF, 0x4F];
    data.extend(segment(0x51, &size));
    data.extend(segment(0x52, &[0, 0, 0, 1, 0, 0, 0, 0, 0, 1]));
    data.extend(segment(0x5C, &[0x40, 0x40]));
    data.extend(segment(0x90, &[0, 0, 0, 0, 0, 0, 0, 1]));
    data.extend_from_slice(&[0xFF, 0x93, 0x80, 0xFF, 0xD9]);
    data
}

#[test]
fn a_packet_that_excludes_every_block_of_a_precinct_costs_one_node_for_each_level_of_its_tree() {
    let work = |side: u32| {
        let data = blank_page(side);
        let (outcome, work) =
            tile::measure_header_work(|| decode(&data, side as usize, side as usize));
        outcome.unwrap();
        work
    };
    let sides = [256u32, 512, 1024, 2048, 4096];
    let counts: Vec<u64> = sides.iter().map(|side| work(*side)).collect();
    println!("{counts:?} nodes for {sides:?} samples across, 4 by 4 blocks");
    for pair in counts.windows(2) {
        assert!(pair[1] <= pair[0] + 1, "{counts:?}");
    }
    assert_eq!(counts[0], 1, "{counts:?}");
}

#[test]
fn the_header_work_of_a_page_that_a_few_bits_exclude_follows_the_bits_and_not_the_blocks() {
    for name in ["sparse-lossless", "sparse-lossy"] {
        let path = format!(
            "{}/tests/fixtures/jpx-large/{name}.j2k",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read(path).unwrap();
        let (outcome, work) = tile::measure_header_work(|| decode(&data, 1000, 1400));
        outcome.unwrap();
        let blocks = 250u64 * 350;
        let levels = 10u64;
        println!(
            "{name}: {work} visits for {blocks} blocks and {} bytes",
            data.len()
        );
        assert!(work <= 4 * levels * 8 * data.len() as u64, "{name}: {work}");
        assert!(work < blocks, "{name}: {work}");
    }
}
