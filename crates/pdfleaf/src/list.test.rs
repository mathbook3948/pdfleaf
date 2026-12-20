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

fn spread(x: f64, y: f64, size: f64) -> Spread {
    Spread {
        x,
        text: None,
        top: y,
        bottom: y,
        size,
    }
}

fn next_row(nesting: &Nesting) -> f64 {
    nesting.last.map_or(500.0, |(_, y)| y - 20.0)
}

fn bullet_at(nesting: &mut Nesting, x: f64) -> Placed {
    let y = next_row(nesting);
    nesting.place(Kind::Bullet, spread(x, y, 10.0))
}

fn numbered_at(nesting: &mut Nesting, text: &str, x: f64) -> Placed {
    let y = next_row(nesting);
    nesting.place(marker(text).kind(), spread(x, y, 10.0))
}

fn numbered_beside(nesting: &mut Nesting, text: &str, x: f64) -> Placed {
    let y = nesting.last.map_or(500.0, |(_, y)| y);
    nesting.place(marker(text).kind(), spread(x, y, 10.0))
}

fn shape(placed: &Placed) -> (usize, &str, bool) {
    (placed.indent, placed.label.as_str(), placed.tight)
}

#[test]
fn every_usual_bullet_glyph_is_a_bullet() {
    for glyph in [
        '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{25AB}', '\u{25CF}', '\u{25CB}', '\u{25A0}',
        '\u{25A1}', '\u{2023}', '\u{2043}', '\u{2219}', '\u{00B7}', '\u{F0B7}', '\u{F0A7}',
        '\u{F0D8}', '\u{F0FC}', '\u{F06C}', '\u{F06E}', '\u{F071}', '\u{F0A8}', '\u{2013}', '-',
        '*',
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
    assert_eq!(ordered("C) x").face, Face::Upper);
    assert_eq!(ordered("(z) x").letter, Some(26));
}

#[test]
fn hangul_letters_read_in_their_own_order() {
    assert_eq!(ordered("\u{AC00}. x").letter, Some(1));
    assert_eq!(ordered("\u{B098}) x").letter, Some(2));
    assert_eq!(ordered("(\u{D558}) x").letter, Some(14));
    assert_eq!(ordered("\u{B2E4}. x").face, Face::Hangul);
    assert_eq!(kind("\u{AC01}. x"), None);
    assert_eq!(kind("\u{AC00}\u{B098}. x"), None);
}

#[test]
fn roman_numeral_characters_read_as_roman_numerals() {
    assert_eq!(ordered("\u{2160}. x").roman, Some(1));
    assert_eq!(ordered("\u{2163}. x").face, Face::Upper);
    assert_eq!(ordered("(\u{217B}) x").roman, Some(12));
    assert_eq!(ordered("\u{2171}. x").face, Face::Lower);
    assert_eq!(
        flags(&[(0, "\u{2170}. one"), (1, "\u{2171}. two")]),
        [true, true]
    );
}

#[test]
fn a_roman_numeral_character_with_no_delimiter_is_a_marker_only_beside_its_sibling() {
    assert_eq!(
        flags(&[
            (0, "\u{2160} \u{C11C}\u{B860}"),
            (1, "\u{2161} \u{BCF8}\u{B860}")
        ]),
        [true, true]
    );
    assert_eq!(flags(&[(0, "\u{2160} \u{C11C}\u{B860}")]), [false]);
}

#[test]
fn consecutive_hangul_letters_are_items_and_a_lone_one_is_not() {
    assert_eq!(
        flags(&[(0, "\u{AC00}. one"), (1, "\u{B098}. two")]),
        [true, true]
    );
    assert_eq!(flags(&[(0, "\u{AC00}. one")]), [false]);
    assert_eq!(
        flags(&[(0, "a. one"), (1, "\u{B098}. two")]),
        [false, false]
    );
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
    let spots = vec![spot(0.0, 0); candidates.len()];
    confirmed(&candidates, &spots)
}

fn spot(x: f64, structure: usize) -> Spot {
    Spot {
        x,
        size: 10.0,
        margin: x,
        lines: 3,
        structure,
        hangs: true,
        pressed: false,
    }
}

fn across(placed: &[(usize, &str, f64, usize)]) -> Vec<bool> {
    let candidates: Vec<(usize, Marker)> = placed
        .iter()
        .map(|(block, text, _, _)| (*block, marker(text)))
        .collect();
    let spots: Vec<Spot> = placed.iter().map(|(_, _, x, at)| spot(*x, *at)).collect();
    confirmed(&candidates, &spots)
}

#[test]
fn a_lone_capital_letter_is_not_an_item() {
    assert_eq!(flags(&[(0, "A. Smith wrote")]), [false]);
}

#[test]
fn two_consecutive_letters_are_items() {
    assert_eq!(flags(&[(0, "a. one"), (0, "b. two")]), [true, true]);
    assert_eq!(flags(&[(0, "A. one"), (1, "B. two")]), [true, true]);
}

#[test]
fn a_descending_pair_does_not_back_each_other() {
    assert_eq!(flags(&[(0, "B. one"), (1, "A. two")]), [false, false]);
    assert_eq!(
        flags(&[(0, "\u{2462} a"), (1, "\u{2461} b"), (2, "\u{2460} c")]),
        [false, false, false]
    );
    assert_eq!(
        flags(&[(0, "\u{2460} a"), (1, "\u{2462} b")]),
        [false, false]
    );
}

#[test]
fn a_restart_keeps_every_marker_that_has_an_ascending_neighbour() {
    assert_eq!(
        flags(&[
            (0, "\u{2460} a"),
            (1, "\u{2461} b"),
            (2, "\u{2460} c"),
            (3, "\u{2461} d"),
        ]),
        [true, true, true, true]
    );
}

#[test]
fn letters_of_different_style_do_not_back_each_other() {
    assert_eq!(flags(&[(0, "a. one"), (0, "b) two")]), [false, false]);
    assert_eq!(flags(&[(0, "a. one"), (0, "B. two")]), [false, false]);
}

#[test]
fn letters_far_apart_do_not_back_each_other() {
    assert_eq!(
        across(&[(0, "A. one", 0.0, 0), (20, "B. two", 0.0, 0)]),
        [false, false]
    );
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
fn a_nested_numbered_list_that_does_not_start_at_one_is_set_off_by_a_blank_line() {
    let mut nesting = Nesting::default();
    numbered_at(&mut nesting, "7. a", 10.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "8. b", 30.0)),
        (3, "8. ", false)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "9. c", 30.0)),
        (3, "9. ", true)
    );
    let mut nesting = Nesting::default();
    numbered_at(&mut nesting, "7. a", 10.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "1. b", 30.0)),
        (3, "1. ", true)
    );
    let mut nesting = Nesting::default();
    numbered_at(&mut nesting, "7. a", 10.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 30.0)), (3, "- ", true));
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
        shape(&numbered_at(&mut nesting, "4. a", 10.0)),
        (0, "4. ", true)
    );
    numbered_at(&mut nesting, "1. a", 30.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "5. a", 10.0)),
        (0, "5. ", true)
    );
    assert_eq!(
        shape(&numbered_at(&mut nesting, "1. a", 30.0)),
        (3, "1. ", true)
    );
}

