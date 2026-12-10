use super::*;
use crate::text::Direction;
use std::sync::Arc;

fn glyph(text: &str, x: f64, clipped: bool) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: 0.0,
        x1: x + 5.0,
        y1: 10.0,
        origin_x: x,
        origin_y: 0.0,
        size: 10.0,
        direction: Direction::Rightward,
        vertical: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        clipped,
    }
}

fn kept(chars: Vec<TextChar>) -> String {
    let mut chars = chars;
    drop_hidden(&mut chars);
    chars.iter().map(|char| &*char.text).collect()
}

#[test]
fn a_word_with_one_glyph_inside_is_kept_whole() {
    let chars = vec![
        glyph("a", 0.0, false),
        glyph("b", 5.0, true),
        glyph("c", 10.0, true),
    ];
    assert_eq!(kept(chars), "abc");
}

#[test]
fn a_word_with_every_glyph_clipped_is_dropped_and_its_neighbours_stay() {
    let chars = vec![
        glyph("a", 0.0, false),
        glyph(" ", 5.0, false),
        glyph("b", 10.0, true),
        glyph("c", 15.0, true),
        glyph(" ", 20.0, false),
        glyph("d", 25.0, false),
    ];
    assert_eq!(kept(chars), "a  d");
}

#[test]
fn glyphs_of_a_page_with_nothing_clipped_are_all_kept() {
    let chars = vec![glyph("a", 0.0, false), glyph("b", 100.0, false)];
    assert_eq!(kept(chars), "ab");
}
