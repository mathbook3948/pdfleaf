use super::classify::is_reference;
use super::classify::page_number;
use super::header::Below;
use super::header::Piece;
use super::header::is_spread;
use super::header::reaches_across;
use super::header::run_reach;
use super::header::settle_strays;
use super::*;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const SIZE: f64 = 10.0;

fn unlearned() -> &'static Leading {
    Box::leak(Box::default())
}

fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    super::detect(lines, &Leading::default())
}

fn words_of(text: &str, x: f64) -> Vec<(f64, f64)> {
    let mut at = x;
    text.split(' ')
        .map(|word| {
            let span = (at, at + 5.0 * word.chars().count() as f64);
            at = span.1 + 5.0;
            span
        })
        .collect()
}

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
        first_word: 5.0 * text.split(' ').next().unwrap_or("").chars().count() as f64,
        bullet: 0,

        words: words_of(text, x),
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
    let (tables, _, rest) = detect(sales());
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
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 10);
}

#[test]
fn two_aligned_rows_are_not_a_table() {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows, 5);
    assert_eq!(tables[0].rows()[2], vec!["EU", "", ""]);
}

#[test]
fn a_source_line_below_the_table_stays_text() {
    let mut lines = sales();
    lines.push(line("Source: OECD", 72.0, 628.0));
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
}

#[test]
fn three_columns_of_wrapped_prose_stay_text() {
    let lines = prose_columns(&[40.0, 260.0, 480.0], 8);
    let count = lines.len();
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, _) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

fn description_grid() -> (Vec<Line>, Grid<'static>) {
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
        leading: unlearned(),
        rows: 6,
        aligned: 6,
        cols: 3,
        set_apart: false,
        header: 0,
        bands: Vec::new(),
        groups: HashMap::new(),
        cells,
    };
    (lines, grid)
}

#[test]
fn a_description_wrapped_beside_one_row_of_labels_is_not_read_as_columns_of_prose() {
    let (lines, grid) = description_grid();
    assert!(grid.is_table(&lines));
}

fn countries(last: &str, next: &str, widest: &str) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    let mut lines = row(&["Country", "GDP", "Growth"], &XS, 700.0);
    lines.extend(row(&[widest, "27.4", "2.5%"], &XS, 688.0));
    lines.extend(row(&["Japan", "4.2", "1.0%"], &XS, 676.0));
    lines.extend(row(&[last, "1.7", "2.1%"], &XS, 664.0));
    lines.push(line(next, 72.0, 652.0));
    detect(lines)
}

#[test]
fn a_ragged_last_row_cell_keeps_the_word_that_did_not_fit() {
    let (tables, _, rest) = countries("Republic of", "Korea", "United States");
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[3],
        vec!["Republic of Korea", "1.7", "2.1%"]
    );
}

#[test]
fn a_last_row_cell_that_fills_its_column_keeps_its_wrapped_line() {
    let (tables, _, rest) = countries("Korea and Some", "More Text", "United Kingdom");
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[3],
        vec!["Korea and Some More Text", "1.7", "2.1%"]
    );
}

#[test]
fn a_line_under_a_short_last_row_cell_stays_text() {
    let (tables, _, rest) = countries("France", "Source: OECD", "Korea");
    assert_eq!(tables[0].rows()[3], vec!["France", "1.7", "2.1%"]);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Source: OECD");
}

#[test]
fn a_line_under_the_widest_cell_of_its_column_stays_text() {
    let (tables, _, rest) = countries("United Kingdom", "Source: OECD", "Korea");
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
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 1);
    assert!(rest[0].text.starts_with("This paragraph"));
}

#[test]
fn a_heading_before_the_table_stays_text() {
    let mut lines = vec![line("Quarterly sales", 72.0, 730.0)];
    lines.extend(sales());
    let (tables, _, rest) = detect(lines);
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
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 4);
}

#[test]
fn a_far_gap_between_rows_splits_the_table() {
    let mut lines = sales();
    lines.extend(row(&["Sprocket", "West", "7"], &XS, 560.0));
    let (tables, _, rest) = detect(lines);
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
    assert!(grown.2.is_empty());
    assert!(large <= 4 * small + 100, "{small} then {large}");
}

#[test]
fn the_work_on_scattered_lines_grows_in_step_with_their_number() {
    let (_, small) = crate::work::measure(|| detect(scattered_lines(1_500)));
    let (grown, large) = crate::work::measure(|| detect(scattered_lines(6_000)));

    assert!(grown.0.is_empty());
    assert_eq!(grown.2.len(), 12_000);
    assert!(large <= 4 * small + 100, "{small} then {large}");
}

#[test]
fn a_bullet_the_layout_put_in_front_of_a_cell_is_left_out_of_the_cell() {
    let mut lines = sales();
    let mut bulleted = line("\u{25AA} Gadget", XS[0], 660.0);
    bulleted.bullet = "\u{25AA} ".len();
    lines[6] = bulleted;
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows()[2], vec!["Gadget", "South", "950"]);
}

const DESCRIPTION: [&str; 3] = [
    "the module reads each record from the input",
    "stream and writes a summary of the fields it",
    "found along with any warnings",
];

fn described(name: &str, number: &str, top: f64, lines: usize) -> Vec<Line> {
    let mut rows = row(&[name, number], &[72.0, 480.0], top);
    for (step, text) in DESCRIPTION.iter().take(lines).enumerate() {
        rows.push(line(text, 200.0, top - 12.0 * step as f64));
    }
    rows
}

fn described_table(rows: usize, air: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut top = 700.0;
    for index in 0..rows {
        let count = 1 + index % 3;
        lines.extend(described(
            &format!("Name{index}"),
            &format!("{}", 10 + index),
            top,
            count,
        ));
        top -= 12.0 * (count - 1) as f64 + air;
    }
    lines
}

#[test]
fn rows_set_apart_with_a_wrapped_description_beside_short_cells_are_a_table() {
    let (tables, _, rest) = detect(described_table(5, 30.0));
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    let rows = tables[0].rows();
    assert_eq!(rows.len(), 5);
    assert_eq!(
        rows[0],
        vec!["Name0", "the module reads each record from the input", "10"]
    );
    assert_eq!(
        rows[2][1],
        "the module reads each record from the input stream and writes a summary of the fields it found along with any warnings"
    );
}

#[test]
fn a_gap_between_rows_wider_than_a_few_lines_does_not_end_a_table_whose_rows_keep_it() {
    let (tables, _, rest) = detect(described_table(5, 38.0));
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 5);
}

#[test]
fn a_row_far_beyond_the_gaps_the_table_kept_starts_another() {
    let mut lines = described_table(4, 30.0);
    lines.extend(described("Late", "99", 330.0, 1));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(rest.len(), 3);
}

#[test]
fn wrapped_lines_of_two_columns_that_share_baselines_join_the_row_above() {
    let left = [
        "the module reads each record from the input",
        "stream and writes a summary of the fields it",
        "found along with any warnings",
    ];
    let right = [
        "a second column describes how the parser",
        "treats each field and what it does when a",
        "value is missing",
    ];
    let mut lines = Vec::new();
    for row_index in 0..4 {
        let top = 700.0 - 54.0 * f64::from(row_index);
        for (step, a) in left.iter().enumerate() {
            lines.push(line(a, 72.0, top - 12.0 * step as f64));
        }
        for (step, b) in right.iter().take(2).enumerate() {
            lines.push(line(b, 330.0, top - 12.0 * step as f64));
        }
    }
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 4);
}

#[test]
fn dense_rows_of_long_cells_with_no_short_column_stay_text() {
    let mut lines = Vec::new();
    for index in 0..5 {
        let baseline = 700.0 - 12.0 * f64::from(index);
        lines.extend(row(
            &[
                "the module reads each record",
                "and writes a summary of fields",
            ],
            &[72.0, 330.0],
            baseline,
        ));
    }
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 10);
}

#[test]
fn a_column_of_list_markers_beside_text_is_a_list_not_a_table() {
    let mut lines = Vec::new();
    for index in 0..4 {
        let baseline = 700.0 - 30.0 * f64::from(index);
        lines.push(line(&format!("{}.", index + 1), 72.0, baseline));
        lines.extend(described("", "", baseline, 0));
        lines.push(line(DESCRIPTION[0], 100.0, baseline));
        lines.push(line(DESCRIPTION[1], 100.0, baseline - 12.0));
    }
    let (tables, _, _) = detect(lines);
    assert!(tables.is_empty());
}

#[test]
fn rows_closer_than_a_line_are_the_parts_of_one_formula_not_rows() {
    let mut lines = Vec::new();
    for (index, cells) in [["d", "dL", "dL"], ["", "-", "= 0"], ["dt", "dq", "dq"]]
        .iter()
        .enumerate()
    {
        let baseline = 700.0 - 6.0 * index as f64;
        for (cell, x) in cells.iter().zip(XS) {
            if !cell.is_empty() {
                lines.push(line(cell, x, baseline));
            }
        }
    }
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 8);
}

#[test]
fn rows_that_share_no_shape_are_not_a_table() {
    let mut lines = row(&["Name", "Date"], &XS, 700.0);
    lines.extend(row(&["Date", "12"], &XS[1..], 680.0));
    lines.extend(row(&["Name", "12"], &[XS[0], XS[2]], 660.0));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

fn with_words(mut line: Line, words: &[(f64, f64)], x1: f64) -> Line {
    line.words = words.to_vec();
    line.rect.x1 = x1;
    line
}

#[test]
fn a_line_that_fuses_two_cells_is_cut_where_a_word_starts_at_the_next_column() {
    let mut lines = sales();
    let fused = with_words(
        line("South 950", 200.0, 660.0),
        &[(200.0, 225.0), (330.0, 345.0)],
        345.0,
    );
    lines.retain(|line| !(line.baseline == 660.0 && line.rect.x0 > 100.0));
    lines.push(fused);
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[2], vec!["Gadget", "South", "950"]);
}

