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
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        clipped: false,
        clip: None,
        fixed: false,
    }
}

fn detect(rulings: &[Ruling], mut chars: Vec<TextChar>) -> (Vec<Table>, Vec<TextChar>) {
    let found = super::detect(rulings, &mut chars, &Siblings::default());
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
    }
}

fn vline(x: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Vertical,
        at: x,
        from,
        to,
    }
}

fn grid_lines(xs: &[f64], ys: &[f64]) -> Vec<Ruling> {
    let (left, right) = (xs[0], xs[xs.len() - 1]);
    let (bottom, top) = (ys[0], ys[ys.len() - 1]);
    let mut rulings: Vec<Ruling> = ys.iter().map(|y| hline(*y, left, right)).collect();
    rulings.extend(xs.iter().map(|x| vline(*x, bottom, top)));
    rulings
}

fn word(text: &str, x: f64, y: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(index, char)| glyph(&char.to_string(), x + 8.0 * index as f64, y))
        .collect()
}

fn texts(table: &Table) -> Vec<Vec<String>> {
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

fn two_by_three_under(above: Vec<TextChar>) -> (Vec<Table>, Vec<TextChar>) {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = Vec::new();
    for (text, x, y) in [
        ("Alpha", 10.0, 160.0),
        ("Beta", 110.0, 160.0),
        ("31", 210.0, 160.0),
        ("Delta", 10.0, 110.0),
        ("Epsilon", 110.0, 110.0),
        ("28", 210.0, 110.0),
    ] {
        chars.extend(word(text, x, y));
    }
    chars.extend(above);
    detect(&rulings, chars)
}

#[test]
fn a_row_of_cells_above_the_grid_each_within_one_column_is_its_header_row() {
    let mut above = word("Name", 10.0, 215.0);
    above.extend(word("Price", 210.0, 215.0));
    let (tables, rest) = two_by_three_under(above);
    assert!(rest.is_empty());
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].rows, tables[0].cols), (3, 3));
    assert_eq!(
        texts(&tables[0]),
        vec![
            vec!["Name", "", "Price"],
            vec!["Alpha", "Beta", "31"],
            vec!["Delta", "Epsilon", "28"]
        ]
    );
}

#[test]
fn a_grid_of_words_alone_takes_no_header_row_from_above() {
    let mut above = word("Table", 10.0, 215.0);
    above.extend(word("Staff", 110.0, 215.0));
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = two_by_three_chars();
    chars.extend(above);
    let (tables, rest) = detect(&rulings, chars);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 10);
}

fn figures_under_a_header_row_under(above: Vec<TextChar>) -> (Vec<Table>, Vec<TextChar>) {
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = Vec::new();
    for (text, x) in [("Name", 10.0), ("Sales", 110.0), ("Margin", 210.0)] {
        chars.extend(word(text, x, 160.0));
    }
    for (text, x) in [("Delta", 10.0), ("1204", 110.0), ("31", 210.0)] {
        chars.extend(word(text, x, 110.0));
    }
    chars.extend(above);
    detect(&rulings, chars)
}

#[test]
fn a_grid_whose_first_row_is_text_over_figures_takes_no_header_row_from_above() {
    let mut above = word("Table", 10.0, 215.0);
    above.extend(word("Results", 110.0, 215.0));
    let (tables, rest) = figures_under_a_header_row_under(above);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 12);
}

#[test]
fn a_grid_whose_first_row_holds_figures_takes_the_row_above_as_its_header() {
    let mut above = word("Name", 10.0, 215.0);
    above.extend(word("Sales", 110.0, 215.0));
    let rulings = grid_lines(&[0.0, 100.0, 200.0, 300.0], &[100.0, 150.0, 200.0]);
    let mut chars = Vec::new();
    for (text, x) in [("Alpha", 10.0), ("1204", 110.0), ("31", 210.0)] {
        chars.extend(word(text, x, 160.0));
    }
    for (text, x) in [("Delta", 10.0), ("980", 110.0), ("28", 210.0)] {
        chars.extend(word(text, x, 110.0));
    }
    chars.extend(above);
    let (tables, rest) = detect(&rulings, chars);
    assert!(rest.is_empty());
    assert_eq!(tables[0].rows, 3);
    assert_eq!(texts(&tables[0])[0], vec!["Name", "Sales", ""]);
}

#[test]
fn one_line_across_several_columns_above_the_grid_is_a_caption_and_stays_text() {
    let (tables, rest) = two_by_three_under(word("Table1", 40.0, 215.0));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 6);
}

#[test]
fn a_lone_cell_above_the_grid_is_not_a_header_row() {
    let (tables, rest) = two_by_three_under(word("Name", 10.0, 215.0));
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 4);
}

#[test]
fn a_row_with_a_cell_across_two_columns_above_the_grid_is_not_a_header_row() {
    let mut above = word("Name", 10.0, 215.0);
    above.extend(word("Priceslist", 150.0, 215.0));
    let (tables, rest) = two_by_three_under(above);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 14);
}

#[test]
fn a_row_set_farther_above_the_grid_than_its_first_row_is_tall_is_not_a_header_row() {
    let mut above = word("Name", 10.0, 280.0);
    above.extend(word("Price", 210.0, 280.0));
    let (tables, rest) = two_by_three_under(above);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 9);
}

#[test]
fn a_row_whose_cells_wrap_onto_lines_above_it_is_not_a_header_row() {
    let mut above = word("Name", 10.0, 215.0);
    above.extend(word("Price", 210.0, 215.0));
    above.extend(word("Total", 210.0, 227.0));
    let (tables, rest) = two_by_three_under(above);
    assert_eq!(tables[0].rows, 2);
    assert_eq!(rest.len(), 14);
}
