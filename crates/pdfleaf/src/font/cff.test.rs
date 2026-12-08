use super::*;
use crate::font::test_fonts::CffSpec;
use crate::font::test_fonts::cff;
use crate::font::test_fonts::cid_keyed_cff;

fn font() -> Cff {
    let data = cff(&CffSpec {
        glyph_names: &["A", "uni0416", "fi"],
        encoding: &[65, 200, 66],
    });
    Cff::parse(&data).expect("a font")
}

#[test]
fn charset_gives_each_glyph_its_name() {
    let font = font();
    assert_eq!(font.glyph_name(1), Some("A"));
    assert_eq!(font.glyph_name(2), Some("uni0416"));
    assert_eq!(font.glyph_name(3), Some("fi"));
    assert_eq!(font.glyph_name(4), None);
}

#[test]
fn builtin_encoding_selects_glyphs_by_code() {
    let font = font();
    assert_eq!(font.glyph_for_code(65), Some(1));
    assert_eq!(font.glyph_for_code(200), Some(2));
    assert_eq!(font.glyph_for_code(66), Some(3));
    assert_eq!(font.glyph_for_code(67), None);
}

#[test]
fn a_name_keyed_font_uses_identifiers_as_glyph_ids() {
    let font = font();
    assert_eq!(font.glyph_for_cid(2), Some(2));
    assert_eq!(font.glyph_for_cid(4), None);
}

#[test]
fn standard_strings_cover_the_isoadobe_names() {
    assert_eq!(STANDARD_STRINGS[1], "space");
    assert_eq!(STANDARD_STRINGS[34], "A");
    assert_eq!(STANDARD_STRINGS[228], "zcaron");
}

#[test]
fn standard_strings_follow_the_standard_encoding_order() {
    let names: Vec<&str> = (0..=255u8)
        .filter_map(|code| BaseEncoding::Standard.glyph_name(code))
        .collect();
    assert_eq!(names.as_slice(), &STANDARD_STRINGS[1..=149]);
}

#[test]
fn dictionary_numbers_read_every_operand_form() {
    let entries = parse_dict(&[139, 0, 247, 0, 1, 251, 0, 2, 28, 1, 0, 3, 29, 0, 1, 0, 0, 4]);
    let operands: Vec<i64> = entries
        .iter()
        .flat_map(|(_, values)| values.clone())
        .collect();
    assert_eq!(operands, [0, 108, -108, 256, 65536]);
    assert_eq!(entries.len(), 5);
}

#[test]
fn damaged_data_is_refused() {
    assert!(Cff::parse(&[]).is_none());
    assert!(Cff::parse(&[1, 0, 4, 2, 0, 9, 4]).is_none());
    let mut data = cff(&CffSpec {
        glyph_names: &["A"],
        encoding: &[65],
    });
    data.truncate(30);
    assert!(Cff::parse(&data).is_none());
}

#[test]
fn a_cid_keyed_font_names_its_character_collection() {
    let data = cid_keyed_cff("Adobe", "Japan1", &[34, 843]);
    let font = Cff::parse(&data).expect("a font");
    assert!(font.is_keyed_by("Adobe", "Japan1"));
    assert!(!font.is_keyed_by("Adobe", "GB1"));
    assert!(!font.is_keyed_by("Other", "Japan1"));
    assert_eq!(font.glyph_for_cid(843), Some(2));
}

#[test]
fn a_name_keyed_font_belongs_to_no_collection() {
    assert!(!font().is_keyed_by("Adobe", "Japan1"));
}
