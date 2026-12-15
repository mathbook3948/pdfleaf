use super::*;

fn bits_of(pattern: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut padded: String = pattern.chars().filter(|c| *c != ' ').collect();
    while !padded.len().is_multiple_of(8) {
        padded.push('1');
    }
    for chunk in padded.as_bytes().chunks(8) {
        let text = std::str::from_utf8(chunk).unwrap();
        bytes.push(u8::from_str_radix(text, 2).unwrap());
        if bytes.last() == Some(&0xFF) {
            bytes.push(0);
        }
    }
    bytes
}

fn counts(lengths: &[(usize, u8)]) -> [u8; 16] {
    let mut counts = [0u8; 16];
    for (length, count) in lengths {
        counts[length - 1] = *count;
    }
    counts
}

#[test]
fn canonical_codes_decode_to_their_symbols_in_order() {
    let table = Table::new(&counts(&[(1, 1), (2, 1), (3, 1)]), &[10, 20, 30]).unwrap();
    let data = bits_of("0 10 110 111");
    let mut bits = Bits::new(&data, 0);
    let decoded: Vec<Option<u8>> = (0..4).map(|_| table.decode(&mut bits)).collect();
    assert_eq!(decoded, [Some(10), Some(20), Some(30), None]);
}

#[test]
fn codes_longer_than_the_lookup_decode_through_the_slow_path() {
    let symbols: Vec<u8> = (0..=255).collect();
    let table = Table::new(&counts(&[(9, 255), (10, 1)]), &symbols)
        .unwrap_or_else(|| Table::new(&counts(&[(9, 200), (10, 56)]), &symbols).unwrap());
    let data = bits_of("000000000 000000001 000000010");
    let mut bits = Bits::new(&data, 0);
    assert_eq!(table.decode(&mut bits), Some(0));
    assert_eq!(table.decode(&mut bits), Some(1));
    assert_eq!(table.decode(&mut bits), Some(2));
    assert!(!bits.overrun());
}

#[test]
fn a_long_code_after_short_ones_reads_the_right_symbol() {
    let mut lengths = vec![
        (1, 1u8),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (6, 1),
        (7, 1),
        (8, 1),
    ];
    lengths.push((16, 3));
    let symbols: Vec<u8> = (0..11).collect();
    let table = Table::new(&counts(&lengths), &symbols).unwrap();
    let data = bits_of("11111110 1111111100000000 1111111100000010 1111111111111111");
    let mut bits = Bits::new(&data, 0);
    assert_eq!(table.decode(&mut bits), Some(7));
    assert_eq!(table.decode(&mut bits), Some(8));
    assert_eq!(table.decode(&mut bits), Some(10));
    assert_eq!(table.decode(&mut bits), None);
}

#[test]
fn tables_that_are_not_prefix_codes_are_refused() {
    assert!(Table::new(&counts(&[(1, 3)]), &[1, 2, 3]).is_none());
    assert!(Table::new(&counts(&[(2, 5)]), &[1, 2, 3, 4, 5]).is_none());
    assert!(Table::new(&counts(&[(1, 2)]), &[1]).is_none());
    assert!(Table::new(&counts(&[(1, 1)]), &[1, 2]).is_none());
    assert!(Table::new(&[255; 16], &[0; 256]).is_none());
}

#[test]
fn a_pattern_no_code_has_is_no_symbol() {
    let table = Table::new(&counts(&[(2, 1)]), &[7]).unwrap();
    let data = bits_of("01 11 11 11");
    let mut bits = Bits::new(&data, 0);
    assert_eq!(table.decode(&mut bits), None);
    let empty = Table::new(&[0; 16], &[]).unwrap();
    let mut again = Bits::new(&data, 0);
    assert_eq!(empty.decode(&mut again), None);
}
