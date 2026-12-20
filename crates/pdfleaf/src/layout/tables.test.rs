use super::*;
use crate::text::FontStyle;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: y,
        x1: x + 8.0,
        y1: y + 10.0,
        origin_x: x,
        origin_y: y + 2.0,
        size: 10.0,
        direction: crate::text::Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

pub(super) fn detect(rulings: &[Ruling], mut chars: Vec<TextChar>) -> (Vec<Table>, Vec<TextChar>) {
    let found = super::detect(rulings, &mut chars, &Siblings::default(), &[]);
    (found.tables, chars)
}

fn work_ceiling(rulings: usize, glyphs: usize) -> u64 {
    let pairs = rulings * rulings / 4;
    let one_query_over_budget = glyphs;
    let lines_built_from_claims = 2 * MAX_CLAIM_TESTS;
    (pairs + MAX_CLAIM_TESTS + lines_built_from_claims + one_query_over_budget + 4 * rulings) as u64
}

fn hline(y: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Horizontal,
        at: y,
        from,
        to,
        width: 0.0,
    }
}

fn vline(x: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Vertical,
        at: x,
        from,
        to,
        width: 0.0,
    }
}

fn grid_lines(xs: &[f64], ys: &[f64]) -> Vec<Ruling> {
    let (left, right) = (xs[0], xs[xs.len() - 1]);
    let (bottom, top) = (ys[0], ys[ys.len() - 1]);
    let mut rulings: Vec<Ruling> = ys.iter().map(|y| hline(*y, left, right)).collect();
    rulings.extend(xs.iter().map(|x| vline(*x, bottom, top)));
    rulings
}

pub(super) fn word(text: &str, x: f64, y: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(index, char)| glyph(&char.to_string(), x + 8.0 * index as f64, y))
        .collect()
}

pub(super) fn texts(table: &Table) -> Vec<Vec<String>> {
    table
        .rows()
        .into_iter()
        .map(|row| row.into_iter().map(|cell| cell.text).collect())
        .collect()
}

fn two_by_three_chars() -> Vec<TextChar> {
    let mut chars = Vec::new();
    chars.extend(word("Alpha", 10.0, 160.0));
    chars.extend(word("Beta", 110.0, 160.0));
    chars.extend(word("Gamma", 210.0, 160.0));
    chars.extend(word("Delta", 10.0, 110.0));
    chars.extend(word("Epsilon", 110.0, 110.0));
    chars.extend(word("Zeta", 210.0, 110.0));
    chars
}

#[test]
fn a_two_by_three_grid_with_text_is_a_table_with_those_cells() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let (tables, rest) = detect(&rulings, two_by_three_chars());
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    let table = &tables[0];
    assert_eq!((table.rows, table.cols), (2, 3));
    assert_eq!(
        texts(table),
        vec![
            vec!["Alpha", "Beta", "Gamma"],
            vec!["Delta", "Epsilon", "Zeta"]
        ]
    );
    assert_eq!(
        table.rect,
        Rect {
            x0: 0.0,
            y0: 100.0,
            x1: 300.0,
            y1: 200.0
        }
    );
    assert_eq!(table.cells.len(), 6);
}

pub(super) fn boxed(x0: f64, y0: f64, x1: f64, y1: f64) -> [Ruling; 4] {
    let half = 0.375;
    [
        hline(y0, x0 - half, x1 + half),
        hline(y1, x0 - half, x1 + half),
        vline(x0, y0 - half, y1 + half),
        vline(x1, y0 - half, y1 + half),
    ]
}

#[test]
fn a_table_whose_cells_each_have_their_own_border_reads_as_one_table() {
    let mut rulings = boxed(-2.25, 97.75, 302.25, 202.25).to_vec();
    for (x0, x1) in [(0.0, 98.5), (100.75, 199.25), (201.5, 300.0)] {
        for (y0, y1) in [(100.0, 148.875), (151.125, 200.0)] {
            rulings.extend(boxed(x0, y0, x1, y1));
        }
    }
    let (tables, rest) = detect(&rulings, two_by_three_chars());
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!(
        texts(&tables[0]),
        vec![
            vec!["Alpha", "Beta", "Gamma"],
            vec!["Delta", "Epsilon", "Zeta"]
        ]
    );
}

#[test]
fn a_short_line_beside_a_long_one_or_a_line_with_text_between_stays_apart() {
    let segment = |at: f64, from: f64, to: f64| Segment { at, from, to };
    let centres = Centres::of(&word("ab", 120.0, 98.0));
    let lines = doubled_as_one(
        vec![
            segment(0.0, 0.0, 300.0),
            segment(4.0, 20.0, 40.0),
            segment(50.0, 0.0, 300.0),
            segment(54.0, 0.0, 300.0),
            segment(100.0, 0.0, 300.0),
            segment(106.0, 0.0, 300.0),
        ],
        Orientation::Horizontal,
        &|| &centres,
        || 10.0,
    );
    let ats: Vec<f64> = lines.iter().map(|line| line.at).collect();
    assert_eq!(ats, vec![0.0, 4.0, 50.0, 100.0, 106.0]);
}

