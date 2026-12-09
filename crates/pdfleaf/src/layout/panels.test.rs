use super::*;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x: f64, baseline: f64, size: f64, bold: bool) -> Line {
    let width = 0.5 * size * text.chars().count() as f64;
    Line {
        annotation: false,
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

fn grid<'a>(cells: &'a [(usize, &'a Vec<Line>)]) -> Vec<(usize, &'a [Line])> {
    cells
        .iter()
        .map(|(col, lines)| (*col, lines.as_slice()))
        .collect()
}

#[test]
fn cells_that_each_wrap_into_a_paragraph_are_panels() {
    let paragraph = wrapped();
    let cells = [
        (0, &paragraph),
        (1, &paragraph),
        (0, &paragraph),
        (1, &paragraph),
    ];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_heading_over_two_lines_of_words_is_a_panel() {
    let card = headed();
    let cells = [(0, &card), (1, &card), (0, &card), (1, &card)];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_bold_first_line_over_plain_words_is_a_panel() {
    let mut card = wrapped();
    card.truncate(2);
    card.insert(0, line("Fast growth", 0.0, 112.0, 10.0, true));
    let cells = [(0, &card), (1, &card), (0, &card), (1, &card)];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_heading_over_a_short_value_is_not_a_panel() {
    let mut card = short("1,200");
    card.insert(0, line("Sales", 0.0, 112.0, 14.0, true));
    let cells = [(0, &card), (1, &card), (0, &card), (1, &card)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn a_column_of_short_data_next_to_wrapped_cells_is_a_table() {
    let (name, paragraph) = (short("Fees"), wrapped());
    let cells = [
        (0, &name),
        (1, &paragraph),
        (0, &name),
        (1, &paragraph),
        (0, &name),
        (1, &paragraph),
    ];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn a_header_row_over_wrapped_cells_is_still_panels_of_prose_in_most_cells() {
    let (head, paragraph) = (short("Pros"), wrapped());
    let cells = [
        (0, &head),
        (1, &head),
        (0, &paragraph),
        (1, &paragraph),
        (0, &paragraph),
        (1, &paragraph),
    ];
    assert!(are_panels(&grid(&cells), 2));
}

#[test]
fn a_grid_of_short_cells_is_a_table() {
    let cell = short("1,200");
    let cells = [(0, &cell), (1, &cell), (0, &cell), (1, &cell)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn one_line_of_many_words_is_not_a_paragraph() {
    let cell = short("The fees we charge for opening the account");
    let cells = [(0, &cell), (1, &cell), (0, &cell), (1, &cell)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn prose_in_half_of_the_cells_is_not_most_of_them() {
    let (paragraph, cell) = (wrapped(), short("1,200"));
    let cells = [(0, &paragraph), (1, &cell), (0, &paragraph), (1, &cell)];
    assert!(!are_panels(&grid(&cells), 2));
}

#[test]
fn empty_cells_are_not_counted() {
    let (paragraph, empty) = (wrapped(), Vec::new());
    let cells = [(0, &paragraph), (1, &empty), (0, &empty), (1, &paragraph)];
    assert!(are_panels(&grid(&cells), 2));
}
