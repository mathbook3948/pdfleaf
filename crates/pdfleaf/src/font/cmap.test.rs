use super::*;

fn parse(source: &str) -> CMap {
    CMap::parse(source.as_bytes()).unwrap()
}

#[test]
fn identity_reads_two_byte_codes() {
    let cmap = CMap::identity(false);
    assert!(cmap.has_codespace());
    assert!(!cmap.is_vertical());
    assert_eq!(cmap.read_code(&[0x12, 0x34, 0x56]), (0x1234, 2));
    assert_eq!(cmap.cid(0x1234), Some(0x1234));
    assert_eq!(cmap.cid(0), Some(0));
    assert_eq!(cmap.cid(0xFFFF), Some(0xFFFF));
    assert_eq!(cmap.cid(0x10000), None);
    assert!(CMap::identity(true).is_vertical());
}

#[test]
fn predefined_knows_the_identity_and_ucs2_maps() {
    assert_eq!(CMap::predefined(b"Identity-H"), Some(CMap::identity(false)));
    assert_eq!(CMap::predefined(b"Identity-V"), Some(CMap::identity(true)));
    assert_eq!(CMap::predefined(b"NoSuchMap-H"), None);
    assert_eq!(CMap::predefined(b"UniJIS-UCS2-X"), None);
    let horizontal = CMap::predefined(b"UniJIS-UCS2-H").expect("UCS-2 map");
    assert!(!horizontal.is_vertical());
    assert_eq!(horizontal.read_code(&[0x30, 0x42, 0x41]), (0x3042, 2));
    assert_eq!(
        horizontal.coded_unicode(0x3042).as_deref(),
        Some("\u{3042}")
    );
    assert_eq!(horizontal.cid(0x3042), Some((1 << 31) + 0x3042));
    assert!(
        CMap::predefined(b"UniGB-UCS2-HW-V")
            .expect("UCS-2 map")
            .is_vertical()
    );
}

#[test]
fn read_code_handles_short_and_empty_input() {
    let cmap = CMap::identity(false);
    assert_eq!(cmap.read_code(&[]), (0, 0));
    assert_eq!(cmap.read_code(&[0x41]), (0x41, 1));
    assert_eq!(CMap::default().read_code(&[0x41, 0x42]), (0x41, 1));
}

#[test]
fn read_code_extends_until_a_codespace_matches() {
    let cmap = parse(
        "1 begincodespacerange <00> <7F> endcodespacerange
         1 begincodespacerange <8140> <9FFC> endcodespacerange
         1 begincodespacerange <A0000000> <A0FFFFFF> endcodespacerange",
    );
    assert_eq!(cmap.read_code(&[0x41, 0x42]), (0x41, 1));
    assert_eq!(cmap.read_code(&[0x81, 0x40, 0x41]), (0x8140, 2));
    assert_eq!(
        cmap.read_code(&[0xA0, 0x01, 0x02, 0x03, 0x04]),
        (0xA001_0203, 4)
    );
    assert_eq!(cmap.read_code(&[0xFE, 0x41]), (0xFE, 1));
    assert_eq!(cmap.read_code(&[0x81]), (0x81, 1));
}

#[test]
fn codespace_ranges_match_byte_by_byte() {
    let cmap = parse("1 begincodespacerange <8140> <9FFC> endcodespacerange");
    assert_eq!(cmap.read_code(&[0x82, 0x00]), (0x82, 1));
    assert_eq!(cmap.read_code(&[0x82, 0x50]), (0x8250, 2));
}

#[test]
fn reads_cid_ranges_and_chars() {
    let cmap = parse(
        "1 begincodespacerange <0000> <FFFF> endcodespacerange
         2 begincidrange <0000> <00FF> 100 <0200> <02FF> 1000 endcidrange
         1 begincidchar <0300> 7 endcidchar",
    );
    assert_eq!(cmap.cid(0), Some(100));
    assert_eq!(cmap.cid(0x41), Some(165));
    assert_eq!(cmap.cid(0x100), None);
    assert_eq!(cmap.cid(0x2FF), Some(1255));
    assert_eq!(cmap.cid(0x300), Some(7));
}

