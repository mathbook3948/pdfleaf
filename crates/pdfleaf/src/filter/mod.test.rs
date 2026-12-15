use super::*;
use crate::error::ErrorKind;
use miniz_oxide::deflate::compress_to_vec_zlib;

fn name(text: &str) -> Name {
    Name(text.as_bytes().to_vec())
}

fn name_object(text: &str) -> Object {
    Object::Name(name(text))
}

fn dict(entries: Vec<(&str, Object)>) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(name(key), value);
    }
    dict
}

fn parms(entries: &[(&str, i64)]) -> Object {
    Object::Dictionary(dict(
        entries
            .iter()
            .map(|&(key, value)| (key, Object::Integer(value)))
            .collect(),
    ))
}

fn hex_of(bytes: &[u8]) -> Vec<u8> {
    let mut text: Vec<u8> = bytes
        .iter()
        .flat_map(|byte| format!("{byte:02X}").into_bytes())
        .collect();
    text.push(b'>');
    text
}

#[test]
fn no_filter_returns_the_raw_bytes() {
    assert_eq!(decode(b"abc", &Dictionary::new(), 10).unwrap(), b"abc");
}

#[test]
fn no_filter_is_still_bounded_by_the_limit() {
    assert_eq!(
        decode(b"abcd", &Dictionary::new(), 3).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn null_filter_and_empty_array_mean_no_filter() {
    let null = dict(vec![("Filter", Object::Null)]);
    let empty = dict(vec![("Filter", Object::Array(Vec::new()))]);
    assert_eq!(decode(b"abc", &null, 10).unwrap(), b"abc");
    assert_eq!(decode(b"abc", &empty, 10).unwrap(), b"abc");
}

#[test]
fn single_name_filter() {
    let stream = dict(vec![("Filter", name_object("ASCIIHexDecode"))]);
    assert_eq!(decode(b"41 42>", &stream, 10).unwrap(), b"AB");
}

#[test]
fn every_filter_name_is_recognised() {
    let cases: [(&str, &[u8]); 8] = [
        ("ASCIIHexDecode", b"41>"),
        ("AHx", b"41>"),
        ("ASCII85Decode", b"5l~>"),
        ("A85", b"5l~>"),
        ("RunLengthDecode", &[0, 65, 128]),
        ("RL", &[0, 65, 128]),
        ("Crypt", b"A"),
        ("LZW", &[0x80, 0x10, 0x60, 0x20]),
    ];
    for (filter, raw) in cases {
        let stream = dict(vec![("Filter", name_object(filter))]);
        assert_eq!(decode(raw, &stream, 10).unwrap(), b"A", "{filter}");
    }
}

#[test]
fn flate_through_both_spellings() {
    let packed = compress_to_vec_zlib(b"hello", 6);
    for filter in ["FlateDecode", "Fl"] {
        let stream = dict(vec![("Filter", name_object(filter))]);
        assert_eq!(decode(&packed, &stream, 10).unwrap(), b"hello");
    }
}

#[test]
fn inline_image_keys_are_read() {
    let stream = dict(vec![
        ("F", Object::Array(vec![name_object("AHx")])),
        ("DP", Object::Array(vec![Object::Null])),
    ]);
    assert_eq!(decode(b"41>", &stream, 10).unwrap(), b"A");
}

#[test]
fn a_file_specification_in_f_is_not_a_filter() {
    let stream = dict(vec![("F", Object::String(b"other.pdf".to_vec()))]);
    assert_eq!(decode(b"41>", &stream, 10).unwrap(), b"41>");
}

#[test]
fn a_chain_of_filters_runs_in_order() {
    let packed = compress_to_vec_zlib(b"chained text", 6);
    let stream = dict(vec![(
        "Filter",
        Object::Array(vec![
            name_object("ASCIIHexDecode"),
            name_object("FlateDecode"),
        ]),
    )]);
    assert_eq!(
        decode(&hex_of(&packed), &stream, 100).unwrap(),
        b"chained text"
    );
}

#[test]
fn a_chain_applies_parms_by_position() {
    let rows = [0u8, 1, 2, 3, 1, 1, 1, 1];
    let packed = compress_to_vec_zlib(&rows, 6);
    let stream = dict(vec![
        (
            "Filter",
            Object::Array(vec![name_object("AHx"), name_object("Fl")]),
        ),
        (
            "DecodeParms",
            Object::Array(vec![
                Object::Null,
                parms(&[("Predictor", 12), ("Columns", 3)]),
            ]),
        ),
    ]);
    assert_eq!(
        decode(&hex_of(&packed), &stream, 100).unwrap(),
        vec![1, 2, 3, 1, 2, 3]
    );
}

#[test]
fn a_single_parms_dictionary_applies_to_a_single_filter() {
    let packed = compress_to_vec_zlib(&[2, 1, 2, 3, 1, 2], 6);
    let stream = dict(vec![
        ("Filter", name_object("FlateDecode")),
        ("DecodeParms", parms(&[("Predictor", 2), ("Columns", 3)])),
    ]);
    assert_eq!(
        decode(&packed, &stream, 100).unwrap(),
        vec![2, 3, 5, 3, 4, 6]
    );
}

#[test]
fn lzw_early_change_zero_is_read_from_parms() {
    let stream = dict(vec![
        ("Filter", name_object("LZWDecode")),
        ("DecodeParms", parms(&[("EarlyChange", 0)])),
    ]);
    let raw = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
    assert_eq!(decode(&raw, &stream, 100).unwrap(), b"-----A---B");
}

#[test]
fn lzw_with_a_png_predictor() {
    let mut writer_bytes = Vec::new();
    let mut buffer = 0u32;
    let mut buffered = 0;
    for code in [256u32, 0, 1, 2, 257] {
        buffer = buffer << 9 | code;
        buffered += 9;
        while buffered >= 8 {
            buffered -= 8;
            writer_bytes.push((buffer >> buffered) as u8);
        }
        buffer &= (1 << buffered) - 1;
    }
    writer_bytes.push((buffer << (8 - buffered)) as u8);
    let stream = dict(vec![
        ("Filter", name_object("LZW")),
        ("DecodeParms", parms(&[("Predictor", 11), ("Columns", 2)])),
    ]);
    assert_eq!(decode(&writer_bytes, &stream, 100).unwrap(), vec![1, 2]);
}

#[test]
fn a_bomb_in_a_chain_is_stopped_at_the_inner_stage() {
    let bomb = compress_to_vec_zlib(&vec![0u8; 32 * 1024 * 1024], 9);
    let stream = dict(vec![(
        "Filter",
        Object::Array(vec![name_object("AHx"), name_object("Fl")]),
    )]);
    assert_eq!(
        decode(&hex_of(&bomb), &stream, 1 << 20).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn the_limit_bounds_the_intermediate_stage() {
    let packed = compress_to_vec_zlib(b"x", 6);
    let stream = dict(vec![(
        "Filter",
        Object::Array(vec![name_object("AHx"), name_object("Fl")]),
    )]);
    let hex = hex_of(&packed);
    assert!(hex.len() > 4);
    assert_eq!(
        decode(&hex, &stream, 4).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn image_filters_are_unsupported() {
    for filter in [
        "DCTDecode",
        "DCT",
        "JPXDecode",
        "CCITTFaxDecode",
        "CCF",
        "JBIG2Decode",
    ] {
        let stream = dict(vec![("Filter", name_object(filter))]);
        assert_eq!(
            decode(b"x", &stream, 10).unwrap_err().kind(),
            ErrorKind::Unsupported,
            "{filter}"
        );
    }
}

#[test]
fn an_unknown_filter_is_unsupported() {
    let stream = dict(vec![("Filter", name_object("MysteryDecode"))]);
    assert_eq!(
        decode(b"x", &stream, 10).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
}

#[test]
fn identity_crypt_passes_through() {
    let identity = dict(vec![
        ("Filter", name_object("Crypt")),
        ("DecodeParms", parms(&[])),
    ]);
    assert_eq!(decode(b"abc", &identity, 10).unwrap(), b"abc");
    let named = dict(vec![
        ("Filter", name_object("Crypt")),
        (
            "DecodeParms",
            Object::Dictionary(dict(vec![("Name", name_object("Identity"))])),
        ),
    ]);
    assert_eq!(decode(b"abc", &named, 10).unwrap(), b"abc");
}

#[test]
fn a_named_crypt_filter_passes_through_since_the_store_already_decrypted() {
    let stream = dict(vec![
        ("Filter", name_object("Crypt")),
        (
            "DecodeParms",
            Object::Dictionary(dict(vec![("Name", name_object("StdCF"))])),
        ),
    ]);
    assert_eq!(decode(b"abc", &stream, 10).unwrap(), b"abc");
}

#[test]
fn wrong_types_are_damaged() {
    let bad_filter = dict(vec![("Filter", Object::Integer(3))]);
    let bad_entry = dict(vec![("Filter", Object::Array(vec![Object::Integer(3)]))]);
    let bad_parms = dict(vec![
        ("Filter", name_object("FlateDecode")),
        ("DecodeParms", Object::Integer(1)),
    ]);
    let bad_parms_entry = dict(vec![
        ("Filter", name_object("FlateDecode")),
        ("DecodeParms", Object::Array(vec![Object::Integer(1)])),
    ]);
    let bad_value = dict(vec![
        ("Filter", name_object("FlateDecode")),
        (
            "DecodeParms",
            Object::Dictionary(dict(vec![("Predictor", Object::String(Vec::new()))])),
        ),
    ]);
    for stream in [bad_filter, bad_entry, bad_parms, bad_parms_entry, bad_value] {
        assert_eq!(
            decode(b"x", &stream, 10).unwrap_err().kind(),
            ErrorKind::Damaged
        );
    }
}

#[test]
fn damaged_flate_in_a_chain_still_yields_partial_data() {
    let packed = compress_to_vec_zlib(&vec![b'a'; 5000], 6);
    let cut = packed.get(..packed.len() - 4).unwrap();
    let stream = dict(vec![("Filter", name_object("FlateDecode"))]);
    let partial = decode(cut, &stream, 10_000).unwrap();
    assert!(!partial.is_empty());
    assert!(partial.iter().all(|&byte| byte == b'a'));
}

fn filtered(filter: &str, raw: Vec<u8>) -> (Vec<u8>, Dictionary) {
    (raw, dict(vec![("Filter", name_object(filter))]))
}

#[test]
fn a_prefix_is_the_start_of_what_every_filter_decodes_to() {
    let plain: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
    let cases = [
        filtered("FlateDecode", compress_to_vec_zlib(&plain, 6)),
        filtered("ASCIIHexDecode", hex_of(&plain)),
        filtered(
            "RunLengthDecode",
            plain
                .chunks(100)
                .flat_map(|chunk| {
                    let mut run = vec![chunk.len() as u8 - 1];
                    run.extend_from_slice(chunk);
                    run
                })
                .chain([128])
                .collect(),
        ),
        (plain.clone(), dict(Vec::new())),
    ];
    for (raw, dict) in cases {
        for limit in [0, 1, 7, 4096, 5000, 9000] {
            let prefix = decode_prefix(&raw, &dict, limit).unwrap();
            assert_eq!(prefix, plain[..limit.min(plain.len())], "limit {limit}");
        }
    }
}

#[test]
fn a_prefix_of_a_bomb_is_cheap_and_not_an_error() {
    let bomb = compress_to_vec_zlib(&vec![b' '; 1 << 24], 6);
    let dict = dict(vec![("Filter", name_object("FlateDecode"))]);
    let (prefix, work) = crate::work::measure(|| decode_prefix(&bomb, &dict, 4096).unwrap());
    assert_eq!(prefix, vec![b' '; 4096]);
    assert!(work < 100_000, "{work}");
}

#[test]
fn a_prefix_runs_through_a_chain_of_filters() {
    let plain = b"0 0 0 0 0 0 d1 q Q".repeat(1000);
    let chain = hex_of(&compress_to_vec_zlib(&plain, 6));
    let dict = dict(vec![(
        "Filter",
        Object::Array(vec![
            name_object("ASCIIHexDecode"),
            name_object("FlateDecode"),
        ]),
    )]);
    let prefix = decode_prefix(&chain, &dict, 18).unwrap();
    assert_eq!(prefix, b"0 0 0 0 0 0 d1 q Q");
}

#[cfg(feature = "ocr")]
mod image_chains {
    use super::*;

    fn chain(filters: Vec<&str>, parms: Vec<Object>) -> Dictionary {
        dict(vec![
            (
                "Filter",
                Object::Array(filters.into_iter().map(name_object).collect()),
            ),
            ("DecodeParms", Object::Array(parms)),
        ])
    }

    #[test]
    fn a_chain_with_no_image_filter_decodes_fully_and_has_no_tail() {
        let (bytes, tail) =
            decode_image(&hex_of(b"abc"), &chain(vec!["ASCIIHexDecode"], vec![]), 100).unwrap();
        assert_eq!(bytes, b"abc");
        assert_eq!(tail, Tail::Samples);
        let (bytes, tail) = decode_image(b"raw", &Dictionary::new(), 100).unwrap();
        assert_eq!((bytes.as_slice(), tail), (&b"raw"[..], Tail::Samples));
    }

    #[test]
    fn a_last_ccitt_filter_is_left_for_the_caller_with_its_parms() {
        let fax = parms(&[("K", -1), ("Columns", 8)]);
        let dictionary = chain(
            vec!["ASCIIHexDecode", "CCITTFaxDecode"],
            vec![Object::Null, fax.clone()],
        );
        let (bytes, found) = decode_image(&hex_of(&[1, 2, 3]), &dictionary, 100).unwrap();
        assert_eq!(bytes, vec![1, 2, 3]);
        let Tail::Ccitt(found) = found else {
            panic!("not CCITT");
        };
        assert_eq!(Some(Object::Dictionary(found)), Some(fax));
        let (bytes, found) =
            decode_image(b"fax", &dict(vec![("Filter", name_object("CCF"))]), 100).unwrap();
        assert_eq!(bytes, b"fax");
        assert_eq!(found, Tail::Ccitt(Dictionary::new()));
    }

    #[test]
    fn a_last_jbig2_dct_or_jpx_filter_is_left_for_the_caller() {
        let globals = parms(&[("JBIG2Globals", 7)]);
        let dictionary = chain(
            vec!["ASCIIHexDecode", "JBIG2Decode"],
            vec![Object::Null, globals.clone()],
        );
        let (bytes, found) = decode_image(&hex_of(&[9, 8]), &dictionary, 100).unwrap();
        assert_eq!(bytes, vec![9, 8]);
        let Tail::Jbig2(found) = found else {
            panic!("not JBIG2");
        };
        assert_eq!(Some(Object::Dictionary(found)), Some(globals));
        let dictionary = chain(vec!["ASCIIHexDecode", "DCTDecode"], vec![]);
        let (bytes, found) = decode_image(&hex_of(&[1, 2]), &dictionary, 100).unwrap();
        assert_eq!((bytes, found), (vec![1, 2], Tail::Dct));
        let (_, found) =
            decode_image(b"x", &dict(vec![("Filter", name_object("DCT"))]), 100).unwrap();
        assert_eq!(found, Tail::Dct);
        let dictionary = chain(vec!["ASCIIHexDecode", "JPXDecode"], vec![]);
        let (bytes, found) = decode_image(&hex_of(&[3, 4]), &dictionary, 100).unwrap();
        assert_eq!((bytes, found), (vec![3, 4], Tail::Jpx));
    }

    #[test]
    fn an_image_filter_that_is_not_last_is_unsupported() {
        for filters in [
            vec!["JPXDecode", "FlateDecode"],
            vec!["CCITTFaxDecode", "FlateDecode"],
            vec!["DCTDecode", "FlateDecode"],
            vec!["JBIG2Decode", "ASCIIHexDecode"],
        ] {
            let error = decode_image(&hex_of(b"x"), &chain(filters, vec![]), 100).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported);
        }
    }

    #[test]
    fn the_limit_bounds_every_stage_of_an_image_chain() {
        let bomb = compress_to_vec_zlib(&vec![0u8; 1 << 20], 9);
        let dictionary = dict(vec![("Filter", name_object("FlateDecode"))]);
        let error = decode_image(&bomb, &dictionary, 1000).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::LimitExceeded);
        assert!(decode(b"abcd", &Dictionary::new(), 2).is_err());
        assert!(decode_image(b"abcd", &Dictionary::new(), 2).is_err());
    }

    #[test]
    fn the_plain_decode_still_refuses_ccitt() {
        let dictionary = dict(vec![("Filter", name_object("CCITTFaxDecode"))]);
        assert_eq!(
            decode(b"x", &dictionary, 10).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
    }
}
