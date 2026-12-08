use super::*;
use crate::crypt::hex;

fn block(text: &str) -> [u8; 16] {
    block_of(&hex(text))
}

#[test]
fn fips_197_aes_128_block() {
    let aes = Aes::new(&hex("000102030405060708090a0b0c0d0e0f")).unwrap();
    let mut state = block("00112233445566778899aabbccddeeff");
    aes.encrypt_block(&mut state);
    assert_eq!(state, block("69c4e0d86a7b0430d8cdb78070b4c55a"));
    aes.decrypt_block(&mut state);
    assert_eq!(state, block("00112233445566778899aabbccddeeff"));
}

#[test]
fn fips_197_aes_192_block() {
    let aes = Aes::new(&hex("000102030405060708090a0b0c0d0e0f1011121314151617")).unwrap();
    let mut state = block("00112233445566778899aabbccddeeff");
    aes.encrypt_block(&mut state);
    assert_eq!(state, block("dda97ca4864cdfe06eaf70a0ec0d7191"));
    aes.decrypt_block(&mut state);
    assert_eq!(state, block("00112233445566778899aabbccddeeff"));
}

#[test]
fn fips_197_aes_256_block() {
    let aes = Aes::new(&hex(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    ))
    .unwrap();
    let mut state = block("00112233445566778899aabbccddeeff");
    aes.encrypt_block(&mut state);
    assert_eq!(state, block("8ea2b7ca516745bfeafc49904b496089"));
    aes.decrypt_block(&mut state);
    assert_eq!(state, block("00112233445566778899aabbccddeeff"));
}

#[test]
fn rejects_key_lengths_other_than_16_24_32() {
    assert!(Aes::new(&[0; 15]).is_none());
    assert!(Aes::new(&[]).is_none());
    assert!(Aes::new(&[0; 33]).is_none());
}

const PLAIN: &str = "6bc1bee22e409f96e93d7e117393172a ae2d8a571e03ac9c9eb76fac45af8e51 30c81c46a35ce411e5fbc1191a0a52ef f69f2445df4f9b17ad2b417be66c3710";

#[test]
fn sp_800_38a_cbc_aes_128() {
    let aes = Aes::new(&hex("2b7e151628aed2a6abf7158809cf4f3c")).unwrap();
    let iv = block("000102030405060708090a0b0c0d0e0f");
    let cipher = hex(
        "7649abac8119b246cee98e9b12e9197d 5086cb9b507219ee95db113a917678b2 73bed6b8e3c1743b7116e69e22229516 3ff1caa1681fac09120eca307586e1a7",
    );
    assert_eq!(cbc_encrypt(&aes, &iv, &hex(PLAIN)), cipher);
    assert_eq!(cbc_decrypt(&aes, &iv, &cipher), hex(PLAIN));
}

#[test]
fn sp_800_38a_cbc_aes_256() {
    let aes = Aes::new(&hex(
        "603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4",
    ))
    .unwrap();
    let iv = block("000102030405060708090a0b0c0d0e0f");
    let cipher = hex(
        "f58c4c04d6e5f1ba779eabfb5f7bfbd6 9cfc4e967edb808d679f777bc6702c7d 39f23369a9d9bacfa530e26304231461 b2eb05e2c39be9fcda6c19078c6a9d1b",
    );
    assert_eq!(cbc_encrypt(&aes, &iv, &hex(PLAIN)), cipher);
    assert_eq!(cbc_decrypt(&aes, &iv, &cipher), hex(PLAIN));
}

fn sealed(aes: &Aes, iv: [u8; 16], plain: &[u8]) -> Vec<u8> {
    let pad = 16 - plain.len() % 16;
    let mut padded = plain.to_vec();
    padded.extend(std::iter::repeat_n(pad as u8, pad));
    let mut out = iv.to_vec();
    out.extend(cbc_encrypt(aes, &iv, &padded));
    out
}

#[test]
fn leading_iv_decryption_removes_padding() {
    let aes = Aes::new(&[7; 16]).unwrap();
    for length in [0usize, 1, 15, 16, 17, 40] {
        let plain: Vec<u8> = (0..length as u8).collect();
        assert_eq!(
            decrypt_with_leading_iv(&aes, &sealed(&aes, [3; 16], &plain)),
            plain
        );
    }
}

#[test]
fn bad_padding_leaves_the_data_as_decrypted() {
    let aes = Aes::new(&[7; 16]).unwrap();
    let iv = [9u8; 16];
    let plain = [5u8, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 0];
    let mut data = iv.to_vec();
    data.extend(cbc_encrypt(&aes, &iv, &plain));
    assert_eq!(decrypt_with_leading_iv(&aes, &data), plain);
}

#[test]
fn damaged_lengths_never_panic() {
    let aes = Aes::new(&[7; 16]).unwrap();
    for length in 0..100 {
        let data = vec![0xa5u8; length];
        let out = decrypt_with_leading_iv(&aes, &data);
        assert!(out.len() <= length.saturating_sub(16));
    }
    assert!(decrypt_with_leading_iv(&aes, &[0u8; 31]).is_empty());
}