#[test]
fn a_full_range_stays_one_entry() {
    let cmap = parse("1 begincidrange <0000> <FFFF> 0 endcidrange");
    assert_eq!(cmap.cids.len(), 1);
    assert_eq!(cmap.cid(0xABCD), Some(0xABCD));
}

#[test]
fn later_cid_definitions_win() {
    let cmap = parse("2 begincidrange <00> <FF> 0 <10> <20> 500 endcidrange");
    assert_eq!(cmap.cid(0x05), Some(5));
    assert_eq!(cmap.cid(0x15), Some(505));
    assert_eq!(cmap.cid(0x30), Some(0x30));
}

#[test]
fn ignores_notdef_ranges() {
    let cmap =
        parse("1 beginnotdefrange <00> <1F> 1 endnotdefrange 1 begincidchar <41> 3 endcidchar");
    assert_eq!(cmap.cid(0x05), None);
    assert_eq!(cmap.cid(0x41), Some(3));
}

#[test]
fn reads_bfchar() {
    let cmap = parse(
        "2 beginbfchar <0003> <0020> <0024> <00410042> endbfchar
         1 beginbfchar <0030> <D83DDE00> endbfchar",
    );
    assert_eq!(cmap.unicode(3).as_deref(), Some(" "));
    assert_eq!(cmap.unicode(0x24).as_deref(), Some("AB"));
    assert_eq!(cmap.unicode(0x30).as_deref(), Some("\u{1F600}"));
    assert_eq!(cmap.unicode(0x99).as_deref(), None);
}

#[test]
fn invalid_utf16_destinations_become_replacement_characters() {
    let cmap = parse("2 beginbfchar <01> <D800> <02> <DC00 0041> endbfchar");
    assert_eq!(cmap.unicode(1).as_deref(), Some("\u{FFFD}"));
    assert_eq!(cmap.unicode(2).as_deref(), Some("\u{FFFD}A"));
}

#[test]
fn bfrange_increments_the_last_unit() {
    let cmap = parse("1 beginbfrange <0010> <0013> <0041> endbfrange");
    assert_eq!(cmap.unicode(0x10).as_deref(), Some("A"));
    assert_eq!(cmap.unicode(0x13).as_deref(), Some("D"));
    assert_eq!(cmap.unicode(0x14).as_deref(), None);
    let cmap = parse("1 beginbfrange <00> <02> <00660069> endbfrange");
    assert_eq!(cmap.unicode(0).as_deref(), Some("fi"));
    assert_eq!(cmap.unicode(1).as_deref(), Some("fj"));
    assert_eq!(cmap.unicode(2).as_deref(), Some("fk"));
}

#[test]
fn bfrange_accepts_an_array_of_strings() {
    let cmap = parse("1 beginbfrange <10> <12> [<0041> <00420043> <0044>] endbfrange");
    assert_eq!(cmap.unicode(0x10).as_deref(), Some("A"));
    assert_eq!(cmap.unicode(0x11).as_deref(), Some("BC"));
    assert_eq!(cmap.unicode(0x12).as_deref(), Some("D"));
}

#[test]
fn bfrange_array_longer_than_the_range_is_cut() {
    let cmap = parse("1 beginbfrange <10> <11> [<0041> <0042> <0043>] endbfrange");
    assert_eq!(cmap.unicode(0x11).as_deref(), Some("B"));
    assert_eq!(cmap.unicode(0x12).as_deref(), None);
}

#[test]
fn bfrange_accepts_a_glyph_name() {
    let cmap = parse("1 beginbfrange <01> <01> /fi endbfrange");
    assert_eq!(cmap.unicode(1).as_deref(), Some("\u{FB01}"));
}

#[test]
fn bfrange_with_a_high_code_below_the_low_is_skipped() {
    let cmap = parse("2 beginbfrange <10> <05> <0041> <20> <20> <0042> endbfrange");
    assert_eq!(cmap.unicode(0x10).as_deref(), None);
    assert_eq!(cmap.unicode(0x20).as_deref(), Some("B"));
}

#[test]
fn a_bfrange_over_every_four_byte_code_stays_one_entry() {
    let cmap = parse("1 beginbfrange <00000000> <FFFFFFFF> <0041> endbfrange");
    assert_eq!(cmap.unicode(0).as_deref(), Some("A"));
    assert_eq!(cmap.unicode(1).as_deref(), Some("B"));
}

