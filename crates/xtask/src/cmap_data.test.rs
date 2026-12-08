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
    let (units, texts) = dense_table(&map);
    assert_eq!(units.len(), 0x13);
    assert_eq!(units.get(1), Some(&0x30));
    assert_eq!(units.get(0x12), Some(&0x3043));
    assert_eq!(texts, vec![(2, "((".to_string())]);
}

#[test]
fn numbers_are_written_as_varints_and_zigzag() {
    let mut out = Vec::new();
    for value in [127, 128, 624_485] {
        put_varint(&mut out, value);
    }
    put_zigzag(&mut out, -2);
    put_zigzag(&mut out, 2);
    assert_eq!(out, [0x7F, 0x80, 0x01, 0xE5, 0x8E, 0x26, 3, 4]);
}

#[test]
fn runs_are_written_as_gaps_spans_and_identifier_steps() {
    let mut out = Vec::new();
    encode_runs(
        &mut out,
        &[(0x20, 0x7E, 1), (0x7F, 0x7F, 16), (0x90, 0xA0, 18)],
    );
    assert_eq!(
        out,
        [3, 0x20, 0x5E, 2, 0x00, 0x00, 0x9F, 0x01, 0x10, 0x10, 2]
    );
}

#[test]
fn a_unicode_table_is_written_as_two_byte_planes_and_a_text_list() {
    let mut out = Vec::new();
    encode_unicode_table(&mut out, &[0, 0x3042, 0x41], &[(2, "ab".to_string())]).unwrap();
    assert_eq!(out, [3, 0, 0x30, 0, 0, 0x42, 0x41, 1, 2, 2, b'a', b'b']);
}
