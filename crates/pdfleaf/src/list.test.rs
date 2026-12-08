use super::*;

fn kind(text: &str) -> Option<Kind> {
    Marker::parse(text).map(|marker| marker.kind())
}

fn is_bullet(text: &str) -> bool {
    kind(text) == Some(Kind::Bullet)
}

fn ordered(text: &str) -> Ordinal {
    match kind(text) {
        Some(Kind::Ordered(ordinal)) => ordinal,
        other => panic!("{text:?} is not an ordered marker: {other:?}"),
    }
}

fn marker(text: &str) -> Marker {
    Marker::parse(text).unwrap()
}

fn bullet_at(nesting: &mut Nesting, x: f64) -> Placed {
    nesting.place(Kind::Bullet, x, 10.0)
}

fn numbered_at(nesting: &mut Nesting, text: &str, x: f64) -> Placed {
    nesting.place(marker(text).kind(), x, 10.0)
}

fn shape(placed: &Placed) -> (usize, &str, bool) {
    (placed.indent, placed.label.as_str(), placed.tight)
}

#[test]
fn every_usual_bullet_glyph_is_a_bullet() {
    for glyph in [
        '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{25AB}', '\u{25CF}', '\u{25CB}', '\u{25A0}',
        '\u{25A1}', '\u{2023}', '\u{2043}', '\u{2219}', '\u{00B7}', '\u{F0B7}', '\u{F0A7}',
        '\u{2013}', '-', '*',
    ] {
        assert!(is_bullet(&format!("{glyph} item")), "{glyph:?}");
    }
}

#[test]
fn a_glyph_without_a_space_after_it_is_not_a_bullet() {
    assert_eq!(kind("-5 degrees"), None);
    assert_eq!(kind("\u{2022}item"), None);
}

#[test]
fn the_marker_takes_the_spaces_after_it() {
    assert_eq!(marker("\u{2022}   item").len(), "\u{2022}   ".len());
    assert_eq!(marker("12. item").len(), 4);
}

#[test]
fn digits_read_with_a_dot_a_bracket_or_both_brackets() {
    for text in ["1. a", "1) a", "(1) a", "42. a"] {
        assert!(ordered(text).number.is_some(), "{text}");
    }
    assert_eq!(ordered("(7) a").delimiter, Delimiter::Wrapped);
    assert_eq!(ordered("7) a").delimiter, Delimiter::Paren);
}

#[test]
fn a_long_number_is_not_a_marker() {
    assert_eq!(kind("2024. A year"), None);
    assert_eq!(kind("3.5 is a number"), None);
}

#[test]
fn letters_read_in_both_cases_and_all_delimiters() {
    assert_eq!(ordered("a. x").letter, Some(1));
    assert_eq!(ordered("C) x").letter, Some(3));
    assert!(ordered("C) x").upper);
    assert_eq!(ordered("(z) x").letter, Some(26));
}

#[test]
fn roman_numerals_read_in_both_cases() {
    assert_eq!(ordered("ii. x").roman, Some(2));
    assert_eq!(ordered("(iv) x").roman, Some(4));
    assert_eq!(ordered("XIV. x").roman, Some(14));
    assert_eq!(kind("XL. x"), None);
    assert_eq!(ordered("XIX. x").roman, Some(19));
    assert_eq!(ordered("iii) x").roman, Some(3));
}

#[test]
fn a_single_roman_letter_is_also_a_letter() {
    let ordinal = ordered("i. x");
    assert_eq!((ordinal.letter, ordinal.roman), (Some(9), Some(1)));
}

#[test]
fn words_and_mixed_case_numerals_are_not_markers() {
    for text in ["did. x", "iiii. x", "iX. x", "ab. x", "mix) x"] {
        assert_eq!(kind(text), None, "{text}");
    }
}

#[test]
fn a_marker_needs_a_space_and_text_after_the_token() {
    assert_eq!(kind("1."), None);
    assert_eq!(kind("a.b x"), None);
}

fn flags(texts: &[(usize, &str)]) -> Vec<bool> {
    let candidates: Vec<(usize, Marker)> = texts
        .iter()
        .map(|(block, text)| (*block, marker(text)))
        .collect();
    confirmed(&candidates)
}

#[test]
fn a_lone_capital_letter_is_not_an_item() {
    assert_eq!(flags(&[(0, "A. Smith wrote")]), [false]);
}

#[test]
fn two_consecutive_letters_are_items() {
    assert_eq!(flags(&[(0, "a. one"), (0, "b. two")]), [true, true]);
    assert_eq!(flags(&[(0, "B. one"), (1, "A. two")]), [true, true]);
}

#[test]
fn letters_of_different_style_do_not_back_each_other() {
    assert_eq!(flags(&[(0, "a. one"), (0, "b) two")]), [false, false]);
    assert_eq!(flags(&[(0, "a. one"), (0, "B. two")]), [false, false]);
}

#[test]
fn letters_far_apart_do_not_back_each_other() {
    assert_eq!(flags(&[(0, "A. one"), (2, "B. two")]), [false, false]);
}

