use super::*;
use crate::error::ErrorKind;
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::deflate::compress_to_vec_zlib;

const HELLO_ZLIB: [u8; 13] = [
    0x78, 0x9C, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x06, 0x2C, 0x02, 0x15,
];

fn sample_text() -> Vec<u8> {
    (0..5000u32)
        .flat_map(|n| format!("line {n} of text\n").into_bytes())
        .collect()
}

#[test]
fn decodes_a_known_zlib_vector() {
    assert_eq!(decode(&HELLO_ZLIB, 100).unwrap(), b"hello");
}

#[test]
fn round_trips_larger_data() {
    let text = sample_text();
    assert_eq!(
        decode(&compress_to_vec_zlib(&text, 6), text.len()).unwrap(),
        text
    );
}

#[test]
fn invalid_header_falls_back_to_raw_deflate() {
    let text = sample_text();
    assert_eq!(
        decode(&compress_to_vec(&text, 6), text.len()).unwrap(),
        text
    );
}

#[test]
fn truncated_stream_returns_the_bytes_before_the_cut() {
    let text = sample_text();
    let packed = compress_to_vec_zlib(&text, 6);
    let cut = packed.get(..packed.len() / 2).unwrap();
    let partial = decode(cut, text.len()).unwrap();
    assert!(!partial.is_empty());
    assert!(partial.len() < text.len());
    assert!(text.starts_with(&partial));
}

#[test]
fn corrupt_tail_returns_the_bytes_before_the_damage() {
    let text = sample_text();
    let mut packed = compress_to_vec_zlib(&text, 6);
    let tail_start = packed.len() * 3 / 4;
    for byte in packed.iter_mut().skip(tail_start) {
        *byte = 0xFF;
    }
    let partial = decode(&packed, text.len()).unwrap();
    assert!(!partial.is_empty());
    assert!(text.starts_with(partial.get(..partial.len() / 2).unwrap()));
}

#[test]
fn bad_checksum_still_returns_the_data() {
    let mut packed = HELLO_ZLIB;
    packed[12] ^= 0xFF;
    assert_eq!(decode(&packed, 100).unwrap(), b"hello");
}

#[test]
fn garbage_and_empty_input_do_not_fail() {
    assert!(decode(&[], 100).unwrap().is_empty());
    assert!(decode(&[0xFF; 32], 100).is_ok());
    assert!(decode(&[0x78], 100).unwrap().is_empty());
}

#[test]
fn output_of_exactly_the_limit_is_accepted() {
    let packed = compress_to_vec_zlib(&[7u8; 10_000], 6);
    assert_eq!(decode(&packed, 10_000).unwrap().len(), 10_000);
}

#[test]
fn output_one_byte_over_the_limit_is_an_error() {
    let packed = compress_to_vec_zlib(&[7u8; 10_001], 6);
    assert_eq!(
        decode(&packed, 10_000).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn a_deflate_bomb_stops_at_the_limit() {
    let bomb = compress_to_vec_zlib(&vec![0u8; 64 * 1024 * 1024], 9);
    assert!(bomb.len() < 100_000);
    let error = decode(&bomb, 1024 * 1024).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_zero_limit_accepts_only_empty_output() {
    assert_eq!(
        decode(&HELLO_ZLIB, 0).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert!(decode(&compress_to_vec_zlib(&[], 6), 0).unwrap().is_empty());
}