#[test]
fn a_first_row_that_fuses_two_cells_is_cut_once_the_rows_below_show_the_columns() {
    let mut lines = Vec::new();
    lines.push(line("Item", 72.0, 700.0));
    lines.push(with_words(
        line("Region 5", 200.0, 700.0),
        &[(200.0, 230.0), (330.0, 360.0)],
        360.0,
    ));
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    lines.extend(row(&["Gadget", "South", "950"], &XS, 660.0));
    lines.extend(row(&["Gizmo", "East", "40"], &XS, 640.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Item", "Region", "5"]);
}

#[test]
fn fragments_of_one_justified_line_join_when_the_lines_above_bridge_their_gap() {
    let mut lines = Vec::new();
    for row_index in 0..4 {
        let top = 700.0 - 44.0 * f64::from(row_index);
        lines.push(line(&format!("Name{row_index}"), 72.0, top));
        lines.push(line("n", 480.0, top));
        lines.push(line(DESCRIPTION[0], 200.0, top));
        let second = line(DESCRIPTION[1], 200.0, top - 12.0);
        if row_index < 2 {
            lines.push(second);
            continue;
        }
        let spans = second.word_spans().unwrap();
        let [left, mut right]: [Line; 2] = second.split_at_words(&spans, &[4]).try_into().unwrap();
        right.rect.x0 += 20.0;
        right.rect.x1 += 20.0;
        lines.push(left);
        lines.push(right);
    }
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].rows()[3][1].text,
        "the module reads each record from the input stream and writes a summary of the fields it"
    );
}

fn fused_rows(count: u32) -> Vec<Line> {
    let mut lines = row(&["Name", "Date", "12"], &XS, 100_000.0);
    lines.extend(row(&["Name", "Date", "12"], &XS, 99_980.0));
    for index in 2..count {
        let baseline = 100_000.0 - 20.0 * f64::from(index);
        lines.push(line("Name", 72.0, baseline));
        lines.push(with_words(
            line("Date 12", 200.0, baseline),
            &[(200.0, 220.0), (330.0, 340.0)],
            340.0,
        ));
    }
    lines
}

#[test]
fn the_work_on_rows_with_fused_cells_grows_in_step_with_their_number() {
    let (found, small) = crate::work::measure(|| detect(fused_rows(1_000)));
    let (grown, large) = crate::work::measure(|| detect(fused_rows(4_000)));

    assert_eq!(found.0[0].rows, 1_000);
    assert_eq!(grown.0[0].rows, 4_000);
    assert!(large <= 4 * small + 3_000, "{small} then {large}");
}

fn fused_line(count: u32) -> Vec<Line> {
    let pitch = 30.0;
    let width = pitch * f64::from(count);
    let cells = |baseline: f64| -> Vec<Line> {
        (0..count)
            .map(|cell| line("a", 20.0 + pitch * f64::from(cell), baseline))
            .chain([line("z", 20.0 + width + 40.0, baseline)])
            .collect()
    };
    let mut lines: Vec<Line> = (0..3)
        .flat_map(|row| cells(1_000.0 - 12.0 * f64::from(row)))
        .collect();
    lines.push(line("z", 20.0 + width + 40.0, 964.0));
    let words: Vec<String> = (0..count).map(|cell| format!("w{}", cell % 10)).collect();
    let spans: Vec<(f64, f64)> = (0..count)
        .map(|cell| {
            let x = 20.0 + pitch * f64::from(cell);
            (x, x + 10.0)
        })
        .collect();
    let mut fused = line(&words.join(" "), 20.0, 964.0);
    fused.words = spans;
    fused.rect.x1 = 20.0 + width - pitch + 10.0;
    lines.push(fused);
    lines
}

#[test]
fn the_work_on_one_line_fused_from_many_cells_grows_in_step_with_their_number() {
    let (found, small) = crate::work::measure(|| detect(fused_line(1_000)));
    let (grown, large) = crate::work::measure(|| detect(fused_line(4_000)));

    assert_eq!(found.0.len(), 1);
    assert_eq!(found.0[0].rows, 4);
    assert_eq!(found.0[0].cols, 1_001);
    assert_eq!(grown.0[0].cols, 4_001);
    assert!(large <= 5 * small + 1_000, "{small} then {large}");
}

#[test]
fn a_fused_line_is_left_whole_when_its_run_does_not_make_a_table() {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.push(line("Widget", 72.0, 680.0));
    lines.push(with_words(
        line("North 1,200", 200.0, 680.0),
        &[(200.0, 230.0), (330.0, 360.0)],
        360.0,
    ));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 5, "{rest:?}");
    assert!(rest.iter().any(|line| line.text == "North 1,200"));
}

#[test]
fn a_line_fused_from_three_cells_is_cut_at_both_columns() {
    let mut lines = row(&["Item", "Region", "Sales"], &XS, 700.0);
    lines.extend(row(&["Widget", "North", "1,200"], &XS, 680.0));
    lines.extend(row(&["Gadget", "South", "950"], &XS, 660.0));
    lines.push(with_words(
        line("Gizmo East 40", 72.0, 640.0),
        &[(72.0, 97.0), (200.0, 220.0), (330.0, 350.0)],
        350.0,
    ));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows()[3], vec!["Gizmo", "East", "40"]);
}

fn fused(cells: &[(&str, f64)], baseline: f64) -> Line {
    let text: Vec<&str> = cells.iter().map(|(text, _)| *text).collect();
    let spans: Vec<(f64, f64)> = cells
        .iter()
        .map(|(text, x)| (*x, *x + 5.0 * text.chars().count() as f64))
        .collect();
    let end = spans.last().map_or(0.0, |span| span.1);
    with_words(line(&text.join(" "), cells[0].1, baseline), &spans, end)
}

const WIDE: [f64; 3] = [72.0, 130.0, 190.0];

fn body_rows(baseline: f64) -> Vec<Line> {
    let mut lines = row(&["Widget", "North", "1,200"], &WIDE, baseline);
    lines.extend(row(&["Gadget", "South", "950"], &WIDE, baseline - 20.0));
    lines.extend(row(&["Gizmo", "East", "40"], &WIDE, baseline - 40.0));
    lines
}

#[test]
fn a_header_fused_into_one_line_joins_the_rows_below_it() {
    let mut lines = vec![fused(
        &[("Item", 72.0), ("Region", 130.0), ("Sales", 190.0)],
        720.0,
    )];
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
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
fn a_fused_header_makes_a_table_of_two_rows_under_it() {
    let mut lines = vec![fused(
        &[("Item", 72.0), ("Region", 130.0), ("Sales", 190.0)],
        720.0,
    )];
    lines.extend(row(&["Widget", "North", "1,200"], &WIDE, 700.0));
    lines.extend(row(&["Gadget", "South", "950"], &WIDE, 680.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Item", "Region", "Sales"]);
    assert_eq!(tables[0].rows, 3);
}

#[test]
fn two_rows_under_a_line_that_covers_too_few_columns_stay_text() {
    let mut lines = vec![fused(&[("Item", 72.0), ("Sales", 190.0)], 720.0)];
    lines.extend(row(&["Widget", "North", "1,200"], &WIDE, 700.0));
    lines.extend(row(&["Gadget", "South", "950"], &WIDE, 680.0));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 7);
}

#[test]
fn a_line_over_too_few_columns_above_a_table_stays_outside_it() {
    let mut lines = vec![fused(&[("Item", 72.0), ("Sales", 190.0)], 720.0)];
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 3);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].text, "Item Sales");
}

#[test]
fn a_unit_line_under_a_header_at_a_wider_pitch_is_a_row_of_its_own() {
    let mut lines = row(&["Item", "Region", "Sales"], &WIDE, 740.0);
    lines.push(line("(kg)", 190.0, 720.0));
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows()[0], vec!["Item", "Region", "Sales"]);
    assert_eq!(tables[0].rows()[1], vec!["", "", "(kg)"]);
    assert_eq!(tables[0].rows, 5);
}

#[test]
fn a_header_wrapped_over_two_lines_is_one_row_when_the_second_line_sits_close() {
    let mut lines = row(&["Item", "Region", "Sales"], &WIDE, 732.0);
    lines.push(line("total", 190.0, 718.0));
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows()[0], vec!["Item", "Region", "Sales total"]);
}

#[test]
fn header_cells_that_sit_at_staggered_heights_make_one_row() {
    let mut lines = row(&["Observed", "Forecast"], &WIDE[1..], 706.0);
    lines.push(line("Time", 72.0, 700.0));
    lines.extend(row(&["returns", "returns"], &WIDE[1..], 694.0));
    lines.extend(body_rows(676.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].rows()[0],
        vec!["Time", "Observed returns", "Forecast returns"]
    );
    assert_eq!(tables[0].rows, 4);
}

#[test]
fn a_header_cell_over_two_columns_puts_its_text_in_the_first_of_them() {
    let xs = [72.0, 130.0, 190.0, 250.0];
    let mut lines = vec![
        line("Name", 72.0, 720.0),
        with_words(
            line("Q1 totals", 130.0, 720.0),
            &[(130.0, 143.0), (148.0, 215.0)],
            215.0,
        ),
        line("Sum", 250.0, 720.0),
    ];
    lines.extend(row(&["Widget", "N", "12", "40"], &xs, 700.0));
    lines.extend(row(&["Gadget", "S", "13", "41"], &xs, 680.0));
    lines.extend(row(&["Gizmo", "E", "14", "42"], &xs, 660.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows()[0], vec!["Name", "Q1 totals", "", "Sum"]);
}

#[test]
fn a_header_line_much_larger_than_the_rows_stays_outside_the_table() {
    let mut caption = fused(
        &[("Item", 72.0), ("Region", 130.0), ("Sales", 190.0)],
        720.0,
    );
    caption.size = 14.0;
    let mut lines = vec![caption];
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 3);
    assert_eq!(rest.len(), 1);
}

