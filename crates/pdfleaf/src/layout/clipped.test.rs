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
        mirrored: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn kept(chars: Vec<TextChar>) -> String {
    let mut chars = chars;
    drop_hidden(&mut chars, &mut Vec::new());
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

#[test]
fn the_clipped_glyphs_of_a_kept_word_collapse_onto_the_clip_edge_and_stay_glued() {
    let mut chars = vec![
        glyph("a", 0.0, false),
        glyph("b", 5.0, true),
        glyph("c", 10.0, true),
    ];
    for char in &mut chars[1..] {
        char.clip = Some([0.0, 0.0, 8.0, 10.0]);
    }
    let mut inks = vec![Ink::BLACK; 3];
    drop_hidden(&mut chars, &mut inks);
    clamp(&mut chars);
    let boxes: Vec<(f64, f64)> = chars.iter().map(|char| (char.x0, char.x1)).collect();
    assert_eq!(boxes, vec![(0.0, 5.0), (5.0, 10.0), (8.0, 8.0)]);
    assert!(chars.windows(2).all(|pair| glued(&pair[0], &pair[1])));
}

#[test]
fn a_glyph_the_clip_leaves_less_than_half_of_is_clamped_and_the_rest_keep_their_box() {
    let mut chars = vec![
        glyph("a", 0.0, false),
        glyph("b", 5.0, false),
        glyph("c", 10.0, true),
    ];
    chars[1].clip = Some([0.0, 0.0, 9.0, 10.0]);
    chars[2].clip = Some([0.0, 0.0, 11.0, 10.0]);
    drop_hidden(&mut chars, &mut Vec::new());
    clamp(&mut chars);
    let boxes: Vec<(f64, f64)> = chars.iter().map(|char| (char.x0, char.x1)).collect();
    assert_eq!(boxes, vec![(0.0, 5.0), (5.0, 10.0), (10.0, 11.0)]);
}
