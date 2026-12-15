use super::*;

#[derive(Default)]
struct Rows {
    gray: Vec<Vec<u8>>,
    bits: Vec<Vec<u8>>,
}

impl RowSink for Rows {
    fn push_gray(&mut self, row: &[u8]) -> Result<()> {
        self.gray.push(row.to_vec());
        Ok(())
    }

    fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        self.bits.push(row.to_vec());
        Ok(())
    }
}

#[test]
fn a_negative_determinant_mirrors() {
    assert!(mirrors(&[1.0, 0.0, 0.0, -1.0, 0.0, 0.0]));
    assert!(mirrors(&[-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    assert!(!mirrors(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    assert!(!mirrors(&[-1.0, 0.0, 0.0, -1.0, 0.0, 0.0]));
    assert!(!mirrors(&[0.0, 1.0, -1.0, 0.0, 0.0, 0.0]));
    assert!(mirrors(&[0.0, 1.0, 1.0, 0.0, 0.0, 0.0]));
}

#[test]
fn gray_rows_are_reversed() {
    let mut rows = Rows::default();
    Mirror::new(&mut rows, 4, true)
        .push_gray(&[1, 2, 3, 4])
        .unwrap();
    assert_eq!(rows.gray, vec![vec![4, 3, 2, 1]]);
}

#[test]
fn packed_rows_of_a_width_off_a_byte_are_reversed() {
    let mut rows = Rows::default();
    let mut mirror = Mirror::new(&mut rows, 11, true);
    mirror.push_bits(&[0b0110_1001, 0b1010_0000]).unwrap();
    mirror.push_bits(&[0b1111_1111, 0b1110_0000]).unwrap();
    mirror.push_bits(&[0b0000_0000, 0b0000_0000]).unwrap();
    mirror.push_bits(&[0b1000_0000, 0b0000_0000]).unwrap();
    assert_eq!(
        rows.bits,
        vec![
            vec![0b1011_0010, 0b1101_1111],
            vec![0xFF, 0xFF],
            vec![0b0000_0000, 0b0001_1111],
            vec![0b0000_0000, 0b0011_1111],
        ]
    );
}

#[test]
fn rows_pass_through_when_off() {
    let mut rows = Rows::default();
    let mut mirror = Mirror::new(&mut rows, 3, false);
    mirror.push_gray(&[1, 2, 3]).unwrap();
    mirror.push_bits(&[0b1010_0000]).unwrap();
    assert_eq!(rows.gray, vec![vec![1, 2, 3]]);
    assert_eq!(rows.bits, vec![vec![0b1010_0000]]);
}