#[test]
fn a_run_of_close_parallel_lines_such_as_hatching_stays_apart() {
    let centres = Centres::of(&[]);
    let segments: Vec<Segment> = (0..20)
        .map(|step| Segment {
            at: 3.0 * f64::from(step),
            from: 0.0,
            to: 300.0,
        })
        .collect();
    let lines = doubled_as_one(segments, Orientation::Horizontal, &|| &centres, || 10.0);
    assert_eq!(lines.len(), 20);
}

fn doubled_under_a_row(count: usize) -> (u64, usize) {
    let mut chars = Vec::new();
    let mut segments = Vec::new();
    for step in 0..count {
        let x = 12.0 * step as f64;
        chars.extend(word("a", x, -3.0));
        segments.push(Segment {
            at: 0.0,
            from: x + 4.0,
            to: x + 10.0,
        });
        segments.push(Segment {
            at: 4.0,
            from: x + 4.0,
            to: x + 10.0,
        });
    }
    let centres = Centres::of(&chars);
    let (lines, counted) = crate::work::measure(|| {
        crate::work::measure_held(|| {
            doubled_as_one(segments, Orientation::Horizontal, &|| &centres, || 10.0)
        })
    });
    assert_eq!(lines.0.len(), count);
    (counted, lines.1)
}

#[test]
fn doubled_lines_under_a_long_row_of_text_cost_in_step_with_their_number() {
    let (small, small_held) = doubled_under_a_row(400);
    let (large, large_held) = doubled_under_a_row(1_600);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
    assert!(small_held > 0);
    assert!(
        large_held <= 4 * small_held,
        "{small_held} then {large_held}"
    );
}

#[test]
fn rulings_drawn_in_pieces_and_slightly_off_still_make_one_grid() {
    let mut rulings = vec![
        hline(200.0, 0.0, 150.0),
        hline(200.5, 149.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
        vline(0.0, 100.0, 200.0),
        vline(99.0, 100.0, 200.0),
        vline(200.0, 100.0, 200.0),
        vline(300.0, 100.0, 200.0),
    ];
    rulings.push(vline(100.5, 100.0, 200.0));
    let (tables, _) = detect(&rulings, two_by_three_chars());
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (2, 3));
}

#[test]
fn a_missing_interior_ruling_makes_a_spanning_cell() {
    let mut rulings = vec![
        hline(200.0, 0.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
        vline(0.0, 100.0, 200.0),
        vline(100.0, 100.0, 150.0),
        vline(200.0, 100.0, 200.0),
        vline(300.0, 100.0, 200.0),
    ];
    rulings.retain(|ruling| ruling.at >= 0.0);
    let mut chars = Vec::new();
    chars.extend(word("Wide", 10.0, 160.0));
    chars.extend(word("Gamma", 210.0, 160.0));
    chars.extend(word("Delta", 10.0, 110.0));
    chars.extend(word("Epsilon", 110.0, 110.0));
    chars.extend(word("Zeta", 210.0, 110.0));
    let (tables, _) = detect(&rulings, chars);
    let table = &tables[0];
    assert_eq!(
        texts(table),
        vec![vec!["Wide", "", "Gamma"], vec!["Delta", "Epsilon", "Zeta"]]
    );
    let wide = &table.cells[0];
    assert_eq!(
        (wide.row, wide.col, wide.row_span, wide.col_span),
        (0, 0, 1, 2)
    );
    assert_eq!(table.cells.len(), 5);
}

#[test]
fn a_ruling_covering_at_least_half_an_edge_keeps_the_cells_apart() {
    let rulings = vec![
        hline(200.0, 0.0, 200.0),
        hline(150.0, 0.0, 200.0),
        hline(100.0, 0.0, 200.0),
        vline(0.0, 100.0, 200.0),
        vline(100.0, 100.0, 175.0),
        vline(200.0, 100.0, 200.0),
    ];
    let mut chars = word("Left", 10.0, 160.0);
    chars.extend(word("Right", 110.0, 160.0));
    chars.extend(word("Low", 10.0, 110.0));
    chars.extend(word("High", 110.0, 110.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].cells.len(), 4);
    assert_eq!(
        texts(&tables[0]),
        vec![vec!["Left", "Right"], vec!["Low", "High"]]
    );
}

#[test]
fn a_single_box_is_not_a_table() {
    let rulings = grid_lines(&[0.0, 300.0], &[100.0, 200.0]);
    let chars = word("Boxed", 10.0, 160.0);
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn one_row_or_one_column_is_not_a_table() {
    let row = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0]);
    let (tables, _) = detect(&row, two_by_three_chars());
    assert!(tables.is_empty());
    let column = grid_lines(&[0.0, 100.0], &[100.0, 150.0, 200.0]);
    let (tables, _) = detect(&column, two_by_three_chars());
    assert!(tables.is_empty());
}

#[test]
fn a_grid_with_text_in_one_cell_only_is_not_a_table() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let chars = word("Alone", 10.0, 160.0);
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_page_border_grid_with_a_cell_of_twenty_lines_is_not_a_table() {
    let rulings = grid_lines(&[0.0, 300.0, 600.0], &[0.0, 400.0, 800.0]);
    let mut chars = word("Side", 310.0, 600.0);
    for line in 0..20 {
        chars.extend(word("Body text", 10.0, 380.0 - 15.0 * line as f64));
    }
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_cell_of_twelve_lines_is_still_a_table() {
    let rulings = grid_lines(&[0.0, 300.0, 600.0], &[0.0, 400.0, 800.0]);
    let mut chars = word("Side", 310.0, 600.0);
    for line in 0..12 {
        chars.extend(word("Body text", 10.0, 380.0 - 15.0 * line as f64));
    }
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables.len(), 1);
}

