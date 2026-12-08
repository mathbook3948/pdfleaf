use super::*;

const DATA: &str = "\
0009;<control>;Cc;0;S;;;;;N;CHARACTER TABULATION;;;;
0020;SPACE;Zs;0;WS;;;;;N;;;;;
0024;DOLLAR SIGN;Sc;0;ET;;;;;N;;;;;
00A0;NO-BREAK SPACE;Zs;0;CS;<noBreak> 0020;;;;N;NON-BREAKING SPACE;;;;
00A1;INVERTED EXCLAMATION MARK;Po;0;ON;;;;;N;;;;;
00A2;CENT SIGN;Sc;0;ET;;;;;N;;;;;
00E9;LATIN SMALL LETTER E WITH ACUTE;Ll;0;L;0065 0301;;;;N;;;;00C9;
2000;EN QUAD;Zs;0;WS;2002;;;;N;;;;;
2001;EM QUAD;Zs;0;WS;2003;;;;N;;;;;
E000;<Private Use, First>;Co;0;L;;;;;N;;;;;
F8FF;<Private Use, Last>;Co;0;L;;;;;N;;;;;
";

const SOURCE: &str = "fn before() {}\n\nconst RANGES: [(u32, u32); 1] = [\n    (0x1, 0x2),\n];\n\nconst SPACE_RANGES: [(u32, u32); 1] = [\n    (0x3, 0x4),\n];\n\nfn after() {}\n";

#[test]
fn parse_expands_first_and_last_pairs_into_one_entry() {
    let entries = parse(DATA).unwrap();

    let private = entries.iter().find(|entry| entry.category == "Co").unwrap();
    assert_eq!((private.first, private.last), (0xE000, 0xF8FF));
    assert_eq!(entries.len(), 10);
}

#[test]
fn punctuation_ranges_keep_symbols_and_punctuation_beyond_ascii_and_merge_neighbors() {
    let entries = parse(DATA).unwrap();

    assert_eq!(punctuation_ranges(&entries), vec![(0xA1, 0xA2)]);
}

#[test]
fn space_ranges_hold_the_four_controls_and_the_zs_category() {
    let entries = parse(DATA).unwrap();

    assert_eq!(
        space_ranges(&entries),
        vec![
            (0x9, 0xA),
            (0xC, 0xD),
            (0x20, 0x20),
            (0xA0, 0xA0),
            (0x2000, 0x2001)
        ]
    );
}

#[test]
fn regenerate_replaces_only_the_two_tables() {
    let updated = regenerate(SOURCE, DATA).unwrap();

    assert_eq!(
        updated,
        "fn before() {}\n\nconst RANGES: [(u32, u32); 1] = [\n    (0xA1, 0xA2),\n];\n\nconst SPACE_RANGES: [(u32, u32); 5] = [\n    (0x9, 0xA),\n    (0xC, 0xD),\n    (0x20, 0x20),\n    (0xA0, 0xA0),\n    (0x2000, 0x2001),\n];\n\nfn after() {}\n"
    );
    assert_eq!(regenerate(&updated, DATA).unwrap(), updated);
}

#[test]
fn regenerate_rejects_a_source_without_the_table_and_data_that_is_not_unicode_data() {
    assert!(regenerate("fn only() {}\n", DATA).is_err());
    assert!(regenerate(SOURCE, "").is_err());
    assert!(regenerate(SOURCE, "not;enough\n").is_err());
}
