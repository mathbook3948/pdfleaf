use super::*;
use crate::crypt::hex;
use crate::syntax::object::Name;

fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn bytes(text: &str) -> Object {
    Object::String(hex(text))
}

fn dictionary(entries: Vec<(&str, Object)>) -> Dictionary {
    let mut dictionary = Dictionary::new();
    for (key, value) in entries {
        dictionary.insert(Name(key.as_bytes().to_vec()), value);
    }
    dictionary
}

fn standard_filter(method: &str, length: i64) -> Object {
    Object::Dictionary(dictionary(vec![(
        "StdCF",
        Object::Dictionary(dictionary(vec![
            ("CFM", name(method)),
            ("Length", Object::Integer(length)),
        ])),
    )]))
}

const OWNER_128: &str = "566fa873ee33c797cd3b904fdadf814afa34df9a38f6ed41b984e2c6da2aa6f5";

fn crypt_filters(method: &str, length: i64) -> Vec<(&'static str, Object)> {
    vec![
        ("CF", standard_filter(method, length)),
        ("StmF", name("StdCF")),
        ("StrF", name("StdCF")),
    ]
}

fn assert_creator(security: &Security, cipher: &str) {
    assert_eq!(security.decrypt_string(2, 0, &hex(cipher)), b"Chromium");
}

fn encrypted(result: Result<Security>) -> Error {
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Encrypted, "{error}");
    error
}

fn rc4_40() -> Dictionary {
    dictionary(vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(1)),
        ("R", Object::Integer(2)),
        ("Length", Object::Integer(40)),
        ("P", Object::Integer(-4)),
        (
            "O",
            bytes("c92422687facee686e373f10b5c7d04738053152f7e2ee30e11c69ec442576ab"),
        ),
        (
            "U",
            bytes("237f6bfb52c9e01b2718dc7733de43ad6fc3f6b6d70a0a50960f1d6b7692a7a6"),
        ),
    ])
}

#[test]
fn opens_rc4_40_with_the_empty_password() {
    let security = Security::open(&rc4_40(), &hex("cf65c1adca522b70425d36624cf2a86b")).unwrap();
    assert_creator(&security, "16c91c2209278d5e");
    assert_eq!(
        security.decrypt_string(2, 0, &hex("06ca072c4b1ebc75d37e5fdbb6")),
        b"Skia/PDF m158"
    );
    assert!(security.encrypts_metadata());
}

#[test]
fn a_wrong_id_fails_authentication() {
    encrypted(Security::open(&rc4_40(), b"another id"));
}

#[test]
fn opens_rc4_128_revision_3() {
    let encrypt = dictionary(vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(2)),
        ("R", Object::Integer(3)),
        ("Length", Object::Integer(128)),
        ("P", Object::Integer(-4)),
        ("O", bytes(OWNER_128)),
        (
            "U",
            bytes("1966ad8ce0d39c2d661b33639c5088490122456a91bae5134273a6db134c87c4"),
        ),
    ]);
    let security = Security::open(&encrypt, &hex("0aa51161a674682d8b279711b6b3709c")).unwrap();
    assert_creator(&security, "a3b57c3dd24695de");
}

#[test]
fn opens_rc4_128_through_crypt_filters() {
    let mut entries = vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(4)),
        ("R", Object::Integer(4)),
        ("Length", Object::Integer(128)),
        ("P", Object::Integer(-4)),
        ("O", bytes(OWNER_128)),
        (
            "U",
            bytes("2729dc3ae7a2e82ffadcfe0828a12d040122456a91bae5134273a6db134c87c4"),
        ),
    ];
    entries.extend(crypt_filters("V2", 16));
    let security = Security::open(
        &dictionary(entries),
        &hex("771830f1c5a45403f0f14b2bd3bd23d3"),
    )
    .unwrap();
    assert_creator(&security, "f69331720e94584b");
}

fn aes_128(extra: Vec<(&'static str, Object)>, user: &str) -> Dictionary {
    let mut entries = vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(4)),
        ("R", Object::Integer(4)),
        ("Length", Object::Integer(128)),
        ("P", Object::Integer(-4)),
        ("O", bytes(OWNER_128)),
        ("U", bytes(user)),
    ];
    entries.extend(crypt_filters("AESV2", 16));
    entries.extend(extra);
    dictionary(entries)
}