fn lattice_with_tall_cells(tall: &[(usize, usize)], lines: usize) -> (Vec<Ruling>, Vec<TextChar>) {
    let xs = [0.0, 200.0, 400.0, 600.0];
    let ys = [0.0, 1000.0, 2000.0, 3000.0];
    let mut chars = Vec::new();
    for row in 0..3 {
        for (col, x) in xs.iter().take(3).enumerate() {
            let top = ys[3 - row] - 20.0;
            let count = if tall.contains(&(row, col)) { lines } else { 1 };
            for line in 0..count {
                chars.extend(word("Cell", x + 10.0, top - 14.0 * line as f64));
            }
        }
    }
    (grid_lines(&xs, &ys), chars)
}

#[test]
fn a_long_cell_in_a_lattice_of_text_cells_is_still_a_table() {
    let (rulings, chars) = lattice_with_tall_cells(&[(1, 2)], 20);
    let (tables, rest) = detect(&rulings, chars);
    assert_eq!(tables.len(), 1);
    assert!(rest.is_empty());
}

#[test]
fn a_lattice_where_a_third_of_the_text_cells_are_long_is_not_a_table() {
    let (rulings, chars) = lattice_with_tall_cells(&[(0, 0), (1, 1), (2, 2), (0, 2)], 20);
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_cell_longer_than_any_table_cell_plausibly_is_never_a_table() {
    let (rulings, chars) = lattice_with_tall_cells(&[(1, 2)], 70);
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_glyph_outside_the_grid_stays_in_the_flow() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = two_by_three_chars();
    let outside = word("Caption", 10.0, 60.0);
    chars.extend(outside.clone());
    let (tables, rest) = detect(&rulings, chars);
    assert_eq!(tables.len(), 1);
    assert_eq!(rest, outside);
}

#[test]
fn a_glyph_belongs_to_the_cell_holding_its_center() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let mut chars = word("One", 10.0, 160.0);
    chars.extend(word("Two", 110.0, 160.0));
    chars.extend(word("Three", 10.0, 110.0));
    chars.push(glyph("X", 96.0, 110.0));
    chars.extend(word("Four", 110.0, 110.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(
        texts(&tables[0]),
        vec![vec!["One", "Two"], vec!["Three", "X Four"]]
    );
}

#[test]
fn a_word_a_cell_rule_passes_through_stays_whole_in_the_cell_holding_its_center() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let mut chars = word("One", 10.0, 160.0);
    chars.extend(word("Middle", 84.0, 160.0));
    chars.extend(word("Three", 10.0, 110.0));
    chars.extend(word("Four", 110.0, 110.0));
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(
        texts(&tables[0]),
        vec![vec!["One", "Middle"], vec!["Three", "Four"]]
    );
}

#[test]
fn a_word_whose_glyph_centers_straddle_a_row_rule_goes_to_one_row_whole() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let mut chars = word("One", 10.0, 160.0);
    chars.extend(word("Two", 110.0, 160.0));
    chars.extend(word("Three", 10.0, 110.0));
    let mut tall = word("Four", 110.0, 141.0);
    tall[0].y1 += 10.0;
    chars.extend(tall);
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(
        texts(&tables[0]),
        vec![vec!["One", "Two Four"], vec!["Three", ""]]
    );
}

