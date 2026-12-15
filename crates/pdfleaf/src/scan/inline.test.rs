use super::*;

fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn dict(entries: &[(&str, Object)]) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), value.clone());
    }
    dict
}

#[test]
fn abbreviated_keys_become_the_full_keys() {
    let short = dict(&[
        ("W", Object::Integer(8)),
        ("H", Object::Integer(4)),
        ("BPC", Object::Integer(1)),
        ("IM", Object::Boolean(true)),
        ("I", Object::Boolean(false)),
        (
            "D",
            Object::Array(vec![Object::Integer(1), Object::Integer(0)]),
        ),
        ("L", Object::Integer(4)),
    ]);
    let full = expand(&short, None).unwrap();
    assert_eq!(full.get("Width"), Some(&Object::Integer(8)));
    assert_eq!(full.get("Height"), Some(&Object::Integer(4)));
    assert_eq!(full.get("BitsPerComponent"), Some(&Object::Integer(1)));
    assert_eq!(full.get("ImageMask"), Some(&Object::Boolean(true)));
    assert_eq!(full.get("Interpolate"), Some(&Object::Boolean(false)));
    assert_eq!(full.get("Length"), Some(&Object::Integer(4)));
    assert!(full.get("Decode").is_some());
    assert!(full.get("W").is_none() && full.get("BPC").is_none());
}

#[test]
fn a_full_key_wins_over_its_abbreviation() {
    let both = dict(&[("W", Object::Integer(2)), ("Width", Object::Integer(9))]);
    let full = expand(&both, None).unwrap();
    assert_eq!(full.get("Width"), Some(&Object::Integer(9)));
    assert_eq!(full.len(), 1);
}

#[test]
fn color_space_abbreviations_become_the_full_names() {
    for (short, long) in [
        ("G", "DeviceGray"),
        ("RGB", "DeviceRGB"),
        ("CMYK", "DeviceCMYK"),
        ("DeviceGray", "DeviceGray"),
    ] {
        let full = expand(&dict(&[("CS", name(short))]), None).unwrap();
        assert_eq!(full.get("ColorSpace"), Some(&name(long)), "{short}");
    }
}

#[test]
fn an_indexed_space_expands_its_name_and_its_base() {
    let table = Object::String(vec![0, 0, 0, 255, 255, 255]);
    let indexed = Object::Array(vec![
        name("I"),
        name("RGB"),
        Object::Integer(1),
        table.clone(),
    ]);
    let full = expand(&dict(&[("CS", indexed)]), None).unwrap();
    let Some(Object::Array(items)) = full.get("ColorSpace") else {
        panic!("no colour space array");
    };
    assert_eq!(items[0], name("Indexed"));
    assert_eq!(items[1], name("DeviceRGB"));
    assert_eq!(items[2], Object::Integer(1));
    assert_eq!(items[3], table);
}

#[test]
fn a_color_space_name_that_is_not_an_abbreviation_comes_from_the_resources() {
    let entry = Object::Array(vec![name("ICCBased"), Object::Null]);
    let image = dict(&[("CS", name("Cs1"))]);
    assert_eq!(resource_space(&image), Some(&Name(b"Cs1".to_vec())));
    let full = expand(&image, Some(&entry)).unwrap();
    assert_eq!(full.get("ColorSpace"), Some(&entry));
    let missing = expand(&image, None).unwrap();
    assert_eq!(missing.get("ColorSpace"), Some(&name("Cs1")));
}

#[test]
fn the_base_of_an_indexed_space_named_in_the_resources_comes_from_them() {
    let base = Object::Array(vec![name("ICCBased"), Object::Null]);
    let table = Object::String(vec![0, 0, 0, 255, 255, 255]);
    let space = Object::Array(vec![
        name("I"),
        name("Cs0"),
        Object::Integer(1),
        table.clone(),
    ]);
    let image = dict(&[("CS", space)]);
    assert_eq!(resource_space(&image), Some(&Name(b"Cs0".to_vec())));
    let full = expand(&image, Some(&base)).unwrap();
    let Some(Object::Array(items)) = full.get("ColorSpace") else {
        panic!("no colour space array");
    };
    assert_eq!(items[0], name("Indexed"));
    assert_eq!(items[1], base);
    assert_eq!(items[3], table);
    let separation = Object::Array(vec![name("Separation"), name("Spot")]);
    assert_eq!(resource_space(&dict(&[("CS", separation)])), None);
}

#[test]
fn an_abbreviated_or_device_space_needs_no_resource() {
    for space in ["G", "RGB", "CMYK", "DeviceGray", "DeviceRGB"] {
        assert_eq!(
            resource_space(&dict(&[("CS", name(space))])),
            None,
            "{space}"
        );
    }
    assert_eq!(resource_space(&dict(&[("W", Object::Integer(1))])), None);
}

#[test]
fn filter_abbreviations_become_the_full_names() {
    let chain = Object::Array(vec![name("A85"), name("Fl")]);
    let full = expand(&dict(&[("F", chain)]), None).unwrap();
    assert_eq!(
        full.get("Filter"),
        Some(&Object::Array(vec![
            name("ASCII85Decode"),
            name("FlateDecode")
        ]))
    );
    for (short, long) in [
        ("AHx", "ASCIIHexDecode"),
        ("LZW", "LZWDecode"),
        ("RL", "RunLengthDecode"),
        ("CCF", "CCITTFaxDecode"),
        ("DCT", "DCTDecode"),
    ] {
        let full = expand(&dict(&[("F", name(short))]), None).unwrap();
        assert_eq!(full.get("Filter"), Some(&name(long)), "{short}");
    }
}

#[test]
fn decode_parameters_are_kept() {
    let parms = Object::Dictionary(dict(&[("K", Object::Integer(-1))]));
    let full = expand(&dict(&[("DP", parms.clone())]), None).unwrap();
    assert_eq!(full.get("DecodeParms"), Some(&parms));
}

#[test]
fn jbig2_and_jpx_are_refused_whatever_the_chain() {
    for filter in [
        name("JBIG2Decode"),
        name("JPXDecode"),
        Object::Array(vec![name("Fl"), name("JBIG2Decode")]),
        Object::Array(vec![name("JPXDecode")]),
    ] {
        let refused = expand(&dict(&[("F", filter.clone())]), None);
        assert!(
            refused.is_err_and(|error| error.kind() == crate::ErrorKind::Unsupported),
            "{filter:?}"
        );
        let full = expand(&dict(&[("Filter", filter)]), None);
        assert!(full.is_err());
    }
}

#[test]
fn the_stream_holds_the_bytes_and_the_expanded_dictionary() {
    let image = dict(&[("W", Object::Integer(1)), ("F", name("Fl"))]);
    let Ok(Object::Stream(stream)) = stream(&image, None, b"abc") else {
        panic!("no stream");
    };
    assert_eq!(&stream.raw[..], b"abc");
    assert_eq!(stream.dict.get("Filter"), Some(&name("FlateDecode")));
}
