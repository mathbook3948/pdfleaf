//! The decoder against two other decoders over the files of `tests/fixtures/jpx-matrix.py`:
//! hayro-jpeg2000 as a black box in this test, and the CRC of what opj_decompress wrote, which
//! the manifest holds.

use super::*;
use crate::ErrorKind;
use hayro_jpeg2000::DecodeSettings;
use hayro_jpeg2000::DecoderContext;
use hayro_jpeg2000::Image;

const MATRIX: &str = include_str!("../../../tests/fixtures/jpx-matrix.tsv");
const IRREVERSIBLE_TOLERANCE: u32 = 2;
const REDUCED_TOLERANCE: u32 = 2;
const SUBSAMPLED_REDUCED_MEAN: f64 = 0.5;
const LEVELS_TRIED: u32 = 3;

const OTHER_GRID: [&str; 1] = ["sub-gray-x2"];
const PALETTE_UNREDUCED: [&str; 1] = ["palette"];
const DECODED_WRONG: [(&str, &str); 1] = [("gray-ppt-300", "gray-ppt-100000")];
const UNSUPPORTED: [&str; 1] = ["five-components-raw"];

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    file: &'static str,
    width: usize,
    height: usize,
    reversible: bool,
    checks: [&'static str; 3],
}

fn cases() -> Vec<Case> {
    MATRIX
        .lines()
        .map(|line| {
            let fields: Vec<&'static str> = line.split('\t').collect();
            Case {
                name: fields[0],
                file: fields[1],
                width: fields[2].parse().unwrap(),
                height: fields[3].parse().unwrap(),
                reversible: fields[5] == "reversible",
                checks: [fields[6], fields[7], fields[8]],
            }
        })
        .collect()
}