#[test]
fn a_number_that_is_not_the_next_one_starts_a_new_list_at_its_value() {
    assert_eq!(
        labels(&["1. a", "2. a", "5. a", "6. a"]),
        ["1. ", "2. ", "5) ", "6) "]
    );
    assert_eq!(
        labels(&["1. a", "2. a", "1. a", "2. a"]),
        ["1. ", "2. ", "1) ", "2) "]
    );
    assert_eq!(labels(&["3. a", "2. a", "1. a"]), ["3. ", "2) ", "1. "]);
    assert_eq!(
        labels(&["\u{FF11}. a", "\u{FF12}. a", "\u{FF11}. a", "\u{FF12}. a"]),
        ["1. ", "2. ", "1) ", "2) "]
    );
}

#[test]
fn a_restarted_list_is_apart_from_the_list_before_it() {
    let mut nesting = Nesting::default();
    let mut put = |text: &str| shape(&numbered_at(&mut nesting, text, 10.0)).2;
    assert!(!put("1. a"));
    assert!(put("2. a"));
    assert!(!put("1. a"));
    assert!(put("2. a"));
    assert!(!put("2. a"));
}

#[test]
fn a_marker_that_is_not_a_number_in_digits_is_a_dash_that_keeps_its_marker() {
    for text in [
        "i. a",
        "v) a",
        "X. a",
        "(l) a",
        "c. a",
        "D. a",
        "m) a",
        "\u{2460} a",
        "\u{4E00}\u{3001} a",
    ] {
        let mut nesting = Nesting::default();
        assert_eq!(
            shape(&numbered_at(&mut nesting, text, 10.0)),
            (0, "- ", false),
            "{text}"
        );
        assert_eq!(marker(text).dropped(), 0, "{text}");
    }
    assert_eq!(marker("12. a").dropped(), 4);
    assert_eq!(marker("\u{2022} a").dropped(), "\u{2022} ".len());
}

#[test]
fn a_list_of_digits_after_a_list_of_letters_is_not_a_second_delimiter() {
    assert_eq!(
        labels(&["a) x", "b) y", "1) z", "2) w"]),
        ["- ", "- ", "1. ", "2. "]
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

fn run_of(size: usize) -> Vec<(usize, Marker)> {
    (0..size).map(|_| (0, marker("a) x"))).collect()
}

#[test]
fn backing_costs_a_fixed_number_of_lookups_per_marker() {
    let (keep, lookups) = confirm(&run_of(1000));
    assert!(keep.iter().all(|kept| !kept));
    assert_eq!(lookups, 2 * 1000);
    let (_, doubled) = confirm(&run_of(2000));
    assert_eq!(doubled, 2 * lookups);
}

#[test]
fn a_two_way_marker_looks_up_each_reading_once_per_neighbour() {
    let (keep, lookups) = confirm(&[(0, marker("i) x")), (0, marker("ii) y"))]);
    assert_eq!(keep, [true, true]);
    assert!(lookups <= 2 * 4 + 2 * 2);
}

#[test]
fn a_run_is_indexed_apart_from_the_runs_around_it() {
    assert_eq!(flags(&[(0, "a. x"), (50, "b. y")]), [false, false]);
}

#[test]
fn letters_apart_by_a_few_blocks_of_body_text_are_items() {
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (3, "c. y", 72.0, 0)]),
        [true, true]
    );
    assert_eq!(
        across(&[(0, "ii) x", 72.0, 0), (4, "iii) y", 72.5, 0)]),
        [true, true]
    );
}

#[test]
fn letters_apart_are_not_items_when_something_else_stands_between_or_they_do_not_line_up() {
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (3, "c. y", 72.0, 1)]),
        [false, false]
    );
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (3, "c. y", 120.0, 0)]),
        [false, false]
    );
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (30, "c. y", 72.0, 0)]),
        [false, false]
    );
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (3, "d. y", 72.0, 0)]),
        [false, false]
    );
    assert_eq!(
        across(&[(0, "b. x", 72.0, 0), (3, "C. y", 72.0, 0)]),
        [false, false]
    );
}

