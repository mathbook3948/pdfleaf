//! The memory a decode holds, counted at the resident buffers of the decoder and not at the
//! allocator.

use super::*;
use crate::scan::tests::Recorder;

const LARGE: &str = include_str!("../../../tests/fixtures/jpx-large.tsv");

fn read_large(name: &str) -> (Vec<u8>, usize, usize, Vec<&'static str>) {
    let line = LARGE.lines().find(|line| line.starts_with(name)).unwrap();
    let fields: Vec<&'static str> = line.split('\t').collect();
    let path = format!(
        "{}/tests/fixtures/jpx-large/{}",
        env!("CARGO_MANIFEST_DIR"),
        fields[1]
    );
    (
        std::fs::read(path).unwrap(),
        fields[2].parse().unwrap(),
        fields[3].parse().unwrap(),
        fields[6..9].to_vec(),
    )
}

fn per_bit(blocks_across: usize) -> usize {
    let levels = usize::BITS as usize - blocks_across.leading_zeros() as usize + 1;
    let node = std::mem::size_of::<((u8, u32, u32), (u32, u32))>() + 1;
    std::mem::size_of::<tile::Block>() + std::mem::size_of::<(u32, u32)>() + 2 * 4 * levels * node
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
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

fn held_by(data: &[u8], width: usize, height: usize, dpi: u32) -> (usize, usize) {
    let plan = plan(&header(width, height), data, dpi).unwrap();
    let samples = plan.width * plan.height;
    let (outcome, held) = work::measure_held(|| {
        let mut recorder = Recorder::default();
        feed(&plan, &mut recorder)
    });
    outcome.unwrap();
    (held, samples)
}

#[test]
fn a_decode_holds_a_band_of_rows_and_not_the_image() {
    for name in ["large-lossless", "large-lossless-tiled", "large-lossy"] {
        let (data, width, height, _) = read_large(name);
        let (held, samples) = held_by(&data, width, height, 0);
        println!("{name}: {held} bytes held for {samples} samples");
        assert!(held < samples, "{name}: {held} bytes for {samples} samples");
        let (half, samples) = held_by(&data, width, height, 2 * WORKING_DPI);
        assert!(half < samples, "{name}: {half} bytes for {samples} samples");
    }
}

fn with_height(data: &[u8], height: usize) -> Vec<u8> {
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0x51])
        .unwrap()
        + 6
        + 4;
    let mut shorter = data.to_vec();
    shorter[at..at + 4].copy_from_slice(&(height as u32).to_be_bytes());
    shorter
}

fn held_with_index(data: &[u8], width: usize, height: usize) -> (usize, usize) {
    let ((held, _), (blocks, pieces)) = tile::measure_index(|| held_by(data, width, height, 0));
    let index = blocks as usize
        * (std::mem::size_of::<tile::Block>() + std::mem::size_of::<(u32, u32)>())
        + pieces as usize * std::mem::size_of::<tile::Piece>();
    (held, index)
}

#[test]
fn what_a_decode_holds_does_not_grow_with_the_height_of_the_page() {
    let (data, width, height, _) = read_large("large-lossless");
    let (full, _) = held_by(&data, width, height, 0);
    let (tiled_data, _, _, _) = read_large("large-lossless-tiled");
    let (tiled, _) = held_by(&tiled_data, width, height, 0);
    assert!(tiled <= full + full / 2, "{tiled} against {full}");
}

#[test]
fn doubling_the_height_adds_only_the_code_block_index_it_takes_in() {
    for name in ["large-lossless", "large-lossy", "large-small-blocks-layers"] {
        let (data, width, height, _) = read_large(name);
        let (full, full_index) = held_with_index(&data, width, height);
        let (half, half_index) =
            held_with_index(&with_height(&data, height / 2), width, height / 2);
        println!(
            "{name}: {half} bytes at {} rows, {full} at {height}, index {half_index} and {full_index}",
            height / 2
        );
        assert!(full_index > half_index, "{name}");
        let one_row = width * std::mem::size_of::<f32>();
        assert!(
            full <= half + (full_index - half_index) + one_row,
            "{name}: {full} against {half} with {} bytes of index more and a row of {one_row}",
            full_index - half_index
        );
    }
}

#[test]
fn the_pages_decode_to_what_opj_decompress_writes() {
    for name in ["large-lossless", "large-lossless-tiled"] {
        let (data, width, height, checks) = read_large(name);
        for (level, check) in checks.iter().enumerate() {
            let plan = plan(&header(width, height), &data, WORKING_DPI << level).unwrap();
            let mut bytes = Vec::new();
            rows(&plan, |row| {
                bytes.extend_from_slice(row);
                Ok(())
            })
            .unwrap();
            let crc = crc32(&bytes);
            assert_eq!(format!("{crc:08x}"), *check, "{name} at level {level}");
        }
    }
}