#[test]
fn opens_aes_128() {
    let encrypt = aes_128(
        vec![],
        "f6aa6a52bfa10f4a7b6c9063561e6fcd0122456a91bae5134273a6db134c87c4",
    );
    let security = Security::open(&encrypt, &hex("c70f774d05f6a14a576bff3b00c72a73")).unwrap();
    assert_creator(
        &security,
        "831da80c6d87396bed56d3a928847bc54c832732dbf8ec8bc3a70ed8b1639508",
    );
}

#[test]
fn opens_aes_128_without_metadata_encryption() {
    let encrypt = aes_128(
        vec![("EncryptMetadata", Object::Boolean(false))],
        "a51d6936445881b521bc5bc0f2f6c8d10122456a91bae5134273a6db134c87c4",
    );
    let security = Security::open(&encrypt, &hex("edaf39843549764ae3db38142451e927")).unwrap();
    assert!(!security.encrypts_metadata());
    assert_creator(
        &security,
        "b5d23c6ae40009f79b9a20c2f6812a40997ceca32568651c08d35e251d7c181e",
    );
}

fn aes_256(revision: i64, owner: &str, owner_key: &str, user: &str, user_key: &str) -> Dictionary {
    let mut entries = vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(5)),
        ("R", Object::Integer(revision)),
        ("Length", Object::Integer(256)),
        ("P", Object::Integer(-4)),
        ("O", bytes(owner)),
        ("OE", bytes(owner_key)),
        ("U", bytes(user)),
        ("UE", bytes(user_key)),
    ];
    entries.extend(crypt_filters("AESV3", 32));
    dictionary(entries)
}

const AES_256_USER: &str = "5b7d1ef1c53c5b1520c1a69a64975c0ba4b7d8c1be06e0c317b0500896ce9f34ce5904203155983ec2ce6e6a7b34b2bd";
const AES_256_USER_KEY: &str = "aa0f217b30ed35cf3ca61526df914fa83bac97b54b1b9da26a1baa99c11f9df5";
const AES_256_OWNER: &str = "9d56fdb42c907e09702146a7df20b740a7c74717eeff98166f29ba50eabfd2169804cfe36f7238d543cc53413ee1ef0b";
const AES_256_OWNER_KEY: &str = "282f9724336a0324e8a911c0399476546cf5086c5745062488ba8943699034d0";

#[test]
fn opens_aes_256_revision_6() {
    let encrypt = aes_256(
        6,
        AES_256_OWNER,
        AES_256_OWNER_KEY,
        AES_256_USER,
        AES_256_USER_KEY,
    );
    let security = Security::open(&encrypt, b"").unwrap();
    assert_creator(
        &security,
        "b68708bc7ec7b5d380a4438c1d70e00f5be34816efdebf62386a074c1e06a4ba",
    );
}

#[test]
fn opens_aes_256_revision_5() {
    let encrypt = aes_256(
        5,
        "347d3ef3be31b3ef67b0df9f262d5ff1857ea55b82a0c220c7d39bfae13968c0bfe6f99f0a8a8fa445fd0da1fb604690",
        "b9b679d8e8df1621c373386fcc67d91ec577b764139be88b181ef61b378db8a0",
        "ece4be31344c6f5396bdc1b9a4d4cb3839cb2842dae3079364d26979b976a8f4125b3e8327ae5c93ecf955f92aee3f06",
        "2661f59bab58cf616eca8f482422362f6150def060b1fd54c059cf6e4f0ccdf9",
    );
    let security = Security::open(&encrypt, b"").unwrap();
    assert_creator(
        &security,
        "c1be2f7afae5baf170dd5ef9fad2cd1b9f6b4fb24bc55e823f37e431d60ff146",
    );
}

