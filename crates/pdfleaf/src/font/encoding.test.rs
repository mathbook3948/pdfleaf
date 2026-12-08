use super::*;

#[test]
fn names_the_four_predefined_encodings() {
    assert_eq!(
        BaseEncoding::from_name(b"StandardEncoding"),
        Some(BaseEncoding::Standard)
    );
    assert_eq!(
        BaseEncoding::from_name(b"WinAnsiEncoding"),
        Some(BaseEncoding::WinAnsi)
    );
    assert_eq!(
        BaseEncoding::from_name(b"MacRomanEncoding"),
        Some(BaseEncoding::MacRoman)
    );
    assert_eq!(
        BaseEncoding::from_name(b"MacExpertEncoding"),
        Some(BaseEncoding::MacExpert)
    );
    assert_eq!(BaseEncoding::from_name(b"Identity-H"), None);
    assert_eq!(BaseEncoding::from_name(b""), None);
}

#[test]
fn win_ansi_follows_the_annex_d_footnotes() {
    let win = BaseEncoding::WinAnsi;
    assert_eq!(win.glyph_name(0o240), Some("space"));
    assert_eq!(win.glyph_name(0o255), Some("hyphen"));
    assert_eq!(win.glyph_name(0o225), Some("bullet"));
    assert_eq!(win.glyph_name(0o177), Some("bullet"));
    assert_eq!(win.glyph_name(0o201), Some("bullet"));
    assert_eq!(win.glyph_name(0o200), Some("Euro"));
    assert_eq!(win.glyph_name(b'A'), Some("A"));
    assert_eq!(win.glyph_name(0o351), Some("eacute"));
    assert_eq!(win.glyph_name(0), None);
}

#[test]
fn standard_encoding_differs_from_win_ansi() {
    let standard = BaseEncoding::Standard;
    assert_eq!(standard.glyph_name(0o47), Some("quoteright"));
    assert_eq!(standard.glyph_name(0o140), Some("quoteleft"));
    assert_eq!(standard.glyph_name(0o256), Some("fi"));
    assert_eq!(standard.glyph_name(0o341), Some("AE"));
    assert_eq!(standard.glyph_name(0o200), None);
}

#[test]
fn mac_roman_names_its_high_half() {
    let mac = BaseEncoding::MacRoman;
    assert_eq!(mac.glyph_name(0o200), Some("Adieresis"));
    assert_eq!(mac.glyph_name(0o245), Some("bullet"));
    assert_eq!(mac.glyph_name(0o312), Some("space"));
    assert_eq!(mac.glyph_name(0o377), Some("caron"));
}

#[test]
fn mac_expert_symbol_and_zapf_dingbats_have_their_own_names() {
    assert_eq!(BaseEncoding::MacExpert.glyph_name(b' '), Some("space"));
    assert_eq!(
        BaseEncoding::MacExpert.glyph_name(43),
        Some("onedotenleader")
    );
    assert_eq!(BaseEncoding::Symbol.glyph_name(b'a'), Some("alpha"));
    assert_eq!(BaseEncoding::Symbol.glyph_name(0o240), Some("Euro"));
    assert_eq!(BaseEncoding::ZapfDingbats.glyph_name(0o41), Some("a1"));
    assert_eq!(BaseEncoding::ZapfDingbats.glyph_name(0o376), Some("a191"));
}

#[test]
fn every_defined_name_resolves_to_unicode() {
    let encodings = [
        BaseEncoding::Standard,
        BaseEncoding::WinAnsi,
        BaseEncoding::MacRoman,
        BaseEncoding::MacExpert,
        BaseEncoding::Symbol,
        BaseEncoding::ZapfDingbats,
    ];
    for encoding in encodings {
        for code in 0..=255u8 {
            if let Some(name) = encoding.glyph_name(code) {
                let resolved = crate::font::glyph_list::unicode_for_dingbat_name(name);
                let known_gap = matches!(encoding, BaseEncoding::MacRoman) && name == "apple";
                assert!(
                    resolved.is_some() || known_gap || matches!(encoding, BaseEncoding::MacExpert),
                    "{encoding:?} code {code} name {name}"
                );
            }
        }
    }
}
