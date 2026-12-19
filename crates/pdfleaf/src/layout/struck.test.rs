use std::sync::Arc;

use super::*;
use crate::text::FontStyle;

fn glyph(text: &str, x: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: 97.0,
        x1: x + 6.0,
        y1: 109.0,
        origin_x: x,
        origin_y: 100.0,
        size: 10.0,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn typed(text: &str) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| glyph(&char.to_string(), at as f64 * 6.0))
        .collect()
}

fn line(at: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Horizontal,
        at,
        from,
        to,
        width: 0.0,
    }
}

fn struck(chars: &[TextChar]) -> String {
    chars
        .iter()
        .map(|char| if char.struck { '~' } else { '.' })
        .collect()
}

#[test]
fn a_line_through_a_word_from_its_left_edge_to_its_right_edge_strikes_it_out() {
    let mut chars = typed("an old one");

    mark(&mut chars, &[line(102.5, 18.0, 36.0)]);

    assert_eq!(struck(&chars), "...~~~....");
}

#[test]
fn a_line_through_two_words_strikes_out_the_space_between_them_too() {
    let mut chars = typed("an old one");

    mark(&mut chars, &[line(102.5, 18.0, 60.0)]);

    assert_eq!(struck(&chars), "...~~~~~~~");
}

#[test]
fn an_underline_and_an_overline_strike_nothing_out() {
    let mut chars = typed("an old one");

    mark(
        &mut chars,
        &[line(98.0, 18.0, 36.0), line(108.5, 18.0, 36.0)],
    );

    assert_eq!(struck(&chars), "..........");
}

#[test]
fn a_highlighter_bar_over_a_word_strikes_nothing_out_but_a_thin_line_there_does() {
    let mut highlighted = typed("an old one");
    let mut struck_out = typed("an old one");

    mark(
        &mut highlighted,
        &[Ruling {
            width: 8.0,
            ..line(103.0, 18.0, 36.0)
        }],
    );
    mark(
        &mut struck_out,
        &[Ruling {
            width: 1.0,
            ..line(103.0, 18.0, 36.0)
        }],
    );

    assert_eq!(struck(&highlighted), "..........");
    assert_eq!(struck(&struck_out), "...~~~....");
}

#[test]
fn a_grid_line_that_runs_past_the_text_it_crosses_strikes_nothing_out() {
    let mut chars = typed("37");

    mark(&mut chars, &[line(102.5, -50.0, 300.0)]);

    assert_eq!(struck(&chars), "..");
}

#[test]
fn a_stroke_inside_one_letter_strikes_nothing_out() {
    let mut chars = typed("4%");

    mark(&mut chars, &[line(102.5, 1.5, 5.0)]);

    assert_eq!(struck(&chars), "..");
}

#[test]
fn a_line_that_stops_short_of_the_last_letter_it_crosses_strikes_nothing_out() {
    let mut chars = typed("old");

    mark(&mut chars, &[line(102.5, 0.0, 16.0)]);

    assert_eq!(struck(&chars), "...");
}

#[test]
fn a_glyph_set_sideways_is_never_struck_out() {
    let mut chars = typed("old");
    chars
        .iter_mut()
        .for_each(|char| char.direction = Direction::Upward);

    mark(&mut chars, &[line(102.5, 0.0, 18.0)]);

    assert_eq!(struck(&chars), "...");
}
