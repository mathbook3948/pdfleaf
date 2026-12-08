use super::*;
use std::collections::HashMap;

#[test]
fn a_table_keyed_by_words_and_strings_finds_what_it_holds() {
    let mut table: HashMap<(u64, &str), usize, Seeded> = HashMap::with_hasher(Seeded::new());
    for at in 0..1000_u64 {
        table.insert((at, "same"), at as usize);
    }
    assert_eq!(table.len(), 1000);
    assert!((0..1000_u64).all(|at| table.get(&(at, "same")) == Some(&(at as usize))));
    assert_eq!(table.get(&(7, "other")), None);
}

#[test]
fn the_hashes_of_two_strings_that_differ_only_in_length_differ() {
    let seeded = Seeded::new();
    assert_ne!(seeded.hash_one("a"), seeded.hash_one("a\0"));
    assert_ne!(seeded.hash_one(""), seeded.hash_one("\0"));
}

#[test]
fn one_builder_hashes_equal_keys_alike() {
    let seeded = Seeded::new();
    assert_eq!(seeded.hash_one((3_u64, "x")), seeded.hash_one((3_u64, "x")));
}
