use super::*;

#[test]
fn a_cmap_file_gives_its_codespaces_and_ranges() {
    let text = "/Parent-H usecmap\n/Ordering (Japan1) def\n/WMode 1 def\n2 begincodespacerange\n<00> <80>\n<8140> <9ffc>\nendcodespacerange\n2 begincidrange\n<20> <7e> 1\n<8140> <817e> 633\nendcidrange\n1 begincidchar\n<80> 97\nendcidchar\n";
    let parsed = parse_cmap(text).unwrap();
    assert_eq!(parsed.parent.as_deref(), Some("Parent-H"));
    assert_eq!(parsed.ordering, "Japan1");
    assert!(parsed.vertical);
    assert_eq!(parsed.codespaces, vec![(1, 0, 0x80), (2, 0x8140, 0x9ffc)]);
    assert_eq!(
        parsed.ranges,
        vec![
            (1, 0x20, 0x7e, 1),
            (1, 0x80, 0x80, 97),
            (2, 0x8140, 0x817e, 633)
        ]
    );
}

#[test]
fn overlapping_ranges_are_refused() {
    let text = "2 begincidrange\n<20> <40> 1\n<30> <50> 20\nendcidrange\n";
    assert!(parse_cmap(text).is_err());
}

#[test]
fn ranges_that_continue_each_other_are_joined() {
    let ranges = [
        (2, 0x8140, 0x8150, 10),
        (2, 0x8151, 0x8160, 27),
        (2, 0x8170, 0x8170, 5),
    ];
    assert_eq!(
        coalesce(&ranges),
        vec![(0x8140, 0x8160, 10), (0x8170, 0x8170, 5)]
    );
}

#[test]
fn a_unicode_map_drops_variation_selectors_and_the_replacement_character() {
    let text = "3 beginbfchar\n<0000> <fffd>\n<0001> <0030fe00>\n<0002> <00280028>\nendbfchar\n1 beginbfrange\n<0010> <0012> <3041>\nendbfrange\n";
    let map = parse_cid_unicode(text);
    assert_eq!(map.get(&0), None);
    assert_eq!(map.get(&1).map(String::as_str), Some("0"));
    assert_eq!(map.get(&2).map(String::as_str), Some("(("));
    assert_eq!(map.get(&0x12).map(String::as_str), Some("\u{3043}"));
    let (digits, texts) = dense_table(&map);
    assert_eq!(digits.len(), 4 * 0x13);
    assert_eq!(digits.get(4..8), Some("0030"));
    assert_eq!(digits.get(0x12 * 4..), Some("3043"));
    assert_eq!(texts, vec![(2, "((".to_string())]);
}
