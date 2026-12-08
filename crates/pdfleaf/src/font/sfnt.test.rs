use super::*;
use crate::font::test_fonts::cmap;
use crate::font::test_fonts::format0;
use crate::font::test_fonts::format4;
use crate::font::test_fonts::format4_with_glyph_array;
use crate::font::test_fonts::format6;
use crate::font::test_fonts::format12;
use crate::font::test_fonts::post_v1;
use crate::font::test_fonts::post_v2;
use crate::font::test_fonts::sfnt;

fn font(subtables: &[(u16, u16, Vec<u8>)]) -> Sfnt {
    let data = sfnt(0x0001_0000, &[(b"cmap", cmap(subtables))]);
    Sfnt::parse(data).expect("a font")
}

#[test]
fn format4_maps_glyphs_back_to_unicode() {
    let font = font(&[(3, 1, format4(&[(0x41, 0x43, 1)]))]);
    assert_eq!(font.unicode_of_glyph(1), Some('A'));
    assert_eq!(font.unicode_of_glyph(3), Some('C'));
    assert_eq!(font.unicode_of_glyph(4), None);
}

#[test]
fn format4_reads_the_glyph_id_array() {
    let font = font(&[(3, 1, format4_with_glyph_array(0x61, &[7, 0, 9]))]);
    assert_eq!(font.unicode_of_glyph(7), Some('a'));
    assert_eq!(font.unicode_of_glyph(9), Some('c'));
    assert_eq!(font.unicode_of_glyph(8), None);
}

#[test]
fn format12_maps_planes_beyond_the_first() {
    let font = font(&[(3, 10, format12(&[(0x1F600, 0x1F601, 5), (0x20, 0x20, 2)]))]);
    assert_eq!(font.unicode_of_glyph(5), Some('\u{1F600}'));
    assert_eq!(font.unicode_of_glyph(6), Some('\u{1F601}'));
    assert_eq!(font.unicode_of_glyph(2), Some(' '));
}

#[test]
fn format6_and_format0_subtables_map_codes_to_glyphs() {
    let font = font(&[(0, 3, format6(0x30, &[4, 5])), (1, 0, format0(&[(65, 9)]))]);
    assert_eq!(font.unicode_of_glyph(4), Some('0'));
    assert_eq!(font.unicode_of_glyph(5), Some('1'));
    assert_eq!(font.glyph_for_code(65), Some(9));
    assert_eq!(font.glyph_for_code(66), None);
}

#[test]
fn private_use_and_control_codes_are_not_text() {
    let font = font(&[(3, 1, format4(&[(0xF020, 0xF021, 1), (0x01, 0x01, 10)]))]);
    assert_eq!(font.unicode_of_glyph(1), None);
    assert_eq!(font.unicode_of_glyph(10), None);
}

#[test]
fn the_lowest_code_names_a_glyph_shared_by_several_codes() {
    let font = font(&[(3, 1, format4(&[(0x20, 0x20, 2), (0xA0, 0xA0, 2)]))]);
    assert_eq!(font.unicode_of_glyph(2), Some(' '));
}

#[test]
fn full_unicode_subtables_rank_before_the_bmp_one() {
    let font = font(&[
        (3, 1, format4(&[(0x41, 0x41, 1)])),
        (3, 10, format12(&[(0x42, 0x42, 1)])),
    ]);
    assert_eq!(font.unicode_of_glyph(1), Some('B'));
}

#[test]
fn symbolic_subtable_reads_codes_in_the_private_page() {
    let font = font(&[(3, 0, format4(&[(0xF041, 0xF042, 1)]))]);
    assert_eq!(font.glyph_for_code(0x41), Some(1));
    assert_eq!(font.glyph_for_code(0x42), Some(2));
    assert_eq!(font.glyph_for_code(0x43), None);
}

#[test]
fn post_version_one_names_glyphs_by_the_macintosh_order() {
    let data = sfnt(0x0001_0000, &[(b"post", post_v1())]);
    let font = Sfnt::parse(data).expect("a font");
    assert_eq!(font.glyph_name(3).as_deref(), Some("space"));
    assert_eq!(font.glyph_name(36).as_deref(), Some("A"));
    assert_eq!(font.glyph_name(257).as_deref(), Some("dcroat"));
    assert_eq!(font.glyph_name(258), None);
}