#[test]
fn a_header_line_too_far_above_the_rows_stays_outside_the_table() {
    let mut lines = vec![fused(
        &[("Item", 72.0), ("Region", 130.0), ("Sales", 190.0)],
        760.0,
    )];
    lines.extend(body_rows(700.0));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 3);
    assert_eq!(rest.len(), 1);
}

#[test]
fn a_page_of_two_prose_columns_under_a_fused_line_stays_text() {
    let left = "the quick brown fox jumps over the lazy dog again";
    let right = "pack my box with five dozen liquor jugs right now";
    let mut lines = vec![fused(&[("Title", 72.0), ("Page", 330.0)], 720.0)];
    for step in 0..2 {
        let baseline = 700.0 - 12.0 * f64::from(step);
        lines.push(line(left, 72.0, baseline));
        lines.push(line(right, 330.0, baseline));
    }
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 5);
}

fn tables_with_fused_headers(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        let top = 1_000_000.0 - 200.0 * f64::from(index);
        lines.push(fused(
            &[("Item", 72.0), ("Region", 130.0), ("Sales", 190.0)],
            top,
        ));
        lines.extend(body_rows(top - 20.0));
    }
    lines
}

#[test]
fn the_work_on_tables_with_fused_headers_grows_in_step_with_their_number() {
    let (found, small) = crate::work::measure(|| detect(tables_with_fused_headers(500)));
    let (grown, large) = crate::work::measure(|| detect(tables_with_fused_headers(2_000)));

    assert_eq!(found.0.len(), 500);
    assert_eq!(grown.0.len(), 2_000);
    assert!(grown.0.iter().all(|table| table.rows == 4));
    assert!(grown.2.is_empty());
    assert!(large <= 4 * small + 1_000, "{small} then {large}");
}

fn staggered_pairs(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        let top = 1_000_000.0 - 400.0 * f64::from(index);
        for step in 0..12 {
            lines.push(line(
                "x",
                72.0 + f64::from(step % 3) * 60.0,
                top - 5.0 * f64::from(step),
            ));
        }
        lines.extend(row(&["Widget", "North"], &WIDE, top - 100.0));
        lines.extend(row(&["Gadget", "South"], &WIDE, top - 120.0));
    }
    lines
}

#[test]
fn the_work_on_runs_that_look_upward_grows_in_step_with_their_number() {
    let (_, small) = crate::work::measure(|| detect(staggered_pairs(500)));
    let (_, large) = crate::work::measure(|| detect(staggered_pairs(2_000)));

    assert!(large <= 4 * small + 1_000, "{small} then {large}");
}

const PAIR: [f64; 2] = [72.0, 327.0];

fn pair_rows(baseline: f64) -> Vec<Line> {
    let mut lines = row(&["north", "1,200"], &PAIR, baseline);
    lines.extend(row(&["south", "950"], &PAIR, baseline - 20.0));
    lines.extend(row(&["east", "40"], &PAIR, baseline - 40.0));
    lines
}

fn assert_table_alone(lines: Vec<Line>, rows: usize, outside: usize) {
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1, "{rest:?}");
    assert_eq!(tables[0].rows, rows, "{tables:?}");
    assert_eq!(rest.len(), outside, "{rest:?}");
}

#[test]
fn a_sentence_over_two_columns_above_a_small_table_stays_outside_it() {
    let text = "the quick brown fox jumps over the lazy dog today. pack my box";
    let mut lines = vec![line(text, 72.0, 712.0)];
    lines.extend(pair_rows(700.0));
    assert_table_alone(lines, 3, 1);
}

#[test]
fn a_sentence_that_runs_on_into_the_first_row_of_its_column_is_not_a_header() {
    let text = "the quick brown fox jumps over the lazy dog today, pack my box";
    let mut lines = vec![line(text, 72.0, 712.0)];
    lines.extend(pair_rows(700.0));
    assert_table_alone(lines, 3, 1);
}

#[test]
fn a_heading_between_a_row_and_a_table_does_not_join_the_header_cell() {
    let mut heading = line("Substance and Sexual Activity", 72.0, 712.0);
    heading.size = 9.0;
    let mut lines = row(&["Smoking status:", "Not on file"], &PAIR, 724.0);
    lines.push(heading);
    lines.extend(pair_rows(700.0));
    assert_table_alone(lines, 3, 3);
}

#[test]
fn rows_of_numbers_set_above_a_table_are_not_its_header() {
    let mut lines = vec![
        fused(&[("375", 72.0), ("400", 130.0), ("39", 190.0)], 724.0),
        fused(&[("400", 72.0), ("425", 130.0), ("41", 190.0)], 712.0),
    ];
    lines.extend(row(&["425", "450", "44"], &WIDE, 700.0));
    lines.extend(row(&["450", "475", "46"], &WIDE, 680.0));
    lines.extend(row(&["475", "500", "49"], &WIDE, 660.0));
    assert_table_alone(lines, 3, 2);
}

#[test]
fn a_header_does_not_make_a_table_of_a_run_with_enough_rows_that_is_not_one() {
    let mut lines = vec![fused(&[("pairscore", 72.0), ("total", 327.0)], 720.0)];
    for (step, text) in [
        "if the first value is",
        "and the second value is",
        "link the first pair to",
    ]
    .iter()
    .enumerate()
    {
        let baseline = 700.0 - 20.0 * step as f64;
        lines.push(line(text, 72.0, baseline));
        lines.push(line("then take the next one", 327.0, baseline));
    }
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty(), "{tables:?} {rest:?}");
}

const REFERENCE: [f64; 4] = [40.0, 90.0, 320.0, 370.0];

fn reference(cells: &[&str], baseline: f64) -> Vec<Line> {
    row(cells, &REFERENCE, baseline)
}

fn reference_columns(first: [&str; 4], second: [&str; 4], third: [&str; 4]) -> Vec<Line> {
    let mut lines = vec![fused(
        &[
            ("[Cop13]", 40.0),
            ("Cope", 90.0),
            ("[Cur14]", 320.0),
            ("Curtis", 370.0),
        ],
        720.0,
    )];
    lines.extend(reference(&first, 700.0));
    lines.extend(reference(&second, 688.0));
    lines.extend(reference(&third, 676.0));
    lines
}

#[test]
fn a_reference_list_cut_into_rows_does_not_grow_a_header_row() {
    let lines = reference_columns(
        [
            "[Gad06]",
            "a dictionary of english for on-",
            "[Gat15]",
            "a neural algorithm of artistic",
        ],
        [
            "[Hoc97]",
            "line learners and for teachers of",
            "[Vin15]",
            "style transfer and a neural conv-",
        ],
        [
            "[Vit15]",
            "english as a second language",
            "[Zei14]",
            "ersational model for open chat",
        ],
    );
    let (tables, _, rest) = detect(lines);
    let rows: usize = tables.iter().map(|table| table.rows).sum();
    assert!(rows == 3, "{} {rows} {}", tables.len(), rest.len());
}

#[test]
fn a_run_of_prose_that_continues_across_rows_does_not_grow_a_header_row() {
    let lines = reference_columns(
        [
            "[Gad06]",
            "a dictionary of english for",
            "[Gat15]",
            "a neural algorithm of artistic",
        ],
        [
            "[Hoc97]",
            "learners and for teachers of",
            "[Vin15]",
            "style transfer and a neural c",
        ],
        [
            "[Vit15]",
            "english as a second language",
            "[Zei14]",
            "onversational model for chat",
        ],
    );
    let (tables, _, rest) = detect(lines);
    let rows: usize = tables.iter().map(|table| table.rows).sum();
    assert!(rows == 3, "{} {rows} {}", tables.len(), rest.len());
}

#[test]
fn a_table_of_long_one_sentence_descriptions_keeps_its_header() {
    let xs = [72.0, 150.0, 200.0];
    let mut lines = vec![fused(
        &[("Feature", 72.0), ("Limit", 150.0), ("Description", 200.0)],
        720.0,
    )];
    for (baseline, cells) in [
        (
            700.0,
            [
                "Caching",
                "64",
                "Stores each result of the lookup so that later requests are answered quickly.",
            ],
        ),
        (
            680.0,
            [
                "Logging",
                "8",
                "Writes a line for every request that the server handles to the log file.",
            ],
        ),
        (
            660.0,
            [
                "Retries",
                "3",
                "Sends a failed request again after a short wait, up to a fixed number of times.",
            ],
        ),
    ] {
        lines.extend(row(&cells, &xs, baseline));
    }
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows().len(), 4);
    assert_eq!(tables[0].rows()[0], vec!["Feature", "Limit", "Description"]);
}

fn contents(entries: &[(&str, &str)]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (at, (title, page)) in entries.iter().enumerate() {
        lines.extend(row(
            &[title, page],
            &[72.0, 400.0],
            700.0 - 20.0 * at as f64,
        ));
    }
    lines
}

fn texts_of(lines: &[Line]) -> Vec<&str> {
    let mut lines: Vec<&Line> = lines.iter().collect();
    lines.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn titles_with_the_page_that_each_starts_on_read_as_lines_not_a_table() {
    let (tables, _, rest) = detect(contents(&[
        ("1. Front Matter", "1"),
        ("2. Introduction to Researching Wicked Problems", "3"),
        ("3. Our Mental Shortcuts", "13"),
        ("4. Identifying a Topic", "25"),
    ]));
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(
        texts_of(&rest),
        vec![
            "1. Front Matter 1",
            "2. Introduction to Researching Wicked Problems 3",
            "3. Our Mental Shortcuts 13",
            "4. Identifying a Topic 25",
        ]
    );
    assert!(rest.iter().all(Line::ends_in_page_number), "{rest:?}");
}

#[test]
fn roman_and_arabic_page_numbers_each_run_forward_in_a_table_of_contents() {
    let (tables, _, rest) = detect(contents(&[
        ("About the Publisher", "vii"),
        ("About This Project", "ix"),
        ("Acknowledgments", "xi"),
        ("Experiment One", "3"),
        ("Experiment Two", "13"),
    ]));
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 5);
}

