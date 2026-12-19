use super::*;
use crate::layout::Block;
use std::sync::Arc;

fn tilted_glyph(text: &str, degrees: f64, along: f64, across: f64) -> TextChar {
    let tilt = Tilt::of(degrees.to_radians());
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (
        200.0 + along * cos - across * sin,
        300.0 + along * sin + across * cos,
    );
    TextChar {
        text: text.into(),
        x0: x - 6.0,
        y0: y - 6.0,
        x1: x + 12.0,
        y1: y + 12.0,
        origin_x: x,
        origin_y: y,
        size: 10.0,
        direction: Direction::Tilted(tilt),
        vertical: false,
        mirrored: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: Some([0.0, -2.0, 6.0, 8.0]),
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn flat_glyph(text: &str, x: f64, y: f64) -> TextChar {
    TextChar {
        direction: Direction::Rightward,
        cell: None,
        x0: x,
        y0: y - 2.0,
        x1: x + 6.0,
        y1: y + 8.0,
        origin_x: x,
        origin_y: y,
        ..tilted_glyph(text, 0.0, 0.0, 0.0)
    }
}

fn line_at(word: &str, degrees: f64, across: f64) -> Vec<TextChar> {
    word.chars()
        .enumerate()
        .map(|(at, letter)| tilted_glyph(&letter.to_string(), degrees, at as f64 * 6.0, across))
        .collect()
}

fn lay_out(mut chars: Vec<TextChar>) -> Vec<String> {
    super::super::lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    )
    .iter()
    .flat_map(|block| block.lines().into_iter().map(|line| line.text.clone()))
    .collect()
}

#[test]
fn glyphs_sharing_an_angle_are_one_line_in_their_own_frame() {
    for degrees in [30.0, 45.0, -60.0, 100.0, 170.0, -135.0] {
        assert_eq!(
            lay_out(line_at("tilted", degrees, 0.0)),
            vec!["tilted"],
            "{degrees}"
        );
    }
}

#[test]
fn lines_at_two_angles_are_two_regions_and_the_larger_comes_first() {
    let mut chars = line_at("ab", 30.0, 0.0);
    chars.extend(line_at("wide", -50.0, 0.0));
    assert_eq!(lay_out(chars), vec!["wide", "ab"]);
}

#[test]
fn a_glyph_whose_angle_no_other_glyph_shares_is_left_out() {
    let mut chars = line_at("keep", 30.0, 0.0);
    chars.push(tilted_glyph("x", 47.0, 0.0, 60.0));
    assert_eq!(lay_out(chars), vec!["keep"]);
}

#[test]
fn angles_that_differ_by_rounding_alone_are_one_direction() {
    let mut chars = line_at("ab", 30.0, 0.0);
    let nudged = tilted_glyph("c", 30.0, 12.0, 0.0);
    let Direction::Tilted(tilt) = nudged.direction else {
        unreachable!();
    };
    chars.push(TextChar {
        direction: Direction::Tilted(Tilt::of(tilt.radians() + 1.0e-13)),
        ..nudged
    });
    assert_eq!(lay_out(chars), vec!["abc"]);
}

#[test]
fn scattered_glyphs_that_each_turn_their_own_way_are_all_left_out() {
    let chars: Vec<TextChar> = "curved"
        .chars()
        .enumerate()
        .map(|(at, letter)| {
            tilted_glyph(
                &letter.to_string(),
                20.0 + 5.0 * at as f64,
                at as f64 * 30.0,
                0.0,
            )
        })
        .collect();
    assert!(lay_out(chars).is_empty());
}

fn along_curve(word: &str, turn: f64) -> Vec<TextChar> {
    let (mut x, mut y) = (200.0, 300.0);
    let mut chars = Vec::new();
    for (at, letter) in word.chars().enumerate() {
        let degrees = 30.0 - turn * at as f64;
        let mut char = tilted_glyph(&letter.to_string(), degrees, 0.0, 0.0);
        let (dx, dy) = (x - char.origin_x, y - char.origin_y);
        char.origin_x += dx;
        char.origin_y += dy;
        char.x0 += dx;
        char.y0 += dy;
        char.x1 += dx;
        char.y1 += dy;
        let (sin, cos) = degrees.to_radians().sin_cos();
        x += 6.0 * cos;
        y += 6.0 * sin;
        chars.push(char);
    }
    chars
}

#[test]
fn glyphs_set_one_after_another_along_a_curve_read_as_one_line() {
    assert_eq!(lay_out(along_curve("curvedseal", 7.0)), vec!["curvedseal"]);
}

#[test]
fn a_curve_that_passes_through_a_quarter_turn_still_reads_as_one_line() {
    assert_eq!(
        lay_out(along_curve("archedtitle", 6.0)),
        vec!["archedtitle"]
    );
}

#[test]
fn a_curve_reads_after_the_upright_text_beside_it_and_leaves_it_alone() {
    let mut chars = along_curve("seal", 10.0);
    chars.extend(
        "flat words here"
            .chars()
            .enumerate()
            .map(|(at, letter)| flat_glyph(&letter.to_string(), 20.0 + 6.0 * at as f64, 100.0)),
    );
    assert_eq!(lay_out(chars), vec!["flat words here", "seal"]);
}

#[test]
fn upright_text_that_runs_into_a_curve_stays_on_its_own_line() {
    upright_text_runs_into_a_curve(false);
}

#[test]
fn upright_text_shown_glyph_by_glyph_that_runs_into_a_curve_stays_on_its_own_line() {
    upright_text_runs_into_a_curve(true);
}

fn upright_text_runs_into_a_curve(glyph_by_glyph: bool) {
    let mut chars: Vec<TextChar> = "Name:"
        .chars()
        .enumerate()
        .map(|(at, letter)| flat_glyph(&letter.to_string(), 170.0 + 6.0 * at as f64, 300.0))
        .collect();
    if glyph_by_glyph {
        for (at, char) in chars.iter_mut().enumerate() {
            char.run = 100 + at;
        }
    }
    let flat: Vec<(f64, f64)> = chars.iter().map(|char| (char.x0, char.y0)).collect();
    chars.extend(
        along_curve("curvedseal", 3.0)
            .into_iter()
            .enumerate()
            .map(|(at, mut char)| {
                if glyph_by_glyph {
                    char.run = 200 + at;
                }
                char
            }),
    );
    let mut settled = chars.clone();
    settle(&mut settled);
    let kept: Vec<(f64, f64)> = settled[..5].iter().map(|char| (char.x0, char.y0)).collect();
    assert_eq!(kept, flat);
    let mut texts = lay_out(chars);
    texts.sort();
    assert_eq!(texts, vec!["Name:", "curvedseal"]);
}

#[test]
fn a_tilted_line_leaves_the_upright_text_beside_it_alone() {
    let mut chars = line_at("tilt", 40.0, 0.0);
    chars.extend(
        "flat"
            .chars()
            .enumerate()
            .map(|(at, letter)| flat_glyph(&letter.to_string(), 400.0 + at as f64 * 6.0, 600.0)),
    );
    let texts = lay_out(chars);
    assert!(
        texts.contains(&"flat".to_string()) && texts.contains(&"tilt".to_string()),
        "{texts:?}"
    );
}

#[test]
fn tilted_blocks_are_marked_and_upright_ones_are_not() {
    let mut tilted = line_at("tilt", 40.0, 0.0);
    let blocks = super::super::lay_out(
        &mut tilted,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    );
    assert!(
        blocks
            .iter()
            .filter_map(Block::as_text)
            .all(|block| block.tilted)
    );
    let mut flat: Vec<TextChar> = "flat"
        .chars()
        .enumerate()
        .map(|(at, letter)| flat_glyph(&letter.to_string(), 400.0 + at as f64 * 6.0, 600.0))
        .collect();
    let blocks = super::super::lay_out(
        &mut flat,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    );
    assert!(
        blocks
            .iter()
            .filter_map(Block::as_text)
            .all(|block| !block.tilted)
    );
}

#[test]
fn a_mirrored_tilted_glyph_keeps_its_cell_above_its_origin() {
    let mut char = TextChar {
        mirrored: true,
        ..tilted_glyph("a", 30.0, 0.0, 0.0)
    };
    upright(&mut char);
    assert!((char.y1 - char.origin_y - 8.0).abs() < 1e-9);
    assert!((char.origin_y - char.y0 - 2.0).abs() < 1e-9);
    assert!((char.x0 - char.origin_x).abs() < 1e-9);
    assert!((char.x1 - char.origin_x - 6.0).abs() < 1e-9);
}