#[test]
fn a_user_password_is_reported_as_needed() {
    let encrypt = aes_256(
        6,
        "1cf37d817df72efbac0412d047f6b1ca73323500a427230fe31e004be2f7673909fbc11b29c6ab7c11c9eaed62530064",
        "3f4d6030397cd7cf5b600d7d3207b5c7ae2e83f294df460d82394d0ab16ebbe3",
        "e367e783647e86887b758c8ae956fca526d83517901bc5c6985e03dd6b3c9e7c17f4254f930e113381a39f41efd06d5a",
        "1d864034146856fd6d8ab9b724c30a7098efa53f2a7aac389452de216e5dc620",
    );
    let error = encrypted(Security::open(&encrypt, b""));
    assert!(error.to_string().contains("password"), "{error}");
}

#[test]
fn identity_and_none_filters_pass_data_through() {
    let encrypt = dictionary(vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(4)),
        ("R", Object::Integer(4)),
        ("P", Object::Integer(-4)),
        ("O", bytes(OWNER_128)),
        (
            "U",
            bytes("2729dc3ae7a2e82ffadcfe0828a12d040122456a91bae5134273a6db134c87c4"),
        ),
        ("CF", standard_filter("V2", 16)),
        ("StmF", name("Identity")),
        ("StrF", name("StdCF")),
    ]);
    let security = Security::open(&encrypt, &hex("771830f1c5a45403f0f14b2bd3bd23d3")).unwrap();
    assert_eq!(security.decrypt_stream(5, 0, b"plain", None), b"plain");
    assert_creator(&security, "f69331720e94584b");
}

#[test]
fn unknown_handler_version_revision_and_filter_are_encrypted_errors() {
    let mut other_handler = rc4_40();
    other_handler.insert(Name(b"Filter".to_vec()), name("Adobe.PubSec"));
    encrypted(Security::open(&other_handler, b""));

    let mut other_version = rc4_40();
    other_version.insert(Name(b"V".to_vec()), Object::Integer(3));
    encrypted(Security::open(&other_version, b""));

    let mut other_revision = rc4_40();
    other_revision.insert(Name(b"R".to_vec()), Object::Integer(7));
    encrypted(Security::open(&other_revision, b""));

    let mut unknown_filter = aes_128(vec![], "00");
    unknown_filter.insert(Name(b"StmF".to_vec()), name("Missing"));
    encrypted(Security::open(&unknown_filter, b""));

    let mut unknown_method = aes_128(vec![], "00");
    unknown_method.insert(Name(b"CF".to_vec()), standard_filter("Strange", 16));
    encrypted(Security::open(&unknown_method, b""));
}

#[test]
fn short_or_missing_strings_are_errors_not_panics() {
    for key in ["O", "U", "P"] {
        let mut missing = rc4_40();
        missing.insert(Name(key.as_bytes().to_vec()), Object::Null);
        encrypted(Security::open(&missing, b""));
    }
    for length in [0usize, 1, 15, 31] {
        let mut short = rc4_40();
        short.insert(Name(b"O".to_vec()), Object::String(vec![0; length]));
        encrypted(Security::open(&short, b""));
        let mut short = rc4_40();
        short.insert(Name(b"U".to_vec()), Object::String(vec![0; length]));
        encrypted(Security::open(&short, b""));
    }
    for length in [0usize, 10, 47] {
        let mut short = aes_256(
            6,
            AES_256_OWNER,
            AES_256_OWNER_KEY,
            AES_256_USER,
            AES_256_USER_KEY,
        );
        short.insert(Name(b"U".to_vec()), Object::String(vec![1; length]));
        encrypted(Security::open(&short, b""));
    }
    for length in [0usize, 16, 31] {
        let mut short = aes_256(
            6,
            AES_256_OWNER,
            AES_256_OWNER_KEY,
            AES_256_USER,
            AES_256_USER_KEY,
        );
        short.insert(Name(b"UE".to_vec()), Object::String(vec![1; length]));
        encrypted(Security::open(&short, b""));
    }
}