#[test]
fn a_word_the_outer_edge_of_a_reached_cell_passes_through_stays_whole_outside_the_table() {
    let mut rulings = vec![
        hline(200.0, 0.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
    ];
    rulings.extend([
        vline(0.0, 100.0, 200.0),
        vline(100.0, 100.0, 200.0),
        vline(200.0, 100.0, 200.0),
    ]);
    let mut chars = Vec::new();
    chars.extend(word("Row", 10.0, 160.0));
    chars.extend(word("Cat", 110.0, 160.0));
    chars.extend(word("Dog", 210.0, 160.0));
    chars.extend(word("Two", 10.0, 110.0));
    chars.extend(word("Cow", 110.0, 110.0));
    let spilled = word("Pig", 292.0, 110.0);
    chars.extend(spilled.clone());
    let (tables, rest) = detect(&rulings, chars);
    assert_eq!(texts(&tables[0])[1], vec!["Two", "Cow", ""]);
    assert_eq!(rest, spilled);
}

#[test]
fn two_separate_grids_are_two_tables() {
    let mut rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    rulings.extend(grid_lines(&[0.0, 100.0, 200.0], &[0.0, 40.0, 80.0]));
    let mut chars = word("A", 10.0, 160.0);
    chars.extend(word("B", 110.0, 160.0));
    chars.extend(word("C", 10.0, 10.0));
    chars.extend(word("D", 110.0, 50.0));
    let (tables, rest) = detect(&rulings, chars);
    assert_eq!(tables.len(), 2);
    assert!(rest.is_empty());
}

#[test]
fn a_cell_joins_its_lines_with_a_space_and_drops_a_hyphen_between_them() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let mut chars = word("first", 10.0, 175.0);
    chars.extend(word("second", 10.0, 160.0));
    chars.extend(word("inter-", 110.0, 175.0));
    chars.extend(word("national", 110.0, 160.0));
    chars.extend(word("x", 10.0, 110.0));
    chars.extend(word("y", 110.0, 110.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(
        texts(&tables[0]),
        vec![vec!["first second", "international"], vec!["x", "y"]]
    );
}

#[test]
fn no_rulings_leave_the_glyphs_alone() {
    let chars = two_by_three_chars();
    let (tables, rest) = detect(&[], chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_grid_of_too_many_cells_is_not_read() {
    let xs: Vec<f64> = (0..=101).map(|index| 10.0 * index as f64).collect();
    let ys: Vec<f64> = (0..=101).map(|index| 10.0 * index as f64).collect();
    let rulings = grid_lines(&xs, &ys);
    let mut chars = word("A", 2.0, 2.0);
    chars.extend(word("B", 12.0, 2.0));
    let (tables, _) = detect(&rulings, chars);
    assert!(tables.is_empty());
}

#[test]
fn many_empty_full_width_grids_over_much_text_finish_quickly_and_keep_the_text() {
    let mut rulings = Vec::new();
    for grid in 0..600 {
        let base = 1000.0 + 12.0 * grid as f64;
        rulings.extend(grid_lines(
            &[0.0, 300.0, 600.0],
            &[base, base + 3.0, base + 6.0],
        ));
    }
    let mut chars = Vec::new();
    for line in 0..300 {
        for column in 0..60 {
            chars.push(glyph("a", 1.0 + 10.0 * column as f64, 2.0 * line as f64));
        }
    }
    let count = chars.len();
    let ceiling = work_ceiling(rulings.len(), count);
    let ((tables, rest), counted) = crate::work::measure(|| detect(&rulings, chars));
    assert!(counted <= ceiling, "{counted} > {ceiling}");
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
}

#[test]
fn nested_grids_that_reject_their_glyphs_keep_the_text_and_leave_later_tables_found() {
    let mut rulings = Vec::new();
    let (mut origin, mut width) = (0.0, 1.0e8);
    let mut depth = 0;
    while width > 40.0 {
        let (mid, far) = (origin + width / 2.0, origin + width);
        rulings.extend(grid_lines(&[origin, mid, far], &[origin, mid, far]));
        origin += 10.0;
        width = width / 2.0 - 20.0;
        depth += 1;
    }
    assert!(depth >= 18);
    rulings.extend(grid_lines(
        &[-1000.0, -900.0, -800.0],
        &[-1000.0, -950.0, -900.0],
    ));
    rulings.extend(grid_lines(&[2.0e8, 4.0e8, 6.0e8], &[0.0, 1.0e8, 2.0e8]));
    let mut chars = word("P", -990.0, -990.0);
    chars.extend(word("Q", -890.0, -940.0));
    let mut crowd = Vec::new();
    for index in 0..120_000_u32 {
        let text = char::from_u32(0x20000 + index).unwrap().to_string();
        crowd.push(glyph(
            &text,
            origin + 1.0 + 0.0001 * f64::from(index),
            origin + 1.0,
        ));
    }
    chars.extend(crowd.clone());
    chars.extend(word("L", 2.0e8 + 10.0, 100.0));
    chars.extend(word("M", 4.0e8 + 10.0, 1.0e8 + 100.0));
    let grids = rulings.len() / 6;
    let ceiling = (chars.len() + grids * GRID_DESCENTS) as u64;
    let ((tables, rest), counted) = crate::work::measure(|| detect(&rulings, chars));
    assert!(counted <= ceiling, "{counted} > {ceiling}");
    assert_eq!(tables.len(), 2);
    assert_eq!(rest, crowd);
}

#[test]
fn a_grid_whose_missing_rulings_merge_cells_into_an_l_shape_is_not_a_table() {
    let mut rulings = vec![
        hline(250.0, 0.0, 300.0),
        hline(200.0, 100.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
        vline(0.0, 100.0, 250.0),
        vline(100.0, 100.0, 200.0),
        vline(200.0, 100.0, 250.0),
        vline(300.0, 100.0, 250.0),
    ];
    rulings.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut chars = word("A", 10.0, 210.0);
    chars.extend(word("B", 210.0, 210.0));
    chars.extend(word("C", 110.0, 160.0));
    chars.extend(word("D", 210.0, 110.0));
    let (tables, rest) = detect(&rulings, chars.clone());
    assert!(tables.is_empty());
    assert_eq!(rest, chars);
}

#[test]
fn a_frame_with_one_band_over_two_columns_is_not_a_table() {
    let rulings = vec![
        hline(400.0, 0.0, 600.0),
        hline(350.0, 0.0, 600.0),
        hline(0.0, 0.0, 600.0),
        vline(0.0, 0.0, 400.0),
        vline(300.0, 0.0, 350.0),
        vline(600.0, 0.0, 400.0),
    ];
    let mut chars = word("Overview", 10.0, 370.0);
    chars.extend(word("Left", 10.0, 300.0));
    chars.extend(word("Right", 310.0, 300.0));
    let (tables, rest) = detect(&rulings, chars);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), "OverviewLeftRight".len());
}

const CROWD: usize = 120_000;
const GRID_DESCENTS: usize = 600;

fn nested_grids(depth: usize, text_beside_crowd: bool) -> (Vec<Ruling>, Vec<TextChar>) {
    let mut rulings = Vec::new();
    let mut words = Vec::new();
    let (mut origin, mut width) = (0.0, 1.0e8);
    for _ in 0..depth {
        let (mid, far) = (origin + width / 2.0, origin + width);
        rulings.extend(grid_lines(&[origin, mid, far], &[origin, mid, far]));
        if text_beside_crowd {
            words.extend(word("T", origin + 0.75 * width, origin + 0.75 * width));
        }
        origin += 10.0;
        width = width / 2.0 - 20.0;
    }
    let mut chars: Vec<TextChar> = (0..CROWD)
        .map(|index| {
            let text = char::from_u32(0x20000 + index as u32).unwrap().to_string();
            glyph(&text, origin + 1.0 + 0.0001 * index as f64, origin + 1.0)
        })
        .collect();
    chars.extend(words);
    (rulings, chars)
}

fn work_to_detect(depth: usize, text_beside_crowd: bool) -> u64 {
    let (rulings, chars) = nested_grids(depth, text_beside_crowd);
    let count = chars.len();
    let ((tables, rest), counted) = crate::work::measure(|| detect(&rulings, chars));
    assert!(tables.is_empty());
    assert_eq!(rest.len(), count);
    counted
}

#[test]
fn a_crowd_under_nested_grids_that_reject_it_costs_its_size_once_whatever_the_depth() {
    for text_beside_crowd in [false, true] {
        let shallow = work_to_detect(4, text_beside_crowd);
        let deep = work_to_detect(18, text_beside_crowd);
        let ceiling = |depth: usize| (CROWD + depth * GRID_DESCENTS) as u64;
        assert!(shallow <= ceiling(4), "{shallow} > {}", ceiling(4));
        assert!(deep <= ceiling(18), "{deep} > {}", ceiling(18));
        assert!(
            deep - shallow <= 14 * GRID_DESCENTS as u64,
            "{shallow} at depth 4, {deep} at depth 18"
        );
    }
}

#[test]
fn a_bullet_the_layout_put_in_front_of_a_cell_is_left_out_of_the_cell() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = two_by_three_chars();
    let mut bullet = glyph("\u{25AA}", 108.0, 160.0);
    bullet.font = Arc::new(FontStyle::bullet());
    let at = chars
        .iter()
        .position(|char| &*char.text == "B")
        .unwrap_or(0);
    chars.insert(at, bullet);
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(texts(&tables[0])[0], vec!["Alpha", "Beta", "Gamma"]);
}

fn columns_of_lines(lines: &[&str], xs: &[f64], top: f64) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (at, text) in lines.iter().enumerate() {
        for (col, x) in xs.iter().enumerate() {
            chars.extend(word(&format!("{text}{col}"), *x, top - 20.0 * at as f64));
        }
    }
    chars
}

#[test]
fn a_ruling_that_runs_past_the_outer_verticals_reaches_the_text_beside_the_grid() {
    let mut rulings = vec![
        hline(200.0, 0.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
    ];
    rulings.extend([
        vline(100.0, 100.0, 200.0),
        vline(200.0, 100.0, 200.0),
        vline(250.0, 100.0, 200.0),
    ]);
    let mut chars = Vec::new();
    chars.extend(word("Row", 10.0, 160.0));
    chars.extend(word("Cat", 110.0, 160.0));
    chars.extend(word("Dog", 210.0, 160.0));
    chars.extend(word("Two", 10.0, 110.0));
    chars.extend(word("Cow", 110.0, 110.0));
    chars.extend(word("Pig", 210.0, 110.0));
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(texts(&tables[0])[0], vec!["Row", "Cat", "Dog"]);
}

#[test]
fn a_ruling_that_runs_past_the_outer_verticals_over_no_text_adds_no_column() {
    let mut rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    rulings.push(hline(200.0, 0.0, 260.0));
    let mut chars = Vec::new();
    chars.extend(word("Cat", 10.0, 160.0));
    chars.extend(word("Dog", 110.0, 160.0));
    chars.extend(word("Cow", 10.0, 110.0));
    chars.extend(word("Pig", 110.0, 110.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!((tables[0].rows, tables[0].cols), (2, 2));
}

#[test]
fn verticals_that_run_past_the_last_ruling_reach_the_row_below_it() {
    let rulings = vec![
        hline(200.0, 0.0, 200.0),
        hline(150.0, 0.0, 200.0),
        hline(100.0, 0.0, 200.0),
        vline(0.0, 50.0, 200.0),
        vline(100.0, 50.0, 200.0),
        vline(200.0, 50.0, 200.0),
    ];
    let mut chars = columns_of_lines(&["a"], &[10.0, 110.0], 160.0);
    chars.extend(columns_of_lines(&["b"], &[10.0, 110.0], 110.0));
    chars.extend(columns_of_lines(&["c"], &[10.0, 110.0], 60.0));
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows, 3);
}

#[test]
fn a_tall_band_of_lines_that_share_baselines_in_every_column_is_read_as_rows() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[0.0, 140.0, 200.0]);
    let mut chars = columns_of_lines(&["Head"], &[10.0, 110.0], 170.0);
    chars.extend(columns_of_lines(&["x", "y", "z"], &[10.0, 110.0], 120.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 4);
    assert_eq!(
        texts(&tables[0])[1..],
        [vec!["x0", "x1"], vec!["y0", "y1"], vec!["z0", "z1"]]
    );
}

fn band_of_two_entries(entry: &str, second: &str) -> (Vec<Ruling>, Vec<TextChar>) {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[0.0, 100.0, 200.0]);
    let mut chars = columns_of_lines(&["Head"], &[10.0, 110.0], 170.0);
    chars.extend(columns_of_lines(&[entry, second], &[10.0, 110.0], 70.0));
    (rulings, chars)
}

#[test]
fn a_band_of_two_lines_ending_in_dot_leaders_is_read_as_two_rows() {
    let (rulings, chars) = band_of_two_entries("x....", "y....");
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 3);
}

