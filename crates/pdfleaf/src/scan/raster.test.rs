use super::*;
use crate::ErrorKind;
use crate::scan::tests::Recorder;
use crate::scan::tests::dict;
use crate::scan::tests::name;
use crate::syntax::object::Stream;
use std::sync::Arc;

struct Direct;

impl Resolve for Direct {
    fn resolve(&self, object: &Object) -> Result<Object> {
        Ok(object.clone())
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }
}

fn header(bits: usize, colors: Colors, width: usize, height: usize) -> Header {
    Header {
        width,
        height,
        bits,
        colors,
        decode: None,
    }
}

fn gray_header(bits: usize, width: usize, height: usize) -> Header {
    header(bits, Colors::Plain(Base::Gray), width, height)
}

fn fed(header: &Header, data: &[u8]) -> Recorder {
    let mut recorder = Recorder::default();
    feed(header, data, &mut recorder).unwrap();
    recorder
}

#[test]
fn a_one_bit_gray_image_goes_through_as_it_is() {
    let recorded = fed(
        &gray_header(1, 10, 2),
        &[0b1010_0000, 0b0100_0000, 0xFF, 0x00],
    );
    assert_eq!(
        recorded.bits,
        vec![vec![0b1010_0000, 0b0100_0000], vec![0xFF, 0x00]]
    );
    assert!(recorded.gray.is_empty());
}

#[test]
fn a_decode_array_that_swaps_the_ends_inverts_a_one_bit_image() {
    let mut inverted = gray_header(1, 8, 1);
    inverted.decode = Some(vec![1.0, 0.0]);
    assert_eq!(fed(&inverted, &[0b1100_0011]).bits, vec![vec![0b0011_1100]]);
}

#[test]
fn a_stencil_mask_paints_black_where_the_sample_is_zero_and_inverts_with_decode() {
    let mask = header(1, Colors::Mask, 8, 1);
    assert_eq!(fed(&mask, &[0b0000_1111]).bits, vec![vec![0b0000_1111]]);
    let mut flipped = mask.clone();
    flipped.decode = Some(vec![1.0, 0.0]);
    assert_eq!(fed(&flipped, &[0b0000_1111]).bits, vec![vec![0b1111_0000]]);
}

#[test]
fn two_and_four_bit_gray_samples_spread_over_the_full_range() {
    let two = fed(&gray_header(2, 4, 1), &[0b0001_1011]);
    assert_eq!(two.gray, vec![vec![0, 85, 170, 255]]);
    let four = fed(&gray_header(4, 3, 1), &[0x0F, 0x80]);
    assert_eq!(four.gray, vec![vec![0, 255, 136]]);
}

#[test]
fn four_bit_rows_are_padded_to_whole_bytes() {
    let recorded = fed(&gray_header(4, 3, 2), &[0x0F, 0x80, 0xF0, 0x00]);
    assert_eq!(recorded.gray, vec![vec![0, 255, 136], vec![255, 0, 0]]);
}

#[test]
fn eight_and_sixteen_bit_gray_keep_the_high_byte() {
    assert_eq!(
        fed(&gray_header(8, 3, 1), &[0, 128, 255]).gray,
        vec![vec![0, 128, 255]]
    );
    assert_eq!(
        fed(&gray_header(16, 2, 1), &[0x80, 0xFF, 0x00, 0x12]).gray,
        vec![vec![128, 0]]
    );
}

#[test]
fn a_decode_array_inverts_an_eight_bit_image_and_can_narrow_its_range() {
    let mut inverted = gray_header(8, 2, 1);
    inverted.decode = Some(vec![1.0, 0.0]);
    assert_eq!(fed(&inverted, &[0, 255]).gray, vec![vec![255, 0]]);
    let mut narrow = gray_header(8, 2, 1);
    narrow.decode = Some(vec![0.0, 0.5]);
    assert_eq!(fed(&narrow, &[0, 255]).gray, vec![vec![0, 128]]);
}

