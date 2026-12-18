use std::sync::Arc;

use super::*;
use crate::layout::aligned::tests::line;
use crate::layout::aligned::tests::row;
use crate::layout::blocks::Leading;
use crate::layout::tables::Panels;
use crate::layout::tables::Table;
use crate::text::FontStyle;

fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    super::super::detect(lines, &Leading::default())
}

fn fused(words: &[&str], at: &[f64], right: bool, baseline: f64) -> Line {
    let spans: Vec<(f64, f64)> = words
        .iter()
        .zip(at)
        .map(|(word, at)| {
            let width = 5.0 * word.chars().count() as f64;
            match right {
                true => (at - width, *at),
                false => (*at, at + width),
            }
        })
        .collect();
    let text = words.join(" ");
    let mut made = line(&text, spans[0].0, baseline);
    made.rect.x1 = spans[spans.len() - 1].1;
    made.words = spans;
    made
}

const PITCH: [f64; 3] = [220.0, 245.0, 270.0];

fn sheet(heads: &[&str], rows: &[[&str; 3]]) -> Vec<Line> {
    let lefts: Vec<f64> = PITCH.iter().map(|at| at - 15.0).collect();
    let mut lines = vec![
        line("Region", 72.0, 700.0),
        fused(heads, &lefts, false, 700.0),
    ];
    for (at, cells) in rows.iter().enumerate() {
        let baseline = 680.0 - 20.0 * at as f64;
        lines.push(line("North", 72.0, baseline));
        lines.push(fused(cells, &PITCH, true, baseline));
    }
    lines
}

const FIGURES: [[&str; 3]; 4] = [
    ["332", "79", "4841"],
    ["297", "821", "14"],
    ["24", "353", "930"],
    ["3140", "5", "757"],
];

#[test]
fn figures_set_a_word_space_apart_in_every_row_are_one_column_each() {
    let (tables, _, _) = detect(sheet(&["Q1", "Q2", "Q3"], &FIGURES));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 4);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1", "Q2", "Q3"],);
    assert_eq!(tables[0].rows()[1], vec!["North", "332", "79", "4841"]);
    assert_eq!(tables[0].rows()[4], vec!["North", "3140", "5", "757"]);
}

#[test]
fn left_aligned_figures_are_cut_as_well() {
    let lefts = [200.0, 225.0, 250.0];
    let mut lines = vec![
        line("Region", 72.0, 700.0),
        fused(&["Q1", "Q2", "Q3"], &lefts, false, 700.0),
    ];
    for (at, cells) in [["10", "20", "30"], ["11", "21", "31"], ["12", "22", "32"]]
        .iter()
        .enumerate()
    {
        let baseline = 680.0 - 20.0 * at as f64;
        lines.push(line("North", 72.0, baseline));
        lines.push(fused(cells, &lefts, false, baseline));
    }
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[1], vec!["North", "10", "20", "30"]);
}

#[test]
fn rows_that_differ_in_the_number_of_figures_stay_in_one_cell() {
    let mut rows = FIGURES;
    rows[2] = ["24", "353", ""];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &rows);
    let at = lines.len() - 2;
    lines[at] = fused(&["24", "353"], &[245.0, 270.0], true, 640.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 2);
}

#[test]
fn figures_whose_edges_do_not_line_up_stay_in_one_cell() {
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    let at = lines.len() - 1;
    lines[at] = fused(&["3140", "5", "757"], &[220.0, 251.0, 270.0], true, 620.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 2);
}

#[test]
fn two_rows_are_too_few_to_cut_a_cell() {
    let lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES[..2]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 2);
}

