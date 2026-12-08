use super::*;
use crate::crypt::hex;

fn keystream(key: &str) -> Vec<u8> {
    rc4(&hex(key), &[0u8; 16])
}

#[test]
fn matches_rfc_6229_for_a_40_bit_key() {
    assert_eq!(
        keystream("0102030405"),
        hex("b2396305f03dc027ccc3524a0a1118a8")
    );
}

#[test]
fn matches_rfc_6229_for_a_128_bit_key() {
    assert_eq!(
        keystream("0102030405060708090a0b0c0d0e0f10"),
        hex("9ac7cc9a609d1ef7b2932899cde41b97")
    );
}

#[test]
fn matches_rfc_6229_for_a_56_bit_key() {
    assert_eq!(
        keystream("01020304050607"),
        hex("293f02d47f37c9b633f2af5285feb46b")
    );
}

#[test]
fn applying_twice_restores_the_data() {
    let key = b"secret";
    let data = b"hello rc4 world";
    assert_eq!(rc4(key, &rc4(key, data)), data);
}

#[test]
fn an_empty_key_leaves_data_alone() {
    assert_eq!(rc4(b"", b"abc"), b"abc");
}
