use super::*;
use crate::error::ErrorKind;
use crate::syntax::object::Name;
use crate::syntax::object::Object;

fn parms(entries: &[(&str, i64)]) -> Dictionary {
    let mut dict = Dictionary::new();
    for &(key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), Object::Integer(value));
    }
    dict
}

fn png(columns: i64, colors: i64, data: &[u8]) -> Vec<u8> {
    let dict = parms(&[("Predictor", 15), ("Columns", columns), ("Colors", colors)]);
    undo(data.to_vec(), Some(&dict)).unwrap()
}

#[test]
fn predictor_one_and_none_leave_the_data_alone() {
    assert_eq!(undo(vec![1, 2, 3], None).unwrap(), vec![1, 2, 3]);
    let dict = parms(&[("Predictor", 1), ("Columns", 0)]);
    assert_eq!(undo(vec![1, 2, 3], Some(&dict)).unwrap(), vec![1, 2, 3]);
}

#[test]
fn png_none_sub_up_rows() {
    let encoded = [0, 1, 2, 3, 1, 1, 1, 1, 2, 1, 1, 1];
    assert_eq!(png(3, 1, &encoded), vec![1, 2, 3, 1, 2, 3, 2, 3, 4]);
}

#[test]
fn png_average_row() {
    let encoded = [0, 10, 20, 30, 3, 5, 5, 5];
    assert_eq!(png(3, 1, &encoded), vec![10, 20, 30, 10, 20, 30]);
}

#[test]
fn png_paeth_row() {
    let encoded = [0, 10, 20, 30, 4, 1, 1, 1];
    assert_eq!(png(3, 1, &encoded), vec![10, 20, 30, 11, 21, 31]);
}

#[test]
fn png_uses_the_pixel_width_for_the_left_neighbour() {
    let encoded = [1, 1, 2, 3, 4, 5, 6];
    assert_eq!(png(2, 3, &encoded), vec![1, 2, 3, 5, 7, 9]);
}

#[test]
fn png_unknown_filter_byte_acts_as_none() {
    assert_eq!(png(2, 1, &[9, 5, 6]), vec![5, 6]);
}

#[test]
fn png_partial_last_row_is_kept() {
    assert_eq!(png(3, 1, &[0, 1, 2, 3, 2, 1]), vec![1, 2, 3, 2]);
}

#[test]
fn png_empty_data_is_empty() {
    assert!(png(3, 1, &[]).is_empty());
}

#[test]
fn tiff_eight_bit_rgb() {
    let dict = parms(&[("Predictor", 2), ("Columns", 2), ("Colors", 3)]);
    let encoded = vec![1, 2, 3, 1, 1, 1, 10, 20, 30, 1, 1, 1];
    assert_eq!(
        undo(encoded, Some(&dict)).unwrap(),
        vec![1, 2, 3, 2, 3, 4, 10, 20, 30, 11, 21, 31]
    );
}

#[test]
fn tiff_sixteen_bit() {
    let dict = parms(&[("Predictor", 2), ("Columns", 2), ("BitsPerComponent", 16)]);
    let encoded = vec![0x00, 0xFF, 0x00, 0x02];
    assert_eq!(
        undo(encoded, Some(&dict)).unwrap(),
        vec![0x00, 0xFF, 0x01, 0x01]
    );
}

#[test]
fn tiff_four_bit() {
    let dict = parms(&[("Predictor", 2), ("Columns", 4), ("BitsPerComponent", 4)]);
    let encoded = vec![0x12, 0x3F];
    assert_eq!(undo(encoded, Some(&dict)).unwrap(), vec![0x13, 0x65]);
}

#[test]
fn tiff_one_bit() {
    let dict = parms(&[("Predictor", 2), ("Columns", 8), ("BitsPerComponent", 1)]);
    assert_eq!(
        undo(vec![0b1100_0001], Some(&dict)).unwrap(),
        vec![0b1000_0001]
    );
}

#[test]
fn bad_parameters_are_damaged_not_allocated() {
    let cases: [&[(&str, i64)]; 7] = [
        &[("Predictor", 7)],
        &[("Predictor", 12), ("Columns", 0)],
        &[("Predictor", 12), ("Columns", i64::MAX)],
        &[("Predictor", 12), ("Columns", 1 << 40)],
        &[("Predictor", 12), ("Colors", 0)],
        &[("Predictor", 12), ("Colors", 1 << 40)],
        &[("Predictor", 2), ("BitsPerComponent", 3)],
    ];
    for case in cases {
        let dict = parms(case);
        let error = undo(vec![0; 4], Some(&dict)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Damaged, "{case:?}");
    }
}

#[test]
fn a_huge_row_width_with_little_data_stays_small() {
    let dict = parms(&[
        ("Predictor", 12),
        ("Columns", 1 << 24),
        ("Colors", 255),
        ("BitsPerComponent", 16),
    ]);
    assert_eq!(undo(vec![0, 1, 2], Some(&dict)).unwrap(), vec![1, 2]);
}