#[test]
fn a_bfchar_after_a_bfrange_overrides_one_code_of_it() {
    let cmap = parse(
        "1 beginbfrange <0000> <00FF> <0000> endbfrange 1 beginbfchar <0041> <0078> endbfchar",
    );
    assert_eq!(cmap.unicode(0x40).as_deref(), Some("@"));
    assert_eq!(cmap.unicode(0x41).as_deref(), Some("x"));
    assert_eq!(cmap.unicode(0x42).as_deref(), Some("B"));
}

#[test]
fn a_parent_fills_the_codes_its_child_leaves_out() {
    let mut child = parse("1 beginbfchar <01> <0061> endbfchar");
    let parent = parse("1 beginbfrange <00> <05> <0041> endbfrange");
    child.merge_parent(&parent);
    assert_eq!(child.unicode(0).as_deref(), Some("A"));
    assert_eq!(child.unicode(1).as_deref(), Some("a"));
    assert_eq!(child.unicode(2).as_deref(), Some("C"));
}

#[test]
fn a_two_byte_bfrange_maps_every_code() {
    let cmap = parse("1 beginbfrange <0000> <FFFF> <0000> endbfrange");
    assert_eq!(cmap.unicode(0x4E2D).as_deref(), Some("\u{4E2D}"));
    assert_eq!(cmap.unicode(0xFFFF).as_deref(), Some("\u{FFFF}"));
}

#[test]
fn many_small_entries_hit_the_entry_cap() {
    let mut source = String::new();
    for section in 0..17 {
        source.push_str("65536 begincidchar\n");
        for index in 0..65536u32 {
            source.push_str(&format!("<{:08X}> {}\n", section * 65536 + index, index));
        }
        source.push_str("endcidchar\n");
    }
    assert!(CMap::parse(source.as_bytes()).is_err());
}

#[test]
fn skips_malformed_entries_and_keeps_going() {
    let cmap = parse(
        "5 beginbfchar <01> <0041> <> <0042> <0003> 7 <03> <0043> <0000000041> <0044> endbfchar
         beginbfchar <04> <0045> endbfchar",
    );
    assert_eq!(cmap.unicode(1).as_deref(), Some("A"));
    assert_eq!(cmap.unicode(4).as_deref(), Some("E"));
    assert_eq!(cmap.unicode(3).as_deref(), Some("C"));
    assert_eq!(cmap.unicode(0x41).as_deref(), None);
}

#[test]
fn mismatched_code_lengths_are_skipped() {
    let cmap = parse(
        "1 begincidrange <00> <FFFF> 0 endcidrange 1 begincodespacerange <00> <FFFF> endcodespacerange",
    );
    assert_eq!(cmap.cid(5), None);
    assert!(!cmap.has_codespace());
}

#[test]
fn garbage_and_truncated_input_do_not_panic() {
    for source in [
        "",
        "begincodespacerange",
        "begincodespacerange <00",
        "beginbfrange <00> <01> [ <0041>",
        "beginbfrange <00> <01>",
        "begincidrange <00> <01> -5 endcidrange",
        "/WMode",
        "usecmap",
        "\u{FF}\u{FE} beginbfchar ) ( << >> endbfchar",
    ] {
        assert!(CMap::parse(source.as_bytes()).is_ok(), "{source}");
    }
}

#[test]
fn reads_wmode_and_usecmap() {
    let cmap = parse("/Parent usecmap /WMode 1 def");
    assert_eq!(cmap.use_cmap(), Some(&b"Parent"[..]));
    assert!(cmap.is_vertical());
    let horizontal = parse("/WMode 0 def");
    assert!(!horizontal.is_vertical());
    assert_eq!(horizontal.use_cmap(), None);
}