#[test]
fn a_wrapped_title_keeps_its_page_number_on_its_own_line() {
    let mut lines = contents(&[("Preface", "2"), ("History of Things", "9")]);
    lines.extend(row(
        &["Legal Framework and the", "14"],
        &[72.0, 400.0],
        660.0,
    ));
    lines.push(line("Election Administration", 72.0, 640.0));
    lines.extend(row(&["Recommendations", "30"], &[72.0, 400.0], 620.0));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty(), "{tables:?}");
    let texts = texts_of(&rest);
    assert!(texts.contains(&"Legal Framework and the 14"), "{texts:?}");
    assert!(texts.contains(&"Election Administration"), "{texts:?}");
}

#[test]
fn a_column_of_numbers_that_goes_up_by_one_is_a_table() {
    let (tables, _, rest) = detect(contents(&[
        ("Alpha", "1"),
        ("Bravo", "2"),
        ("Charlie", "3"),
        ("Delta", "4"),
    ]));
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_column_of_numbers_that_runs_back_is_a_table() {
    let (tables, _, rest) = detect(contents(&[
        ("Alpha", "10"),
        ("Bravo", "30"),
        ("Charlie", "20"),
        ("Delta", "50"),
    ]));
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
}

#[test]
fn page_numbers_are_short_arabic_or_roman_numbers() {
    assert_eq!(page_number("12"), Some((false, 12)));
    assert_eq!(page_number(" xiv "), Some((true, 14)));
    assert_eq!(page_number("12345"), None);
    assert_eq!(page_number("1,200"), None);
    assert_eq!(page_number("n/a"), None);
    assert_eq!(page_number(""), None);
}

fn grid_of(texts: &[&str], columns: usize, xs: &[f64]) -> Vec<Line> {
    texts
        .chunks(columns)
        .enumerate()
        .flat_map(|(at, cells)| row(cells, xs, 700.0 - 20.0 * at as f64))
        .collect()
}

const NEAR: [f64; 2] = [72.0, 200.0];

#[test]
fn circled_choices_set_in_a_grid_are_not_a_table() {
    let lines = grid_of(
        &[
            "① Paris",
            "② Rome",
            "③ Berlin",
            "④ Madrid",
            "⑤ London",
            "⑥ Vienna",
        ],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn lettered_choices_set_in_a_grid_are_not_a_table() {
    let lines = grid_of(
        &[
            "(A) Paris",
            "(B) Rome",
            "(C) Berlin",
            "(D) Madrid",
            "(E) London",
            "(F) Vienna",
        ],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn numbered_choices_set_in_three_columns_are_not_a_table() {
    let lines = grid_of(
        &[
            "1) Paris",
            "2) Rome",
            "3) Berlin",
            "4) Madrid",
            "5) London",
            "6) Vienna",
            "7) Oslo",
            "8) Lima",
            "9) Kyiv",
        ],
        3,
        &XS,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 9);
}

#[test]
fn a_stem_above_choices_is_not_taken_in_as_a_header() {
    let mut lines = vec![line("Which city is the capital?", 72.0, 720.0)];
    lines.extend(grid_of(
        &[
            "① Paris",
            "② Rome",
            "③ Berlin",
            "④ Madrid",
            "⑤ London",
            "⑥ Vienna",
        ],
        2,
        &NEAR,
    ));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 7);
}

#[test]
fn choices_with_a_short_last_row_are_not_a_table() {
    let lines = grid_of(
        &["① Paris", "② Rome", "③ Berlin", "④ Madrid", "⑤ London"],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 5);
}

#[test]
fn circled_choices_above_lettered_choices_in_one_grid_are_not_a_table() {
    let lines = grid_of(
        &[
            "① Paris",
            "② Rome",
            "③ Berlin",
            "④ Madrid",
            "⑤ London",
            "⑥ Vienna",
            "(A) Oslo",
            "(B) Lima",
            "(C) Kyiv",
            "(D) Cairo",
            "(E) Quito",
            "(F) Hanoi",
        ],
        3,
        &XS,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 12);
}

#[test]
fn choices_of_three_lanes_in_one_grid_are_not_a_table() {
    let lines = grid_of(
        &[
            "① Paris",
            "② Rome",
            "③ Berlin",
            "(A) Oslo",
            "(B) Lima",
            "(C) Kyiv",
            "1) Cairo",
            "2) Quito",
            "3) Hanoi",
        ],
        3,
        &XS,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 9);
}

#[test]
fn a_change_of_lane_in_the_middle_of_a_row_stays_a_table() {
    let lines = grid_of(
        &[
            "① Paris",
            "② Rome",
            "③ Berlin",
            "④ Madrid",
            "(A) Oslo",
            "(B) Lima",
            "(C) Kyiv",
            "(D) Cairo",
            "(E) Quito",
        ],
        3,
        &XS,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_table_numbered_down_its_first_column_stays_a_table() {
    let lines = grid_of(
        &[
            "1.",
            "Widget",
            "North",
            "2.",
            "Gadget",
            "South",
            "3.",
            "Gizmo",
            "East",
            "4.",
            "Doohickey",
            "West",
        ],
        3,
        &XS,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_table_whose_cells_are_marked_but_not_in_one_sequence_stays_a_table() {
    let lines = grid_of(
        &[
            "(A) Paris",
            "(B) Rome",
            "(A) Berlin",
            "(B) Madrid",
            "(A) London",
            "(B) Vienna",
        ],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_table_whose_columns_each_carry_their_own_labels_stays_a_table() {
    let lines = grid_of(
        &[
            "(a) apple",
            "(a) red",
            "(b) pear",
            "(b) green",
            "(c) plum",
            "(c) purple",
        ],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn consecutive_bare_numbers_alone_in_cells_stay_a_table() {
    let lines = grid_of(&["1", "2", "3", "4", "5", "6", "7", "8", "9"], 3, &XS);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn two_columns_of_consecutive_bare_numbers_stay_a_table() {
    let lines = grid_of(&["1", "2", "3", "4", "5", "6"], 2, &NEAR);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn bare_numbered_choices_set_in_a_grid_are_not_a_table() {
    let lines = grid_of(
        &["1 apple", "2 pear", "3 plum", "4 fig", "5 kiwi", "6 lime"],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn bare_numbered_choices_with_a_measure_in_each_are_not_a_table() {
    let lines = grid_of(
        &[
            "1 2.5 m/s",
            "2 5.0 m/s",
            "3 7.5 m/s",
            "4 10.0 m/s",
            "5 12.5 m/s",
            "6 15.0 m/s",
        ],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn bare_numbered_choices_set_in_three_columns_are_not_a_table() {
    let lines = grid_of(
        &[
            "1 Paris", "2 Rome", "3 Berlin", "4 Madrid", "5 London", "6 Vienna", "7 Oslo",
            "8 Lima", "9 Kyiv",
        ],
        3,
        &XS,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 9);
}

#[test]
fn bare_numbered_choices_under_a_stem_are_not_a_table() {
    let mut lines = vec![line("Which fruit do you like?", 72.0, 720.0)];
    lines.extend(grid_of(
        &["1 apple", "2 pear", "3 plum", "4 fig", "5 kiwi", "6 lime"],
        2,
        &NEAR,
    ));
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 7);
}

#[test]
fn bare_numbers_that_do_not_start_at_one_stay_a_table() {
    let lines = grid_of(
        &["3 apple", "4 pear", "5 plum", "6 fig", "7 kiwi", "8 lime"],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn bare_numbered_choices_with_a_short_last_row_are_not_a_table() {
    let lines = grid_of(
        &[
            "1 apple", "2 pear", "3 plum", "4 fig", "5 kiwi", "6 lime", "7 date",
        ],
        2,
        &NEAR,
    );
    let (tables, _, rest) = detect(lines);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 7);
}

#[test]
fn a_price_list_of_one_unit_stays_a_table() {
    let lines = grid_of(&["1 kg", "2 kg", "3 kg", "4 kg", "5 kg", "6 kg"], 2, &NEAR);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_price_list_under_column_headers_stays_a_table() {
    let lines = grid_of(
        &[
            "Weight", "Weight", "1 kg", "2 kg", "3 kg", "4 kg", "5 kg", "6 kg",
        ],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_multiplication_table_stays_a_table() {
    let lines = grid_of(&["1", "2", "3", "2", "4", "6", "3", "6", "9"], 3, &XS);
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_table_of_years_stays_a_table() {
    let lines = grid_of(
        &[
            "2019", "2020", "2021", "2022", "2023", "2024", "2025", "2026", "2027",
        ],
        3,
        &XS,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_calendar_month_stays_a_table() {
    let days: Vec<String> = (1..=21).map(|day| day.to_string()).collect();
    let texts: Vec<&str> = days.iter().map(String::as_str).collect();
    let xs = [72.0, 130.0, 190.0, 250.0, 310.0, 370.0, 430.0];
    let (tables, _, _) = detect(grid_of(&texts, 7, &xs));
    assert_eq!(tables.len(), 1);
}

#[test]
fn a_numbered_table_with_data_beside_its_numbers_stays_a_table() {
    let lines = grid_of(
        &[
            "No.", "Name", "Score", "1", "Ann", "90", "2", "Bob", "85", "3", "Cy", "70", "4", "Di",
            "66",
        ],
        3,
        &XS,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn rows_of_a_number_and_a_word_counting_down_the_columns_stay_a_table() {
    let lines = grid_of(
        &["1 apple", "4 fig", "2 pear", "5 kiwi", "3 plum", "6 lime"],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

#[test]
fn bare_numbers_mixed_with_markers_in_one_grid_stay_a_table() {
    let lines = grid_of(
        &["1 apple", "2 pear", "(C) plum", "4 fig", "5 kiwi", "6 lime"],
        2,
        &NEAR,
    );
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
}

const SIDES: [f64; 2] = [72.0, 300.0];

fn index_page(left: &[(&str, f64)], right: &[(&str, f64)]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (side, entries) in [left, right].into_iter().enumerate() {
        for (at, (text, indent)) in entries.iter().enumerate() {
            lines.push(line(text, SIDES[side] + indent, 700.0 - 12.0 * at as f64));
        }
    }
    lines
}

fn panel_texts(panels: &[Panels]) -> Vec<Vec<String>> {
    panels
        .iter()
        .flat_map(|panel| &panel.lines)
        .map(|entry| entry.iter().map(|line| line.text.clone()).collect())
        .collect()
}

const LEFT: [(&str, f64); 6] = [
    ("Acrobat, 13", 0.0),
    ("Adobe, 12, 45-47", 0.0),
    ("Reader, 14", 10.0),
    ("Algorithms, 101", 0.0),
    ("Arrays, 7, 9-11", 10.0),
    ("Atlas, 33", 0.0),
];

const RIGHT: [(&str, f64); 6] = [
    ("Bayes, 20, 21", 0.0),
    ("Binary trees, 88-90", 0.0),
    ("Bits, 3", 10.0),
    ("Bytes, 4, 66", 0.0),
    ("Cache, 51", 0.0),
    ("Cycles, 17-19", 0.0),
];

#[test]
fn two_page_columns_of_entries_that_end_in_page_numbers_read_as_an_index_not_a_table() {
    let (tables, panels, rest) = detect(index_page(&LEFT, &RIGHT));
    assert!(tables.is_empty(), "{tables:?}");
    assert!(rest.is_empty(), "{rest:?}");
    let entries = panel_texts(&panels);
    assert_eq!(entries.len(), 12);
    assert_eq!(entries[0], vec!["Acrobat, 13"]);
    assert_eq!(entries[5], vec!["Atlas, 33"]);
    assert_eq!(entries[6], vec!["Bayes, 20, 21"]);
    assert_eq!(entries[11], vec!["Cycles, 17-19"]);
}

#[test]
fn an_entry_that_wraps_with_its_page_numbers_on_a_second_line_stays_one_entry() {
    let mut left = LEFT.to_vec();
    left[1] = ("Adobe, 12, 45-47, 51-53, 60,", 0.0);
    left.insert(2, ("61-63", 10.0));
    let mut right = RIGHT.to_vec();
    right.push(("Data, 30", 0.0));
    let (tables, panels, _) = detect(index_page(&left, &right));
    assert!(tables.is_empty(), "{tables:?}");
    let entries = panel_texts(&panels);
    assert_eq!(
        entries[1],
        vec!["Adobe, 12, 45-47, 51-53, 60,", "61-63"],
        "{entries:?}"
    );
    assert_eq!(entries.len(), 13, "{entries:?}");
}

#[test]
fn three_page_columns_of_entries_read_as_an_index() {
    let mut lines = index_page(&LEFT, &RIGHT);
    for (at, (text, indent)) in RIGHT.iter().enumerate() {
        let text = text.replace("Bayes", "Dijkstra").replace("Cache", "Eval");
        lines.push(line(&text, 520.0 + indent, 700.0 - 12.0 * at as f64));
    }
    let (tables, panels, _) = detect(lines);
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(panel_texts(&panels).len(), 18);
}

#[test]
fn a_term_with_a_page_number_beside_values_stays_a_table() {
    let right = ["5", "9", "14", "31", "40", "2"];
    let mut lines = Vec::new();
    for (at, ((text, _), value)) in LEFT.iter().zip(right).enumerate() {
        lines.extend(row(&[text, value], &SIDES, 700.0 - 12.0 * at as f64));
    }
    let (tables, panels, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn a_price_list_stays_a_table() {
    let items = [
        ("Widget", "$4.50"),
        ("Gadget", "$12.00"),
        ("Gizmo", "$7.25"),
        ("Sprocket", "$0.99"),
        ("Cog", "$3.10"),
    ];
    let mut lines = Vec::new();
    for (at, (name, price)) in items.iter().enumerate() {
        lines.extend(row(&[name, price], &SIDES, 700.0 - 12.0 * at as f64));
    }
    let (tables, panels, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn a_glossary_of_terms_and_definitions_stays_a_table() {
    let entries = [
        ("Index", "A list of terms"),
        ("Glossary", "A list of words"),
        ("Table", "Rows and columns"),
        ("Column", "A vertical set"),
        ("Row", "A horizontal set"),
    ];
    let mut lines = Vec::new();
    for (at, (term, meaning)) in entries.iter().enumerate() {
        lines.extend(row(&[term, meaning], &SIDES, 700.0 - 12.0 * at as f64));
    }
    let (tables, panels, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn a_two_column_table_of_numbers_stays_a_table() {
    let rows = [
        ("1990", "12, 14"),
        ("1991", "15, 16"),
        ("1992", "17, 18"),
        ("1993", "19, 20"),
    ];
    let mut lines = Vec::new();
    for (at, (year, values)) in rows.iter().enumerate() {
        lines.extend(row(&[year, values], &SIDES, 700.0 - 12.0 * at as f64));
    }
    let (tables, panels, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn a_table_of_contents_with_a_title_beside_each_page_still_reads_as_lines() {
    let (tables, panels, rest) = detect(contents(&[
        ("Acrobat, the reader", "1"),
        ("Adobe, the maker", "12"),
        ("Algorithms, the craft", "30"),
        ("Atlas, the book", "41"),
    ]));
    assert!(tables.is_empty());
    assert!(panels.is_empty());
    assert_eq!(rest.len(), 4);
}

fn long_index(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        let baseline = 100_000.0 - 12.0 * f64::from(index);
        lines.extend(row(&["Acrobat, 13", "Bayes, 20, 21"], &SIDES, baseline));
    }
    lines
}

#[test]
fn the_work_on_an_index_grows_in_step_with_its_length() {
    let (found, small) = crate::work::measure(|| detect(long_index(1_000)));
    let (grown, large) = crate::work::measure(|| detect(long_index(4_000)));

    assert!(found.0.is_empty());
    assert_eq!(panel_texts(&grown.1).len(), 8_000);
    assert!(large <= 4 * small + 100, "{small} then {large}");
}

#[test]
fn lines_under_a_page_column_that_runs_longer_than_the_other_stay_in_that_column() {
    let mut left = LEFT.to_vec();
    left.extend([("Aviation, 9", 0.0), ("Axes, 2, 4", 0.0)]);
    let (tables, panels, rest) = detect(index_page(&left, &RIGHT));
    assert!(tables.is_empty(), "{tables:?}");
    assert!(rest.is_empty(), "{rest:?}");
    let entries = panel_texts(&panels);
    assert_eq!(entries.len(), 14, "{entries:?}");
    assert_eq!(entries[7], vec!["Axes, 2, 4"]);
    assert_eq!(entries[8], vec!["Bayes, 20, 21"]);
}

fn pairs_page(rows: &[(&str, &str)]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (at, (left, right)) in rows.iter().enumerate() {
        lines.extend(row(&[left, right], &SIDES, 700.0 - 12.0 * at as f64));
    }
    lines
}

const RESULTS: [(&str, &str); 4] = [
    ("Arsenal, 3", "Chelsea, 1"),
    ("Everton, 2", "Brighton, 0"),
    ("Leeds, 1", "Fulham, 1"),
    ("Spurs, 0", "Wolves, 2"),
];

#[test]
fn rows_of_a_name_and_a_number_in_every_column_under_headers_stay_a_table() {
    let mut rows = vec![("Home", "Away")];
    rows.extend(RESULTS);
    let (tables, panels, _) = detect(pairs_page(&rows));
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn rows_of_a_name_and_a_number_in_every_column_without_headers_stay_a_table() {
    let (tables, panels, _) = detect(pairs_page(&RESULTS));
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn rows_of_an_author_and_a_year_in_every_column_stay_a_table() {
    let (tables, panels, _) = detect(pairs_page(&[
        ("Smith, 2004", "Jones, 1999"),
        ("Walker, 2011", "Adams, 1987"),
        ("Brown, 1995", "Young, 2008"),
        ("Hall, 2001", "Clark, 1993"),
    ]));
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn a_page_number_takes_n_and_f_only_as_its_last_letters() {
    for token in ["12", "12n", "12f", "12ff", "45-47,", "7\u{2013}9"] {
        assert!(is_reference(token), "{token}");
    }
    for token in ["1n2f", "12nf", "n", "f12", "12fn", "ff"] {
        assert!(!is_reference(token), "{token}");
    }
}

#[test]
fn headed_columns_of_names_and_numbers_stay_a_table_even_when_they_sort() {
    let (tables, panels, _) = detect(pairs_page(&[
        ("Home", "Away"),
        ("Arsenal, 3", "Fulham, 1"),
        ("Brighton, 2", "Leeds, 0"),
        ("Chelsea, 1", "Spurs, 1"),
        ("Everton, 0", "Wolves, 2"),
    ]));
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

#[test]
fn headerless_columns_of_names_and_numbers_that_sort_through_both_columns_read_as_an_index() {
    let (tables, panels, _) = detect(pairs_page(&[
        ("Arsenal, 3", "Fulham, 1"),
        ("Brighton, 2", "Leeds, 0"),
        ("Chelsea, 1", "Spurs, 1"),
        ("Everton, 0", "Wolves, 2"),
    ]));
    assert!(tables.is_empty());
    assert_eq!(panel_texts(&panels).len(), 8);
}

#[test]
fn columns_that_open_with_subentries_that_carry_no_page_number_read_as_an_index() {
    let left = [
        ("analysis", 10.0),
        ("Arrays, 7", 0.0),
        ("Atlas, 33", 0.0),
        ("Axes, 2, 4", 0.0),
    ];
    let right = [
        ("sorting", 10.0),
        ("Bayes, 20, 21", 0.0),
        ("Bytes, 4, 66", 0.0),
        ("Cache, 51", 0.0),
    ];
    let (tables, panels, _) = detect(index_page(&left, &right));
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(panel_texts(&panels).len(), 8);
}

#[test]
fn long_entries_that_wrap_to_three_lines_in_both_columns_read_as_an_index() {
    let long = "theory and practice of the subject";
    let more = "as taught in early school years";
    let heads = ["Bin", "Dat", "Eel", "Gap", "Hip", "Ink"].map(|head| format!("{head}, {long}"));
    let mut left: Vec<(&str, f64)> = Vec::new();
    let mut right: Vec<(&str, f64)> = Vec::new();
    for (at, head) in heads.iter().enumerate() {
        let side = if at < 3 { &mut left } else { &mut right };
        side.extend([
            (head.as_str(), 0.0),
            (more, 10.0),
            ("schools, 4, 18, 30", 10.0),
        ]);
    }
    left.push(("Fan, 8", 0.0));
    right.push(("Jam, 9", 0.0));
    let (tables, panels, _) = detect(index_page(&left, &right));
    assert!(tables.is_empty(), "{tables:?}");
    let entries = panel_texts(&panels);
    assert_eq!(entries.len(), 8, "{entries:?}");
    assert_eq!(entries[0].len(), 3);
}

#[test]
fn a_header_row_that_sits_flush_with_the_entries_below_it_still_makes_a_table() {
    let (tables, panels, _) = detect(pairs_page(&[
        ("Home", "Away"),
        ("Arsenal, 3", "Fulham, 1"),
        ("Brighton, 2", "Leeds, 0"),
        ("Chelsea, 1", "Spurs, 1"),
    ]));
    assert_eq!(tables.len(), 1);
    assert!(panels.is_empty());
}

fn run_of(lines: &[Line], held: usize) -> Run<'static> {
    let mut run = Run::new(unlearned());
    for index in 0..held {
        let members = [&lines[index]];
        let bands = widen(&run.bands, &members).unwrap();
        run.push(
            entry_of(index, vec![index], lines, unlearned(), false),
            bands,
        );
    }
    run
}

#[test]
fn overlapping_bands_stay_apart_when_no_line_wraps_from_one_into_the_other() {
    let lines = [
        line("Al, 333", 100.0, 700.0),
        line("Bo, 44", 125.0, 688.0),
        line("Cy, 5", 100.0, 676.0),
    ];
    let run = run_of(&lines, 2);
    assert_eq!(run.bands.len(), 2);
    assert!(run.joined_bands(&lines, &[&lines[2]]).is_none());
}

#[test]
fn overlapping_bands_join_when_a_line_wraps_from_one_into_the_other() {
    let lines = [
        line("Al, see", 100.0, 700.0),
        line("3, 4", 130.0, 688.0),
        line("Cy, 5", 100.0, 676.0),
    ];
    let run = run_of(&lines, 2);
    assert_eq!(run.bands.len(), 2);
    assert_eq!(
        run.joined_bands(&lines, &[&lines[2]]).map(|b| b.len()),
        Some(1)
    );
}

const TAX: [f64; 5] = [72.0, 102.0, 132.0, 192.0, 250.0];

fn tax_rows(first: f64) -> Vec<Line> {
    let mut lines = row(&["0", "5", "0", "0", "0"], &TAX, first);
    lines.extend(row(&["5", "15", "1", "1", "1"], &TAX, first - 10.0));
    lines.extend(row(&["15", "25", "2", "2", "2"], &TAX, first - 20.0));
    lines.extend(row(&["25", "50", "4", "4", "4"], &TAX, first - 30.0));
    lines
}

fn wrapped_header() -> Vec<Line> {
    let mut lines = row(&["At", "But", "Single", "Married", "Head"], &TAX, 740.0);
    lines.extend(row(
        &["least", "less", "filing"],
        &[72.0, 102.0, 192.0],
        730.0,
    ));
    lines.extend(row(&["than", "separately"], &[102.0, 192.0], 720.0));
    lines
}

#[test]
fn a_header_wrapped_over_three_lines_at_the_pitch_of_the_rows_is_one_row() {
    let mut lines = wrapped_header();
    lines.extend(tax_rows(710.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].rows()[0],
        vec![
            "At least",
            "But less than",
            "Single",
            "Married filing separately",
            "Head"
        ]
    );
    assert_eq!(tables[0].rows, 5);
}

#[test]
fn two_text_rows_that_fill_every_column_above_figures_stay_two_rows() {
    let mut lines = row(&["Item", "Region", "Sales"], &WIDE, 740.0);
    lines.extend(row(&["Widget", "North", "high"], &WIDE, 730.0));
    lines.extend(row(&["Gadget", "South", "low"], &WIDE, 720.0));
    lines.extend(row(&["Gizmo", "East", "40"], &WIDE, 710.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows, 4);
    assert_eq!(tables[0].rows()[1], vec!["Widget", "North", "high"]);
}

#[test]
fn a_text_row_with_a_blank_cell_in_wide_columns_above_figures_stays_a_row() {
    let mut lines = row(&["Name", "City", "Votes"], &XS, 740.0);
    lines.extend(row(&["Alice", "Paris"], &XS, 730.0));
    lines.extend(row(&["Bob", "Rome", "12"], &XS, 720.0));
    lines.extend(row(&["Carl", "Oslo", "9"], &XS, 710.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows()[0], vec!["Name", "City", "Votes"]);
    assert_eq!(tables[0].rows()[1][0], "Alice");
}

#[test]
fn a_lower_case_row_with_an_empty_cell_in_a_wide_column_stays_a_row() {
    let mut lines = row(&["Country", "Capital", "Population"], &XS, 740.0);
    lines.extend(row(&["france", "paris"], &XS, 730.0));
    lines.extend(row(&["germany", "berlin", "83"], &XS, 720.0));
    lines.extend(row(&["italy", "rome", "59"], &XS, 710.0));
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        tables[0].rows()[0],
        vec!["Country", "Capital", "Population"]
    );
    assert_eq!(tables[0].rows()[1][0], "france");
}

#[test]
fn a_wrapped_looking_row_over_a_body_of_text_stays_a_row() {
    let mut lines = wrapped_header();
    for (at, words) in [
        ["ab", "cd", "10", "10", "10"],
        ["ef", "gh", "20", "20", "20"],
    ]
    .iter()
    .enumerate()
    {
        lines.extend(row(words, &TAX, 710.0 - 10.0 * at as f64));
    }
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables[0].rows()[0][0], "At");
    assert_eq!(tables[0].rows()[1][0], "least");
}

fn centered_headers(top: f64) -> Vec<Line> {
    let mut lines = row(&["PORT", "SHIPCALLS"], &[72.0, 214.0], top);
    lines.extend(row(&["Foreign", "Domestic"], &[178.0, 236.0], top - 15.0));
    let rows = [
        ("MANILA", "2454", "6,125"),
        ("CEBU", "1138", "79,500"),
        ("DAVAO", "750", "17,807"),
        ("LUCENA", "74", "4,428"),
    ];
    for (step, (port, foreign, domestic)) in rows.into_iter().enumerate() {
        let baseline = top - 30.0 - 15.0 * step as f64;
        lines.push(line(port, 72.0, baseline));
        lines.push(line(foreign, 228.0 - 5.0 * foreign.len() as f64, baseline));
        lines.push(line(
            domestic,
            300.0 - 5.0 * domestic.len() as f64,
            baseline,
        ));
    }
    lines
}

#[test]
fn header_rows_centered_wider_than_right_aligned_figures_sit_over_the_figure_columns() {
    let (tables, _, rest) = detect(centered_headers(720.0));
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (6, 3));
    assert_eq!(
        tables[0].rows(),
        vec![
            vec!["PORT", "SHIPCALLS", ""],
            vec!["", "Foreign", "Domestic"],
            vec!["MANILA", "2454", "6,125"],
            vec!["CEBU", "1138", "79,500"],
            vec!["DAVAO", "750", "17,807"],
            vec!["LUCENA", "74", "4,428"],
        ]
    );
}

#[test]
fn a_header_that_lines_up_with_its_columns_is_still_one_row_over_the_body() {
    let mut lines = row(
        &["Port", "Foreign", "Domestic"],
        &[72.0, 200.0, 275.0],
        720.0,
    );
    for (step, cells) in [
        ["MANILA", "2454", "6,125"],
        ["CEBU", "1138", "79,500"],
        ["DAVAO", "750", "17,807"],
    ]
    .iter()
    .enumerate()
    {
        let baseline = 705.0 - 15.0 * step as f64;
        lines.extend(row(cells, &[72.0, 200.0, 275.0], baseline));
    }
    let (tables, _, rest) = detect(lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!((tables[0].rows, tables[0].cols), (4, 3));
    assert_eq!(tables[0].rows()[0], vec!["Port", "Foreign", "Domestic"]);
}

fn tables_with_centered_headers(count: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for index in 0..count {
        lines.extend(centered_headers(1_000_000.0 - 200.0 * f64::from(index)));
    }
    lines
}

#[test]
fn the_work_on_tables_with_centered_headers_grows_in_step_with_their_number() {
    let (found, small) = crate::work::measure(|| detect(tables_with_centered_headers(500)));
    let (grown, large) = crate::work::measure(|| detect(tables_with_centered_headers(2_000)));

    assert_eq!(found.0.len(), 500);
    assert_eq!(grown.0.len(), 2_000);
    assert!(grown.0.iter().all(|table| table.rows == 6));
    assert!(large <= 4 * small + 1_000, "{small} then {large}");
}

const BODY: [&str; 10] = [
    "Check your emotions. If a claim",
    "causes strong emotion, anger or",
    "pride, you must fact-check this",
    "claim. Remember that we more",
    "readily accept information that",
    "confirms our beliefs and we tend",
    "to think less critically about",
    "that kind of information than",
    "challenges our beliefs, which we",
    "must weigh with care.",
];

const SIDEBAR: [&str; 10] = [
    "In these",
    "chapters we're",
    "focusing on",
    "researching a",
    "wicked problem,",
    "but the SIFT",
    "method is a",
    "great thing to",
    "use before you",
    "share it widely.",
];

fn beside_a_sidebar(pitch: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    for step in 0..BODY.len() {
        let baseline = 700.0 - pitch * step as f64;
        lines.push(line(BODY[step], 72.0, baseline));
        lines.push(line(SIDEBAR[step], 330.0, baseline));
    }
    lines
}

fn read(lines: Vec<Line>) -> (usize, Vec<String>) {
    let leading = Leading::of_page(&lines);
    let (tables, _, rest) = super::detect(lines, &leading);
    let blocks = crate::layout::blocks::build_with(rest, &leading);
    let texts = blocks
        .iter()
        .map(|block| {
            let lines: Vec<&str> = block.lines.iter().map(|line| line.text.as_str()).collect();
            lines.join(" ")
        })
        .collect();
    (tables.len(), texts)
}

#[test]
fn a_column_of_prose_beside_a_narrow_column_of_prose_at_the_leading_of_the_page_stays_text() {
    let (tables, texts) = read(beside_a_sidebar(1.556 * SIZE));
    assert_eq!(tables, 0);
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert_eq!(texts[0], BODY.join(" "));
    assert_eq!(texts[1], SIDEBAR.join(" "));
}

#[test]
fn a_narrow_column_of_wrapped_lines_is_judged_by_its_own_measure() {
    let lines: Vec<Line> = SIDEBAR
        .iter()
        .enumerate()
        .map(|(step, text)| line(text, 330.0, 700.0 - 15.56 * step as f64))
        .collect();
    let leading = Leading::of_page(&lines);
    let column: Vec<&Line> = lines.iter().collect();
    assert!(is_prose_column(&column, &leading));
}

#[test]
fn a_table_of_short_text_cells_at_the_same_leading_stays_a_table() {
    let rows = [
        ["Ada Lovelace", "Lead engineer", "London"],
        ["Alan Turing", "Cryptanalyst", "Wilmslow"],
        ["Grace Hopper", "Rear admiral", "New York"],
        ["Edsger Dijkstra", "Professor", "Nuenen"],
        ["Barbara Liskov", "Institute professor", "Boston"],
        ["Donald Knuth", "Emeritus professor", "Stanford"],
    ];
    let mut lines = Vec::new();
    for (step, cells) in rows.iter().enumerate() {
        lines.extend(row(cells, &XS, 700.0 - 15.56 * step as f64));
    }
    let (tables, texts) = read(lines);
    assert_eq!(tables, 1);
    assert!(texts.is_empty(), "{texts:?}");
}

fn schedules() -> Vec<Line> {
    let amounts = [
        ["$0", "$7,825", "10%", "$0"],
        ["7,825", "31,850", "$782.50 + 15%", "7,825"],
        ["31,850", "64,250", "4,386.25 + 25%", "31,850"],
        ["64,250", "97,925", "12,486.25 + 28%", "64,250"],
        ["97,925", "174,850", "21,915.25 + 33%", "97,925"],
        ["174,850", "...............", "47,300.50 + 35%", "174,850"],
    ];
    let rights = [110.0, 170.0, 250.0, 330.0];
    let mut lines = Vec::new();
    for shift in [0.0, 300.0] {
        lines.push(line(
            "Schedule Y Married Filing Separate",
            72.0 + shift,
            760.0,
        ));
        lines.push(line(
            "Returns If you checked Box 3, 4, or 5",
            72.0 + shift,
            748.0,
        ));
        lines.push(line("If taxable", 72.0 + shift, 720.0));
        lines.push(line("The tax is:", 180.0 + shift, 720.0));
        lines.push(line("income is:", 72.0 + shift, 708.0));
        for (step, cells) in amounts.iter().enumerate() {
            let baseline = 660.0 - 17.0 * step as f64;
            for (cell, right) in cells.iter().zip(rights) {
                let width = 5.0 * cell.chars().count() as f64;
                lines.push(line(cell, right + shift - width, baseline));
            }
        }
    }
    lines
}

#[test]
fn rate_schedules_side_by_side_stay_tables_beside_headers_set_at_the_body_pitch() {
    let (tables, texts) = read(schedules());
    assert!(tables > 0, "{texts:?}");
    assert!(
        texts.iter().all(|text| !text.contains("$7,825 31,850")),
        "{texts:?}"
    );
}

#[test]
fn the_rows_of_a_table_of_figures_do_not_teach_the_leading_of_the_page() {
    let lines = schedules();
    let leading = Leading::of_page(&lines);
    assert!(leading.limit(&lines[0]) <= MAX_LINE_PITCH);
}

fn prose_at(top: f64, pitch: f64) -> Vec<Line> {
    BODY.iter()
        .take(4)
        .enumerate()
        .map(|(step, text)| line(text, 72.0, top - pitch * step as f64))
        .collect()
}

#[test]
fn a_paragraph_a_few_lines_below_a_table_at_the_leading_of_the_page_stays_out_of_it() {
    let pitch = 1.556 * SIZE;
    let glossary = [
        ["Bow", "The front of a boat"],
        ["Stern", "The back end of it"],
        ["Port", "The left side facing forward"],
        ["Starboard", "The right side facing forward"],
        ["Keel", "The spine along the bottom"],
        ["Hull", "The watertight body"],
    ];
    for gap in [2.0, 3.0, 3.3, 4.0, 6.0] {
        let mut lines = prose_at(720.0, pitch);
        for (step, cells) in glossary.iter().enumerate() {
            lines.extend(row(cells, &XS, 640.0 - pitch * step as f64));
        }
        let last = 640.0 - pitch * (glossary.len() - 1) as f64;
        lines.extend(prose_at(last - gap * 10.0, pitch));
        let leading = Leading::of_page(&lines);
        let (tables, _, rest) = super::detect(lines, &leading);
        let texts: Vec<String> = crate::layout::blocks::build_with(rest, &leading)
            .iter()
            .map(|block| {
                let lines: Vec<&str> = block.lines.iter().map(|line| line.text.as_str()).collect();
                lines.join(" ")
            })
            .collect();
        assert_eq!(tables.len(), 1, "gap {gap}: {texts:?}");
        assert_eq!(tables[0].rows, glossary.len(), "gap {gap}");
        assert_eq!(texts.len(), 2, "gap {gap}: {texts:?}");
    }
}

#[test]
fn a_question_above_indented_options_keeps_its_own_line() {
    let pitch = 1.556 * SIZE;
    let mut lines = prose_at(720.0, pitch);
    lines.push(line("How often do you read the news?", 72.0, 650.0));
    let options = [
        "( ) Yes, every day",
        "( ) Most days",
        "( ) Some days",
        "( ) Rarely or never",
    ];
    for (step, text) in options.iter().enumerate() {
        lines.push(line(text, 90.0, 650.0 - pitch * (step + 1) as f64));
    }
    lines.extend(prose_at(560.0, pitch));
    let (_, texts) = read(lines);
    assert!(
        texts
            .iter()
            .any(|text| text == "How often do you read the news?"),
        "{texts:?}"
    );
}

fn spread(text: &str, x0: f64, x1: f64, baseline: f64) -> Line {
    let letters: usize = text.split(' ').map(|word| word.chars().count()).sum();
    let space = 2.5;
    let scale = (x1 - x0 - space * (text.split(' ').count() - 1) as f64) / letters as f64;
    let mut at = x0;
    let spans: Vec<(f64, f64)> = text
        .split(' ')
        .map(|word| {
            let span = (at, at + scale * word.chars().count() as f64);
            at = span.1 + space;
            span
        })
        .collect();
    let mut made = with_words(line(text, x0, baseline), &spans, x1);
    made.size = 9.0;
    made
}

fn grouped_header(top: f64) -> Vec<Line> {
    let mut lines = vec![
        spread("No.", 62.0, 76.0, top),
        spread("Political party", 88.0, 141.0, top),
        spread("Provisional registration", 257.0, 348.0, top),
        spread("result on 7 March", 267.0, 337.0, top - 10.8),
        spread("Official registration result on", 370.0, 481.0, top),
        spread("29 April", 410.0, 440.0, top - 10.8),
        spread("Difference in", 493.0, 543.0, top),
        spread("the number", 495.0, 540.0, top - 10.8),
        spread("of candidates", 491.0, 544.0, top - 21.6),
    ];
    for (x0, x1, text) in [
        (250.0, 292.0, "Number of"),
        (311.0, 354.0, "Number of"),
        (373.0, 415.0, "Number of"),
        (435.0, 477.0, "Number of"),
    ] {
        lines.push(spread(text, x0, x1, top - 26.4));
    }
    for (x0, x1, text) in [
        (250.0, 292.0, "commune/"),
        (311.0, 355.0, "candidates"),
        (373.0, 415.0, "commune/"),
        (434.0, 478.0, "candidates"),
    ] {
        lines.push(spread(text, x0, x1, top - 37.2));
    }
    lines.push(spread("sangkat", 256.0, 287.0, top - 48.0));
    lines.push(spread("sangkat", 379.0, 410.0, top - 48.0));
    for (step, cells) in [
        [
            "1",
            "Cambodian Party",
            "1,652",
            "28,008",
            "1,652",
            "28,008",
            "0",
        ],
        [
            "2",
            "Candlelight Party",
            "1,649",
            "23,679",
            "1,623",
            "23,939",
            "+260",
        ],
        [
            "3",
            "Funcinpec Party",
            "715",
            "9,407",
            "680",
            "9,952",
            "+545",
        ],
    ]
    .iter()
    .enumerate()
    {
        let baseline = top - 63.6 - 15.5 * step as f64;
        for (x0, x1, text) in [66.0, 88.0, 260.0, 319.0, 383.0, 442.0, 515.0]
            .iter()
            .zip(cells)
            .map(|(x0, text)| (*x0, *x0 + 5.0 * text.chars().count() as f64, *text))
        {
            lines.push(spread(text, x0, x1, baseline));
        }
    }
    lines
}

fn spans_of(table: &Table) -> Vec<(usize, usize, usize, usize)> {
    table
        .placements()
        .iter()
        .filter(|placed| placed.row_span > 1 || placed.col_span > 1)
        .map(|placed| (placed.row, placed.col, placed.row_span, placed.col_span))
        .collect()
}

#[test]
fn a_group_header_over_two_columns_is_one_cell_that_spans_them() {
    let (tables, _, rest) = detect(grouped_header(720.0));
    assert!(
        rest.is_empty(),
        "{:?}",
        rest.iter().map(|line| &line.text).collect::<Vec<_>>()
    );
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (5, 7));
    assert_eq!(
        spans_of(&tables[0]),
        vec![
            (0, 0, 2, 1),
            (0, 1, 2, 1),
            (0, 2, 1, 2),
            (0, 4, 1, 2),
            (0, 6, 2, 1)
        ]
    );
    assert_eq!(
        tables[0].rows()[0][2],
        "Provisional registration result on 7 March"
    );
    assert_eq!(
        tables[0].rows()[0][6],
        "Difference in the number of candidates"
    );
}

#[test]
fn a_single_row_header_over_plain_columns_has_no_spans() {
    let (tables, _, _) = detect(sales());
    assert!(!tables[0].has_spans());
}

#[test]
fn a_wide_body_cell_that_crosses_a_gutter_is_not_a_span() {
    let mut lines = sales();
    lines.extend(row(&["Total across all regions"], &[72.0], 620.0));
    lines.extend(row(&["Spare", "West", "7"], &XS, 600.0));
    let (tables, _, _) = detect(lines);
    assert!(tables.iter().all(|table| !table.has_spans()));
}

const YEARS: [f64; 5] = [150.0, 230.0, 310.0, 390.0, 470.0];

fn centred_group(title: &str, title_x: f64) -> Vec<Line> {
    let width = 5.0 * title.chars().count() as f64;
    let mut lines = vec![spread(title, title_x, title_x + width, 718.0)];
    lines.extend(row(&["Remittance"], &[560.0], 718.0));
    lines.extend(row(&["Country"], &[72.0], 707.7));
    lines.extend(row(&["inflows"], &[560.0], 707.7));
    lines.extend(row(&["(US$"], &[560.0], 697.4));
    lines.extend(row(
        &["Early", "Middle", "Later", "Recent", "Latest"],
        &YEARS,
        700.7,
    ));
    for (step, name) in ["Cambodia", "Indonesia", "Thailand", "Viet Nam"]
        .iter()
        .enumerate()
    {
        let baseline = 683.8 - 13.0 * step as f64;
        lines.extend(row(&[name], &[72.0], baseline));
        lines.extend(row(
            &["7.5%", "9.4%", "4.0%", "18.6%", "2.7%"],
            &YEARS,
            baseline,
        ));
        lines.extend(row(&["1,272"], &[560.0], baseline));
    }
    lines
}

#[test]
fn a_header_centred_over_a_run_of_headers_spans_them() {
    let (tables, _, rest) = detect(centred_group("Average annual growth", 272.5));
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert!(
        spans_of(&tables[0]).contains(&(0, 1, 1, 5)),
        "{:?}",
        spans_of(&tables[0])
    );
    assert_eq!(tables[0].rows()[0][1], "Average annual growth");
}

#[test]
fn a_header_off_centre_of_the_run_beneath_it_takes_no_span() {
    let (tables, _, _) = detect(centred_group("Growth", 150.0));
    assert!(
        tables
            .iter()
            .all(|table| !spans_of(table).contains(&(0, 1, 1, 5)))
    );
}

#[test]
fn a_header_line_that_wraps_over_one_column_is_not_a_group() {
    let mut lines = vec![spread("Net", 317.5, 332.5, 711.7)];
    lines.extend(row(&["Country"], &[72.0], 700.7));
    lines.extend(row(
        &["Early", "Middle", "Later", "Recent", "Latest"],
        &YEARS,
        700.7,
    ));
    for (step, name) in ["Cambodia", "Indonesia", "Thailand", "Viet Nam"]
        .iter()
        .enumerate()
    {
        let baseline = 683.8 - 13.0 * step as f64;
        lines.extend(row(&[name], &[72.0], baseline));
        lines.extend(row(
            &["7.5%", "9.4%", "4.0%", "18.6%", "2.7%"],
            &YEARS,
            baseline,
        ));
    }
    let (tables, _, _) = detect(lines);
    assert!(tables.iter().all(|table| !table.has_spans()));
}

const PAIRS: [f64; 5] = [72.0, 170.0, 240.0, 340.0, 410.0];

fn two_groups() -> Vec<Line> {
    let mut lines = vec![line("Men", 207.5, 714.0), line("Women", 372.5, 714.0)];
    lines.extend(row(
        &["Region", "2021", "2022", "2021", "2022"],
        &PAIRS,
        700.0,
    ));
    for (step, name) in ["North", "South", "East", "West"].iter().enumerate() {
        let baseline = 686.0 - 14.0 * step as f64;
        lines.extend(row(&[name, "12.5", "14.1", "9.8", "7.2"], &PAIRS, baseline));
    }
    lines
}

#[test]
fn group_titles_set_in_the_gutters_between_their_columns_span_them() {
    let (tables, _, rest) = detect(two_groups());
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (6, 5));
    assert_eq!(spans_of(&tables[0]), vec![(0, 1, 1, 2), (0, 3, 1, 2)]);
    assert_eq!(tables[0].rows()[0][1], "Men");
    assert_eq!(tables[0].rows()[0][3], "Women");
}

#[test]
fn a_title_centred_over_one_column_is_not_a_group_title() {
    let mut lines = two_groups();
    lines[0] = line("Men", 172.5, 714.0);
    lines.remove(1);
    let (tables, _, _) = detect(lines);
    assert!(tables.iter().all(|table| !table.has_spans()));
}

#[test]
fn two_labels_on_one_line_never_share_a_gutter_column() {
    let bands = [
        Band {
            x0: 72.0,
            x1: 102.0,
        },
        Band {
            x0: 170.0,
            x1: 190.0,
        },
    ];
    let members = [
        (line("Date", 72.0, 700.0), Some(0)),
        (line("No", 110.0, 700.0), None),
    ];
    assert!(settle_strays(&members, &bands).is_none());
    let lone = [(line("Men", 120.0, 700.0), None)];
    assert_eq!(
        settle_strays(&lone, &bands).map(|settled| settled[0].1),
        Some(0)
    );
}

#[test]
fn a_lone_line_in_a_gutter_above_a_table_is_not_a_group_title() {
    let mut lines = vec![line("2", 237.5, 714.0)];
    lines.extend(two_groups().split_off(2));
    let (tables, _, _) = detect(lines);
    assert!(tables.iter().all(|table| !table.has_spans()));
}

#[test]
fn a_group_title_over_the_label_column_spans_it_too() {
    let mut lines = vec![line("Men", 123.5, 714.0), line("Women", 372.5, 714.0)];
    lines.extend(two_groups().split_off(2));
    let (tables, _, _) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert_eq!(spans_of(&tables[0]), vec![(0, 0, 1, 2), (0, 3, 1, 2)]);
}

const SIX: [f64; 7] = [72.0, 150.0, 210.0, 270.0, 330.0, 390.0, 450.0];

fn six_bands() -> Vec<Band> {
    SIX.iter()
        .map(|x| Band {
            x0: *x,
            x1: x + 20.0,
        })
        .collect()
}

fn leaf_row() -> Vec<Below> {
    ["Alpa", "Orca", "Math", "Pair", "Feed", "Mixs"]
        .iter()
        .zip(&SIX[1..])
        .enumerate()
        .map(|(at, (text, x))| Below {
            col: at + 1,
            line: line(text, *x, 700.0),
        })
        .collect()
}

fn group_row() -> Piece {
    Piece {
        lines: row(&["Prop", "Inst", "Alig"], &[72.0, 210.0, 390.0], 714.0),
        cols: vec![0, 2, 5],
    }
}

#[test]
fn a_group_title_centred_over_header_cells_reaches_all_of_them() {
    let reach = run_reach(&group_row(), &six_bands(), &leaf_row(), &[]);
    assert_eq!(reach, vec![1, 3, 3]);
    assert!(reaches_across(&group_row(), &reach, 7, false));
    assert!(!is_spread(&group_row(), &six_bands(), false));
}

#[test]
fn a_centred_line_that_wraps_under_another_reaches_only_its_own_column() {
    let top = line("Inst", 210.0, 725.0);
    let reach = run_reach(&group_row(), &six_bands(), &leaf_row(), &[&top]);
    assert_eq!(reach, vec![1, 1, 3]);
}

#[test]
fn a_paragraph_after_a_table_with_words_at_its_column_edges_is_not_a_row() {
    let mut lines = sales();
    let a = "a".repeat(25);
    let b = "b".repeat(25);
    let first = format!("{a} {b} cccccccccc dddddddd");
    let second = format!("{} eeee ffff", "g".repeat(50));
    lines.push(line(&first, 72.0, 620.0));
    lines.push(line(&second, 72.0, 606.0));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    assert!(
        tables[0]
            .rows()
            .iter()
            .all(|row| !row[0].text.starts_with("aaa")),
        "{:?}",
        tables[0].rows()
    );
    assert!(rest.iter().any(|line| line.text == first));
}

#[test]
fn a_fused_last_row_with_a_figure_in_its_column_stays_a_row_over_a_lowercase_paragraph() {
    let mut lines = sales();
    lines.push(with_words(
        line("Gismo North 990", 72.0, 620.0),
        &[(72.0, 97.0), (200.0, 225.0), (330.0, 345.0)],
        345.0,
    ));
    let next = format!("{} and {}", "r".repeat(40), "s".repeat(30));
    lines.push(line(&next, 72.0, 606.0));
    lines.push(line("thank you.", 72.0, 592.0));
    let (tables, _, rest) = detect(lines);
    assert_eq!(tables.len(), 1);
    let rows = tables[0].rows();
    let last: Vec<&str> = rows[4].iter().map(|cell| cell.text.as_str()).collect();
    assert_eq!(last, ["Gismo", "North", "990"]);
    assert!(rest.iter().any(|line| line.text == next));
}
