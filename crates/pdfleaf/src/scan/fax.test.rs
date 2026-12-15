use super::*;
use crate::ErrorKind;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::scan::tests::Recorder;
use crate::scan::tests::dict;

const THREE_ROWS: [u8; 3] = [0xB6, 0x98, 0xB6];

fn header(height: usize) -> Header {
    Header {
        width: 8,
        height,
        bits: 1,
        colors: Colors::Plain(Base::Gray),
        decode: None,
    }
}

fn parms(extra: &[(&str, Object)]) -> Dictionary {
    let mut entries = vec![
        ("K", Object::Integer(0)),
        ("Columns", Object::Integer(8)),
        ("EncodedByteAlign", Object::Boolean(true)),
    ];
    entries.extend_from_slice(extra);
    dict(&entries)
}

fn fed(header: &Header, data: &[u8], parms: &Dictionary) -> Result<Recorder> {
    let mut recorder = Recorder::default();
    feed(header, data, parms, &mut recorder).map(|()| recorder)
}

#[test]
fn black_runs_are_ink_when_black_is_not_one() {
    let recorded = fed(&header(3), &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits, vec![vec![0xF0], vec![0xFF], vec![0xF0]]);
    assert!(recorded.gray.is_empty());
}

#[test]
fn black_is_one_makes_the_white_runs_ink_unless_decode_swaps_them_back() {
    let black_is_one = parms(&[("BlackIs1", Object::Boolean(true))]);
    let recorded = fed(&header(3), &THREE_ROWS, &black_is_one).unwrap();
    assert_eq!(recorded.bits, vec![vec![0x0F], vec![0x00], vec![0x0F]]);
    let mut swapped = header(3);
    swapped.decode = Some(vec![1.0, 0.0]);
    let recorded = fed(&swapped, &THREE_ROWS, &black_is_one).unwrap();
    assert_eq!(recorded.bits, vec![vec![0xF0], vec![0xFF], vec![0xF0]]);
}

#[test]
fn a_stencil_mask_reads_like_a_gray_image() {
    let mut mask = header(3);
    mask.colors = Colors::Mask;
    let recorded = fed(&mask, &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits, vec![vec![0xF0], vec![0xFF], vec![0xF0]]);
}

#[test]
fn rows_missing_from_short_data_are_white() {
    let recorded = fed(&header(4), &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits.len(), 4);
    assert_eq!(recorded.bits[3], vec![0xFF]);
}

#[test]
fn rows_past_the_declared_height_are_ignored() {
    let recorded = fed(&header(2), &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits, vec![vec![0xF0], vec![0xFF]]);
}

#[test]
fn data_that_decodes_to_fewer_than_half_the_rows_is_refused() {
    let error = fed(&header(8), &THREE_ROWS, &parms(&[])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
    assert!(fed(&header(4), &[], &parms(&[])).is_err());
}

#[test]
fn rows_wider_than_the_image_are_cut_and_narrower_ones_padded_with_white() {
    let mut narrow = header(3);
    narrow.width = 6;
    let recorded = fed(&narrow, &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits, vec![vec![0xF3], vec![0xFF], vec![0xF3]]);
    let mut wide = header(3);
    wide.width = 12;
    let recorded = fed(&wide, &THREE_ROWS, &parms(&[])).unwrap();
    assert_eq!(recorded.bits[0], vec![0xF0, 0xFF]);
}

#[test]
fn an_unusable_columns_entry_is_refused() {
    for columns in [0, -4, 70_000] {
        let error = fed(
            &header(3),
            &THREE_ROWS,
            &parms(&[("Columns", Object::Integer(columns))]),
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Damaged, "{columns}");
    }
}

#[test]
fn an_image_that_is_no_gray_or_mask_is_unsupported() {
    let mut color = header(3);
    color.colors = Colors::Plain(Base::Rgb);
    let error = fed(&color, &THREE_ROWS, &parms(&[])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
}

#[test]
fn damaged_data_in_every_mode_returns_without_a_panic() {
    let junk: Vec<u8> = (0..600u32).map(|at| (at * 31 + 5) as u8).collect();
    for k in [-1, 0, 3] {
        for align in [false, true] {
            let _ = fed(
                &header(40),
                &junk,
                &dict(&[
                    ("K", Object::Integer(k)),
                    ("Columns", Object::Integer(8)),
                    ("EncodedByteAlign", Object::Boolean(align)),
                    ("EndOfLine", Object::Boolean(!align)),
                ]),
            );
        }
    }
}