fn lettered_run(count: usize) -> Vec<bool> {
    let texts: Vec<String> = (0..count)
        .map(|at| format!("{}. x", char::from(b'a' + (at % 26) as u8)))
        .collect();
    let placed: Vec<(usize, &str, f64, usize)> = texts
        .iter()
        .enumerate()
        .map(|(at, text)| (at * 3, text.as_str(), 72.0, 0))
        .collect();
    across(&placed)
}

#[test]
fn bridging_costs_a_fixed_amount_of_work_for_each_marker() {
    let (kept, small) = crate::work::measure(|| lettered_run(1000));
    assert!(kept.iter().all(|kept| *kept));
    let (_, large) = crate::work::measure(|| lettered_run(2000));
    assert!(large * 100 <= small * 201, "{small} {large}");
}

fn row(text: &str, x0: f64, width: f64, first_word: f64) -> Line {
    use crate::layout::Rect;
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.to_string(),
        runs: Vec::new(),
        rect: Rect {
            x0,
            y0: 0.0,
            x1: x0 + width,
            y1: 10.0,
        },
        baseline: 0.0,
        size: 10.0,
        font: Default::default(),
        first_word,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
    }
}

#[test]
fn a_narrow_line_that_left_no_room_for_the_next_word_is_run_on() {
    let above = row("1. sub one", 36.0, 50.0, 10.0);
    let next = row("word", 36.0, 20.0, 20.0);
    assert!(runs_on(&above, &next, 90.0));
    assert!(!runs_on(&above, &next, 200.0));
}

#[test]
fn a_wide_line_that_left_no_room_for_the_next_word_is_run_on() {
    let above = row("a full line of text", 36.0, 500.0, 10.0);
    let next = row("word", 36.0, 20.0, 20.0);
    assert!(runs_on(&above, &next, 540.0));
    assert!(!runs_on(&above, &next, 600.0));
}

#[test]
fn a_line_with_room_left_or_one_left_of_the_line_above_is_not_run_on() {
    let next = row("word", 36.0, 20.0, 20.0);
    assert!(!runs_on(&row("short", 36.0, 100.0, 10.0), &next, 200.0));
    let above = row("a full line of text", 60.0, 480.0, 10.0);
    assert!(!runs_on(&above, &next, 540.0));
}

#[test]
fn a_line_after_a_bare_marker_is_not_run_on() {
    let next = row("word", 36.0, 20.0, 20.0);
    assert!(!runs_on(&row("1.", 36.0, 500.0, 10.0), &next, 540.0));
    assert!(!runs_on(&row("\u{2022}", 36.0, 500.0, 10.0), &next, 540.0));
}

#[test]
fn a_sentence_end_frees_the_next_line_to_start_an_item() {
    let next = row("3. The", 36.0, 30.0, 10.0);
    let open = row("a full line of text that goes on and on", 36.0, 500.0, 10.0);
    assert!(continues_sentence(&open, &next, 540.0));
    for ended in ["the end.", "the end;", "the end:", "the end?"] {
        let above = row(ended, 36.0, 500.0, 10.0);
        assert!(runs_on(&above, &next, 540.0));
        assert!(!continues_sentence(&above, &next, 540.0), "{ended}");
    }
}

#[test]
fn an_item_takes_a_flush_line_only_when_the_line_above_was_full() {
    let first = row("1. a full line of text", 36.0, 500.0, 10.0);
    let flush = row("word", 36.0, 20.0, 20.0);
    assert!(joins_item(&first, &first, &flush, 540.0, false));
    assert!(!joins_item(&first, &first, &flush, 600.0, false));
    let left = row("word", 10.0, 20.0, 20.0);
    assert!(!joins_item(&first, &first, &left, 540.0, false));
    let indented = row("word", 60.0, 20.0, 20.0);
    assert!(joins_item(&first, &first, &indented, 600.0, false));
}

#[test]
fn an_item_after_a_single_full_line_item_takes_only_an_indented_line() {
    let first = row("1. a full line of text", 36.0, 500.0, 10.0);
    let flush = row("word", 36.0, 20.0, 20.0);
    assert!(!joins_item(&first, &first, &flush, 540.0, true));
    let indented = row("word", 60.0, 20.0, 20.0);
    assert!(joins_item(&first, &first, &indented, 540.0, true));
}

fn sibling(open: &str, open_x: f64, next: &str, next_x: f64) -> bool {
    follows(&marker(open), open_x, &marker(next), next_x, 10.0)
}

#[test]
fn the_next_number_at_the_same_position_is_a_sibling() {
    assert!(sibling("1. a", 36.0, "2. b", 36.0));
    assert!(sibling("1. a", 36.0, "2. b", 38.0));
    assert!(sibling("9) a", 36.0, "10) b", 36.0));
    assert!(sibling("(1) a", 36.0, "(2) b", 36.0));
}

#[test]
fn a_number_that_is_not_the_next_one_in_the_same_style_and_place_is_no_sibling() {
    assert!(!sibling("1. a", 36.0, "3. b", 36.0));
    assert!(!sibling("2. a", 36.0, "1. b", 36.0));
    assert!(!sibling("1. a", 36.0, "2) b", 36.0));
    assert!(!sibling("1. a", 36.0, "(2) b", 36.0));
    assert!(!sibling("1. a", 36.0, "2. b", 50.0));
}

#[test]
fn letters_and_bullets_are_never_siblings() {
    assert!(!sibling("A. Smith", 36.0, "B. Jones", 36.0));
    assert!(!sibling("a) x", 36.0, "b) y", 36.0));
    assert!(!sibling("i. x", 36.0, "ii. y", 36.0));
    assert!(!sibling("- x", 36.0, "- y", 36.0));
    assert!(!sibling("1. x", 36.0, "- y", 36.0));
}

