use super::*;
use crate::layout::aligned::tests::line;
use crate::layout::aligned::tests::row;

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