#[test]
fn two_rows_under_a_header_whose_words_line_up_with_their_figures_are_cut() {
    let mut lines = vec![
        line("Region", 72.0, 700.0),
        fused(&["Q1", "Q2", "Q3"], &PITCH, true, 700.0),
    ];
    for (at, cells) in FIGURES[..2].iter().enumerate() {
        let baseline = 680.0 - 20.0 * at as f64;
        lines.push(line("North", 72.0, baseline));
        lines.push(fused(cells, &PITCH, true, baseline));
    }
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 4);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1", "Q2", "Q3"]);
    assert_eq!(tables[0].rows()[2], vec!["North", "297", "821", "14"]);
}

#[test]
fn figures_set_no_wider_than_a_word_space_apart_are_not_cut() {
    let tight = [[1, 234], [2, 345], [3, 456], [4, 567]];
    let mut lines = vec![line("Region", 72.0, 700.0), line("Amount", 200.0, 700.0)];
    for (at, cells) in tight.iter().enumerate() {
        let baseline = 680.0 - 20.0 * at as f64;
        let words = [cells[0].to_string(), cells[1].to_string()];
        let text = format!("{} {}", words[0], words[1]);
        let mut made = line(&text, 200.0, baseline);
        made.words = vec![(200.0, 205.0), (207.5, 227.5)];
        lines.push(line("North", 72.0, baseline));
        lines.push(made);
    }
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 2);
}

fn cells_of(tables: &[Table]) -> Vec<Vec<String>> {
    tables
        .iter()
        .flat_map(|table| table.rows())
        .map(|row| row.iter().map(|cell| cell.text.clone()).collect())
        .collect()
}

fn prose_rows(cells: [&str; 4]) -> Vec<Line> {
    let mut lines = row(&["Event", "Note"], &[72.0, 200.0], 700.0);
    for (at, cell) in cells.iter().enumerate() {
        let baseline = 680.0 - 20.0 * at as f64;
        lines.push(line("Launch", 72.0, baseline));
        lines.push(line(cell, 200.0, baseline));
    }
    lines
}

#[test]
fn prose_that_holds_several_numbers_stays_in_one_cell() {
    let lines = prose_rows([
        "between 12 and 15",
        "between 11 and 19",
        "between 13 and 17",
        "between 14 and 16",
    ]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].cols, 2);
    assert_eq!(tables[0].rows()[1][1], "between 12 and 15");
}

#[test]
fn dates_stay_in_one_cell() {
    let lines = prose_rows([
        "12 March 2024",
        "15 April 2024",
        "20 June 2024",
        "18 May 2024",
    ]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].cols, 2);
    assert_eq!(tables[0].rows()[2][1], "15 April 2024");
}

#[test]
fn number_ranges_stay_in_one_cell() {
    let lines = prose_rows(["10-20", "30-40", "50-60", "70-80"]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].cols, 2);
    assert_eq!(tables[0].rows()[3][1], "50-60");
}

#[test]
fn a_figures_row_alone_is_never_cut() {
    let lines = vec![
        line("Total", 72.0, 700.0),
        fused(&["332", "479", "484"], &PITCH, true, 700.0),
    ];
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert!(rest.iter().any(|line| line.text == "332 479 484"));
}

fn names(rows: &[(&str, &str)]) -> Vec<Line> {
    let mut lines = row(&["Name", "Details"], &[72.0, 140.0], 700.0);
    for (at, (name, city)) in rows.iter().enumerate() {
        let baseline = 680.0 - 20.0 * at as f64;
        lines.push(line(name, 72.0, baseline));
        lines.push(fused(&[city, "Land"], &[140.0, 190.0], false, baseline));
    }
    lines
}

#[test]
fn text_that_starts_at_one_place_after_words_that_end_at_another_is_a_column() {
    let lines = names(&[
        ("Anna", "Berlin"),
        ("Christopher", "Rome"),
        ("Bo", "Madrid"),
        ("Tom", "Oslo"),
    ]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[2], vec!["Christopher", "Rome", "Land"]);
}

