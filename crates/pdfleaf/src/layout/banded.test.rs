use super::*;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const SIZE: f64 = 10.0;

fn line(text: &str, x: f64, baseline: f64) -> Line {
    let width = 5.0 * text.chars().count() as f64;
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.into(),
        runs: plain_runs(text),
        rect: Rect {
            x0: x,
            y0: baseline - 2.0,
            x1: x + width,
            y1: baseline + 8.0,
        },
        baseline,
        size: SIZE,
        font: Arc::new(FontStyle::default()),
        first_word: width,
        bullet: 0,
        splits_word: false,
        words: vec![(x, x + width)],
    }
}

fn band(top: f64, bottom: f64) -> [Ruling; 2] {
    [top, bottom].map(|at| Ruling {
        orientation: Orientation::Horizontal,
        at,
        from: 50.0,
        to: 400.0,
        width: 0.0,
    })
}

fn zebra() -> Vec<Ruling> {
    [(150.0, 120.0), (90.0, 60.0), (30.0, 0.0)]
        .iter()
        .flat_map(|(top, bottom)| band(*top, *bottom))
        .collect()
}

fn table(rows: &[&[(usize, &str, f64)]]) -> Table {
    let mut cells = Vec::new();
    for (row, entries) in rows.iter().enumerate() {
        for (col, text, baseline) in entries.iter() {
            cells.push(Cell {
                row,
                col: *col,
                row_span: 1,
                col_span: 1,
                lines: vec![line(text, 60.0 + 150.0 * *col as f64, *baseline)],
            });
        }
    }
    Table {
        rect: Rect {
            x0: 60.0,
            y0: 0.0,
            x1: 380.0,
            y1: 160.0,
        },
        rows: rows.len(),
        cols: 2,
        cells,
    }
}

fn texts(table: &Table) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new(); table.cols]; table.rows];
    for cell in &table.cells {
        let text: Vec<&str> = cell.lines.iter().map(|line| line.text.as_str()).collect();
        rows[cell.row][cell.col] = text.join(" ");
    }
    rows
}

#[test]
fn the_lines_of_a_band_are_one_row_whatever_the_aligned_rows_were() {
    let split = table(&[
        &[(0, "Item", 135.0), (1, "Covers", 135.0)],
        &[(0, "Fees", 80.0), (1, "charged each", 80.0)],
        &[(1, "month of the year", 68.0)],
        &[(0, "Limits", 45.0), (1, "sent in a day", 45.0)],
    ]);
    let banded = reband(vec![split], &zebra());
    assert_eq!(
        texts(&banded[0]),
        vec![
            vec!["Item", "Covers"],
            vec!["Fees", "charged each month of the year"],
            vec!["Limits", "sent in a day"],
        ]
    );
}

#[test]
fn a_table_beyond_the_width_of_the_bands_is_left_alone() {
    let mut wide = table(&[
        &[(0, "Fees", 100.0), (1, "charged each", 100.0)],
        &[(1, "month of the year", 85.0)],
    ]);
    wide.rect.x1 = 500.0;
    let kept = reband(vec![wide.clone()], &zebra());
    assert_eq!(kept[0], wide);
}

#[test]
fn rows_that_each_hold_an_entry_are_not_merged_into_a_band() {
    let full = table(&[
        &[(0, "Item", 150.0), (1, "Covers", 150.0)],
        &[(0, "Marital", 110.0), (1, "Single", 110.0)],
        &[(0, "Spouse", 95.0), (1, "Not on file", 95.0)],
    ]);
    let kept = reband(vec![full.clone()], &zebra());
    assert_eq!(kept[0], full);
}

#[test]
fn a_line_across_the_edge_of_a_band_leaves_the_table_as_it_was() {
    let crossing = table(&[
        &[(0, "Fees", 100.0), (1, "charged", 100.0)],
        &[(1, "each month", 89.0)],
    ]);
    let kept = reband(vec![crossing.clone()], &zebra());
    assert_eq!(kept[0], crossing);
}

#[test]
fn a_row_that_sits_partly_over_the_bands_is_left_as_it_was() {
    let straddling = table(&[
        &[(0, "Item", 150.0), (1, "Covers", 170.0)],
        &[(0, "Fees", 100.0), (1, "charged", 100.0)],
    ]);
    let kept = reband(vec![straddling.clone()], &zebra());
    assert_eq!(kept[0], straddling);
}

#[test]
fn a_table_with_no_bands_is_left_as_it_was() {
    let plain = table(&[&[(0, "Fees", 100.0), (1, "charged", 100.0)]]);
    assert_eq!(reband(vec![plain.clone()], &[])[0], plain);
}

#[test]
fn a_table_with_a_spanning_cell_is_left_as_it_was() {
    let mut spanning = table(&[&[(0, "Fees", 100.0), (1, "charged", 100.0)]]);
    spanning.cells[0].col_span = 2;
    assert_eq!(reband(vec![spanning.clone()], &zebra())[0], spanning);
}
