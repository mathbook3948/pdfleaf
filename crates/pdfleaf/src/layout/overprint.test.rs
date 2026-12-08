use super::*;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64, size: f64) -> TextChar {
    let width = size * 0.5 * text.chars().count() as f64;
    TextChar {
        text: text.to_string(),
        x0: x,
        y0: y - size * 0.2,
        x1: x + width,
        y1: y + size * 0.8,
        origin_x: x,
        origin_y: y,
        size,
        direction: Direction::Rightward,
        vertical: false,
        font: Arc::new(crate::text::FontStyle::default()),
    }
}

fn wide(text: &str, x: f64, y: f64, size: f64) -> TextChar {
    TextChar {
        x1: x + size,
        ..glyph(text, x, y, size)
    }
}

fn texts(chars: &[TextChar]) -> String {
    chars.iter().map(|char| char.text.as_str()).collect()
}

fn word(text: &str, x: f64, y: f64, size: f64, offset: (f64, f64)) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| {
            glyph(
                &char.to_string(),
                x + offset.0 + size * 0.5 * at as f64,
                y + offset.1,
                size,
            )
        })
        .collect()
}

#[test]
fn text_drawn_four_times_with_a_small_shift_each_time_is_kept_once() {
    let mut chars = Vec::new();
    for copy in 0..4 {
        let shift = 0.2 * copy as f64;
        for char in word("Title", 72.0, 700.0, 12.0, (shift, 0.0)) {
            chars.push(char);
        }
    }
    let mut interleaved = Vec::new();
    for at in 0..5 {
        for copy in 0..4 {
            interleaved.push(chars[copy * 5 + at].clone());
        }
    }
    assert_eq!(texts(&dedupe(chars)), "Title");
    assert_eq!(texts(&dedupe(interleaved)), "Title");
}

#[test]
fn a_whole_string_shown_twice_is_kept_once() {
    let mut chars = word("Report", 72.0, 700.0, 10.0, (0.0, 0.0));
    chars.extend(word("Report", 72.0, 700.0, 10.0, (0.0, 0.0)));
    assert_eq!(texts(&dedupe(chars)), "Report");
}

#[test]
fn a_drop_shadow_offset_by_a_fraction_of_the_size_is_left_out() {
    let mut chars = Vec::new();
    for at in 0..4 {
        let x = 72.0 + 10.0 * at as f64;
        chars.push(wide("W", x, 700.0, 20.0));
        chars.push(wide("W", x + 2.0, 698.0, 20.0));
    }
    assert_eq!(dedupe(chars).len(), 4);
}

#[test]
fn a_shadow_shifted_an_eighth_of_the_size_over_a_wide_glyph_is_left_out() {
    let a = wide("A", 100.0, 100.0, 12.0);
    let shadow = wide("A", 101.5, 98.8, 12.0);
    assert_eq!(dedupe(vec![a, shadow]).len(), 1);
}

#[test]
fn a_copy_shifted_by_a_third_of_the_size_is_kept() {
    let a = wide("A", 100.0, 100.0, 12.0);
    let moved = wide("A", 104.0, 100.0, 12.0);
    assert_eq!(dedupe(vec![a, moved]).len(), 2);
}

#[test]
fn adjacent_repeated_letters_are_kept() {
    let chars = word("ll000", 72.0, 700.0, 10.0, (0.0, 0.0));
    assert_eq!(texts(&dedupe(chars)), "ll000");
}

#[test]
fn repeated_cjk_glyphs_set_side_by_side_are_kept() {
    let chars = vec![
        wide("あ", 100.0, 200.0, 10.0),
        wide("あ", 110.0, 200.0, 10.0),
        wide("〜", 120.0, 200.0, 10.0),
        wide("ー", 130.0, 200.0, 10.0),
        wide("ー", 140.0, 200.0, 10.0),
    ];
    assert_eq!(texts(&dedupe(chars)), "ああ〜ーー");
}

#[test]
fn repeated_cjk_glyphs_set_down_a_column_are_kept() {
    let chars = vec![
        wide("あ", 100.0, 200.0, 10.0),
        wide("あ", 100.0, 190.0, 10.0),
        wide("あ", 100.0, 180.0, 10.0),
    ];
    assert_eq!(dedupe(chars).len(), 3);
}