fn number_of(text: &str) -> Option<u32> {
    ordered(text).number
}

#[test]
fn fullwidth_digits_and_letters_read_as_their_ascii_values() {
    assert_eq!(number_of("\u{FF11}\u{FF0E} a"), Some(1));
    assert_eq!(number_of("\u{FF12}\u{FF09} a"), Some(2));
    assert_eq!(number_of("\u{FF08}\u{FF13}\u{FF09} a"), Some(3));
    assert_eq!(number_of("(\u{FF14}) a"), Some(4));
    assert_eq!(number_of("\u{FF11}\u{FF10}. a"), Some(10));
    assert_eq!(ordered("\u{FF41}\u{FF09} x").letter, Some(1));
    assert_eq!(ordered("\u{FF08}\u{FF22}\u{FF09} x").face, Face::Upper);
    assert_eq!(
        ordered("\u{FF11}\u{FF0E} a").style(),
        ordered("1. a").style()
    );
}

#[test]
fn a_bare_fullwidth_letter_or_digit_is_a_marker_when_a_space_follows() {
    assert_eq!(ordered("\u{FF41} x").delimiter, Delimiter::Bare);
    assert_eq!(ordered("\u{FF41}\u{3000}x").letter, Some(1));
    assert_eq!(number_of("\u{FF12} x"), Some(2));
    assert_eq!(kind("\u{FF41}x"), None);
    assert_eq!(kind("a x"), None);
    assert_eq!(kind("\u{FF41}\u{FF42} x"), None);
}

#[test]
fn the_ideographic_space_ends_a_marker_like_a_space() {
    assert_eq!(
        marker("1.\u{3000}\u{3000}item").len(),
        "1.\u{3000}\u{3000}".len()
    );
    assert_eq!(
        marker("\u{25CF}\u{3000}item").len(),
        "\u{25CF}\u{3000}".len()
    );
}

#[test]
fn circled_numbers_read_their_value_from_one_to_fifty() {
    assert_eq!(number_of("\u{2460} a"), Some(1));
    assert_eq!(number_of("\u{2473} a"), Some(20));
    assert_eq!(number_of("\u{3251} a"), Some(21));
    assert_eq!(number_of("\u{325F} a"), Some(35));
    assert_eq!(number_of("\u{32B1} a"), Some(36));
    assert_eq!(number_of("\u{32BF} a"), Some(50));
    assert_eq!(ordered("\u{2460} a").delimiter, Delimiter::Circled);
}

#[test]
fn parenthesized_and_full_stop_numbers_read_as_wrapped_and_dotted() {
    assert_eq!(number_of("\u{2474} a"), Some(1));
    assert_eq!(ordered("\u{2487} a").delimiter, Delimiter::Wrapped);
    assert_eq!(number_of("\u{2487} a"), Some(20));
    assert_eq!(number_of("\u{2488} a"), Some(1));
    assert_eq!(ordered("\u{249B} a").delimiter, Delimiter::Dot);
    assert_eq!(number_of("\u{249B} a"), Some(20));
}

#[test]
fn cjk_numerals_read_up_to_ninety_nine() {
    for (text, value) in [
        ("\u{4E00}\u{3001} a", 1),
        ("\u{4E5D}\u{3001} a", 9),
        ("\u{5341}\u{3001} a", 10),
        ("\u{5341}\u{4E00}\u{3001} a", 11),
        ("\u{4E8C}\u{5341}\u{3001} a", 20),
        ("\u{4E8C}\u{5341}\u{4E09}\u{3001} a", 23),
        ("\u{FF08}\u{4E94}\u{FF09} a", 5),
        ("(\u{4E09}) a", 3),
    ] {
        assert_eq!(number_of(text), Some(value), "{text}");
    }
    assert_eq!(kind("\u{3007}\u{3001} a"), None);
    assert_eq!(kind("\u{4E00}\u{4E00}\u{3001} a"), None);
    assert_eq!(kind("\u{5341}\u{5341}\u{3001} a"), None);
    assert_eq!(kind("\u{4E8C}\u{5341}\u{4E09}\u{5341}\u{3001} a"), None);
}

#[test]
fn cjk_markers_may_be_followed_by_text_without_a_space() {
    assert_eq!(number_of("\u{4E00}\u{3001}is"), Some(1));
    assert_eq!(number_of("1\u{3001}is"), Some(1));
    assert_eq!(number_of("\u{FF11}\u{FF0E}is"), Some(1));
    assert_eq!(number_of("\u{FF08}\u{4E00}\u{FF09}is"), Some(1));
    assert_eq!(number_of("\u{2460}is"), Some(1));
    assert_eq!(marker("\u{2460}is").len(), "\u{2460}".len());
    assert_eq!(marker("\u{4E00}\u{3001}is").len(), "\u{4E00}\u{3001}".len());
}

#[test]
fn ascii_markers_and_section_numbers_still_need_their_space() {
    assert_eq!(kind("1.is"), None);
    assert_eq!(kind("(1)is"), None);
    assert_eq!(kind("\u{FF11}\u{FF0E}\u{FF11} a"), None);
    assert_eq!(kind("\u{FF11}\u{FF0E}\u{FF11}"), None);
    assert_eq!(kind("\u{FF11}\u{3001}\u{FF12}\u{3001}\u{FF13}"), None);
    assert_eq!(kind("\u{4E00}\u{3001}\u{4E8C}\u{3001}\u{4E09}"), None);
    assert_eq!(kind("\u{4E00}\u{5E74}\u{306F}"), None);
    assert_eq!(kind("\u{FF08}\u{6CE8}\u{FF09}is"), None);
    assert_eq!(kind("\u{2460}\u{2461}"), None);
}

