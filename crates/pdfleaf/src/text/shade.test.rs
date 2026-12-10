use super::*;
use crate::syntax::object::Object;

fn gray(value: f64) -> Ink {
    Ink::from_operator(b"g", &[Object::Real(value)], &[value]).unwrap()
}

fn shade(x0: f64, y0: f64, x1: f64, y1: f64, ink: Ink) -> Shade {
    Shade {
        x0,
        y0,
        x1,
        y1,
        ink,
    }
}

fn lattice(columns: &[f64], rows: &[f64], ink: impl Fn(usize, usize) -> Ink) -> Vec<Shade> {
    let mut out = Vec::new();
    for (row, band) in rows.windows(2).enumerate() {
        for (col, side) in columns.windows(2).enumerate() {
            out.push(shade(side[0], band[0], side[1], band[1], ink(row, col)));
        }
    }
    out
}

fn same(_: usize, _: usize) -> Ink {
    gray(0.9)
}

#[test]
fn cells_that_tile_a_region_give_all_their_edges() {
    let shades = lattice(&[10.0, 100.0, 200.0], &[0.0, 20.0, 40.0, 60.0], same);
    let found = shading(&shades);
    assert_eq!(found.grids.len(), 4 * shades.len());
    assert!(found.bands.is_empty());
}

#[test]
fn cells_whose_edges_differ_by_a_hair_still_share_them() {
    let mut shades = lattice(&[10.0, 100.0, 200.0], &[0.0, 20.0, 40.0], same);
    shades[1].x0 += 0.4;
    shades[3].y1 -= 0.4;
    assert!(!shading(&shades).grids.is_empty());
}

#[test]
fn a_hole_in_the_tiling_leaves_no_grid() {
    let mut shades = lattice(&[10.0, 100.0, 200.0], &[0.0, 20.0, 40.0, 60.0], same);
    shades.remove(3);
    assert!(shading(&shades).grids.is_empty());
}

#[test]
fn cells_that_do_not_touch_are_no_grid() {
    let shades = lattice(&[10.0, 100.0, 110.0, 200.0], &[0.0, 20.0, 30.0, 50.0], same);
    let apart: Vec<Shade> = shades
        .iter()
        .enumerate()
        .filter(|(at, _)| at % 2 == 0)
        .map(|(_, shade)| *shade)
        .collect();
    assert!(shading(&apart).grids.is_empty());
}

#[test]
fn a_lone_box_a_pair_and_a_backdrop_give_nothing() {
    let backdrop = shade(0.0, 0.0, 600.0, 800.0, gray(0.95));
    let lone = shade(50.0, 500.0, 400.0, 600.0, gray(0.9));
    let pair = [
        shade(50.0, 300.0, 400.0, 340.0, gray(0.9)),
        shade(50.0, 340.0, 400.0, 480.0, gray(0.8)),
    ];
    for shades in [vec![backdrop], vec![lone], pair.to_vec()] {
        let found = shading(&shades);
        assert!(found.grids.is_empty() && found.bands.is_empty());
    }
}

#[test]
fn a_box_with_an_accent_bar_and_a_title_is_no_grid() {
    let shades = [
        shade(50.0, 300.0, 60.0, 400.0, gray(0.3)),
        shade(60.0, 380.0, 400.0, 400.0, gray(0.8)),
        shade(60.0, 300.0, 400.0, 380.0, gray(0.9)),
    ];
    assert!(shading(&shades).grids.is_empty());
}

#[test]
fn stacked_bands_of_one_width_that_repeat_a_color_give_their_top_and_bottom_edges() {
    let shades: Vec<Shade> = (0..3)
        .map(|at| {
            let top = 100.0 - 40.0 * at as f64;
            shade(50.0, top - 20.0, 400.0, top, gray(0.9))
        })
        .collect();
    let found = shading(&shades);
    assert_eq!(found.bands.len(), 6);
    assert!(
        found
            .bands
            .iter()
            .all(|rule| rule.orientation == Orientation::Horizontal
                && rule.from == 50.0
                && rule.to == 400.0)
    );
    assert!(found.grids.is_empty());
}

#[test]
fn two_bands_are_not_enough() {
    let shades = [
        shade(50.0, 80.0, 400.0, 100.0, gray(0.9)),
        shade(50.0, 40.0, 400.0, 60.0, gray(0.9)),
    ];
    assert!(shading(&shades).bands.is_empty());
}

#[test]
fn bands_of_alternating_colors_that_touch_are_rows() {
    let shades: Vec<Shade> = (0..4)
        .map(|at| {
            let top = 100.0 - 20.0 * at as f64;
            shade(
                50.0,
                top - 20.0,
                400.0,
                top,
                gray(0.8 + 0.1 * (at % 2) as f64),
            )
        })
        .collect();
    assert_eq!(shading(&shades).bands.len(), 8);
}

#[test]
fn the_segments_of_a_bar_in_different_colors_are_no_bands() {
    let shades = [
        shade(50.0, 0.0, 90.0, 60.0, gray(0.2)),
        shade(50.0, 60.0, 90.0, 80.0, gray(0.5)),
        shade(50.0, 80.0, 90.0, 85.0, gray(0.8)),
    ];
    assert!(shading(&shades).bands.is_empty());
}

#[test]
fn bands_of_different_widths_are_no_bands() {
    let shades: Vec<Shade> = (0..4)
        .map(|at| {
            let top = 100.0 - 40.0 * at as f64;
            shade(50.0, top - 20.0, 100.0 + 50.0 * at as f64, top, gray(0.9))
        })
        .collect();
    assert!(shading(&shades).bands.is_empty());
}

#[test]
fn bands_overlapping_one_another_are_cut_into_chains() {
    let shades = [
        shade(50.0, 0.0, 400.0, 30.0, gray(0.9)),
        shade(50.0, 10.0, 400.0, 40.0, gray(0.9)),
        shade(50.0, 20.0, 400.0, 50.0, gray(0.9)),
    ];
    assert!(shading(&shades).bands.is_empty());
}

#[test]
fn a_backdrop_under_a_grid_leaves_the_grid_alone() {
    let mut shades = lattice(&[10.0, 100.0, 200.0], &[0.0, 20.0, 40.0], same);
    let cells = shades.len();
    shades.push(shade(0.0, -50.0, 600.0, 800.0, gray(0.97)));
    assert_eq!(shading(&shades).grids.len(), 4 * cells);
}