#[test]
fn post_version_two_mixes_standard_and_custom_names() {
    let post = post_v2(&[0, 36, 258, 259, 260], &["uni0416", "g7"]);
    let data = sfnt(0x0001_0000, &[(b"post", post)]);
    let font = Sfnt::parse(data).expect("a font");
    assert_eq!(font.glyph_name(0).as_deref(), Some(".notdef"));
    assert_eq!(font.glyph_name(1).as_deref(), Some("A"));
    assert_eq!(font.glyph_name(2).as_deref(), Some("uni0416"));
    assert_eq!(font.glyph_name(3).as_deref(), Some("g7"));
    assert_eq!(font.glyph_name(4), None);
    assert_eq!(font.glyph_name(5), None);
}

#[test]
fn a_collection_reads_its_first_font() {
    let inner = sfnt(0x0001_0000, &[(b"post", post_v1())]);
    let mut data = b"ttcf".to_vec();
    data.extend(0x0001_0000u32.to_be_bytes());
    data.extend(1u32.to_be_bytes());
    data.extend(16u32.to_be_bytes());
    let shifted: Vec<u8> = {
        let mut copy = inner.clone();
        let delta = 16u32.to_be_bytes();
        let offset =
            u32::from_be_bytes(copy[20..24].try_into().unwrap()) + u32::from_be_bytes(delta);
        copy[20..24].copy_from_slice(&offset.to_be_bytes());
        copy
    };
    data.extend(shifted);
    let font = Sfnt::parse(data).expect("a font");
    assert_eq!(font.glyph_name(3).as_deref(), Some("space"));
}

#[test]
fn damaged_fonts_are_refused_or_empty() {
    assert!(Sfnt::parse(Vec::new()).is_none());
    assert!(Sfnt::parse(b"nope, not a font".to_vec()).is_none());
    let mut data = sfnt(
        0x0001_0000,
        &[(b"cmap", cmap(&[(3, 1, format4(&[(0x41, 0x41, 0x41)]))]))],
    );
    data.truncate(40);
    if let Some(font) = Sfnt::parse(data) {
        assert_eq!(font.unicode_of_glyph(1), None);
        assert_eq!(font.glyph_name(1), None);
        assert_eq!(font.glyph_for_code(65), None);
    }
}

#[test]
fn hostile_groups_stay_within_the_work_budget() {
    let groups: Vec<(u32, u32, u32)> = (0..2000).map(|_| (0, 0x10FFFF, u32::MAX)).collect();
    let font = font(&[(3, 10, format12(&groups))]);
    assert_eq!(font.unicode_of_glyph(1), None);
}

#[test]
fn a_macintosh_cmap_reads_through_the_macintosh_roman_names() {
    let font = font(&[(1, 0, format6(0x41, &[3, 4]))]);
    assert_eq!(font.unicode_of_glyph(3), Some('A'));
    assert_eq!(font.unicode_of_glyph(4), Some('B'));
    let accents = self::font(&[(1, 0, format6(0x8E, &[5]))]);
    assert_eq!(accents.unicode_of_glyph(5), Some('\u{E9}'));
}

#[test]
fn a_unicode_cmap_wins_over_the_macintosh_one() {
    let font = font(&[
        (1, 0, format6(0x41, &[3])),
        (3, 1, format4(&[(0x5A, 0x5A, 3)])),
    ]);
    assert_eq!(font.unicode_of_glyph(3), Some('Z'));
}

#[test]
fn a_small_subtable_cannot_demand_a_large_reverse_walk() {
    let font = font(&[(3, 10, format12(&[(0x20, 0x10FFFF, 1)]))]);
    let table_bytes = font.table(b"cmap").expect("a cmap").len();
    let budget = reverse_step_budget(table_bytes);
    assert!(budget < MAX_REVERSE_STEPS);
    assert_eq!(font.unicode_of_glyph(1), Some(' '));
    let past = u32::try_from(budget + 1000).unwrap();
    assert_eq!(font.unicode_of_glyph(past), None);
}

#[test]
fn the_reverse_walk_budget_grows_with_the_table_and_stops_at_the_cap() {
    assert!(reverse_step_budget(0) > 0);
    assert!(reverse_step_budget(100) > reverse_step_budget(10));
    assert_eq!(reverse_step_budget(usize::MAX), MAX_REVERSE_STEPS);
}

#[test]
fn a_collection_header_with_a_huge_offset_is_refused() {
    let mut data = b"ttcf".to_vec();
    data.extend([0, 1, 0, 0, 0, 0, 0, 1]);
    data.extend(u32::MAX.to_be_bytes());
    data.extend([0u8; 16]);
    assert!(Sfnt::parse(data).is_none());
}
