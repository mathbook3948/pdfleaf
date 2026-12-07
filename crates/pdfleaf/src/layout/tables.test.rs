use super::*;
use crate::text::FontStyle;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64) -> TextChar {
    TextChar {
        text: text.to_string(),
        x0: x,
        y0: y,
        x1: x + 8.0,
        y1: y + 10.0,
        origin_x: x,
        origin_y: y + 2.0,
        size: 10.0,
        direction: crate::text::Direction::Rightward,
        font: Arc::new(FontStyle::default()),
    }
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
    table.rows()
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
        tables[0].rows(),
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
        tables[0].rows(),
        vec![vec!["One", "Two"], vec!["Three", "X Four"]]
    );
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
        tables[0].rows(),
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
