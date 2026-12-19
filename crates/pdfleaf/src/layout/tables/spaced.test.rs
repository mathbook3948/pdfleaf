use super::*;
use crate::layout::tables::tests::boxed;
use crate::layout::tables::tests::detect;
use crate::layout::tables::tests::texts;
use crate::layout::tables::tests::word;

fn frame(x0: f64, y0: f64, x1: f64, y1: f64) -> Group {
    Frame { x0, x1, y0, y1 }.sides()
}

fn joined(frames: &[(f64, f64, f64, f64)], words: &[(&str, f64, f64)]) -> Vec<Group> {
    let chars: Vec<_> = words
        .iter()
        .flat_map(|&(text, x, y)| word(text, x, y))
        .collect();
    let groups = frames
        .iter()
        .map(|&(x0, y0, x1, y1)| frame(x0, y0, x1, y1))
        .collect();
    let mut glyphs = Glyphs {
        chars: &chars,
        index: None,
        tests: 0,
    };
    frames_as_cells(groups, &mut glyphs)
}

#[test]
fn boxes_set_apart_in_rows_and_columns_read_as_one_table() {
    let mut rulings = Vec::new();
    for (x0, x1) in [(0.0, 90.0), (102.0, 192.0), (204.0, 294.0)] {
        for (y0, y1) in [(100.0, 145.0), (157.0, 202.0)] {
            rulings.extend(boxed(x0, y0, x1, y1));
        }
    }
    let mut chars = Vec::new();
    for (text, x, y) in [
        ("Alpha", 10.0, 170.0),
        ("Beta", 112.0, 170.0),
        ("Gamma", 214.0, 170.0),
        ("Delta", 10.0, 115.0),
        ("Epsilon", 112.0, 115.0),
        ("Zeta", 214.0, 115.0),
    ] {
        chars.extend(word(text, x, y));
    }
    let (tables, rest) = detect(&rulings, chars);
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
fn the_two_sides_facing_across_a_gutter_become_one_ruling_in_its_middle() {
    let groups = joined(
        &[
            (0.0, 100.0, 90.0, 145.0),
            (102.0, 100.0, 192.0, 145.0),
            (0.0, 157.0, 90.0, 202.0),
            (102.0, 157.0, 192.0, 202.0),
        ],
        &[],
    );
    let [(horizontals, verticals)] = groups.as_slice() else {
        panic!("{} groups", groups.len());
    };
    let mut xs: Vec<f64> = verticals.iter().map(|line| line.at).collect();
    let mut ys: Vec<f64> = horizontals.iter().map(|line| line.at).collect();
    xs.sort_by(f64::total_cmp);
    ys.sort_by(f64::total_cmp);
    xs.dedup();
    ys.dedup();
    assert_eq!(xs, vec![0.0, 96.0, 192.0]);
    assert_eq!(ys, vec![100.0, 151.0, 202.0]);
}

#[test]
fn a_box_missing_from_the_last_row_still_leaves_one_grid() {
    let groups = joined(
        &[
            (0.0, 157.0, 90.0, 202.0),
            (102.0, 157.0, 192.0, 202.0),
            (204.0, 157.0, 294.0, 202.0),
            (0.0, 100.0, 90.0, 145.0),
            (102.0, 100.0, 192.0, 145.0),
        ],
        &[],
    );
    let [(_, verticals)] = groups.as_slice() else {
        panic!("{} groups", groups.len());
    };
    let mut xs: Vec<f64> = verticals.iter().map(|line| line.at).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    assert_eq!(xs, vec![0.0, 96.0, 198.0, 294.0]);
}

#[test]
fn boxes_whose_rows_do_not_line_up_across_columns_stay_apart() {
    let groups = joined(
        &[
            (0.0, 160.0, 90.0, 200.0),
            (0.0, 100.0, 90.0, 150.0),
            (102.0, 160.0, 192.0, 200.0),
            (102.0, 100.0, 192.0, 130.0),
            (102.0, 135.0, 192.0, 150.0),
        ],
        &[],
    );
    assert_eq!(groups.len(), 5);
}

#[test]
fn a_word_between_boxes_or_where_a_box_is_missing_keeps_them_apart() {
    let lattice = [
        (0.0, 157.0, 90.0, 202.0),
        (102.0, 157.0, 192.0, 202.0),
        (0.0, 100.0, 90.0, 145.0),
        (102.0, 100.0, 192.0, 145.0),
        (204.0, 100.0, 294.0, 145.0),
    ];
    assert_eq!(joined(&lattice, &[("0", 220.0, 170.0)]).len(), 5);
    let pair = [(0.0, 100.0, 90.0, 145.0), (102.0, 100.0, 192.0, 145.0)];
    assert_eq!(joined(&pair, &[("or", 92.0, 115.0)]).len(), 2);
}