#[test]
fn merge_parent_fills_gaps_and_keeps_own_entries() {
    let parent = parse(
        "1 begincodespacerange <00> <FF> endcodespacerange
         1 begincidrange <00> <FF> 0 endcidrange
         2 beginbfchar <01> <0041> <02> <0042> endbfchar",
    );
    let mut child = parse(
        "/Parent usecmap
         1 begincodespacerange <0000> <FFFF> endcodespacerange
         1 begincidchar <05> 900 endcidchar
         1 beginbfchar <02> <0058> endbfchar",
    );
    child.merge_parent(&parent);
    assert_eq!(child.cid(5), Some(900));
    assert_eq!(child.cid(6), Some(6));
    assert_eq!(child.unicode(1).as_deref(), Some("A"));
    assert_eq!(child.unicode(2).as_deref(), Some("X"));
    assert!(child.has_codespace());
    assert_eq!(child.read_code(&[0x41, 0x42]), (0x41, 1));
    assert_eq!(child.use_cmap(), Some(&b"Parent"[..]));
}

#[test]
fn merging_into_an_empty_cmap_copies_the_parent() {
    let mut cmap = CMap::default();
    cmap.merge_parent(&CMap::identity(false));
    assert_eq!(cmap.cid(0x55), Some(0x55));
    assert!(cmap.has_codespace());
}

#[test]
fn reads_a_realistic_to_unicode_stream() {
    let cmap = parse(
        "/CIDInit /ProcSet findresource begin
         12 dict begin
         begincmap
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
         /CMapName /Adobe-Identity-UCS def
         /CMapType 2 def
         1 begincodespacerange <0000> <FFFF> endcodespacerange
         2 beginbfchar <0003> <0020> <0005> <0066006C> endbfchar
         1 beginbfrange <0011> <0013> <0030> endbfrange
         endcmap
         CMapName currentdict /CMap defineresource pop
         end end",
    );
    assert_eq!(cmap.unicode(3).as_deref(), Some(" "));
    assert_eq!(cmap.unicode(5).as_deref(), Some("fl"));
    assert_eq!(cmap.unicode(0x12).as_deref(), Some("1"));
    assert_eq!(cmap.read_code(&[0, 5]), (5, 2));
}

#[test]
fn an_embedded_cmaps_bf_entries_are_not_coded_text() {
    let cmap = CMap::parse(
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange
        1 beginbfchar <0043> <0026> endbfchar",
    )
    .expect("a CMap");
    assert_eq!(cmap.unicode(0x43).as_deref(), Some("&"));
    assert_eq!(cmap.coded_unicode(0x43), None);
}

#[test]
fn bf_entries_of_an_encoding_cmap_can_name_identifiers() {
    let cmap = CMap::parse(
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange
        1 beginbfchar <0043> <0026> endbfchar
        1 beginbfchar <0044> <00410042> endbfchar",
    )
    .expect("a CMap");
    assert_eq!(cmap.bf_cid(0x43), Some(0x26));
    assert_eq!(cmap.bf_cid(0x44), None);
    assert_eq!(cmap.bf_cid(0x45), None);
}

fn legacy_cid(name: &str, bytes: &[u8]) -> (usize, Option<u32>) {
    let cmap = CMap::predefined(name.as_bytes()).expect("legacy map");
    let (code, length) = cmap.read_code(bytes);
    (length, cmap.cid(code))
}

#[test]
fn every_legacy_family_reads_its_codes_into_identifiers() {
    assert_eq!(legacy_cid("GBK-EUC-H", &[0xB0, 0xA1]), (2, Some(940)));
    assert_eq!(legacy_cid("GBK-EUC-H", &[0x41]), (1, Some(846)));
    assert_eq!(legacy_cid("GB-EUC-H", &[0xB0, 0xA1]), (2, Some(940)));
    assert_eq!(
        legacy_cid("GBK2K-H", &[0x81, 0x30, 0x84, 0x36]),
        (4, Some(22354))
    );
    assert_eq!(legacy_cid("B5pc-H", &[0xA4, 0x40]), (2, Some(595)));
    assert_eq!(legacy_cid("ETen-B5-H", &[0xA4, 0x40]), (2, Some(595)));
    assert_eq!(legacy_cid("ETenms-B5-H", &[0xA4, 0x40]), (2, Some(595)));
    assert_eq!(legacy_cid("90ms-RKSJ-H", &[0x82, 0xA0]), (2, Some(843)));
    assert_eq!(
        legacy_cid("90ms-RKSJ-H", &[0xB1]),
        (1, Some(0xB1 - 0xA0 + 326))
    );
    assert_eq!(legacy_cid("EUC-H", &[0xA4, 0xA2]), (2, Some(843)));
    assert_eq!(legacy_cid("H", &[0x24, 0x22]), (2, Some(843)));
    assert_eq!(legacy_cid("KSCms-UHC-H", &[0xB0, 0xA1]), (2, Some(1086)));
    assert_eq!(legacy_cid("KSC-EUC-H", &[0xB0, 0xA1]), (2, Some(1086)));
}