fn claiming(data: &[u8], side: u32) -> Vec<u8> {
    let at = data
        .windows(2)
        .position(|pair| pair == [0xFF, 0x51])
        .unwrap()
        + 6;
    let mut crafted = data.to_vec();
    for field in [0, 4, 16, 20] {
        crafted[at + field..at + field + 4].copy_from_slice(&side.to_be_bytes());
    }
    crafted
}

#[test]
fn a_claimed_page_of_tiny_blocks_under_large_precincts_holds_bytes_in_step_with_the_input() {
    let data = std::fs::read(format!(
        "{}/tests/fixtures/jpx-matrix/gray-block-4x4.j2k",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let side = 6300u32;
    let crafted = claiming(&data, side);
    let plan = plan(&header(side as usize, side as usize), &crafted, WORKING_DPI).unwrap();
    let (outcome, state) = tile::measure_state(|| feed(&plan, &mut Recorder::default()));
    println!(
        "{} input bytes, {state} bytes of tile state, outcome {:?}",
        crafted.len(),
        outcome.as_ref().map(|_| ()).map_err(|error| error.kind())
    );
    let allowed = 8 * crafted.len() * per_bit(side as usize / 4);
    assert!(
        state <= allowed,
        "{state} bytes of state, {allowed} allowed"
    );
}

fn rows_of(data: &[u8], width: usize, height: usize, dpi: u32) -> Result<Vec<u8>> {
    let plan = plan(&header(width, height), data, dpi)?;
    let mut bytes = Vec::new();
    rows(&plan, |row| {
        bytes.extend_from_slice(row);
        Ok(())
    })?;
    Ok(bytes)
}

#[test]
fn a_page_of_tiny_blocks_that_a_few_bits_exclude_decodes_like_opj_decompress() {
    let (data, width, height, checks) = read_large("sparse-lossless");
    let blocks = (width / 4) * (height / 4);
    assert!(
        blocks > 8 * data.len(),
        "{blocks} blocks, {} bytes",
        data.len()
    );
    for (level, check) in checks.iter().enumerate() {
        let bytes = rows_of(&data, width, height, WORKING_DPI << level).unwrap();
        assert_eq!(format!("{:08x}", crc32(&bytes)), *check, "level {level}");
    }
}

#[test]
fn a_lossy_page_of_tiny_blocks_that_a_few_bits_exclude_decodes_like_hayro() {
    use hayro_jpeg2000::DecodeSettings;
    use hayro_jpeg2000::DecoderContext;
    use hayro_jpeg2000::Image;
    let (data, width, height, _) = read_large("sparse-lossy");
    assert!((width / 4) * (height / 4) > 8 * data.len());
    let ours = rows_of(&data, width, height, 0).unwrap();
    let settings = DecodeSettings {
        resolve_palette_indices: true,
        strict: false,
        target_resolution: None,
        cancel: None,
    };
    let image = Image::new(&data, &settings).unwrap();
    let mut context = DecoderContext::default();
    let theirs = image.decode(&mut context).unwrap();
    let theirs = theirs.data_u8().unwrap();
    assert_eq!(ours.len(), theirs.len());
    let worst = ours
        .iter()
        .zip(theirs.iter())
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(worst <= 2, "{worst}");
}

#[test]
fn the_state_of_a_precinct_that_a_few_bits_exclude_follows_the_bits_read() {
    for name in ["sparse-lossless", "sparse-lossy"] {
        let (data, width, height, _) = read_large(name);
        let (state, rows) = {
            let plan = plan(&header(width, height), &data, 0).unwrap();
            let (outcome, state) = tile::measure_state(|| feed(&plan, &mut Recorder::default()));
            outcome.unwrap();
            (state, plan.height)
        };
        let blocks = (width / 4) * (height / 4);
        let allowed = 8 * data.len() * per_bit(width.max(height) / 4);
        println!(
            "{name}: {rows} rows, {blocks} blocks, {} bytes, {state} bytes of state, {allowed} allowed",
            data.len()
        );
        assert!(
            state <= allowed,
            "{name}: {state} bytes of state, {allowed} allowed"
        );
        assert!(
            state < blocks * std::mem::size_of::<tile::Block>(),
            "{name}: {state} bytes of state for {blocks} blocks"
        );
    }
}
