use std::collections::HashMap;

use super::*;
use crate::layout::aligned::tests::WRAPPED;
use crate::layout::aligned::tests::line;
use crate::layout::aligned::tests::unlearned;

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

#[test]
fn page_numbers_are_short_arabic_or_roman_numbers() {
    assert_eq!(page_number("12"), Some((false, 12)));
    assert_eq!(page_number(" xiv "), Some((true, 14)));
    assert_eq!(page_number("12345"), None);
    assert_eq!(page_number("1,200"), None);
    assert_eq!(page_number("n/a"), None);
    assert_eq!(page_number(""), None);
}