#[test]
fn a_band_of_two_lines_of_figures_is_read_as_two_rows() {
    let (rulings, chars) = band_of_two_entries("4", "7");
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(texts(&tables[0])[1..], [vec!["40", "41"], vec!["70", "71"]]);
}

#[test]
fn a_band_of_a_word_line_over_a_line_of_figures_stays_one_row() {
    let (rulings, chars) = band_of_two_entries("x", "7");
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 2);
}

#[test]
fn a_band_of_two_lines_without_leaders_stays_one_row() {
    let (rulings, chars) = band_of_two_entries("x", "y");
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 2);
}

#[test]
fn a_line_set_under_a_full_line_at_the_pitch_of_rows_still_wraps_into_its_cell() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[0.0, 140.0, 200.0]);
    let mut chars = columns_of_lines(&["Head"], &[10.0, 110.0], 170.0);
    chars.extend(word("aaaaaaaaaa", 10.0, 120.0));
    chars.extend(word("p1", 110.0, 120.0));
    chars.extend(word("dd", 10.0, 100.0));
    chars.extend(columns_of_lines(&["b", "c"], &[10.0, 110.0], 80.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(
        texts(&tables[0])[1..],
        [
            vec!["aaaaaaaaaa dd", "p1"],
            vec!["b0", "b1"],
            vec!["c0", "c1"]
        ]
    );
}

#[test]
fn rows_without_any_text_in_a_run_are_one_row() {
    let rulings = grid_lines(
        &[0.0, 100.0, 200.0],
        &[0.0, 50.0, 100.0, 150.0, 200.0, 250.0],
    );
    let mut chars = columns_of_lines(&["Head"], &[10.0, 110.0], 220.0);
    chars.extend(columns_of_lines(&["a"], &[10.0, 110.0], 170.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!((tables[0].rows, tables[0].cols), (3, 2));
    assert_eq!(texts(&tables[0])[2], vec!["", ""]);
}

#[test]
fn lines_that_wrap_inside_each_cell_of_a_band_stay_in_their_cells() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[0.0, 140.0, 200.0]);
    let mut chars = columns_of_lines(&["Head"], &[10.0, 110.0], 170.0);
    for (at, text) in ["one two three", "four five", "six"].iter().enumerate() {
        for x in [10.0, 110.0] {
            chars.extend(word(text, x, 120.0 - 20.0 * at as f64));
        }
    }
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 2);
}