#[test]
fn a_sequence_of_fullwidth_letters_is_confirmed() {
    assert_eq!(
        flags(&[(0, "\u{FF41} x"), (1, "\u{FF42} y"), (1, "\u{FF43} z"),]),
        [true, true, true]
    );
    assert_eq!(flags(&[(0, "\u{FF41} x")]), [false]);
    assert_eq!(
        flags(&[(0, "\u{FF41} x"), (0, "\u{FF43} z")]),
        [false, false]
    );
}

#[test]
fn fullwidth_and_ascii_digits_back_each_other() {
    assert_eq!(
        flags(&[(0, "\u{FF11}\u{FF09} x"), (0, "2) y")]),
        [true, true]
    );
    assert_eq!(flags(&[(0, "\u{FF11}\u{FF09} x")]), [false]);
    assert_eq!(flags(&[(0, "\u{FF11}\u{FF0E} x")]), [true]);
}

#[test]
fn a_single_circled_number_is_not_an_item_whatever_its_value() {
    assert_eq!(flags(&[(0, "\u{2460} x")]), [false]);
    assert_eq!(flags(&[(0, "\u{2473} x")]), [false]);
    assert_eq!(flags(&[(0, "\u{2460}x")]), [false]);
}

#[test]
fn circled_numbers_in_sequence_are_items() {
    assert_eq!(
        flags(&[(0, "\u{2460} x"), (0, "\u{2461} y"), (0, "\u{2462} z")]),
        [true, true, true]
    );
    assert_eq!(
        flags(&[(0, "\u{2460} x"), (0, "\u{2462} z")]),
        [false, false]
    );
    assert_eq!(
        flags(&[(0, "\u{2460} x"), (0, "\u{2474} y")]),
        [false, false]
    );
    assert_eq!(flags(&[(0, "\u{2474} x"), (0, "\u{2475} y")]), [true, true]);
    assert_eq!(flags(&[(0, "\u{2488} x"), (0, "\u{2489} y")]), [true, true]);
}

#[test]
fn cjk_numerals_need_a_neighbour_even_when_large() {
    assert_eq!(flags(&[(0, "\u{4E00}\u{3001}is")]), [false]);
    assert_eq!(flags(&[(0, "\u{5341}\u{3001}is")]), [false]);
    assert_eq!(
        flags(&[(0, "\u{4E00}\u{3001}x"), (0, "\u{4E8C}\u{3001}y")]),
        [true, true]
    );
    assert_eq!(
        flags(&[(0, "\u{5341}\u{3001}x"), (0, "\u{5341}\u{4E00}\u{3001}y")]),
        [true, true]
    );
    assert_eq!(
        flags(&[
            (0, "\u{FF08}\u{4E00}\u{FF09}x"),
            (0, "\u{FF08}\u{4E8C}\u{FF09}y")
        ]),
        [true, true]
    );
}

#[test]
fn cjk_numerals_and_digits_do_not_back_each_other() {
    assert_eq!(
        flags(&[(0, "\u{4E00}\u{3001}x"), (0, "2\u{3001}y")]),
        [false, false]
    );
}

#[test]
fn fullwidth_bullets_are_bullets_with_or_without_a_space() {
    for glyph in ['\u{30FB}', '\u{25C6}', '\u{25C7}', '\u{203B}', '\u{25CE}'] {
        assert!(is_bullet(&format!("{glyph} item")), "{glyph:?}");
        assert!(is_bullet(&format!("{glyph}item")), "{glyph:?}");
    }
    for glyph in ['\u{25CF}', '\u{25CB}', '\u{25A0}', '\u{25A1}'] {
        assert!(is_bullet(&format!("{glyph}item")), "{glyph:?}");
    }
    assert_eq!(marker("\u{30FB}item").len(), "\u{30FB}".len());
}

#[test]
fn a_glyph_that_repeats_is_not_a_bullet() {
    assert_eq!(
        kind("\u{25CB}\u{25CB}\u{682A}\u{5F0F}\u{4F1A}\u{793E}"),
        None
    );
    assert_eq!(kind("\u{30FB}"), None);
    assert_eq!(kind("\u{30FB} "), None);
}

#[test]
fn a_loose_bullet_needs_another_of_its_glyph_beside_it() {
    assert_eq!(flags(&[(0, "\u{30FB}item")]), [false]);
    assert_eq!(flags(&[(0, "\u{203B} note")]), [false]);
    assert_eq!(
        flags(&[(0, "\u{30FB}one"), (0, "\u{30FB}two")]),
        [true, true]
    );
    assert_eq!(
        flags(&[(0, "\u{30FB}one"), (1, "\u{30FB}two")]),
        [true, true]
    );
    assert_eq!(
        flags(&[(0, "\u{30FB}one"), (0, "\u{25C6}two")]),
        [false, false]
    );
    assert_eq!(
        flags(&[(0, "\u{30FB}one"), (3, "\u{30FB}two")]),
        [false, false]
    );
    assert_eq!(flags(&[(0, "\u{25CF}one")]), [false]);
    assert_eq!(flags(&[(0, "\u{25CF} one")]), [true]);
}

#[test]
fn a_bare_fullwidth_marker_line_is_a_marker_only_line() {
    assert!(is_bare_marker("\u{FF41}"));
    assert!(is_bare_marker("\u{2460}"));
    assert!(is_bare_marker("\u{30FB}"));
    assert!(!is_bare_marker("\u{4E00}\u{5E74}"));
}