#[test]
fn roman_numerals_need_a_neighbour() {
    assert_eq!(flags(&[(0, "I. Smith")]), [false]);
    assert_eq!(flags(&[(0, "i. one"), (0, "ii. two")]), [true, true]);
}

#[test]
fn a_single_digit_and_a_bracket_needs_a_neighbour() {
    assert_eq!(flags(&[(0, "3) in prose")]), [false]);
    assert_eq!(flags(&[(0, "1) one"), (0, "2) two")]), [true, true]);
    assert_eq!(flags(&[(0, "10) ten")]), [true]);
    assert_eq!(flags(&[(0, "3. strong")]), [true]);
}

#[test]
fn a_bullet_between_letters_does_not_break_the_run() {
    assert_eq!(
        flags(&[(0, "a. one"), (0, "- nested"), (0, "b. two")]),
        [true, true, true]
    );
}

#[test]
fn a_following_line_wraps_under_an_item_only_when_it_is_indented_past_the_marker() {
    assert!(wraps_under(10.0, 10.0, 20.0));
    assert!(!wraps_under(10.0, 10.0, 10.0));
    assert!(!wraps_under(10.0, 10.0, 14.0));
    assert!(!wraps_under(10.0, 10.0, 5.0));
}

#[test]
fn items_at_one_position_make_one_flat_list() {
    let mut nesting = Nesting::default();
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", false));
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", true));
    assert_eq!(shape(&bullet_at(&mut nesting, 12.0)), (0, "- ", true));
}

#[test]
fn an_item_to_the_right_opens_a_level_under_the_marker_width() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 30.0)), (2, "- ", true));
    assert_eq!(shape(&bullet_at(&mut nesting, 50.0)), (4, "- ", true));
    assert_eq!(shape(&bullet_at(&mut nesting, 50.0)), (4, "- ", true));
}

#[test]
fn backing_out_two_levels_at_once_returns_to_the_matching_level() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    bullet_at(&mut nesting, 30.0);
    bullet_at(&mut nesting, 50.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", true));
    bullet_at(&mut nesting, 30.0);
    bullet_at(&mut nesting, 50.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 30.0)), (2, "- ", true));
}

#[test]
fn an_item_between_two_levels_joins_the_shallower_one() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    bullet_at(&mut nesting, 30.0);
    bullet_at(&mut nesting, 50.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 38.0)), (2, "- ", true));
}

#[test]
fn an_item_left_of_the_first_marker_stays_at_the_first_level() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 30.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", true));
}

#[test]
fn a_numbered_list_nested_in_bullets_indents_by_the_bullet_width() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "1. a", 30.0)),
        (2, "1. ", true)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "2. a", 30.0)),
        (2, "2. ", true)
    );
    assert_eq!(shape(&bullet_at(&mut nesting, 50.0)), (5, "- ", true));
}

#[test]
fn a_bullet_list_nested_in_numbers_indents_by_the_number_width() {
    let mut nesting = Nesting::default();
    numbered_at(&mut nesting, "9. a", 10.0);
    numbered_at(&mut nesting, "10. a", 10.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 30.0)), (4, "- ", true));
}

#[test]
fn numbers_count_within_a_level_from_the_first_value() {
    let mut nesting = Nesting::default();
    assert_eq!(
        shape(&numbered_at(&mut nesting, "3. a", 10.0)),
        (0, "3. ", false)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "7) a", 10.0)),
        (0, "4. ", true)
    );
    numbered_at(&mut nesting, "1. a", 30.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "9. a", 10.0)),
        (0, "5. ", true)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "1. a", 30.0)),
        (3, "1. ", true)
    );
}

#[test]
fn letters_and_roman_numerals_count_from_one() {
    let mut nesting = Nesting::default();
    assert_eq!(
        shape(&numbered_at(&mut nesting, "c. a", 10.0)),
        (0, "1. ", false)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "d. a", 10.0)),
        (0, "2. ", true)
    );
    nesting.end();
    assert_eq!(
        shape(&numbered_at(&mut nesting, "(iii) a", 10.0)),
        (0, "1. ", false)
    );
}

#[test]
fn a_different_kind_at_the_same_level_starts_a_new_list() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "4. a", 10.0)),
        (0, "4. ", false)
    );
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", false));
}

#[test]
fn ending_the_list_forgets_every_level() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 10.0);
    bullet_at(&mut nesting, 30.0);
    nesting.end();
    assert_eq!(shape(&bullet_at(&mut nesting, 30.0)), (0, "- ", false));
}

#[test]
fn depth_is_bounded_and_deeper_items_stay_at_the_deepest_level() {
    let mut nesting = Nesting::default();
    let mut last = Placed {
        indent: 0,
        label: String::new(),
        tight: false,
    };
    for step in 0..MAX_DEPTH + 3 {
        last = bullet_at(&mut nesting, 10.0 + 20.0 * step as f64);
    }
    assert_eq!(last.indent, 2 * (MAX_DEPTH - 1));
    assert_eq!(nesting.levels.len(), MAX_DEPTH);
    assert_eq!(shape(&bullet_at(&mut nesting, 10.0)), (0, "- ", true));
}
