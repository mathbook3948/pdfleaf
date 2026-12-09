use super::*;

#[test]
fn a_line_starting_with_plain_characters_pulls_nothing() {
    assert_eq!(pulled("\u{4f5c}\u{4e1a}"), 0);
    assert_eq!(pulled("abc"), 0);
    assert_eq!(pulled(""), 0);
}

#[test]
fn a_character_before_a_closing_mark_is_pulled_down_with_it() {
    assert_eq!(pulled("\u{4f5c}\u{3002}\u{4e00}"), 1);
    assert_eq!(pulled("\u{5229}\u{ff0c}\u{4e00}"), 1);
}

#[test]
fn an_opening_bracket_is_pulled_down_whole() {
    assert_eq!(pulled("\u{ff08}\u{ff14}\u{ff09}\u{8d1f}"), 2);
    assert_eq!(pulled("\u{300c}\u{4e00}\u{4e8c}"), 1);
}

#[test]
fn a_run_of_marks_is_counted_up_to_a_bound() {
    assert_eq!(
        pulled("\u{4f5c}\u{3002}\u{3002}\u{3002}\u{3002}\u{3002}\u{3002}"),
        3
    );
}

#[test]
fn a_mark_that_starts_the_text_is_not_counted_itself() {
    assert_eq!(pulled("\u{3002}\u{4e00}"), 0);
}
