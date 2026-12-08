use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const SIZE: f64 = 10.0;

fn line(text: &str, x: f64, baseline: f64) -> Line {
    let width = 5.0 * text.chars().count() as f64;
    Line {
        text: text.to_string(),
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
        first_word: 5.0 * text.split(' ').next().unwrap_or("").chars().count() as f64,
        bullet: 0,
    }
}

fn row(cells: &[&str], xs: &[f64], baseline: f64) -> Vec<Line> {
    cells
        .iter()
        .zip(xs)
        .map(|(text, x)| line(text, *x, baseline))
        .collect()
}

const XS: [f64; 3] = [72.0, 200.0, 330.0];

fn sales() -> Vec<Line> {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    lines.extend(row(&["Gadget", "South", "950"], &XS, 660.0));
    lines.extend(row(&["Gizmo", "East", "40"], &XS, 640.0));
    lines
}

#[test]
fn a_header_and_three_rows_with_a_number_column_are_a_table() {
    let (tables, rest) = detect(sales());
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (4, 3));
    assert_eq!(
        tables[0].rows(),
        vec![
            vec!["Item", "Region", "Sales"],
            vec!["Widget", "North", "1,200"],
            vec!["Gadget", "South", "950"],
            vec!["Gizmo", "East", "40"],
        ]
    );
}

#[test]
fn two_columns_of_prose_sharing_baselines_stay_text() {
    let left = "the quick brown fox jumps over the lazy dog again";
    let right = "pack my box with five dozen liquor jugs right now";
    let mut lines = Vec::new();
    for step in 0..5 {
        let baseline = 700.0 - 12.0 * f64::from(step);
        lines.push(line(left, 72.0, baseline));
        lines.push(line(right, 330.0, baseline));
    }
    let (tables, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 10);
}

