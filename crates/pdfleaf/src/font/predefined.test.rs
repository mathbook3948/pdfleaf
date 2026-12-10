use super::*;

#[test]
fn an_ordering_names_its_collection() {
    assert_eq!(Collection::from_ordering(b"GB1"), Some(Collection::Gb1));
    assert_eq!(Collection::from_ordering(b"CNS1"), Some(Collection::Cns1));
    assert_eq!(
        Collection::from_ordering(b"Japan1"),
        Some(Collection::Japan1)
    );
    assert_eq!(
        Collection::from_ordering(b"Korea1"),
        Some(Collection::Korea1)
    );
    assert_eq!(Collection::from_ordering(b"KR"), Some(Collection::Kr));
    assert_eq!(Collection::Kr.ordering(), "KR");
    assert_eq!(Collection::from_ordering(b"Identity"), None);
}

#[test]
fn each_collection_turns_identifiers_into_text() {
    assert_eq!(Collection::Gb1.unicode(940).as_deref(), Some("\u{554A}"));
    assert_eq!(Collection::Cns1.unicode(595).as_deref(), Some("\u{4E00}"));
    assert_eq!(Collection::Japan1.unicode(843).as_deref(), Some("\u{3042}"));
    assert_eq!(
        Collection::Korea1.unicode(1086).as_deref(),
        Some("\u{AC00}")
    );
    assert_eq!(Collection::Japan1.unicode(34).as_deref(), Some("A"));
    assert_eq!(Collection::Kr.unicode(0x0B13).as_deref(), Some("\u{D55C}"));
    assert_eq!(Collection::Kr.unicode(0x0161).as_deref(), Some("\u{AD6D}"));
    assert_eq!(Collection::Kr.unicode(0x075F).as_deref(), Some("\u{C5B4}"));
}

#[test]
fn identifiers_outside_a_collection_have_no_text() {
    assert_eq!(Collection::Gb1.unicode(0), None);
    assert_eq!(Collection::Gb1.unicode(u32::MAX), None);
    assert_eq!(Collection::Korea1.unicode(1 << 31), None);
    assert_eq!(Collection::Kr.unicode(u32::MAX), None);
}

#[test]
fn an_identifier_of_several_characters_gives_all_of_them() {
    assert_eq!(Collection::Korea1.unicode(0x200F).as_deref(), Some("(("));
}

#[test]
fn a_range_table_finds_the_code_and_its_distance() {
    let ranges = [10, 20, 100, 30, 30, 500, 50, 60, 7];
    assert_eq!(lookup_range(&ranges, 9), None);
    assert_eq!(lookup_range(&ranges, 10), Some(100));
    assert_eq!(lookup_range(&ranges, 15), Some(105));
    assert_eq!(lookup_range(&ranges, 20), Some(110));
    assert_eq!(lookup_range(&ranges, 21), None);
    assert_eq!(lookup_range(&ranges, 30), Some(500));
    assert_eq!(lookup_range(&ranges, 55), Some(12));
    assert_eq!(lookup_range(&ranges, 61), None);
    assert_eq!(lookup_range(&[], 5), None);
}

#[test]
fn a_vertical_cmap_builds_on_its_horizontal_one() {
    let chain = LegacyChain::find("ETenms-B5-V").expect("chain");
    assert!(chain.is_vertical());
    assert_eq!(chain.collection(), Some(Collection::Cns1));
    assert_eq!(chain.layers().len(), 3);
    assert!(LegacyChain::find("ETenms-B5-X").is_none());
}
