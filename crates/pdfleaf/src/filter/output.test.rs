use super::*;
use crate::error::ErrorKind;

#[test]
fn accepts_exactly_the_limit() {
    let mut output = Output::new(4);
    output.extend(&[1, 2]).unwrap();
    output.push(3).unwrap();
    output.repeat(4, 1).unwrap();
    assert_eq!(output.into_vec(), vec![1, 2, 3, 4]);
}

#[test]
fn rejects_one_byte_past_the_limit() {
    let mut output = Output::new(3);
    output.extend(&[1, 2, 3]).unwrap();
    assert_eq!(output.push(4).unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert_eq!(
        output.repeat(0, 1).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn capacity_never_passes_the_limit() {
    let mut output = Output::new(100);
    for byte in 0..100 {
        output.push(byte).unwrap();
    }
    assert!(output.bytes.capacity() <= 100);
}
