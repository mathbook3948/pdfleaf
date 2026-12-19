use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const SIZE: f64 = 10.0;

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

fn styled(text: &str, x: f64, baseline: f64, bold: bool) -> Line {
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
        font: Arc::new(FontStyle {
            bold,
            ..FontStyle::default()
        }),
        first_word: 5.0 * text.split(' ').next().unwrap_or("").chars().count() as f64,
        bullet: 0,
        splits_word: false,
        words: words_of(text, x),
    }
}

fn line(text: &str, x: f64, baseline: f64) -> Line {
    styled(text, x, baseline, false)
}

fn rule(y: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Horizontal,
        at: y,
        from,
        to,
        width: 0.0,
    }
}

fn rules(ys: &[f64], from: f64, to: f64) -> Vec<Ruling> {
    ys.iter().map(|y| rule(*y, from, to)).collect()
}

fn row(cells: &[&str], xs: &[f64], baseline: f64) -> Vec<Line> {
    cells
        .iter()
        .zip(xs)
        .map(|(text, x)| line(text, *x, baseline))
        .collect()
}

const XS: [f64; 3] = [72.0, 160.0, 260.0];

fn cells_of(table: &Table) -> Vec<Vec<String>> {
    table
        .rows()
        .into_iter()
        .map(|row| row.into_iter().map(|cell| cell.text).collect())
        .collect()
}

fn find(rulings: &[Ruling], lines: Vec<Line>, framing: Framing) -> (Vec<Table>, Vec<Line>) {
    detect(rulings, lines, framing, &[])
}

fn booktabs() -> (Vec<Ruling>, Vec<Line>) {
    let mut lines = row(&["ARC", "HellaSwag", "MMLU"], &XS, 708.0);
    lines.extend(row(&["0.06", "N/A", "0.15"], &XS, 680.0));
    (rules(&[720.0, 700.0, 660.0], 70.0, 330.0), lines)
}

#[test]
fn a_header_row_over_a_row_of_values_between_three_rules_is_a_table() {
    let (rulings, lines) = booktabs();
    let (tables, rest) = find(&rulings, lines, Framing::Bare);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!(
        cells_of(&tables[0]),
        vec![
            vec!["ARC", "HellaSwag", "MMLU"],
            vec!["0.06", "N/A", "0.15"]
        ]
    );
}

#[test]
fn the_rules_of_a_booktabs_table_set_the_rows_a_second_pass_leaves_alone() {
    let (rulings, lines) = booktabs();
    let (tables, rest) = find(&rulings, lines, Framing::Sectioned);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn a_table_framed_by_two_rules_with_a_bold_header_over_single_entries_is_a_table() {
    let mut lines = vec![
        styled("Added cation", 56.0, 708.0, true),
        styled("Relative Size", 160.0, 708.0, true),
    ];
    for (at, name) in ["K+", "Na+", "Ca2+", "Al3+"].iter().enumerate() {
        lines.push(line(name, 56.0, 684.0 - 24.0 * at as f64));
    }
    let (tables, rest) = find(&rules(&[720.0, 580.0], 50.0, 300.0), lines, Framing::Bare);
    assert!(rest.is_empty());
    assert_eq!((tables[0].rows, tables[0].cols), (5, 2));
    assert_eq!(
        cells_of(&tables[0])[0],
        vec!["Added cation", "Relative Size"]
    );
    assert_eq!(cells_of(&tables[0])[4], vec!["Al3+", ""]);
}

#[test]
fn a_cell_that_wraps_inside_its_ruled_band_stays_one_row() {
    let mut lines = row(&["Item", "Note"], &XS, 708.0);
    lines.extend(row(&["Alpha", "wraps onto"], &XS, 688.0));
    lines.push(line("a second line", XS[1], 676.0));
    lines.extend(row(&["Beta", "short"], &XS, 656.0));
    let (tables, rest) = find(
        &rules(&[720.0, 700.0, 664.0, 644.0], 70.0, 330.0),
        lines,
        Framing::Sectioned,
    );
    assert!(rest.is_empty());
    assert_eq!(
        cells_of(&tables[0]),
        vec![
            vec!["Item", "Note"],
            vec!["Alpha", "wraps onto a second line"],
            vec!["Beta", "short"]
        ]
    );
}

#[test]
fn a_row_above_the_top_rule_that_fits_the_columns_joins_the_table() {
    let mut lines = row(&["Summary", "4"], &XS, 708.0);
    lines.extend(row(&["Legal", "6"], &XS, 688.0));
    lines.extend(row(&["Election", "11"], &XS, 668.0));
    lines.extend(row(&["Civil", "15"], &XS, 648.0));
    let (tables, rest) = find(
        &rules(&[700.0, 680.0, 660.0, 640.0], 70.0, 330.0),
        lines,
        Framing::Sectioned,
    );
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows, 4);
    assert_eq!(cells_of(&tables[0])[0], vec!["Summary", "4"]);
}

#[test]
fn a_heading_with_one_rule_under_it_is_not_a_table() {
    let mut lines = vec![line("Chapter One", 72.0, 708.0)];
    lines.extend(row(&["first column", "second column"], &XS, 680.0));
    lines.extend(row(&["first column", "second column"], &XS, 660.0));
    let (tables, rest) = find(&[rule(700.0, 70.0, 330.0)], lines, Framing::Bare);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 5);
}