#[test]
fn an_odd_key_length_is_an_encrypted_error() {
    let mut odd = rc4_40();
    odd.insert(Name(b"V".to_vec()), Object::Integer(2));
    odd.insert(Name(b"R".to_vec()), Object::Integer(3));
    odd.insert(Name(b"Length".to_vec()), Object::Integer(41));
    encrypted(Security::open(&odd, b""));
    odd.insert(Name(b"Length".to_vec()), Object::Integer(256));
    encrypted(Security::open(&odd, b""));
}

#[test]
fn object_keys_differ_by_number_and_generation() {
    let security = Security::open(&rc4_40(), &hex("cf65c1adca522b70425d36624cf2a86b")).unwrap();
    assert_ne!(
        security.decrypt_string(2, 0, b"text"),
        security.decrypt_string(3, 0, b"text")
    );
    assert_ne!(
        security.decrypt_string(2, 0, b"text"),
        security.decrypt_string(2, 1, b"text")
    );
}

#[test]
fn damaged_aes_data_does_not_panic() {
    let encrypt = aes_128(
        vec![],
        "f6aa6a52bfa10f4a7b6c9063561e6fcd0122456a91bae5134273a6db134c87c4",
    );
    let security = Security::open(&encrypt, &hex("c70f774d05f6a14a576bff3b00c72a73")).unwrap();
    for length in 0..70 {
        let _ = security.decrypt_stream(9, 0, &vec![0x42; length], None);
    }
}

#[test]
fn a_stream_naming_its_own_identity_crypt_filter_stays_as_it_is() {
    let encrypt = aes_128(
        vec![],
        "f6aa6a52bfa10f4a7b6c9063561e6fcd0122456a91bae5134273a6db134c87c4",
    );
    let security = Security::open(&encrypt, &hex("c70f774d05f6a14a576bff3b00c72a73")).unwrap();
    let data = b"already plain stream data";
    assert_eq!(security.decrypt_stream(4, 0, data, Some(b"Identity")), data);
    assert_eq!(security.decrypt_stream(4, 0, data, Some(b"Unknown")), data);
    assert_ne!(security.decrypt_stream(4, 0, data, Some(b"StdCF")), data);
}

#[test]
fn version_four_with_a_revision_two_key_is_refused() {
    let mut encrypt = aes_128(
        vec![],
        "f6aa6a52bfa10f4a7b6c9063561e6fcd0122456a91bae5134273a6db134c87c4",
    );
    encrypt.insert(Name(b"R".to_vec()), Object::Integer(2));
    let error = Security::open(&encrypt, &hex("c70f774d05f6a14a576bff3b00c72a73")).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Encrypted);
}

fn legacy_with_user_password(
    version: i64,
    revision: i64,
    length: i64,
    owner: &str,
    user: &str,
    extra: Vec<(&'static str, Object)>,
) -> Dictionary {
    let mut entries = vec![
        ("Filter", name("Standard")),
        ("V", Object::Integer(version)),
        ("R", Object::Integer(revision)),
        ("Length", Object::Integer(length)),
        ("P", Object::Integer(-4)),
        ("O", bytes(owner)),
        ("U", bytes(user)),
    ];
    entries.extend(extra);
    dictionary(entries)
}

#[test]
fn opens_rc4_40_with_the_empty_owner_password() {
    let encrypt = legacy_with_user_password(
        1,
        2,
        40,
        "7d99ec7aa1e4dec828154a960d56e21aab072ca931b3bd15a0094621a6226be3",
        "ab29dddddff94c2a4979155c03f4b8da5893b2e6ee35958a89d0b1d6a956bd08",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("1131223892"));
}

#[test]
fn opens_rc4_r3_40_with_the_empty_owner_password() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        40,
        "0d35c33f2c2f584f2b2a56d35d8c11cd3781d6963bac3c7c9e2f19d92efa4cfc",
        "48d673744e42ff4b636499e59c72784a00000000000000000000000000000000",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("167e40ca4e"));
}

#[test]
fn opens_rc4_r3_80_with_the_empty_owner_password() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        80,
        "eb8b065154676ddf2ab5ade1f4f0091de72f121eeab925c4205000aefe40a786",
        "802078fb38b50f0e9080ae94dce342d900000000000000000000000000000000",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("98738d5da8018b445c26"));
}