#[test]
fn text_set_at_a_word_space_after_words_of_one_width_is_not_cut() {
    let lines = names(&[
        ("Anna", "Berlin"),
        ("Bob", "Parisx"),
        ("Bo", "Madrid"),
        ("Tom", "Oslox!"),
    ]);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(cells_of(&tables)[1], vec!["Anna", "Berlin Land"]);
}

fn monospace(mut line: Line) -> Line {
    line.font = Arc::new(FontStyle {
        monospace: true,
        ..FontStyle::default()
    });
    line
}

fn phones(at: &[f64]) -> Vec<Line> {
    let mut lines = row(&["Name", "Phone"], &[72.0, 200.0], 700.0);
    for (row, numbers) in [
        ["010", "3273", "8288"],
        ["010", "4412", "9031"],
        ["010", "5520", "1177"],
        ["010", "6638", "2204"],
    ]
    .iter()
    .enumerate()
    {
        let baseline = 680.0 - 20.0 * row as f64;
        lines.push(line("Anna", 72.0, baseline));
        lines.push(monospace(fused(numbers, at, false, baseline)));
    }
    lines
}

#[test]
fn digit_groups_a_font_space_apart_in_a_monospace_font_are_not_cut() {
    let (tables, _, _) = detect(phones(&[200.0, 220.0, 245.0]));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 2);
    assert_eq!(tables[0].rows()[1][1], "010 3273 8288");
}

#[test]
fn digit_groups_two_font_spaces_apart_in_a_monospace_font_are_cut() {
    let (tables, _, _) = detect(phones(&[200.0, 225.0, 255.0]));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].cols, 4);
    assert_eq!(tables[0].rows()[1], vec!["Anna", "010", "3273", "8288"]);
}

#[test]
fn a_header_set_left_over_figures_set_right_is_cut_one_word_to_a_column() {
    let (tables, _, _) = detect(sheet(&["Q1", "Q2", "Q3"], &FIGURES));
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1", "Q2", "Q3"]);
}

#[test]
fn a_header_whose_words_crowd_one_column_stays_whole() {
    let lefts = [200.0, 212.0, 262.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["Q1", "Q2", "Q3"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1 Q2 Q3"]);
}

#[test]
fn a_header_whose_words_crowd_evenly_stays_whole() {
    let lefts = [200.0, 212.0, 224.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["Q1", "Q2", "Q3"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1 Q2 Q3", "", ""]);
}

#[test]
fn the_narrowest_gap_of_single_word_labels_is_not_a_word_space() {
    let lefts = [196.0, 213.0, 233.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["Q1", "Q2", "Q3"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Q1 Q2 Q3"]);
}

#[test]
fn a_phrase_reaching_two_columns_leaves_the_line_whole() {
    let lefts = [195.0, 226.0, 240.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["Alpha", "B", "C"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].rows()[0], vec!["Region", "Alpha B C"]);
}

#[test]
fn a_phrase_that_leaves_an_interior_column_empty_leaves_the_line_whole() {
    let lefts = [190.0, 218.0, 250.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["First", "Q", "Q3"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables[0].rows()[0], vec!["Region", "First Q Q3"]);
}

#[test]
fn a_header_label_of_two_words_is_one_cell_over_its_column() {
    let lefts = [190.0, 218.0, 235.0, 260.0];
    let mut lines = sheet(&["Q1", "Q2", "Q3"], &FIGURES);
    lines[1] = fused(&["First", "Q", "Q2", "Q3"], &lefts, false, 700.0);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Region", "First Q", "Q2", "Q3"]);
}

#[test]
fn units_mapped_out_of_order_are_left_whole_without_judging_holes() {
    let columns = Columns::new(vec![(200.0, 210.0), (300.0, 310.0), (400.0, 410.0)]);
    let units = [
        Unit {
            first: 0,
            last: 0,
            x0: 395.0,
            x1: 405.0,
        },
        Unit {
            first: 1,
            last: 1,
            x0: 195.0,
            x1: 205.0,
        },
    ];
    assert_eq!(place(&units, &columns, true), None);
}
