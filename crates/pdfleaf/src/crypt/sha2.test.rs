use super::*;
use crate::crypt::hex;

const TWO_BLOCK_256: &[u8] = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
const TWO_BLOCK_512: &[u8] = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";

#[test]
fn sha256_matches_fips_180_4_examples() {
    assert_eq!(
        sha256(b"abc").to_vec(),
        hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        sha256(TWO_BLOCK_256).to_vec(),
        hex("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1")
    );
    assert_eq!(
        sha256(b"").to_vec(),
        hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
}

#[test]
fn sha384_matches_fips_180_4_examples() {
    assert_eq!(
        sha384(b"abc").to_vec(),
        hex(
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        )
    );
    assert_eq!(
        sha384(TWO_BLOCK_512).to_vec(),
        hex(
            "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039"
        )
    );
}

#[test]
fn sha512_matches_fips_180_4_examples() {
    assert_eq!(
        sha512(b"abc").to_vec(),
        hex(
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        )
    );
    assert_eq!(
        sha512(TWO_BLOCK_512).to_vec(),
        hex(
            "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
        )
    );
}

#[test]
fn derived_constants_start_like_the_standard_tables() {
    assert_eq!(CONSTANTS.h256[0], 0x6a09e667);
    assert_eq!(CONSTANTS.k256[0], 0x428a2f98);
    assert_eq!(CONSTANTS.k256[63], 0xc67178f2);
    assert_eq!(CONSTANTS.h512[0], 0x6a09e667f3bcc908);
    assert_eq!(CONSTANTS.h384[0], 0xcbbb9d5dc1059ed8);
    assert_eq!(CONSTANTS.k512[0], 0x428a2f98d728ae22);
    assert_eq!(CONSTANTS.k512[79], 0x6c44198c4a475817);
}