#[test]
fn a_footnote_separator_over_notes_is_not_a_table() {
    let mut lines = row(&["1 see", "page 4"], &XS, 100.0);
    lines.extend(row(&["2 see", "page 9"], &XS, 88.0));
    let (tables, rest) = find(&[rule(112.0, 72.0, 150.0)], lines, Framing::Bare);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 4);
}

#[test]
fn a_header_rule_and_a_footer_rule_around_a_page_of_prose_are_not_a_table() {
    let text = "a line of ordinary running prose that spans the whole width";
    let lines: Vec<Line> = (0..20)
        .map(|at| line(text, 72.0, 700.0 - 14.0 * at as f64))
        .collect();
    let (tables, rest) = find(&rules(&[740.0, 60.0], 72.0, 540.0), lines, Framing::Bare);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 20);
}

#[test]
fn two_columns_of_prose_between_two_rules_are_not_a_table() {
    let left = "the first column runs on in prose";
    let right = "and the second column does too";
    let mut lines = Vec::new();
    for at in 0..12 {
        let baseline = 700.0 - 14.0 * at as f64;
        lines.push(styled(left, 72.0, baseline, at == 0));
        lines.push(styled(right, 300.0, baseline, at == 0));
    }
    let (tables, _) = find(&rules(&[740.0, 500.0], 70.0, 540.0), lines, Framing::Bare);
    assert!(tables.is_empty());
}

#[test]
fn labels_and_values_in_one_style_between_two_rules_are_a_form_not_a_table() {
    let mut lines = row(&["Name", "Date"], &XS, 708.0);
    lines.extend(row(&["Checked", "x"], &XS, 684.0));
    lines.extend(row(&["Approved", "y"], &XS, 660.0));
    let (tables, rest) = find(&rules(&[720.0, 640.0], 70.0, 330.0), lines, Framing::Bare);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

#[test]
fn evenly_spaced_gridlines_with_a_few_labels_between_them_are_not_a_table() {
    let mut lines = row(&["Low", "High"], &XS, 708.0);
    lines.extend(row(&["Mid", "Top"], &XS, 428.0));
    let ys: Vec<f64> = (0..8).map(|at| 720.0 - 40.0 * at as f64).collect();
    let (tables, rest) = find(&rules(&ys, 70.0, 330.0), lines, Framing::Sectioned);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 4);
}

#[test]
fn text_that_crosses_a_rule_is_not_set_in_cells() {
    let mut big = row(&["Tall", "Text"], &XS, 701.0);
    for line in &mut big {
        line.rect.y0 = 695.0;
        line.rect.y1 = 715.0;
    }
    let mut lines = big;
    lines.extend(row(&["a", "b"], &XS, 680.0));
    let (tables, _) = find(
        &rules(&[720.0, 700.0, 660.0], 70.0, 330.0),
        lines,
        Framing::Bare,
    );
    assert!(tables.is_empty());
}

#[test]
fn a_frame_that_already_holds_a_table_is_left_alone() {
    let (rulings, lines) = booktabs();
    let held = [Rect {
        x0: 70.0,
        y0: 660.0,
        x1: 330.0,
        y1: 720.0,
    }];
    let (tables, rest) = detect(&rulings, lines, Framing::Bare, &held);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

fn tall_table(rows: usize) -> (Vec<Ruling>, Vec<Line>) {
    let top = 20.0 * rows as f64 + 100.0;
    let mut lines = vec![
        styled("Head one", 72.0, top - 12.0, true),
        styled("Head two", 160.0, top - 12.0, true),
    ];
    for at in 0..rows {
        lines.push(line("cell", 72.0, top - 36.0 - 20.0 * at as f64));
    }
    (rules(&[top, 60.0], 70.0, 330.0), lines)
}

#[test]
fn the_work_on_a_framed_table_grows_in_step_with_its_rows() {
    let (rulings, lines) = tall_table(1_000);
    let (found, small) = crate::work::measure(|| find(&rulings, lines, Framing::Bare));
    let (rulings, lines) = tall_table(4_000);
    let (grown, large) = crate::work::measure(|| find(&rulings, lines, Framing::Bare));
    assert_eq!(found.0.len(), 1);
    assert_eq!(grown.0.len(), 1);
    assert_eq!(grown.0[0].rows, 4_001);
    assert!(large <= 5 * small + 100, "{small} then {large}");
}

#[test]
fn rules_past_the_cap_cost_in_step_with_their_number() {
    let many = |count: usize| {
        let ys: Vec<f64> = (0..count).map(|at| 3.0 * at as f64).collect();
        (rules(&ys, 0.0, 100.0), row(&["a", "b"], &XS, 1.0))
    };
    let (rulings, lines) = many(5_000);
    let (found, small) = crate::work::measure(|| find(&rulings, lines, Framing::Sectioned));
    let (rulings, lines) = many(20_000);
    let (_, large) = crate::work::measure(|| find(&rulings, lines, Framing::Sectioned));
    assert!(found.0.is_empty());
    assert!(large <= 5 * small + 100, "{small} then {large}");
}
