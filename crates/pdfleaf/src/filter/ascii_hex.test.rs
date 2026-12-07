use super::*;
use crate::error::ErrorKind;

#[test]
fn decodes_digits_of_both_cases() {
    assert_eq!(decode(b"48656C6c6F>", 100).unwrap(), b"Hello");
}

#[test]
fn ignores_whitespace() {
    assert_eq!(decode(b"48 65\n6C\t6C\r6F>", 100).unwrap(), b"Hello");
}

#[test]
fn odd_final_digit_is_padded_with_zero() {
    assert_eq!(decode(b"414>", 100).unwrap(), vec![0x41, 0x40]);
}

#[test]
fn stops_at_the_end_marker() {
    assert_eq!(decode(b"41>42", 100).unwrap(), b"A");
}

#[test]
fn tolerates_a_missing_end_marker() {
    assert_eq!(decode(b"4142", 100).unwrap(), b"AB");
}

#[test]
fn empty_input_is_empty_output() {
    assert!(decode(b">", 100).unwrap().is_empty());
    assert!(decode(b"", 100).unwrap().is_empty());
}

#[test]
fn output_over_the_limit_is_an_error() {
    assert_eq!(
        decode(b"414243>", 2).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}
