use super::*;
use crate::font::test_fonts::CffSpec;
use crate::font::test_fonts::cff;
use crate::font::test_fonts::cff_weighted;
use crate::font::test_fonts::cmap;
use crate::font::test_fonts::format4;
use crate::font::test_fonts::post_v2;
use crate::font::test_fonts::sfnt;

fn truetype(cmap_table: Vec<u8>, post: Option<Vec<u8>>) -> Program {
    let mut tables = vec![(b"cmap", cmap_table)];
    if let Some(post) = post {
        tables.push((b"post", post));
    }
    Program::parse(sfnt(0x0001_0000, &tables)).expect("a font")
}

#[test]
fn glyph_text_comes_from_the_unicode_cmap() {
    let program = truetype(cmap(&[(3, 1, format4(&[(0x41, 0x42, 1)]))]), None);
    assert_eq!(program.text_for_glyph(2).as_deref(), Some("B"));
    assert_eq!(program.text_for_glyph(3), None);
}

#[test]
fn glyph_text_falls_back_to_post_names_through_the_glyph_list() {
    let post = post_v2(&[0, 258, 259, 260], &["uni0416", "fi", "g9"]);
    let program = truetype(cmap(&[(3, 1, format4(&[(0x41, 0x41, 1)]))]), Some(post));
    assert_eq!(program.text_for_glyph(1).as_deref(), Some("A"));
    assert_eq!(program.text_for_glyph(2).as_deref(), Some("\u{FB01}"));
    assert_eq!(program.text_for_glyph(3), None);
}

#[test]
fn cid_to_glyph_map_picks_the_glyph_of_each_cid() {
    let program = truetype(cmap(&[(3, 1, format4(&[(0x41, 0x42, 1)]))]), None);
    let map = [0u8, 0, 0, 2, 0, 1];
    assert_eq!(program.glyph_for_cid(1, Some(&map)), Some(2));
    assert_eq!(program.glyph_for_cid(2, Some(&map)), Some(1));
    assert_eq!(program.glyph_for_cid(3, Some(&map)), None);
    assert_eq!(program.glyph_for_cid(7, None), Some(7));
}

#[test]
fn symbolic_codes_find_text_through_the_cmap_and_post() {
    let post = post_v2(&[0, 258], &["eacute"]);
    let program = truetype(cmap(&[(3, 0, format4(&[(0xF0E9, 0xF0E9, 1)]))]), Some(post));
    assert_eq!(program.text_for_code(0xE9).as_deref(), Some("\u{E9}"));
    assert_eq!(program.text_for_code(0xEA), None);
}

#[test]
fn cff_names_give_text_for_built_in_codes() {
    let data = cff(&CffSpec {
        glyph_names: &["uni0416", "fi"],
        encoding: &[200, 201],
    });
    let program = Program::parse(data).expect("a font");
    assert_eq!(program.builtin_name(200).as_deref(), Some("uni0416"));
    assert_eq!(program.text_for_code(201).as_deref(), Some("\u{FB01}"));
    assert_eq!(program.text_for_code(202), None);
    assert_eq!(program.glyph_for_cid(2, None), Some(2));
    assert_eq!(program.text_for_glyph(1).as_deref(), Some("\u{416}"));
}

#[test]
fn opentype_with_cff_reads_names_from_its_cff_table() {
    let data = cff(&CffSpec {
        glyph_names: &["uni0416"],
        encoding: &[200],
    });
    let font = sfnt(0x4F54_544F, &[(b"CFF ", data)]);
    let program = Program::parse(font).expect("a font");
    assert_eq!(program.text_for_glyph(1).as_deref(), Some("\u{416}"));
}

#[test]
fn type1_programs_give_their_encoding_names() {
    let text = "%!PS-AdobeFont-1.0: Foo\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\ndup 66 /fi put\nreadonly def\ncurrentfile eexec";
    let program = Program::parse(text.as_bytes().to_vec()).expect("a font");
    assert_eq!(program.builtin_name(65).as_deref(), Some("A"));
    assert_eq!(program.text_for_code(66).as_deref(), Some("\u{FB01}"));
    assert_eq!(program.builtin_name(67), None);
}

#[test]
fn a_type1_font_with_the_standard_encoding_names_nothing() {
    let text = "%!PS-AdobeFont-1.0: Foo\n/Encoding StandardEncoding def\n";
    let program = Program::parse(text.as_bytes().to_vec()).expect("a font");
    assert_eq!(program.builtin_name(65), None);
}

#[test]
fn unreadable_data_gives_no_program() {
    assert!(Program::parse(Vec::new()).is_none());
    assert!(Program::parse(vec![7; 64]).is_none());
}