#[test]
fn a_column_without_any_text_is_not_kept() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 210.0], &[100.0, 150.0, 200.0]);
    let mut chars = columns_of_lines(&["a"], &[10.0, 110.0], 160.0);
    chars.extend(columns_of_lines(&["b"], &[10.0, 110.0], 110.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].cols, 2);
    assert_eq!(texts(&tables[0])[1], vec!["b0", "b1"]);
}

#[test]
fn text_much_taller_than_the_cells_that_hold_it_is_not_a_table() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0], &[100.0, 104.0, 108.0, 112.0]);
    let mut chars = Vec::new();
    for (row, y) in [99.0, 103.0, 107.0].iter().enumerate() {
        chars.extend(word("x", 10.0, *y));
        chars.extend(word("y", 110.0, *y + row as f64 * 0.0));
    }
    let (tables, rest) = detect(&rulings, chars);
    assert!(tables.is_empty());
    assert_eq!(rest.len(), 6);
}

fn header_lines_over_a_band(header_pitch: f64) -> (Vec<Ruling>, Vec<TextChar>) {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[0.0, 40.0, 200.0]);
    let xs = [10.0, 110.0, 210.0];
    let mut chars = columns_of_lines(&["Item"], &xs, 180.0);
    chars.extend(columns_of_lines(&["name"], &xs, 180.0 - header_pitch));
    chars.extend(columns_of_lines(&["x", "y", "z"], &xs, 140.0));
    chars.extend(columns_of_lines(&["t"], &xs, 20.0));
    (rulings, chars)
}

#[test]
fn header_lines_set_closer_than_the_rows_below_them_in_one_band_are_one_row() {
    let (rulings, chars) = header_lines_over_a_band(9.0);
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 5);
    assert_eq!(
        texts(&tables[0])[..2],
        [
            vec!["Item0 name0", "Item1 name1", "Item2 name2"],
            vec!["x0", "x1", "x2"]
        ]
    );
}