#[test]
fn loose_bullets_cost_one_lookup_per_glyph() {
    let run: Vec<(usize, Marker)> = (0..1000).map(|_| (0, marker("\u{30FB}x"))).collect();
    let (keep, lookups) = confirm(&run);
    assert!(keep.iter().all(|kept| *kept));
    assert_eq!(lookups, 1);
}

#[test]
fn the_next_circled_or_fullwidth_number_in_the_same_place_is_a_sibling() {
    assert!(sibling("\u{2460}a", 72.0, "\u{2461}b", 72.0));
    assert!(sibling(
        "\u{FF11}\u{FF0E}a",
        72.0,
        "\u{FF12}\u{FF0E}b",
        72.0
    ));
    assert!(!sibling(
        "\u{4E00}\u{3001}a",
        72.0,
        "\u{FF12}\u{FF0E}b",
        72.0
    ));
}

fn labels(texts: &[&str]) -> Vec<String> {
    let mut nesting = Nesting::default();
    texts
        .iter()
        .map(|text| numbered_at(&mut nesting, text, 10.0).label)
        .collect()
}

#[test]
fn a_change_of_marker_kind_starts_a_new_list() {
    let mut nesting = Nesting::default();
    let mut put = |text: &str| shape(&numbered_at(&mut nesting, text, 10.0)).2;
    assert!(!put("\u{2461} a"));
    assert!(put("\u{2462} a"));
    assert!(!put("\u{FF41} a"));
    assert!(put("\u{FF42} a"));
    assert!(!put("\u{4E00}\u{3001} a"));
    assert!(put("\u{4E8C}\u{3001} a"));
    assert!(!put("1. a"));
    assert!(!put("a. a"));
    assert!(put("b. a"));
    assert!(!put("2. a"));
    assert!(put("3. a"));
    assert!(!put("\u{FF13}. a"));
    assert!(put("\u{FF14}. a"));
    assert!(!put("(1) a"));
    assert!(put("(2) a"));
    assert!(!put("3) a"));
    assert!(!put("1. a"));
}

#[test]
fn a_new_list_counts_from_its_own_first_marker() {
    assert_eq!(
        labels(&[
            "\u{FF12}. a",
            "\u{FF13}. a",
            "(2) a",
            "(3) a",
            "5) a",
            "6) a"
        ]),
        ["2. ", "3. ", "2) ", "3) ", "5. ", "6. "]
    );
}

#[test]
fn a_repeated_value_starts_a_new_run_for_weak_markers() {
    assert_eq!(
        flags(&[
            (0, "\u{2460} x"),
            (1, "\u{2460} y"),
            (1, "\u{2461} z"),
            (1, "\u{2462} w"),
        ]),
        [false, true, true, true]
    );
    assert_eq!(
        flags(&[(0, "a) x"), (0, "a) y"), (0, "b) z")]),
        [false, true, true]
    );
}

#[test]
fn weak_markers_need_a_neighbour_one_step_away_not_a_repeat() {
    assert_eq!(flags(&[(0, "b) x"), (0, "b) y")]), [false, false]);
    assert_eq!(
        flags(&[(0, "a) x"), (0, "b) y"), (0, "a) z"), (0, "b) w")]),
        [true, true, true, true]
    );
}

fn list_count(labels: &[String]) -> usize {
    let mut count = 0;
    let mut open: Option<char> = None;
    for label in labels {
        let closer = label.trim_end().chars().last();
        if open != closer {
            count += 1;
            open = closer;
        }
    }
    count
}

#[test]
fn ordered_lists_that_follow_each_other_close_with_alternating_delimiters() {
    let result = labels(&["1. a", "2. a", "1) a", "2) a", "(1) a", "(2) a", "1. a"]);
    assert_eq!(result, ["1. ", "2. ", "1) ", "2) ", "1. ", "2. ", "1) "]);
    assert_eq!(list_count(&result), 4);
}

#[test]
fn a_bullet_list_between_ordered_lists_resets_the_delimiter() {
    let mut nesting = Nesting::default();
    let put = |nesting: &mut Nesting, text: &str| numbered_at(nesting, text, 10.0).label;
    assert_eq!(put(&mut nesting, "1. a"), "1. ");
    assert_eq!(put(&mut nesting, "1) a"), "1) ");
    assert_eq!(bullet_at(&mut nesting, 10.0).label, "- ");
    assert_eq!(put(&mut nesting, "1. a"), "1. ");
}

#[test]
fn adjacent_lists_of_different_shapes_close_with_alternating_bullets() {
    let mut nesting = Nesting::default();
    let mut labels = Vec::new();
    labels.push(bullet_at(&mut nesting, 10.0).label);
    labels.push(bullet_at(&mut nesting, 10.0).label);
    for text in ["a. x", "b. x", "A. x", "B. x", "a. x"] {
        labels.push(numbered_at(&mut nesting, text, 10.0).label);
    }
    labels.push(bullet_at(&mut nesting, 10.0).label);
    assert_eq!(labels, ["- ", "- ", "* ", "* ", "- ", "- ", "* ", "- "]);
}

#[test]
fn a_lettered_list_after_a_numbered_one_starts_with_the_usual_bullet() {
    let mut nesting = Nesting::default();
    numbered_at(&mut nesting, "1. x", 10.0);
    assert_eq!(numbered_at(&mut nesting, "a. x", 10.0).label, "- ");
}