#[test]
fn dingbat_style_names_in_a_font_file_give_their_symbols() {
    let data = cff(&CffSpec {
        glyph_names: &["a1", "a10"],
        encoding: &[65, 66],
    });
    let program = Program::parse(data).expect("a font");
    assert_eq!(program.text_for_code(65).as_deref(), Some("\u{2701}"));
    assert_eq!(program.text_for_code(66).as_deref(), Some("\u{2721}"));
    assert_eq!(program.text_for_glyph(1).as_deref(), Some("\u{2701}"));
}

#[test]
fn type1_encoding_names_from_the_dingbat_list_give_symbols() {
    let text = "%!PS-AdobeFont-1.0: Foo\n/Encoding 256 array\ndup 65 /a1 put\nreadonly def\ncurrentfile eexec";
    let program = Program::parse(text.as_bytes().to_vec()).expect("a font");
    assert_eq!(program.text_for_code(65).as_deref(), Some("\u{2701}"));
}

#[test]
fn only_a_cff_with_the_matching_ros_follows_a_collection() {
    use crate::font::test_fonts::cid_keyed_cff;
    let japan = Program::parse(cid_keyed_cff("Adobe", "Japan1", &[1])).expect("a font");
    assert!(japan.follows_collection("Japan1"));
    assert!(!japan.follows_collection("GB1"));
    let identity = Program::parse(cid_keyed_cff("Adobe", "Identity", &[1])).expect("a font");
    assert!(!identity.follows_collection("Japan1"));
    let named = cff(&CffSpec {
        glyph_names: &["A"],
        encoding: &[65],
    });
    assert!(
        !Program::parse(named)
            .expect("a font")
            .follows_collection("Japan1")
    );
    assert!(truetype(cmap(&[]), None).follows_collection("Japan1"));
    let type1 = Program::parse(b"%!PS-AdobeFont-1.0\n".to_vec()).expect("a font");
    assert!(!type1.follows_collection("Japan1"));
}

#[test]
fn a_type1_program_names_its_weight_in_its_clear_text() {
    let text = "%!PS-AdobeFont-1.0: Foo\n/FontInfo 7 dict dup begin\n/Weight (Demibold) readonly def\nend readonly def\ncurrentfile eexec";
    let program = Program::parse(text.as_bytes().to_vec()).expect("a font");
    assert_eq!(program.weight(), Some("Demibold"));
}

#[test]
fn a_weight_past_the_clear_text_of_a_type1_program_is_not_read() {
    let text = "%!PS-AdobeFont-1.0: Foo\ncurrentfile eexec\n/Weight (Bold)";
    let program = Program::parse(text.as_bytes().to_vec()).expect("a font");
    assert_eq!(program.weight(), None);
}

#[test]
fn a_cff_program_names_its_weight_by_a_standard_or_a_custom_string() {
    let standard = Program::parse(cff_weighted(&[391], &[b"a".to_vec()], &[65], Some(384)));
    assert_eq!(standard.expect("a font").weight(), Some("Bold"));
    let custom = [b"a".to_vec(), b"Semibold".to_vec()];
    let custom = Program::parse(cff_weighted(&[391], &custom, &[65], Some(392)));
    assert_eq!(custom.expect("a font").weight(), Some("Semibold"));
}

#[test]
fn an_opentype_program_gives_the_weight_class_of_its_os2_table() {
    let os2 = [0u8, 4, 0, 0, 2, 188, 0, 5];
    let cmap_table = cmap(&[(3, 1, format4(&[(0x41, 0x41, 1)]))]);
    let program = Program::parse(sfnt(
        0x0001_0000,
        &[(b"cmap", cmap_table), (b"OS/2", os2.to_vec())],
    ));
    assert_eq!(program.expect("a font").weight_class(), Some(700));
}

#[test]
fn an_os2_table_too_short_for_its_weight_class_gives_none() {
    let cmap_table = cmap(&[(3, 1, format4(&[(0x41, 0x41, 1)]))]);
    let program = Program::parse(sfnt(
        0x0001_0000,
        &[(b"cmap", cmap_table), (b"OS/2", vec![0, 4, 0, 0, 2])],
    ));
    assert_eq!(program.expect("a font").weight_class(), None);
}

#[test]
fn an_opentype_cff_program_gives_the_weight_class_of_its_os2_table() {
    let data = cff(&CffSpec {
        glyph_names: &["uni0416"],
        encoding: &[200],
    });
    let os2 = vec![0, 4, 0, 0, 1, 144, 0, 5];
    let program = Program::parse(sfnt(0x4F54_544F, &[(b"CFF ", data), (b"OS/2", os2)]));
    assert_eq!(program.expect("a font").weight_class(), Some(400));
}