#[test]
fn the_first_two_lines_of_a_band_at_the_pitch_of_the_rest_stay_two_rows() {
    let (rulings, chars) = header_lines_over_a_band(20.0);
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 6);
    assert_eq!(texts(&tables[0])[1], vec!["name0", "name1", "name2"]);
}

#[test]
fn three_tight_lines_over_loose_ones_in_a_band_are_not_a_header() {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[0.0, 40.0, 200.0]);
    let xs = [10.0, 110.0, 210.0];
    let mut chars = Vec::new();
    for (at, top) in [180.0, 171.0, 162.0, 130.0, 100.0, 70.0].iter().enumerate() {
        chars.extend(columns_of_lines(&[&format!("r{at}x")], &xs, *top));
    }
    chars.extend(columns_of_lines(&["t"], &xs, 20.0));
    let (tables, _) = detect(&rulings, chars);
    assert_eq!(tables[0].rows, 7);
    assert_eq!(texts(&tables[0])[1], vec!["r1x0", "r1x1", "r1x2"]);
}

fn header_strip_rulings() -> Vec<Ruling> {
    vec![
        hline(200.0, 100.0, 300.0),
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
        hline(50.0, 0.0, 300.0),
        vline(0.0, 50.0, 250.0),
        vline(100.0, 50.0, 250.0),
        vline(200.0, 50.0, 200.0),
        vline(300.0, 50.0, 250.0),
    ]
}

fn header_strip_chars() -> Vec<TextChar> {
    let mut chars = Vec::new();
    chars.extend(word("Name", 10.0, 210.0));
    chars.extend(word("Group", 150.0, 220.0));
    chars.extend(word("Left", 110.0, 160.0));
    chars.extend(word("Right", 210.0, 160.0));
    chars.extend(word("Ann", 10.0, 110.0));
    chars.extend(word("1", 110.0, 110.0));
    chars.extend(word("2", 210.0, 110.0));
    chars.extend(word("Bob", 10.0, 60.0));
    chars.extend(word("3", 110.0, 60.0));
    chars.extend(word("4", 210.0, 60.0));
    chars
}

#[test]
fn a_strip_the_verticals_reach_into_is_cut_only_where_a_vertical_crosses_it() {
    let (tables, rest) = detect(&header_strip_rulings(), header_strip_chars());
    assert!(rest.is_empty());
    let spanning: Vec<(usize, usize, usize, usize)> = tables[0]
        .placements()
        .iter()
        .filter(|placed| placed.row_span > 1 || placed.col_span > 1)
        .map(|placed| (placed.row, placed.col, placed.row_span, placed.col_span))
        .collect();
    assert_eq!(spanning, vec![(0, 0, 2, 1), (0, 1, 1, 2)]);
    assert_eq!(texts(&tables[0])[0][1], "Group");
}

#[test]
fn a_strip_the_verticals_reach_into_keeps_every_cell_when_all_of_them_cross_it() {
    let mut rulings = header_strip_rulings();
    rulings[6] = vline(200.0, 50.0, 250.0);
    rulings[0] = hline(200.0, 0.0, 300.0);
    let (tables, _) = detect(&rulings, header_strip_chars());
    assert!(!tables[0].has_spans());
}

fn open_labels_rulings() -> Vec<Ruling> {
    vec![
        hline(150.0, 0.0, 300.0),
        hline(100.0, 0.0, 300.0),
        hline(50.0, 0.0, 300.0),
        vline(0.0, 50.0, 200.0),
        vline(100.0, 50.0, 150.0),
        vline(200.0, 50.0, 150.0),
        vline(300.0, 50.0, 200.0),
    ]
}

fn open_labels_body() -> Vec<TextChar> {
    let mut chars = Vec::new();
    chars.extend(word("Ann", 10.0, 110.0));
    chars.extend(word("1", 110.0, 110.0));
    chars.extend(word("2", 210.0, 110.0));
    chars.extend(word("Bob", 10.0, 60.0));
    chars.extend(word("3", 110.0, 60.0));
    chars.extend(word("4", 210.0, 60.0));
    chars
}

#[test]
fn labels_on_one_baseline_in_an_open_strip_stay_one_cell_for_each_column() {
    let mut chars = open_labels_body();
    chars.extend(word("Name", 10.0, 160.0));
    chars.extend(word("Left", 110.0, 160.0));
    chars.extend(word("Right", 210.0, 160.0));
    let (tables, rest) = detect(&open_labels_rulings(), chars);
    assert!(rest.is_empty());
    assert!(!tables[0].has_spans());
    assert_eq!(texts(&tables[0])[0], vec!["Name", "Left", "Right"]);
}

#[test]
fn labels_whose_baselines_rise_left_to_right_in_an_open_strip_stay_one_cell_each() {
    let mut chars = open_labels_body();
    chars.extend(word("Name", 10.0, 160.0));
    chars.extend(word("Left", 110.0, 160.3));
    chars.extend(word("Right", 210.0, 160.6));
    let (tables, rest) = detect(&open_labels_rulings(), chars);
    assert!(rest.is_empty());
    assert!(!tables[0].has_spans());
    assert_eq!(texts(&tables[0])[0], vec!["Name", "Left", "Right"]);
}