#[test]
fn a_vertical_legacy_cmap_swaps_its_own_codes_and_keeps_the_rest() {
    let horizontal = legacy_cid("90ms-RKSJ-H", &[0x81, 0x41]);
    let vertical = legacy_cid("90ms-RKSJ-V", &[0x81, 0x41]);
    assert_eq!(horizontal, (2, Some(634)));
    assert_eq!(vertical, (2, Some(7887)));
    assert_eq!(
        legacy_cid("90ms-RKSJ-V", &[0x82, 0xA0]),
        legacy_cid("90ms-RKSJ-H", &[0x82, 0xA0])
    );
    assert!(CMap::predefined(b"90ms-RKSJ-V").expect("map").is_vertical());
    assert!(!CMap::predefined(b"90ms-RKSJ-H").expect("map").is_vertical());
}

#[test]
fn a_legacy_cmap_names_its_collection() {
    let collection = |name: &str| CMap::predefined(name.as_bytes()).expect("map").collection();
    assert_eq!(collection("GBK-EUC-H"), Some(Collection::Gb1));
    assert_eq!(collection("HKscs-B5-V"), Some(Collection::Cns1));
    assert_eq!(collection("Ext-RKSJ-H"), Some(Collection::Japan1));
    assert_eq!(collection("KSCpc-EUC-H"), Some(Collection::Korea1));
    assert_eq!(collection("Identity-H"), None);
}

#[test]
fn a_stream_cmap_inherits_a_legacy_parent_through_usecmap() {
    let mut cmap = parse("/90ms-RKSJ-H usecmap 1 begincidrange <8140> <8140> 9000 endcidrange");
    let parent = CMap::predefined(b"90ms-RKSJ-H").expect("parent");
    cmap.merge_parent(&parent);
    assert_eq!(cmap.cid(0x8140), Some(9000));
    assert_eq!(cmap.cid(0x8141), Some(634));
    assert_eq!(cmap.collection(), Some(Collection::Japan1));
    assert_eq!(cmap.read_code(&[0x82, 0xA0]), (0x82A0, 2));
}

#[test]
fn utf16_cmaps_read_pairs_and_give_their_own_text() {
    let cmap = CMap::predefined(b"UniJIS-UTF16-H").expect("UTF-16 map");
    assert_eq!(cmap.read_code(&[0x30, 0x42]), (0x3042, 2));
    assert_eq!(cmap.coded_unicode(0x3042).as_deref(), Some("\u{3042}"));
    let pair = [0xD8, 0x40, 0xDC, 0x87, 0x30, 0x42];
    assert_eq!(cmap.read_code(&pair), (0xD840_DC87, 4));
    assert_eq!(
        cmap.coded_unicode(0xD840_DC87).as_deref(),
        Some("\u{20087}")
    );
    assert_eq!(cmap.coded_unicode(0xD840_0041), None);
    assert!(
        CMap::predefined(b"UniGB-UTF16-V")
            .expect("map")
            .is_vertical()
    );
}

#[test]
fn legacy_lookups_reject_codes_no_range_covers() {
    let cmap = CMap::predefined(b"GBK2K-H").expect("map");
    assert_eq!(cmap.cid(0xFFFF_FFFF), None);
    assert_eq!(cmap.cid(0x8000), None);
}