#[test]
fn a_sibling_list_at_a_deeper_level_alternates_too() {
    let mut nesting = Nesting::default();
    let mut put = |text: &str, x: f64| numbered_at(&mut nesting, text, x).label;
    assert_eq!(put("1. a", 10.0), "1. ");
    assert_eq!(put("1. a", 30.0), "1. ");
    assert_eq!(put("2. a", 30.0), "2. ");
    assert_eq!(put("1) a", 30.0), "1) ");
    assert_eq!(put("2. a", 10.0), "2. ");
}

#[test]
fn a_bullet_or_a_number_alone_is_a_marker_alone() {
    for text in ["\u{2022}", "\u{F0B7}", " \u{25AA} ", "1.", "(a)", "iii."] {
        assert!(is_marker_alone(text), "{text:?}");
    }
}

#[test]
fn the_characters_a_cell_or_a_line_also_holds_are_not_a_marker_alone() {
    for text in ["-", "*", "\u{2013}", "", "word", "1", "a b"] {
        assert!(!is_marker_alone(text), "{text:?}");
    }
}

#[test]
fn a_glyph_is_a_marker_by_itself_with_the_plain_characters_too() {
    for glyph in ["\u{2022}", "-", "*", "\u{2013}", " \u{2022}"] {
        assert!(is_marker_glyph(glyph), "{glyph:?}");
    }
    for glyph in ["a", "x", "", "OT"] {
        assert!(!is_marker_glyph(glyph), "{glyph:?}");
    }
}

#[test]
fn a_one_line_block_or_an_indented_start_does_not_bridge_letters() {
    let candidates = [(0, marker("b. x")), (3, marker("c. y"))];
    let alone = |lines: usize, margin: f64| {
        let spot = Spot {
            x: 72.0,
            size: 10.0,
            margin,
            lines,
            structure: 0,
            hangs: true,
            pressed: false,
        };
        confirmed(&candidates, &[spot, spot])
    };
    assert_eq!(alone(4, 72.0), [true, true]);
    assert_eq!(alone(1, 72.0), [false, false]);
    assert_eq!(alone(4, 50.0), [false, false]);
}

#[test]
fn a_marker_that_already_has_a_neighbour_does_not_reach_across_body_text() {
    assert_eq!(
        across(&[
            (0, "a. x", 72.0, 0),
            (1, "b. y", 72.0, 0),
            (4, "c. z", 72.0, 0),
        ]),
        [true, true, false]
    );
}

#[test]
fn items_in_one_row_share_a_level_whatever_their_x() {
    let mut nesting = Nesting::default();
    assert_eq!(
        shape(&numbered_beside(&mut nesting, "1. a", 100.0)),
        (0, "1. ", false)
    );
    for (text, x, label) in [
        ("2. a", 170.0, "2. "),
        ("3. a", 240.0, "3. "),
        ("4. a", 310.0, "4. "),
    ] {
        let placed = numbered_beside(&mut nesting, text, x);
        assert_eq!(shape(&placed), (0, label, true));
    }
}

#[test]
fn a_row_that_follows_a_row_nests_by_its_x_like_any_item() {
    let mut nesting = Nesting::default();
    numbered_beside(&mut nesting, "1. a", 100.0);
    numbered_beside(&mut nesting, "2. a", 170.0);
    assert_eq!(shape(&bullet_at(&mut nesting, 120.0)), (3, "- ", true));
}

#[test]
fn an_item_that_matches_a_recorded_position_other_than_the_first_is_a_sibling() {
    let mut nesting = Nesting::default();
    numbered_beside(&mut nesting, "1. a", 100.0);
    numbered_beside(&mut nesting, "2. a", 170.0);
    assert_eq!(
        shape(&numbered_at(&mut nesting, "3. a", 172.0)),
        (0, "3. ", true)
    );
}

#[test]
fn an_item_higher_than_the_row_before_it_starts_over() {
    let mut nesting = Nesting::default();
    numbered_beside(&mut nesting, "1. a", 100.0);
    numbered_beside(&mut nesting, "2. a", 170.0);
    let y = nesting.last.map_or(0.0, |(_, y)| y) + 40.0;
    let placed = nesting.place(marker("3. a").kind(), spread(300.0, y, 10.0));
    assert_eq!(shape(&placed), (0, "3. ", false));
}

#[test]
fn a_column_whose_first_item_sits_beside_the_last_of_the_column_before_is_one_level() {
    let mut nesting = Nesting::default();
    for _ in 0..6 {
        assert_eq!(shape(&bullet_at(&mut nesting, 72.0)).0, 0);
    }
    let y = nesting.last.map_or(0.0, |(_, y)| y);
    assert_eq!(
        shape(&nesting.place(Kind::Bullet, spread(320.0, y, 11.0))).0,
        0
    );
    for _ in 0..4 {
        assert_eq!(shape(&bullet_at(&mut nesting, 320.0)).0, 0);
    }
}

#[test]
fn an_item_right_of_every_marker_position_of_a_level_still_nests() {
    let mut nesting = Nesting::default();
    bullet_at(&mut nesting, 72.0);
    let y = nesting.last.map_or(0.0, |(_, y)| y);
    nesting.place(Kind::Bullet, spread(320.0, y, 10.0));
    assert_eq!(shape(&bullet_at(&mut nesting, 340.0)).0, 2);
}

#[test]
fn a_second_row_of_choices_filled_only_in_the_second_column_stays_flat() {
    let mut nesting = Nesting::default();
    numbered_beside(&mut nesting, "1. a", 72.0);
    numbered_beside(&mut nesting, "2. a", 250.0);
    for (text, x) in [("3. a", 250.0), ("4. a", 72.0), ("5. a", 250.0)] {
        assert_eq!(shape(&numbered_at(&mut nesting, text, x)).0, 0);
    }
}