#[test]
fn glyphs_of_different_sizes_at_one_spot_are_kept() {
    let chars = vec![
        glyph("A", 100.0, 100.0, 10.0),
        glyph("A", 100.0, 100.0, 20.0),
        glyph("A", 100.0, 100.0, 40.0),
    ];
    assert_eq!(dedupe(chars).len(), 3);
}

#[test]
fn glyphs_of_different_text_at_one_spot_are_kept() {
    let chars = vec![
        glyph("e", 100.0, 100.0, 10.0),
        glyph("\u{301}", 100.0, 100.0, 10.0),
        glyph("E", 100.0, 100.0, 10.0),
    ];
    assert_eq!(dedupe(chars).len(), 3);
}

#[test]
fn the_same_glyph_in_two_table_cells_is_kept() {
    let chars = vec![
        glyph("7", 100.0, 100.0, 10.0),
        glyph("7", 160.0, 100.0, 10.0),
        glyph("7", 100.0, 88.0, 10.0),
    ];
    assert_eq!(dedupe(chars).len(), 3);
}

#[test]
fn glyphs_that_run_another_way_or_stand_upright_in_a_column_are_kept() {
    let a = glyph("A", 100.0, 100.0, 10.0);
    let mut sideways = a.clone();
    sideways.direction = Direction::Upward;
    let mut vertical = a.clone();
    vertical.vertical = true;
    assert_eq!(dedupe(vec![a, sideways, vertical]).len(), 3);
}

#[test]
fn the_glyph_shown_first_is_the_one_kept() {
    let first = glyph("A", 100.0, 100.0, 10.0);
    let second = glyph("A", 100.3, 100.0, 10.0);
    assert_eq!(dedupe(vec![first.clone(), second]), vec![first]);
}

#[test]
fn glyphs_with_no_usable_place_are_kept() {
    let mut lost = glyph("A", f64::NAN, 100.0, 10.0);
    lost.x1 = f64::NAN;
    let mut flat = glyph("A", 0.0, 0.0, 0.0);
    flat.size = 0.0;
    assert_eq!(
        dedupe(vec![lost.clone(), lost, flat.clone(), flat]).len(),
        4
    );
}

#[test]
fn a_page_of_one_glyph_shown_many_times_at_one_spot_is_fast() {
    let chars: Vec<TextChar> = (0..200_000)
        .map(|at| glyph("A", 100.0 + 0.001 * (at % 7) as f64, 100.0, 10.0))
        .collect();
    assert_eq!(dedupe(chars).len(), 1);
}

#[test]
fn glyphs_far_apart_at_huge_coordinates_are_kept() {
    let chars = vec![
        glyph("A", 1.0e300, 1.0e300, 10.0),
        glyph("A", -1.0e300, 1.0e300, 10.0),
        glyph("A", 1.0e300, 1.0e300, 10.0),
    ];
    assert_eq!(dedupe(chars).len(), 2);
}

#[test]
fn narrow_glyphs_set_one_advance_apart_are_kept_even_when_the_size_is_large() {
    let mut chars = Vec::new();
    for at in 0..4 {
        let mut narrow = glyph("l", 100.0 + 2.4 * at as f64, 100.0, 58.0);
        narrow.x1 = narrow.x0 + 2.4;
        chars.push(narrow);
    }
    assert_eq!(dedupe(chars).len(), 4);
}

#[test]
fn the_same_letter_in_another_font_at_one_spot_is_kept() {
    let a = glyph("A", 100.0, 100.0, 10.0);
    let mut other = a.clone();
    other.font = Arc::new(crate::text::FontStyle {
        name: "Other".to_string(),
        ..Default::default()
    });
    assert_eq!(dedupe(vec![a, other]).len(), 2);
}

#[test]
fn a_glyph_whose_box_is_wider_than_its_neighbours_offset_is_kept() {
    let mut wide_quote = wide("\"", 100.0, 100.0, 80.0);
    wide_quote.x1 = wide_quote.x0 + 44.0;
    let mut narrow_quote = glyph("\"", 122.0, 100.0, 80.0);
    narrow_quote.x1 = narrow_quote.x0 + 23.0;
    assert_eq!(dedupe(vec![wide_quote, narrow_quote]).len(), 2);
}