#[test]
fn utf8_cmaps_read_one_to_four_byte_codes_and_give_their_own_text() {
    let cmap = CMap::predefined(b"UniKS-UTF8-H").expect("UTF-8 map");
    assert_eq!(cmap.read_code(b"A"), (0x41, 1));
    assert_eq!(cmap.read_code("\u{E9}".as_bytes()), (0xC3A9, 2));
    let hangul = "\u{D55C}".as_bytes();
    assert_eq!(cmap.read_code(hangul), (0x00ED_959C, 3));
    assert_eq!(cmap.coded_unicode(0x00ED_959C).as_deref(), Some("\u{D55C}"));
    let supplementary = "\u{20087}".as_bytes();
    assert_eq!(cmap.read_code(supplementary), (0xF0A0_8287, 4));
    assert_eq!(
        cmap.coded_unicode(0xF0A0_8287).as_deref(),
        Some("\u{20087}")
    );
    assert_eq!(cmap.coded_unicode(0x41).as_deref(), Some("A"));
    assert!(
        CMap::predefined(b"UniJIS-UTF8-V")
            .expect("map")
            .is_vertical()
    );
}

#[test]
fn utf8_cmaps_refuse_malformed_sequences_without_stalling() {
    let cmap = CMap::predefined(b"UniKS-UTF8-H").expect("UTF-8 map");
    assert_eq!(cmap.read_code(&[0xE1, 0x41]), (0xE1, 1));
    assert_eq!(cmap.read_code(&[0xE1]), (0xE1, 1));
    assert_eq!(cmap.read_code(&[0xFF, 0x80]), (0xFF, 1));
    assert_eq!(cmap.read_code(&[0x80]), (0x80, 1));
    assert_eq!(cmap.coded_unicode(0xC080), None);
    assert_eq!(cmap.coded_unicode(0x00ED_A080), None);
    assert_eq!(cmap.coded_unicode(0xF080_8080), None);
    assert_eq!(cmap.coded_unicode(0xF7BF_BFBF), None);
    assert_eq!(cmap.coded_unicode(0x00E0_8080), None);
    assert_eq!(cmap.coded_unicode(0xFFFF_FFFF), None);
    assert_eq!(cmap.cid(0xF7BF_BFBF).map(|cid| cid >= 1 << 31), Some(true));
}

#[test]
fn utf32_cmaps_read_four_byte_codes_and_give_their_own_text() {
    let cmap = CMap::predefined(b"UniGB-UTF32-H").expect("UTF-32 map");
    assert_eq!(
        cmap.read_code(&[0, 0, 0xD5, 0x5C, 0, 0, 0, 0x41]),
        (0xD55C, 4)
    );
    assert_eq!(cmap.coded_unicode(0xD55C).as_deref(), Some("\u{D55C}"));
    assert_eq!(cmap.coded_unicode(0x2_0087).as_deref(), Some("\u{20087}"));
    assert_eq!(cmap.read_code(&[0, 0x11, 0, 0]), (0, 1));
    assert_eq!(cmap.read_code(&[0, 0, 0xD5]), (0, 1));
    assert_eq!(cmap.coded_unicode(0xD800), None);
    assert_eq!(cmap.coded_unicode(0x11_0000), None);
    assert!(
        CMap::predefined(b"UniJIS-UTF32-V")
            .expect("map")
            .is_vertical()
    );
}

#[test]
fn only_known_unicode_forms_are_predefined() {
    assert_eq!(CMap::predefined(b"UniKS-UTF7-H"), None);
    assert_eq!(CMap::predefined(b"UniKS-UTF8-X"), None);
    assert_eq!(CMap::predefined(b"KS-UTF8-H"), None);
}

#[test]
fn single_surrogates_are_kept_as_halves_of_a_character() {
    let cmap = parse(
        "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
         2 beginbfchar <0001> <D83D> <0002> <0041> endbfchar\n\
         1 beginbfrange <0010> <0011> <DE00> endbfrange\n\
         1 beginbfrange <0020> <0020> [<DE01>] endbfrange",
    );
    assert_eq!(cmap.surrogate(1), Some(0xD83D));
    assert_eq!(cmap.surrogate(2), None);
    assert_eq!(cmap.unicode(2).as_deref(), Some("A"));
    assert_eq!(cmap.surrogate(0x11), Some(0xDE01));
    assert_eq!(cmap.surrogate(0x20), Some(0xDE01));
    assert!(cmap.maps(2) && !cmap.maps(3));
    let coded = CMap::predefined(b"UniJIS-UCS2-H").expect("UCS-2 map");
    assert_eq!(coded.coded_surrogate(0xD83D), Some(0xD83D));
    assert_eq!(coded.coded_surrogate(0x3042), None);
    assert_eq!(cmap.coded_surrogate(1), None);
}
