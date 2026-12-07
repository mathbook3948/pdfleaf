use super::*;
use crate::error::ErrorKind;

#[test]
fn decodes_a_known_vector() {
    assert_eq!(decode(b"87cURD]i,\"Ebo8@~>", 100).unwrap(), b"Hello World1");
}

#[test]
fn decodes_a_partial_final_group() {
    assert_eq!(decode(b"87cURDZ~>", 100).unwrap(), b"Hello");
}

#[test]
fn z_is_four_zero_bytes() {
    assert_eq!(decode(b"z~>", 100).unwrap(), vec![0, 0, 0, 0]);
}

#[test]
fn skips_the_start_marker_and_whitespace() {
    assert_eq!(
        decode(b"\n<~87cUR\n D]i,\"E bo8@~>", 100).unwrap(),
        b"Hello World1"
    );
}

#[test]
fn tolerates_a_missing_end_marker() {
    assert_eq!(decode(b"87cURDZ", 100).unwrap(), b"Hello");
}

#[test]
fn a_lone_trailing_digit_is_dropped() {
    assert_eq!(decode(b"87cURD~>", 100).unwrap(), b"Hell");
}

#[test]
fn stops_at_the_end_marker() {
    assert_eq!(decode(b"87cURDZ~>87cURDZ", 100).unwrap(), b"Hello");
}

#[test]
fn maximum_group_does_not_panic() {
    assert_eq!(decode(b"uuuuu~>", 100).unwrap().len(), 4);
}

#[test]
fn output_over_the_limit_is_an_error() {
    assert_eq!(
        decode(b"zzz~>", 11).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}
