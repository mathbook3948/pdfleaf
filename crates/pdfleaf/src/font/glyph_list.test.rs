use super::*;

fn unicode(name: &str) -> Option<String> {
    unicode_for_glyph_name(name)
}

#[test]
fn tables_are_sorted_for_binary_search() {
    assert!(
        AGL.windows(2)
            .all(|pair| pair[0].0.as_bytes() < pair[1].0.as_bytes())
    );
    assert!(
        ZAPF_DINGBATS
            .windows(2)
            .all(|pair| pair[0].0.as_bytes() < pair[1].0.as_bytes())
    );
}

#[test]
fn finds_names_in_the_adobe_glyph_list() {
    assert_eq!(unicode("A").as_deref(), Some("A"));
    assert_eq!(unicode("fi").as_deref(), Some("\u{FB01}"));
    assert_eq!(unicode("Euro").as_deref(), Some("\u{20AC}"));
    assert_eq!(unicode("space").as_deref(), Some(" "));
    assert_eq!(unicode("emdash").as_deref(), Some("\u{2014}"));
}

#[test]
fn variant_names_listed_in_the_private_use_area_read_as_their_plain_letter() {
    assert_eq!(unicode("Asmall").as_deref(), Some("A"));
    assert_eq!(unicode("oneoldstyle").as_deref(), Some("1"));
    assert_eq!(unicode("dollarsuperior").as_deref(), Some("$"));
    assert_eq!(unicode("commainferior").as_deref(), Some(","));
}

#[test]
fn other_names_listed_in_the_private_use_area_keep_their_listed_code_point() {
    assert_eq!(unicode("Acutesmall").as_deref(), Some("\u{F7B4}"));
    assert_eq!(unicode("radicalex").as_deref(), Some("\u{F8E5}"));
}

#[test]
fn spelled_out_private_use_code_points_stay_as_written() {
    assert_eq!(unicode("uniF761").as_deref(), Some("\u{F761}"));
}

#[test]
fn finds_names_with_several_code_points() {
    assert_eq!(
        unicode("dalethatafpatah").as_deref(),
        Some("\u{05D3}\u{05B2}")
    );
}

#[test]
fn dingbat_names_resolve_only_through_the_dingbat_lookup() {
    assert_eq!(unicode_for_dingbat_name("a1").as_deref(), Some("\u{2701}"));
    assert_eq!(
        unicode_for_dingbat_name("a100").as_deref(),
        Some("\u{275E}")
    );
    assert_eq!(unicode_for_dingbat_name("A").as_deref(), Some("A"));
    assert_eq!(unicode("a1"), None);
    assert_eq!(unicode("a100"), None);
}

#[test]
fn rejects_names_in_neither_list() {
    assert_eq!(unicode("g123"), None);
    assert_eq!(unicode("a999"), None);
    assert_eq!(unicode(""), None);
    assert_eq!(unicode(".notdef"), None);
    assert_eq!(unicode("nosuchglyph"), None);
}

#[test]
fn reads_uni_names() {
    assert_eq!(unicode("uni0041").as_deref(), Some("A"));
    assert_eq!(unicode("uni00410042").as_deref(), Some("AB"));
    assert_eq!(unicode("uni20AC").as_deref(), Some("\u{20AC}"));
}

#[test]
fn rejects_malformed_uni_names() {
    assert_eq!(unicode("uni"), None);
    assert_eq!(unicode("uni004"), None);
    assert_eq!(unicode("uni00410"), None);
    assert_eq!(unicode("uni0041004"), None);
    assert_eq!(unicode("uni20ac"), None);
    assert_eq!(unicode("uniD800"), None);
    assert_eq!(unicode("uniDFFF"), None);
    assert_eq!(unicode("uni\u{E9}\u{E9}\u{E9}"), None);
    assert_eq!(unicode("uniXYZW"), None);
}

#[test]
fn reads_u_names_of_four_to_six_digits() {
    assert_eq!(unicode("u0041").as_deref(), Some("A"));
    assert_eq!(unicode("u1F600").as_deref(), Some("\u{1F600}"));
    assert_eq!(unicode("u10FFFF").as_deref(), Some("\u{10FFFF}"));
}

#[test]
fn rejects_malformed_u_names() {
    assert_eq!(unicode("u004"), None);
    assert_eq!(unicode("u0000041"), None);
    assert_eq!(unicode("u110000"), None);
    assert_eq!(unicode("uD800"), None);
    assert_eq!(unicode("u00e9"), None);
}

#[test]
fn strips_the_suffix_after_the_first_period() {
    assert_eq!(unicode("A.sc").as_deref(), Some("A"));
    assert_eq!(unicode("fi.alt.more").as_deref(), Some("\u{FB01}"));
    assert_eq!(unicode("uni0041.swash").as_deref(), Some("A"));
    assert_eq!(unicode("g123.alt"), None);
}

#[test]
fn splits_ligature_names_on_underscore() {
    assert_eq!(unicode("f_f_i").as_deref(), Some("ffi"));
    assert_eq!(unicode("A_uni0042").as_deref(), Some("AB"));
    assert_eq!(unicode("f_g123"), None);
    assert_eq!(unicode("f__i"), None);
    assert_eq!(unicode("_"), None);
}