#[test]
fn rgb_samples_become_gray_by_luma() {
    let rgb = header(8, Colors::Plain(Base::Rgb), 4, 1);
    let recorded = fed(&rgb, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    assert_eq!(recorded.gray, vec![vec![76, 150, 29, 255]]);
}

#[test]
fn cmyk_samples_become_gray_through_rgb() {
    let cmyk = header(8, Colors::Plain(Base::Cmyk), 4, 1);
    let recorded = fed(
        &cmyk,
        &[0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 128],
    );
    assert_eq!(recorded.gray, vec![vec![255, 0, 179, 127]]);
}

#[test]
fn an_indexed_image_looks_its_samples_up_in_the_table() {
    let colors = Colors::Indexed {
        base: Base::Rgb,
        hival: 1,
        table: vec![255, 0, 0, 0, 0, 255],
    };
    let one_bit = fed(&header(1, colors.clone(), 4, 1), &[0b0110_0000]);
    assert_eq!(one_bit.gray, vec![vec![76, 29, 29, 76]]);
    let eight = fed(&header(8, colors, 3, 1), &[0, 1, 200]);
    assert_eq!(eight.gray, vec![vec![76, 29, 29]]);
}

#[test]
fn an_indexed_image_with_a_short_table_reads_missing_entries_as_black() {
    let colors = Colors::Indexed {
        base: Base::Gray,
        hival: 3,
        table: vec![255],
    };
    assert_eq!(
        fed(&header(2, colors, 2, 1), &[0b0001_0000]).gray,
        vec![vec![255, 0]]
    );
}

#[test]
fn rows_the_data_is_too_short_to_hold_are_white() {
    let recorded = fed(&gray_header(8, 2, 4), &[0, 0, 0, 0, 9, 9]);
    assert_eq!(recorded.gray.len(), 4);
    assert_eq!(recorded.gray[3], vec![255, 255]);
    let bits = fed(&gray_header(1, 8, 4), &[0, 0, 0]);
    assert_eq!(bits.bits, vec![vec![0], vec![0], vec![0], vec![0xFF]]);
}

#[test]
fn data_with_fewer_than_half_the_rows_is_refused() {
    let mut recorder = Recorder::default();
    let error = feed(&gray_header(8, 2, 8), &[0; 6], &mut recorder).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
    assert!(recorder.gray.is_empty());
}

#[test]
fn extra_rows_are_ignored() {
    assert_eq!(fed(&gray_header(8, 1, 2), &[1, 2, 3, 4]).gray.len(), 2);
}

fn parse(entries: &[(&str, Object)]) -> Result<Header> {
    Header::read(&Direct, &dict(entries))
}

fn plain(space: Object) -> Result<Header> {
    parse(&[
        ("Width", Object::Integer(4)),
        ("Height", Object::Integer(3)),
        ("BitsPerComponent", Object::Integer(8)),
        ("ColorSpace", space),
    ])
}

#[test]
fn the_header_reads_the_device_and_calibrated_spaces() {
    for (space, base) in [
        ("DeviceGray", Base::Gray),
        ("CalGray", Base::Gray),
        ("DeviceRGB", Base::Rgb),
        ("DeviceCMYK", Base::Cmyk),
    ] {
        assert_eq!(plain(name(space)).unwrap().colors, Colors::Plain(base));
    }
    let cal = Object::Array(vec![name("CalRGB"), Object::Dictionary(dict(&[]))]);
    assert_eq!(plain(cal).unwrap().colors, Colors::Plain(Base::Rgb));
}

fn profile(components: i64) -> Object {
    Object::Stream(Stream {
        dict: dict(&[("N", Object::Integer(components))]),
        raw: Arc::from(&b""[..]),
    })
}

#[test]
fn the_header_reads_an_icc_profile_by_its_component_count() {
    for (count, base) in [(1, Base::Gray), (3, Base::Rgb), (4, Base::Cmyk)] {
        let space = Object::Array(vec![name("ICCBased"), profile(count)]);
        assert_eq!(plain(space).unwrap().colors, Colors::Plain(base));
    }
    let odd = Object::Array(vec![name("ICCBased"), profile(2)]);
    assert_eq!(plain(odd).unwrap_err().kind(), ErrorKind::Unsupported);
}

#[test]
fn the_header_reads_an_indexed_space_with_a_string_or_a_stream_table() {
    let by_string = Object::Array(vec![
        name("Indexed"),
        name("DeviceRGB"),
        Object::Integer(1),
        Object::String(vec![1, 2, 3, 4, 5, 6, 7, 8, 9]),
    ]);
    assert_eq!(
        plain(by_string).unwrap().colors,
        Colors::Indexed {
            base: Base::Rgb,
            hival: 1,
            table: vec![1, 2, 3, 4, 5, 6],
        }
    );
    let by_stream = Object::Array(vec![
        name("I"),
        name("DeviceGray"),
        Object::Integer(2),
        Object::Stream(Stream {
            dict: dict(&[]),
            raw: Arc::from(&[9u8, 8, 7][..]),
        }),
    ]);
    assert_eq!(
        plain(by_stream).unwrap().colors,
        Colors::Indexed {
            base: Base::Gray,
            hival: 2,
            table: vec![9, 8, 7],
        }
    );
}

#[test]
fn an_indexed_space_with_a_bad_hival_or_an_indexed_base_is_refused() {
    let bad_hival = Object::Array(vec![
        name("Indexed"),
        name("DeviceGray"),
        Object::Integer(300),
        Object::String(vec![0]),
    ]);
    assert!(plain(bad_hival).is_err());
    let inner = Object::Array(vec![
        name("Indexed"),
        name("DeviceGray"),
        Object::Integer(1),
        Object::String(vec![0, 0]),
    ]);
    let nested = Object::Array(vec![
        name("Indexed"),
        inner,
        Object::Integer(1),
        Object::String(vec![0, 0]),
    ]);
    assert_eq!(plain(nested).unwrap_err().kind(), ErrorKind::Unsupported);
}

#[test]
fn other_colour_spaces_are_unsupported() {
    for space in ["Separation", "DeviceN", "Pattern"] {
        assert_eq!(
            plain(name(space)).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
    }
    let lab = Object::Array(vec![name("Lab"), Object::Dictionary(dict(&[]))]);
    assert_eq!(plain(lab).unwrap_err().kind(), ErrorKind::Unsupported);
}

#[test]
fn an_image_mask_needs_no_colour_space_or_depth() {
    let found = parse(&[
        ("Width", Object::Integer(8)),
        ("Height", Object::Integer(2)),
        ("ImageMask", Object::Boolean(true)),
    ])
    .unwrap();
    assert_eq!(found.colors, Colors::Mask);
    assert_eq!(found.bits, 1);
}

#[test]
fn a_decode_array_of_the_wrong_length_is_ignored() {
    let with = |decode: Vec<Object>| {
        parse(&[
            ("Width", Object::Integer(4)),
            ("Height", Object::Integer(3)),
            ("BitsPerComponent", Object::Integer(8)),
            ("ColorSpace", name("DeviceGray")),
            ("Decode", Object::Array(decode)),
        ])
        .unwrap()
    };
    let swapped = with(vec![Object::Integer(1), Object::Real(0.0)]);
    assert_eq!(swapped.decode, Some(vec![1.0, 0.0]));
    assert!(swapped.inverted());
    assert_eq!(with(vec![Object::Integer(1)]).decode, None);
}

#[test]
fn the_header_refuses_sizes_outside_what_it_reads() {
    let sized = |width: i64, height: i64| {
        parse(&[
            ("Width", Object::Integer(width)),
            ("Height", Object::Integer(height)),
            ("BitsPerComponent", Object::Integer(8)),
            ("ColorSpace", name("DeviceGray")),
        ])
    };
    assert!(sized(10, 10).is_ok());
    assert!(sized(0, 10).is_err());
    assert!(sized(10, -1).is_err());
    assert!(sized(65_536, 1).is_err());
    assert_eq!(
        sized(65_535, 65_535).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(sized(8_000, 5_000).unwrap().width, 8_000);
    assert!(sized(8_001, 5_000).is_err());
}

#[test]
fn the_decode_limit_follows_the_size_of_the_samples() {
    let header = header(8, Colors::Plain(Base::Rgb), 100, 50);
    assert_eq!(header.row_bytes(), 300);
    assert_eq!(header.decode_limit(), 300 * 50 + 4096);
}
