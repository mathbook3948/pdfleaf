use super::*;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x: f64, baseline: f64, size: f64, bold: bool) -> Line {
    let width = 0.5 * size * text.chars().count() as f64;
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.into(),
        runs: plain_runs(text),
        rect: Rect {
            x0: x,
            y0: baseline - 0.2 * size,
            x1: x + width,
            y1: baseline + 0.8 * size,
        },
        baseline,
        size,
        font: Arc::new(FontStyle {
            bold,
            ..FontStyle::default()
        }),
        first_word: 0.5 * size * text.split(' ').next().unwrap_or("").chars().count() as f64,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
    }
}

fn wrapped() -> Vec<Line> {
    [
        "our team grew fast this",
        "year and shipped three",
        "products to customers.",
    ]
    .iter()
    .enumerate()
    .map(|(at, text)| line(text, 0.0, 100.0 - 12.0 * at as f64, 10.0, false))
    .collect()
}

fn headed() -> Vec<Line> {
    let mut lines = vec![line("Fast growth", 0.0, 120.0, 14.0, false)];
    lines.extend(wrapped().into_iter().take(2));
    lines
}

fn short(text: &str) -> Vec<Line> {
    vec![line(text, 0.0, 100.0, 10.0, false)]
}

fn grid<'a>(cells: &'a [(usize, usize, &'a Vec<Line>)]) -> Vec<(usize, usize, &'a [Line])> {
    cells
        .iter()
        .map(|(row, col, lines)| (*row, *col, lines.as_slice()))
        .collect()
}

fn bold_head() -> Vec<Line> {
    let mut card = wrapped();
    card.truncate(2);
    card.insert(0, line("Fast growth", 0.0, 112.0, 10.0, true));
    card
}

#[test]
fn a_heading_over_two_lines_of_words_is_a_panel() {
    let card = headed();
    let cells = [(0, 0, &card), (0, 1, &card), (1, 0, &card), (1, 1, &card)];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_bold_first_line_over_plain_words_is_a_panel() {
    let card = bold_head();
    let cells = [(0, 0, &card), (0, 1, &card), (1, 0, &card), (1, 1, &card)];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_heading_over_a_short_value_is_not_a_panel() {
    let mut card = short("1,200");
    card.insert(0, line("Sales", 0.0, 112.0, 14.0, true));
    let cells = [(0, 0, &card), (0, 1, &card), (1, 0, &card), (1, 1, &card)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn wrapped_cells_without_headings_are_a_table_of_prose() {
    let paragraph = wrapped();
    let cells = [
        (0, 0, &paragraph),
        (0, 1, &paragraph),
        (1, 0, &paragraph),
        (1, 1, &paragraph),
        (2, 0, &paragraph),
        (2, 1, &paragraph),
    ];
    assert!(!are_panels(&grid(&cells), 3));
}

#[test]
fn a_header_row_of_short_labels_makes_a_table_even_over_headed_cells() {
    let (head, card) = (short("Pros"), headed());
    let cells = [
        (0, 0, &head),
        (0, 1, &head),
        (1, 0, &card),
        (1, 1, &card),
        (2, 0, &card),
        (2, 1, &card),
    ];
    assert!(!are_panels(&grid(&cells), 3));
}

#[test]
fn a_first_column_of_short_labels_makes_a_table() {
    let (label, paragraph, empty) = (short("Cost"), wrapped(), Vec::new());
    let cells = [
        (0, 0, &empty),
        (0, 1, &paragraph),
        (1, 0, &label),
        (1, 1, &paragraph),
        (2, 0, &label),
        (2, 1, &paragraph),
    ];
    assert!(!are_panels(&grid(&cells), 3));
}

#[test]
fn a_single_row_of_wrapped_columns_is_panels() {
    let paragraph = wrapped();
    let cells = [(0, 0, &paragraph), (0, 1, &paragraph)];
    assert!(are_panels(&grid(&cells), 1));
}

#[test]
fn a_single_row_of_short_labels_is_a_table() {
    let cell = short("1,200");
    let cells = [(0, 0, &cell), (0, 1, &cell)];
    assert!(!are_panels(&grid(&cells), 1));
}

#[test]
fn a_grid_of_short_cells_is_a_table() {
    let cell = short("1,200");
    let cells = [(0, 0, &cell), (0, 1, &cell), (1, 0, &cell), (1, 1, &cell)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn headed_cells_in_half_of_the_cells_are_not_most_of_them() {
    let (card, paragraph) = (headed(), wrapped());
    let cells = [
        (0, 0, &card),
        (0, 1, &paragraph),
        (1, 0, &card),
        (1, 1, &paragraph),
    ];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn empty_cells_are_not_counted() {
    let (card, empty) = (headed(), Vec::new());
    let cells = [(0, 0, &card), (0, 1, &empty), (1, 0, &empty), (1, 1, &card)];
    assert!(are_panels(&grid(&cells), 2));
}