#[test]
fn two_line_labels_in_an_open_strip_stay_one_cell_for_each_column() {
    let mut chars = open_labels_body();
    for (at, (above, below)) in [("Full", "name"), ("Left", "side"), ("Right", "side")]
        .into_iter()
        .enumerate()
    {
        let x = 10.0 + 100.0 * at as f64;
        chars.extend(word(above, x, 175.0));
        chars.extend(word(below, x, 160.0));
    }
    let (tables, rest) = detect(&open_labels_rulings(), chars);
    assert!(rest.is_empty());
    assert!(!tables[0].has_spans());
    assert_eq!(texts(&tables[0])[0][0], "Full name");
}

fn spine(left: f64, columns: &[(f64, f64)], header: &[&str]) -> Spine {
    Spine {
        left,
        right: columns.last().map_or(left, |column| column.1),
        top: 720.0,
        bottom: 72.0,
        step: 14.0,
        columns: columns.to_vec(),
        header: header.iter().map(|cell| cell.to_string()).collect(),
    }
}

const THREE: [(f64, f64); 3] = [(72.0, 150.0), (200.0, 280.0), (330.0, 400.0)];

#[test]
fn columns_that_lie_over_each_other_one_to_one_are_one_table() {
    let next = [(74.0, 140.0), (210.0, 290.0), (320.0, 410.0)];
    assert!(spine(72.0, &THREE, &[]).continues(&spine(74.0, &next, &[])));
}

#[test]
fn a_table_shifted_by_mirrored_margins_goes_on_when_its_columns_keep_their_places() {
    let shifted = THREE.map(|(x0, x1)| (x0 + 40.0, x1 + 40.0));
    assert!(spine(72.0, &THREE, &[]).continues(&spine(112.0, &shifted, &[])));
}

#[test]
fn tables_with_other_column_counts_do_not_go_on() {
    let two = [(72.0, 150.0), (200.0, 400.0)];
    assert!(!spine(72.0, &THREE, &[]).continues(&spine(72.0, &two, &[])));
}

#[test]
fn a_column_split_differently_does_not_go_on() {
    let split = [(72.0, 250.0), (260.0, 300.0), (330.0, 400.0)];
    assert!(!spine(72.0, &THREE, &[]).continues(&spine(72.0, &split, &[])));
}

#[test]
fn columns_that_miss_each_other_do_not_go_on() {
    let missed = [(72.0, 150.0), (290.0, 300.0), (330.0, 400.0)];
    assert!(!spine(72.0, &THREE, &[]).continues(&spine(72.0, &missed, &[])));
}

#[test]
fn a_table_much_wider_than_the_one_before_does_not_go_on() {
    let wide = [(72.0, 150.0), (200.0, 280.0), (330.0, 800.0)];
    assert!(!spine(72.0, &THREE, &[]).continues(&spine(72.0, &wide, &[])));
}

#[test]
fn columns_out_of_order_do_not_go_on() {
    let tangled = [(72.0, 260.0), (200.0, 280.0), (330.0, 400.0)];
    assert!(!spine(72.0, &tangled, &[]).continues(&spine(72.0, &tangled, &[])));
}

#[test]
fn a_header_is_repeated_when_every_cell_of_it_is() {
    let header = spine(72.0, &THREE, &["Store", "City", "Staff"]);
    assert!(header.repeated_by(&spine(72.0, &THREE, &["Store", "City", "Staff"])));
    assert!(!header.repeated_by(&spine(72.0, &THREE, &["Store", "City", "Part"])));
}

#[test]
fn a_table_that_goes_on_keeps_the_header_of_the_table_it_goes_on_from() {
    let first = spine(72.0, &THREE, &["Store", "City", "Staff"]);
    let second = spine(72.0, &THREE, &["Store 2", "City 2", "5"]).headed_by(&first);
    assert!(first.repeated_by(&second));
}

#[test]
fn a_table_with_a_column_that_holds_no_text_has_no_spine() {
    let table = Table {
        rect: Rect {
            x0: 10.0,
            y0: 0.0,
            x1: 30.0,
            y1: 20.0,
        },
        rows: 1,
        cols: 2,
        cells: Vec::new(),
    };
    assert!(table.spine().is_none());
}

fn placed(top: f64, bottom: f64) -> Spine {
    Spine {
        top,
        bottom,
        ..spine(72.0, &THREE, &["a", "b", "c"])
    }
}

const AREA: (f64, f64) = (72.0, 720.0);

#[test]
fn a_table_down_to_the_foot_of_the_text_area_goes_on_at_its_top() {
    assert!(placed(400.0, 80.0).fills_page(&placed(715.0, 300.0), AREA));
}

#[test]
fn a_table_that_ends_a_row_above_the_foot_of_the_text_area_left_room() {
    assert!(!placed(720.0, 100.0).fills_page(&placed(715.0, 300.0), AREA));
}

#[test]
fn a_table_that_starts_a_row_below_the_top_of_the_text_area_does_not_go_on_from_the_page_before() {
    assert!(!placed(720.0, 80.0).fills_page(&placed(700.0, 300.0), AREA));
}
