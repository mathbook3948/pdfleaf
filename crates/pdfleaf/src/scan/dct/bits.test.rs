use super::*;

#[test]
fn stuffed_bytes_read_as_one_byte_of_ones() {
    let data = [0xFF, 0x00, 0xAB];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.take(8), 0xFF);
    assert_eq!(bits.take(8), 0xAB);
    assert!(!bits.overrun());
}

#[test]
fn a_marker_ends_the_bits_and_asking_for_more_is_an_overrun() {
    let data = [0x12, 0xFF, 0xD9, 0x34];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.take(8), 0x12);
    assert!(!bits.overrun());
    assert_eq!(bits.take(1), 0);
    assert!(bits.overrun());
    assert_eq!(bits.find_marker(), Some(0xD9));
    assert_eq!(bits.position(), 1);
}

#[test]
fn peeking_past_the_end_reads_zeros_without_an_overrun() {
    let data = [0b1010_0000];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.peek(), 0b1010_0000_0000_0000);
    bits.skip(3);
    assert!(!bits.overrun());
    assert!(!bits.bit());
    assert!(!bits.overrun());
}

#[test]
fn restart_markers_are_taken_in_order_only() {
    let data = [0xAA, 0xFF, 0xD0, 0xBB, 0xFF, 0xD1, 0xCC];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.take(8), 0xAA);
    assert!(!bits.restart(1));
    assert!(bits.restart(0));
    assert_eq!(bits.take(8), 0xBB);
    assert!(bits.restart(1));
    assert_eq!(bits.take(8), 0xCC);
}

#[test]
fn the_next_marker_is_found_past_junk_and_stuffed_bytes() {
    let data = [1, 2, 0xFF, 0x00, 3, 0xFF, 0xFF, 0xD9];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.find_marker(), Some(0xD9));
    assert_eq!(bits.position(), 6);
    let mut none = Bits::new(&[1, 2, 3, 0xFF], 0);
    assert_eq!(none.find_marker(), None);
    assert_eq!(none.position(), 4);
}

#[test]
fn a_marker_with_no_bytes_before_it_gives_no_bits() {
    let data = [0xFF, 0xD0];
    let mut bits = Bits::new(&data, 0);
    assert_eq!(bits.peek(), 0);
    assert_eq!(bits.take(4), 0);
    assert!(bits.overrun());
}