#[test]
fn two_aligned_rows_are_not_a_table() {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    let (tables, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn a_key_value_list_of_short_cells_is_a_table() {
    let xs = [72.0, 200.0];
    let mut lines = row(&["Name", "Ada"], &xs, 700.0);
    lines.extend(row(&["Role", "Engineer"], &xs, 680.0));
    lines.extend(row(&["Team", "Compilers"], &xs, 660.0));
    lines.extend(row(&["City", "London"], &xs, 640.0));
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[3], vec!["City", "London"]);
}

#[test]
fn a_cell_wrapped_onto_a_second_line_joins_the_cell_above() {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North and", "1,200"], &XS, 680.0));
    lines.push(line("South", 200.0, 670.0));
    lines.extend(row(&["Gadget", "Southwest", "950"], &XS, 650.0));
    lines.extend(row(&["Gizmo", "East", "40"], &XS, 630.0));
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(
        tables[0].rows()[1],
        vec!["Widget", "North and South", "1,200"]
    );
}

#[test]
fn a_line_that_would_have_fit_above_is_a_row_of_its_own() {
    let mut lines = row(&["Product line", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    lines.push(line("EU", 72.0, 670.0));
    lines.extend(row(&["Gadget", "South", "950"], &XS, 650.0));
    lines.extend(row(&["Gizmo", "East", "40"], &XS, 630.0));
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows, 5);
    assert_eq!(tables[0].rows()[2], vec!["EU", "", ""]);
}

#[test]
fn a_source_line_below_the_table_stays_text() {
    let mut lines = sales();
    lines.push(line("Source: OECD", 72.0, 628.0));
    let (tables, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows(), detect(sales()).0[0].rows());
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Source: OECD");
}

const WRAPPED: [&str; 6] = [
    "the quick brown fox",
    "jumps over the lazy",
    "far across the hill",
    "while the farmer sat",
    "until the light fell",
    "behind the old barn",
];

fn prose_columns(columns: &[f64], rows: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    for step in 0..rows {
        let baseline = 700.0 - 12.0 * step as f64;
        for (shift, x) in columns.iter().enumerate() {
            lines.push(line(WRAPPED[(step + shift) % WRAPPED.len()], *x, baseline));
        }
    }
    lines
}

#[test]
fn columns_of_wrapped_prose_stay_text_however_short_their_lines() {
    let lines = prose_columns(&[72.0, 330.0], 6);
    let count = lines.len();
    let (tables, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
}

#[test]
fn three_columns_of_wrapped_prose_stay_text() {
    let lines = prose_columns(&[40.0, 260.0, 480.0], 8);
    let count = lines.len();
    let (tables, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
}

#[test]
fn a_column_of_line_numbers_beside_prose_is_not_a_table() {
    let mut lines = Vec::new();
    for (step, text) in WRAPPED.iter().enumerate() {
        let baseline = 700.0 - 12.0 * step as f64;
        lines.push(line(&(step + 1).to_string(), 40.0, baseline));
        lines.push(line(text, 100.0, baseline));
    }
    let count = lines.len();
    let (tables, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
}

#[test]
fn two_columns_of_numbers_beside_prose_stay_a_table() {
    let mut lines = Vec::new();
    for (step, text) in WRAPPED.iter().enumerate() {
        let baseline = 700.0 - 12.0 * step as f64;
        lines.push(line(&format!("{}", 1990 + step), 40.0, baseline));
        lines.push(line(text, 100.0, baseline));
        lines.push(line(&format!("{},000", 100 + step), 400.0, baseline));
    }
    let (tables, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_column_of_phrases_that_start_in_lower_case_is_a_table() {
    let xs = [72.0, 130.0];
    let mut lines = row(&["Mode", "Effect on the lamp today"], &xs, 700.0);
    for (at, effect) in [
        "turns the lamp on at sunset",
        "dims the lamp to a low glow",
        "brightens the lamp at sunrise",
        "repeats the evening schedule",
    ]
    .iter()
    .enumerate()
    {
        let name = ["dusk", "night", "dawn", "away"][at];
        lines.extend(row(&[name, effect], &xs, 680.0 - 12.0 * at as f64));
    }
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 5);
}

#[test]
fn a_column_of_descriptions_that_each_end_a_sentence_is_a_table() {
    let xs = [72.0, 150.0];
    let mut lines = Vec::new();
    for (at, (name, text)) in [
        ("Open", "opens the file read only."),
        ("Save", "writes the file back out."),
        ("Quit", "leaves the program at once."),
        ("Undo", "takes the last change back."),
    ]
    .iter()
    .enumerate()
    {
        lines.extend(row(&[name, text], &xs, 700.0 - 12.0 * at as f64));
    }
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
}

#[test]
fn two_lines_of_flowing_text_are_too_little_to_call_a_column_prose() {
    let xs = [72.0, 330.0, 500.0];
    let mut lines = row(&["Alpha", "Bravo", "Charlie"], &xs, 700.0);
    lines.extend(row(&[WRAPPED[0], "echo", "foxtrot"], &xs, 688.0));
    lines.extend(row(&[WRAPPED[1], "golf", "hotel"], &xs, 676.0));
    lines.extend(row(&["india", "juliet", "kilo"], &xs, 664.0));
    let (tables, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

fn description_grid() -> (Vec<Line>, Grid) {
    let mut lines = Vec::new();
    let mut cells = Vec::new();
    for (step, text) in WRAPPED.iter().enumerate() {
        let baseline = 700.0 - 12.0 * step as f64;
        let mut row = vec![Vec::new(); 3];
        if step == 0 {
            lines.push(line("Austria", 72.0, baseline));
            row[0].push(lines.len() - 1);
            lines.push(line("Yes", 150.0, baseline));
            row[1].push(lines.len() - 1);
        }
        lines.push(line(text, 200.0, baseline));
        row[2].push(lines.len() - 1);
        cells.push(row);
    }
    let grid = Grid {
        rows: 6,
        aligned: 6,
        cols: 3,
        cells,
    };
    (lines, grid)
}

#[test]
fn a_description_wrapped_beside_one_row_of_labels_is_not_read_as_columns_of_prose() {
    let (lines, grid) = description_grid();
    assert!(grid.is_table(&lines));
}

fn countries(last: &str, next: &str, widest: &str) -> (Vec<Table>, Vec<Line>) {
    let mut lines = row(&["Country", "GDP", "Growth"], &XS, 700.0);
    lines.extend(row(&[widest, "27.4", "2.5%"], &XS, 688.0));
    lines.extend(row(&["Japan", "4.2", "1.0%"], &XS, 676.0));
    lines.extend(row(&[last, "1.7", "2.1%"], &XS, 664.0));
    lines.push(line(next, 72.0, 652.0));
    detect(lines)
}

#[test]
fn a_ragged_last_row_cell_keeps_the_word_that_did_not_fit() {
    let (tables, rest) = countries("Republic of", "Korea", "United States");
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[3],
        vec!["Republic of Korea", "1.7", "2.1%"]
    );
}

#[test]
fn a_last_row_cell_that_fills_its_column_keeps_its_wrapped_line() {
    let (tables, rest) = countries("Korea and Some", "More Text", "United Kingdom");
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[3],
        vec!["Korea and Some More Text", "1.7", "2.1%"]
    );
}

#[test]
fn a_line_under_a_short_last_row_cell_stays_text() {
    let (tables, rest) = countries("France", "Source: OECD", "Korea");
    assert_eq!(tables[0].rows()[3], vec!["France", "1.7", "2.1%"]);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Source: OECD");
}

#[test]
fn a_line_under_the_widest_cell_of_its_column_stays_text() {
    let (tables, rest) = countries("United Kingdom", "Source: OECD", "Korea");
    assert_eq!(tables[0].rows()[3], vec!["United Kingdom", "1.7", "2.1%"]);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Source: OECD");
}

#[test]
fn a_widest_cell_keeps_a_line_set_closer_than_the_rows() {
    let mut lines = row(&["Country", "GDP", "Growth"], &XS, 700.0);
    lines.extend(row(&["Korea", "1.7", "2.1%"], &XS, 684.0));
    lines.extend(row(&["Japan", "4.2", "1.0%"], &XS, 668.0));
    lines.extend(row(&["Korea and Some", "3.3", "0.4%"], &XS, 652.0));
    lines.push(line("More Text", 72.0, 640.0));
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[3],
        vec!["Korea and Some More Text", "3.3", "0.4%"]
    );
}

#[test]
fn a_paragraph_after_the_table_ends_it_and_stays_text() {
    let mut lines = sales();
    lines.push(line(
        "This paragraph runs across the whole width of the page and past every column",
        72.0,
        625.0,
    ));
    let (tables, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 1);
    assert!(rest[0].text.starts_with("This paragraph"));
}

#[test]
fn a_heading_before_the_table_stays_text() {
    let mut lines = vec![line("Quarterly sales", 72.0, 730.0)];
    lines.extend(sales());
    let (tables, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Quarterly sales");
}

#[test]
fn a_line_that_crosses_a_channel_ends_the_table() {
    let mut lines = sales();
    lines.push(line("A note that spans the first two columns", 72.0, 625.0));
    lines.extend(row(&["Sprocket", "West", "7"], &XS, 610.0));
    let (tables, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 4);
}

#[test]
fn a_far_gap_between_rows_splits_the_table() {
    let mut lines = sales();
    lines.extend(row(&["Sprocket", "West", "7"], &XS, 560.0));
    let (tables, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 3);
}

fn rows_of_a_table(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        let baseline = 100_000.0 - 20.0 * f64::from(index);
        lines.extend(row(&["Name", "Date", "12"], &XS, baseline));
    }
    lines
}

fn scattered_lines(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        let baseline = 200_000.0 - 50.0 * f64::from(index);
        lines.extend(row(&["Name", "Date"], &XS, baseline));
    }
    lines
}

#[test]
fn the_work_on_rows_grows_in_step_with_their_number() {
    let (found, small) = crate::work::measure(|| detect(rows_of_a_table(1_000)));
    let (grown, large) = crate::work::measure(|| detect(rows_of_a_table(4_000)));

    assert_eq!(found.0[0].rows, 1_000);
    assert_eq!(grown.0.len(), 1);
    assert_eq!(grown.0[0].rows, 4_000);
    assert!(grown.1.is_empty());
    assert!(large <= 4 * small + 100, "{small} then {large}");
}

#[test]
fn the_work_on_scattered_lines_grows_in_step_with_their_number() {
    let (_, small) = crate::work::measure(|| detect(scattered_lines(1_500)));
    let (grown, large) = crate::work::measure(|| detect(scattered_lines(6_000)));

    assert!(grown.0.is_empty());
    assert_eq!(grown.1.len(), 12_000);
    assert!(large <= 4 * small + 100, "{small} then {large}");
}

#[test]
fn a_bullet_the_layout_put_in_front_of_a_cell_is_left_out_of_the_cell() {
    let mut lines = sales();
    let mut bulleted = line("\u{25AA} Gadget", XS[0], 660.0);
    bulleted.bullet = "\u{25AA} ".len();
    lines[6] = bulleted;
    let (tables, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows()[2], vec!["Gadget", "South", "950"]);
}