#[test]
fn a_number_in_square_brackets_is_a_marker_kept_in_the_text() {
    let ordinal = ordered("[12] Smith, J. A study.");
    assert_eq!(ordinal.number, Some(12));
    assert_eq!(ordinal.delimiter, Delimiter::Squared);
    assert!(!marker("[12] Smith").kind().is_numbered());
    assert_eq!(kind("[a] letter"), None);
    assert_eq!(kind("[x] done"), None);
}

fn item_with_text(nesting: &mut Nesting, x: f64, text: f64, top: f64, bottom: f64) -> Placed {
    nesting.place(
        Kind::Bullet,
        Spread {
            x,
            text: Some(text),
            top,
            bottom,
            size: 10.0,
        },
    )
}

fn flow(x: f64, top: f64, lines: usize) -> Flow {
    Flow {
        x,
        top,
        lines,
        size: 10.0,
    }
}

#[test]
fn a_paragraph_at_the_text_of_an_item_goes_on_it() {
    let mut nesting = Nesting::default();
    let placed = item_with_text(&mut nesting, 72.0, 90.0, 500.0, 488.0);
    let inside = nesting.inside(flow(90.0, 460.0, 3), Some(72.0), None);
    assert_eq!(inside, Some(placed.label.len()));
}

#[test]
fn a_paragraph_at_the_text_of_an_item_whose_marker_hangs_left_of_the_body_stays_apart() {
    let mut nesting = Nesting::default();
    item_with_text(&mut nesting, 54.0, 72.0, 500.0, 488.0);
    assert_eq!(nesting.inside(flow(72.0, 460.0, 3), Some(72.0), None), None);
}

#[test]
fn a_lone_line_at_the_text_of_an_item_goes_on_it_only_one_line_pitch_under_it() {
    let mut nesting = Nesting::default();
    item_with_text(&mut nesting, 72.0, 90.0, 500.0, 488.0);
    assert_eq!(nesting.inside(flow(90.0, 460.0, 1), Some(72.0), None), None);
    assert!(
        nesting
            .inside(flow(90.0, 476.0, 1), Some(72.0), None)
            .is_some()
    );
}

#[test]
fn a_lone_line_set_apart_at_the_text_of_an_item_goes_on_it_when_the_next_item_carries_on() {
    let first = Spread {
        text: Some(90.0),
        ..spread(72.0, 500.0, 10.0)
    };
    let next = |nesting: &mut Nesting, text: &str| {
        nesting.place(marker("1. first").kind(), first);
        nesting.inside(
            flow(90.0, 460.0, 1),
            Some(72.0),
            Some((marker(text).kind(), 72.0)),
        )
    };
    assert!(next(&mut Nesting::default(), "2. second").is_some());
    assert_eq!(next(&mut Nesting::default(), "4. fourth"), None);
    assert_eq!(next(&mut Nesting::default(), "- bullet"), None);
    let mut nesting = Nesting::default();
    nesting.place(marker("1. first").kind(), first);
    let after = Some((marker("2. second").kind(), 120.0));
    assert_eq!(
        nesting.inside(flow(90.0, 460.0, 1), Some(72.0), after),
        None
    );
}

#[test]
fn the_only_item_of_a_nested_list_is_an_item() {
    let placed = [
        (0, "3. River", 72.0, 0),
        (0, "4. Grew", 72.0, 0),
        (0, "a) Quiet", 90.0, 0),
        (1, "5. Town", 72.0, 0),
    ];
    assert_eq!(across(&placed), [true, true, true, true]);
    let deeper = [
        (0, "1. One", 72.0, 0),
        (0, "2. Two", 72.0, 0),
        (1, "a) Flood", 90.0, 0),
        (2, "i. Read", 108.0, 0),
    ];
    assert_eq!(across(&deeper), [true, true, true, true]);
}

#[test]
fn a_lone_letter_that_is_not_further_in_or_not_first_stays_text() {
    let flush = [
        (0, "1. One", 72.0, 0),
        (0, "2. Two", 72.0, 0),
        (0, "a) Quiet", 72.0, 0),
    ];
    assert_eq!(across(&flush), [true, true, false]);
    let later = [
        (0, "1. One", 72.0, 0),
        (0, "2. Two", 72.0, 0),
        (0, "c) Quiet", 90.0, 0),
    ];
    assert_eq!(across(&later), [true, true, false]);
    let far = [
        (0, "1. One", 72.0, 0),
        (0, "2. Two", 72.0, 0),
        (3, "a) Quiet", 90.0, 0),
    ];
    assert_eq!(across(&far), [true, true, false]);
    let alone = [(0, "a) Quiet", 90.0, 0)];
    assert_eq!(across(&alone), [false]);
}

#[test]
fn an_indented_paragraph_after_an_item_that_starts_with_an_initial_stays_text() {
    let candidates = [
        (0, marker("1. One")),
        (0, marker("2. Two")),
        (1, marker("A. Smith")),
    ];
    let mut spots = vec![spot(72.0, 0), spot(72.0, 0), spot(90.0, 0)];
    spots[2].hangs = false;
    assert_eq!(confirmed(&candidates, &spots), [true, true, false]);
}

#[test]
fn a_dotted_outline_number_is_a_marker_that_keeps_its_text() {
    let marker = Marker::parse("1.2. Cover the furniture").unwrap();
    assert!(marker.is_weak());
    assert!(!marker.kind().is_numbered());
    assert_eq!(marker.dropped(), 0);
    assert!(Marker::parse("2.1.3. Third level").is_some());
    assert!(Marker::parse("3.5 percent").is_none());
    assert!(Marker::parse("1..2. Odd").is_none());
}
