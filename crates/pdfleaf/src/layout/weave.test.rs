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
