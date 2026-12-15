use super::*;

#[test]
fn the_zigzag_order_visits_every_position_once_along_the_diagonals() {
    assert_eq!(ZIGZAG[..12], [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25]);
    assert_eq!(ZIGZAG[63], 63);
    let mut seen = [false; 64];
    for position in ZIGZAG {
        assert!(!seen[usize::from(position)]);
        seen[usize::from(position)] = true;
    }
    for pair in ZIGZAG.windows(2) {
        let (a, b) = (usize::from(pair[0]), usize::from(pair[1]));
        let (ra, ca, rb, cb) = (a / 8, a % 8, b / 8, b % 8);
        assert!(rb + cb == ra + ca || rb + cb == ra + ca + 1);
    }
}

#[test]
fn extending_a_magnitude_restores_its_sign() {
    assert_eq!(extend(0, 0), 0);
    assert_eq!(extend(0, 1), -1);
    assert_eq!(extend(1, 1), 1);
    assert_eq!(extend(0, 2), -3);
    assert_eq!(extend(1, 2), -2);
    assert_eq!(extend(2, 2), 2);
    assert_eq!(extend(3, 2), 3);
    assert_eq!(extend(0, 15), -32767);
    assert_eq!(extend(32767, 15), 32767);
}

#[test]
fn refining_the_dc_term_sets_one_bit_per_block() {
    let data = [0b1000_0000];
    let mut bits = Bits::new(&data, 0);
    let mut block = [0i16; 64];
    block[0] = 8;
    dc_refine(&mut bits, 1, &mut block).unwrap();
    assert_eq!(block[0], 10);
    dc_refine(&mut bits, 1, &mut block).unwrap();
    assert_eq!(block[0], 10);
}

#[test]
fn a_cut_block_is_not_decoded() {
    let table = Table::new(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[0]).unwrap();
    let mut bits = Bits::new(&[], 0);
    let mut block = [0i16; 64];
    let mut pred = 0;
    assert!(sequential(&mut bits, &table, &table, &mut pred, &mut block).is_none());
}
