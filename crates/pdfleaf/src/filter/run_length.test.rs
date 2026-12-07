use super::*;
use crate::error::ErrorKind;

#[test]
fn decodes_literal_and_repeat_runs() {
    let raw = [2, b'a', b'b', b'c', 254, b'x', 128];
    assert_eq!(decode(&raw, 100).unwrap(), b"abcxxx");
}

#[test]
fn longest_repeat_is_128_bytes() {
    assert_eq!(decode(&[129, 7, 128], 1000).unwrap(), vec![7; 128]);
}

#[test]
fn stops_at_128_and_ignores_the_rest() {
    assert_eq!(decode(&[0, b'a', 128, 0, b'b'], 100).unwrap(), b"a");
}

#[test]
fn missing_end_marker_is_tolerated() {
    assert_eq!(decode(&[0, b'a'], 100).unwrap(), b"a");
}

#[test]
fn truncated_literal_run_keeps_what_exists() {
    assert_eq!(decode(&[5, b'a', b'b'], 100).unwrap(), b"ab");
}

#[test]
fn repeat_without_a_byte_stops() {
    assert_eq!(decode(&[0, b'a', 255], 100).unwrap(), b"a");
}

#[test]
fn output_over_the_limit_is_an_error() {
    assert_eq!(
        decode(&[129, 7, 129, 7], 200).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}
