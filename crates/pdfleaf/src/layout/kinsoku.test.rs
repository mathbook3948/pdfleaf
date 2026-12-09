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

#[test]
fn small_kana_and_the_prolonged_sound_mark_stay_with_the_character_before() {
    assert_eq!(pulled("\u{4f5c}\u{3095}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{31f0}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{ff6f}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{ff70}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{303b}"), 1);
}

#[test]
fn halfwidth_stops_and_exclamations_cannot_start_a_line() {
    assert_eq!(pulled("\u{4f5c}\u{ff61}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{ff64}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{301b}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{203c}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{2049}"), 1);
}

#[test]
fn vertical_forms_follow_their_horizontal_counterparts() {
    assert_eq!(pulled("\u{4f5c}\u{fe12}"), 1);
    assert_eq!(pulled("\u{4f5c}\u{fe36}"), 1);
    assert_eq!(pulled("\u{fe17}\u{4e00}\u{4e8c}"), 1);
    assert_eq!(pulled("\u{fe35}\u{4e00}\u{4e8c}"), 1);
    assert_eq!(pulled("\u{fe30}\u{4e00}"), 0);
}

#[test]
fn a_white_tortoise_shell_bracket_is_pulled_down_whole() {
    assert_eq!(pulled("\u{301a}\u{4e00}\u{4e8c}"), 1);
}