fn read_file(file: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/jpx-matrix/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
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

#[derive(Debug)]
struct Decoded {
    width: usize,
    height: usize,
    channels: usize,
    samples: Vec<u8>,
}

fn decode_with_levels(data: &[u8], width: usize, height: usize, skip: u32) -> Result<Decoded> {
    let header = Header {
        width,
        height,
        bits: 8,
        colors: Colors::Codestream,
        decode: None,
    };
    let plan = plan(&header, data, WORKING_DPI << skip)?;
    let mut samples = Vec::new();
    rows(&plan, |row| {
        samples.extend_from_slice(row);
        Ok(())
    })?;
    Ok(Decoded {
        width: plan.width,
        height: plan.height,
        channels: plan.layout.colors.len(),
        samples,
    })
}

fn oracle(data: &[u8], width: usize, height: usize, skip: u32) -> Option<Decoded> {
    let settings = DecodeSettings {
        resolve_palette_indices: true,
        strict: false,
        target_resolution: (skip > 0).then(|| {
            (
                (width >> skip).max(1) as u32,
                (height >> skip).max(1) as u32,
            )
        }),
        cancel: None,
    };
    let image = Image::new(data, &settings).ok()?;
    let channels = usize::from(image.color_space().num_channels());
    let (w, h) = (image.width() as usize, image.height() as usize);
    let mut context = DecoderContext::default();
    let decoded = image.decode(&mut context).ok()?;
    let stride = channels + usize::from(image.has_alpha());
    let bytes = decoded.data_u8().ok()?;
    let mut samples = vec![0u8; w * h * channels];
    for pixel in 0..w * h {
        for at in 0..channels {
            samples[pixel * channels + at] = bytes.get(pixel * stride + at).copied().unwrap_or(0);
        }
    }
    Some(Decoded {
        width: w,
        height: h,
        channels,
        samples,
    })
}

fn compare(ours: &Decoded, theirs: &Decoded) -> (u32, f64) {
    let mut worst = 0;
    let mut total = 0u64;
    for (a, b) in ours.samples.iter().zip(&theirs.samples) {
        let difference = u32::from(a.abs_diff(*b));
        worst = worst.max(difference);
        total += u64::from(difference);
    }
    (worst, total as f64 / ours.samples.len().max(1) as f64)
}

fn shape(decoded: &Decoded) -> (usize, usize, usize) {
    (decoded.width, decoded.height, decoded.channels)
}

fn find(name: &str) -> Case {
    cases().into_iter().find(|case| case.name == name).unwrap()
}

#[test]
fn the_matrix_has_every_feature_the_decoder_reads() {
    let all = cases();
    assert!(all.len() >= 200, "{}", all.len());
    for part in [
        "order-rpcl",
        "order-pcrl",
        "order-cprl",
        "order-rlcp",
        "mode-63",
        "mode-21",
        "tiled-odd",
        "tile-offset",
        "image-offset",
        "poc",
        "roi",
        "sop-eph",
        "plt",
        "tlm",
        "tile-parts",
        "layers",
        "block-4x4",
        "precinct-8",
        "precinct-2x4",
        "size-1x1",
        "size-1000x3",
        "16bit",
        "palette",
        "sycc",
        "rgba",
        "sub-420",
        "ppt",
        "ppm",
    ] {
        assert!(all.iter().any(|case| case.name.contains(part)), "{part}");
    }
}

#[test]
fn every_file_of_the_matrix_decodes_like_the_oracles() {
    let mut worst_lossy = 0;
    let (mut worst_exact, mut files) = (0, 0);
    for case in cases() {
        let data = read_file(case.file);
        let ours = decode_with_levels(&data, case.width, case.height, 0);
        if UNSUPPORTED.contains(&case.name) {
            assert_eq!(ours.unwrap_err().kind(), ErrorKind::Unsupported);
            continue;
        }
        let ours = ours.unwrap_or_else(|error| panic!("{}: {error:?}", case.name));
        files += 1;
        if let Some((_, sibling)) = DECODED_WRONG.iter().find(|(name, _)| *name == case.name) {
            let other = find(sibling);
            let theirs =
                decode_with_levels(&read_file(other.file), other.width, other.height, 0).unwrap();
            assert_eq!(ours.samples, theirs.samples, "{}", case.name);
            continue;
        }
        let theirs = oracle(&data, case.width, case.height, 0)
            .unwrap_or_else(|| panic!("{}: the oracle failed", case.name));
        if OTHER_GRID.contains(&case.name) {
            assert_eq!(ours.height, theirs.height, "{}", case.name);
            continue;
        }
        assert_eq!(shape(&ours), shape(&theirs), "{}", case.name);
        let (worst, mean) = compare(&ours, &theirs);
        println!("{:36} max {worst} mean {mean:.4}", case.name);
        if case.reversible {
            assert_eq!(worst, 0, "{}", case.name);
            worst_exact = worst_exact.max(worst);
        } else {
            assert!(worst <= IRREVERSIBLE_TOLERANCE, "{}: {worst}", case.name);
            worst_lossy = worst_lossy.max(worst);
        }
        if case.checks[0] != "-" {
            let crc = format!("{:08x}", crc32(&ours.samples));
            assert_eq!(crc, case.checks[0], "{} against opj_decompress", case.name);
        }
    }
    println!("{files} files, worst {worst_exact} reversible and {worst_lossy} irreversible");
}

#[test]
fn reduced_decodes_match_the_oracles() {
    let mut compared = 0;
    for case in cases() {
        if UNSUPPORTED.contains(&case.name)
            || DECODED_WRONG.iter().any(|(name, _)| *name == case.name)
        {
            continue;
        }
        let data = read_file(case.file);
        for skip in 1..=LEVELS_TRIED {
            let ours = decode_with_levels(&data, case.width, case.height, skip)
                .unwrap_or_else(|error| panic!("{} at {skip}: {error:?}", case.name));
            assert!(ours.width >= 1 && ours.height >= 1);
            assert_eq!(ours.samples.len(), ours.width * ours.height * ours.channels);
            if let Some(check) = case
                .checks
                .get(skip as usize)
                .filter(|check| **check != "-")
            {
                let crc = format!("{:08x}", crc32(&ours.samples));
                assert_eq!(
                    &crc, check,
                    "{} at {skip} against opj_decompress",
                    case.name
                );
            }
            if OTHER_GRID.contains(&case.name) || PALETTE_UNREDUCED.contains(&case.name) {
                continue;
            }
            let Some(theirs) = oracle(&data, case.width, case.height, skip) else {
                continue;
            };
            assert_eq!(shape(&ours), shape(&theirs), "{} at {skip}", case.name);
            let (worst, mean) = compare(&ours, &theirs);
            println!("{:36} level {skip} max {worst} mean {mean:.4}", case.name);
            if case.name.starts_with("sub-") {
                assert!(
                    mean <= SUBSAMPLED_REDUCED_MEAN,
                    "{} at {skip}: {mean}",
                    case.name
                );
            } else {
                assert!(
                    worst <= REDUCED_TOLERANCE,
                    "{} at {skip}: {worst}",
                    case.name
                );
            }
            compared += 1;
        }
    }
    assert!(compared > 400, "{compared}");
}
