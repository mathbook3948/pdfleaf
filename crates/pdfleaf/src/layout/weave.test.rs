use super::*;
use crate::text::Direction;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: y - 2.0,
        x1: x + 11.0,
        y1: y + 9.0,
        origin_x: x,
        origin_y: y,
        size: 11.0,
        direction: Direction::Rightward,
        vertical: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
    }
}

fn row(text: &str, x: f64, y: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| glyph(&char.to_string(), x + 11.0 * at as f64, y))
        .collect()
}

fn read(mut chars: Vec<TextChar>) -> String {
    weave(&mut chars);
    chars.iter().map(|char| &*char.text).collect()
}

#[test]
fn glyphs_of_a_fallback_font_go_back_between_the_glyphs_of_the_body_font() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("fg", 55.0, 100.0));
    chars.extend(row("cde", 22.0, 101.2));
    chars.extend(row("hi", 77.0, 101.2));
    assert_eq!(read(chars), "abcdefghi");
}

#[test]
fn the_fallback_glyphs_may_come_before_the_body_glyphs() {
    let mut chars = row("cd", 22.0, 101.2);
    chars.extend(row("ab", 0.0, 100.0));
    chars.extend(row("ef", 44.0, 100.0));
    assert_eq!(read(chars), "abcdef");
}

#[test]
fn several_lines_each_keep_their_own_glyphs() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("c", 22.0, 101.2));
    chars.extend(row("de", 0.0, 80.0));
    chars.extend(row("f", 22.0, 81.2));
    assert_eq!(read(chars), "abcdef");
}

#[test]
fn text_on_other_baselines_is_left_in_stream_order() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("cd", 22.0, 80.0));
    chars.extend(row("ef", 0.0, 60.0));
    assert_eq!(read(chars), "abcdef");
}

#[test]
fn pieces_far_apart_are_not_one_line() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("cd", 200.0, 100.0));
    chars.extend(row("ef", 80.0, 100.0));
    assert_eq!(read(chars), "abcdef");
}

#[test]
fn a_piece_that_does_not_fit_a_gap_is_left_alone() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("ef", 100.0, 100.0));
    chars.extend(row("cd", 40.0, 100.0));
    assert_eq!(read(chars), "abefcd");
}

#[test]
fn a_piece_that_overlaps_glyphs_is_left_alone() {
    let mut chars = row("abcd", 0.0, 100.0);
    chars.extend(row("xy", 11.0, 100.0));
    assert_eq!(read(chars), "abcdxy");
}

fn small(text: &str, x: f64, y: f64) -> TextChar {
    TextChar {
        size: 7.0,
        x1: x + 7.0,
        ..glyph(text, x, y)
    }
}

fn woven_with_a_neighbor_pair_between() -> Vec<TextChar> {
    let mut chars = row("ab", 0.0, 100.0);
    chars.push(small("+", 300.0, 95.0));
    chars.extend(row("c", 22.0, 101.2));
    chars.extend(row("n", 312.0, 100.0));
    chars
}

#[test]
fn taking_a_piece_from_between_two_others_does_not_join_them() {
    let mut chars = woven_with_a_neighbor_pair_between();
    weave(&mut chars);
    let lines = crate::layout::lines::build(&chars);
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["abc", "+", "n"]);
}

#[test]
fn a_glyph_next_to_a_moved_piece_never_becomes_a_script_of_the_line_it_now_follows() {
    let mut chars = woven_with_a_neighbor_pair_between();
    weave(&mut chars);
    let lines = crate::layout::lines::build(&chars);
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.runs)
            .all(|run| run.style.script == crate::layout::Script::Normal)
    );
}

#[test]
fn only_the_pieces_that_lost_a_neighbor_are_marked_apart() {
    let mut chars = woven_with_a_neighbor_pair_between();
    weave(&mut chars);
    let marks: Vec<(&str, bool)> = chars.iter().map(|char| (&*char.text, char.apart)).collect();
    assert_eq!(
        marks,
        [
            ("a", false),
            ("b", false),
            ("c", false),
            ("+", true),
            ("n", true)
        ]
    );
}

#[test]
fn glyphs_are_neither_lost_nor_repeated() {
    let mut chars = row("ab", 0.0, 100.0);
    chars.extend(row("fg", 55.0, 100.0));
    chars.extend(row("cde", 22.0, 101.2));
    let mut before: Vec<String> = chars.iter().map(|char| char.text.to_string()).collect();
    weave(&mut chars);
    let mut after: Vec<String> = chars.iter().map(|char| char.text.to_string()).collect();
    before.sort();
    after.sort();
    assert_eq!(before, after);
}

fn work_to_weave(mut chars: Vec<TextChar>) -> u64 {
    crate::work::measure(|| weave(&mut chars)).1
}

fn drawn_right_to_left(glyphs: usize) -> Vec<TextChar> {
    (0..glyphs)
        .rev()
        .map(|at| glyph("n", 11.0 * at as f64, 100.0))
        .collect()
}

fn on_many_baselines(glyphs: usize) -> Vec<TextChar> {
    let per_row = 400;
    (0..glyphs)
        .map(|at| {
            glyph(
                "n",
                40.0 * (at % per_row) as f64,
                50.0 + 1.5 * (at / per_row) as f64,
            )
        })
        .collect()
}

fn assert_in_step(shape: fn(usize) -> Vec<TextChar>, size: usize) {
    let small = work_to_weave(shape(size));
    let large = work_to_weave(shape(size * 4));
    assert!(
        large <= 5 * small + 2_000,
        "{small} at {size}, then {large}"
    );
}

#[test]
fn pieces_drawn_right_to_left_cost_in_step_with_their_number() {
    assert_in_step(drawn_right_to_left, 2_000);
}

#[test]
fn pieces_on_many_neighbouring_baselines_cost_in_step_with_their_number() {
    assert_in_step(on_many_baselines, 4_000);
}

#[test]
fn the_work_counter_sees_every_step_of_a_weave() {
    assert!(work_to_weave(drawn_right_to_left(1_000)) > 1_000);
    assert!(work_to_weave(on_many_baselines(1_000)) > 1_000);
}

#[test]
fn pieces_drawn_right_to_left_become_one_line_in_order() {
    let mut chars = drawn_right_to_left(50);
    for (at, char) in chars.iter_mut().enumerate() {
        char.text = format!("{:02}", 49 - at).into();
    }
    weave(&mut chars);
    let texts: Vec<String> = chars.iter().map(|char| char.text.to_string()).collect();
    let expected: Vec<String> = (0..50).map(|at| format!("{at:02}")).collect();
    assert_eq!(texts, expected);
}

#[test]
fn a_piece_that_steps_back_keeps_its_own_order_when_it_joins() {
    let mut mark = glyph("^", 12.0, 100.0);
    mark.x1 = 14.0;
    let mut chars = vec![mark, glyph("c", 10.0, 100.0), glyph("d", 22.0, 100.0)];
    chars.extend(row("ab", -10.0, 100.0));
    assert_eq!(read(chars), "ab^cd");
}
