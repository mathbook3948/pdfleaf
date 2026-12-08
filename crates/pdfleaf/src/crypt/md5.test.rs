use super::*;
use crate::crypt::hex;

fn digest_of(text: &str) -> Vec<u8> {
    md5(text.as_bytes()).to_vec()
}

#[test]
fn matches_the_rfc_1321_test_suite() {
    let suite = [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ];
    for (text, expected) in suite {
        assert_eq!(digest_of(text), hex(expected), "{text}");
    }
}

#[test]
fn lengths_around_the_block_boundary_agree_with_known_digests() {
    assert_eq!(
        md5(&[b'a'; 55]).to_vec(),
        hex("ef1772b6dff9a122358552954ad0df65")
    );
    assert_eq!(
        md5(&[b'a'; 56]).to_vec(),
        hex("3b0c8ac703f828b04c6c197006d17218")
    );
    assert_eq!(
        md5(&[b'a'; 64]).to_vec(),
        hex("014842d480b571495a4a0363793f7367")
    );
}