#[test]
fn opens_rc4_r3_40_whose_owner_entry_was_made_from_a_shortened_digest() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        40,
        "4db42bacc6c29c4befff93eb3447dbfd1beb7c4801afe5f27c2fedd15f19c24d",
        "424df4e182fe81f998921bd2508c8a3b00000000000000000000000000000000",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("2c531a394e"));
}

#[test]
fn opens_rc4_r3_80_whose_owner_entry_was_made_from_a_shortened_digest() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        80,
        "98dbccbad49bd1960e206c6fc895356d0cd25b86478b8ccbffaa61ad98cbf09b",
        "f15d39374c29a1359712f9ff1ae1176900000000000000000000000000000000",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("a858fece6efe2b977b8b"));
}

#[test]
fn opens_rc4_128_with_the_empty_owner_password() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        128,
        "6b8930fffbbfff633765563bb31c2904752734814e72b56597f774cf9003971f",
        "55a8dd72a53aad1c85322ac40683dc9900000000000000000000000000000000",
        vec![],
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("a9a92ffc70faaf7110fa1cd86858001a"));
}

#[test]
fn opens_aes_128_with_the_empty_owner_password() {
    let encrypt = legacy_with_user_password(
        4,
        4,
        128,
        "6b8930fffbbfff633765563bb31c2904752734814e72b56597f774cf9003971f",
        "55a8dd72a53aad1c85322ac40683dc9900000000000000000000000000000000",
        crypt_filters("AESV2", 16),
    );
    let security = Security::open(&encrypt, &hex("a1b2c3d4e5f60718293a4b5c6d7e8f90")).unwrap();
    assert_eq!(security.key, hex("a9a92ffc70faaf7110fa1cd86858001a"));
}

#[test]
fn opens_aes_256_revision_6_with_the_empty_owner_password() {
    let encrypt = aes_256(
        6,
        "a9c1ad64345ef740a140107ae5028147a8f7a6e35e19875c21a863e2fe98d338108bdaa2f6755e8f203f8a3c7ecedde7",
        "ec7e28c9e2cdb0c41eabcde2ad867be60e7ecaf07d4e98c6ad2a67c019277d14",
        "d5f0e38b16373f677fd9510ba3003e5e71e1370f2535fe92b5e67d9e5a8c6beda7cf773b5708f325a4bd8ef65b3bb9b7",
        "061a0042fa149a1c8833430bccf41d9bc6318154660ecaf10ba6135a32e481ea",
    );
    let security = Security::open(&encrypt, b"").unwrap();
    assert_eq!(
        security.key,
        hex("91a42a26d3efc26c924a808bb8e2e1679bee57592c373c4112d81698b8c92a05")
    );
}

#[test]
fn opens_aes_256_revision_5_with_the_empty_owner_password() {
    let encrypt = aes_256(
        5,
        "b43d38e38e260db7b6fd5efe10444ee25cb95d14abd898feed5f8c955e4d5da6ef554d7467287c157c9350333ddcfb30",
        "22e10d3f028b424dd09c0651c098928d61e2f0b2601dd3fc9a3796439abce5a4",
        "d20314ba442a70ddfde8510419e36fa2508f7e458cfd77df37de29f29491688181b31d963f2becf20a8325534ddfd170",
        "ac4291c647981edc1f80c429e3193c8f830f3c81747fdb5019eedc5e272c5752",
    );
    let security = Security::open(&encrypt, b"").unwrap();
    assert_eq!(
        security.key,
        hex("20dc3fc4d2d14d6bfb93d2c022e63646074f47461fbb2432a9830cd02295e5cf")
    );
}

#[test]
fn a_file_with_neither_password_empty_stays_refused() {
    let encrypt = legacy_with_user_password(
        2,
        3,
        128,
        "6b8930fffbbfff633765563bb31c2904752734814e72b56597f774cf9003971f",
        "55a8dd72a53aad1c85322ac40683dc9900000000000000000000000000000000",
        vec![],
    );
    let error = encrypted(Security::open(
        &encrypt,
        &hex("00000000000000000000000000000000"),
    ));
    assert!(error.to_string().contains("password"), "{error}");
}
