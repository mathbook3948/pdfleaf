use super::*;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64, direction: Direction) -> TextChar {
    TextChar {
        text: text.to_string(),
        x0: x,
        y0: y,
        x1: x + 10.0,
        y1: y + 10.0,
        origin_x: x,
        origin_y: y,
        size: 10.0,
        direction,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
    }
}

fn texts(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .flat_map(|block| block.lines().into_iter().map(|line| line.text.clone()))
        .collect()
}

#[test]
fn glyphs_that_run_one_way_are_laid_out_in_their_own_frame() {
    let chars = vec![
        glyph("a", 0.0, 100.0, Direction::Rightward),
        glyph("b", 10.0, 100.0, Direction::Rightward),
        glyph("x", 300.0, 0.0, Direction::Upward),
        glyph("y", 300.0, 10.0, Direction::Upward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["ab", "xy"]);
}

#[test]
fn the_largest_group_of_glyphs_comes_first() {
    let chars = vec![
        glyph("x", 300.0, 0.0, Direction::Upward),
        glyph("a", 0.0, 100.0, Direction::Rightward),
        glyph("b", 10.0, 100.0, Direction::Rightward),
        glyph("c", 20.0, 100.0, Direction::Rightward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["abc", "x"]);
}

#[test]
fn text_turned_a_half_turn_reads_in_its_own_direction() {
    let chars = vec![
        glyph("a", 100.0, 100.0, Direction::Leftward),
        glyph("b", 90.0, 100.0, Direction::Leftward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["ab"]);
}

#[test]
fn a_page_with_no_glyphs_lays_out_to_nothing() {
    assert!(lay_out(Vec::new(), &[]).is_empty());
}

#[test]
fn the_median_of_no_values_is_zero() {
    assert_eq!(median(std::iter::empty()), 0.0);
    assert_eq!(median([3.0, 1.0, 2.0].into_iter()), 2.0);
    assert_eq!(median([f64::NAN, 5.0].into_iter()), 5.0);
}

fn rule_lines(xs: &[f64], ys: &[f64]) -> Vec<Ruling> {
    use crate::text::Orientation;
    let mut rulings = Vec::new();
    for y in ys {
        rulings.push(Ruling {
            orientation: Orientation::Horizontal,
            at: *y,
            from: xs[0],
            to: xs[xs.len() - 1],
        });
    }
    for x in xs {
        rulings.push(Ruling {
            orientation: Orientation::Vertical,
            at: *x,
            from: ys[0],
            to: ys[ys.len() - 1],
        });
    }
    rulings
}

#[test]
fn a_table_is_ordered_as_one_unit_between_the_text_around_it() {
    let rulings = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let chars = vec![
        glyph("e", 0.0, 400.0, Direction::Rightward),
        glyph("a", 10.0, 160.0, Direction::Rightward),
        glyph("b", 110.0, 160.0, Direction::Rightward),
        glyph("c", 10.0, 110.0, Direction::Rightward),
        glyph("d", 110.0, 110.0, Direction::Rightward),
        glyph("f", 0.0, 20.0, Direction::Rightward),
    ];
    let blocks = lay_out(chars, &rulings);
    assert_eq!(blocks.len(), 3);
    assert!(matches!(blocks[0], Block::Text(_)));
    assert!(matches!(blocks[1], Block::Table(_)));
    assert!(matches!(blocks[2], Block::Text(_)));
    assert_eq!(texts(&blocks), vec!["e", "a", "b", "c", "d", "f"]);
}

#[test]
fn rotated_text_is_never_put_in_a_table() {
    let rulings = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let chars = vec![
        glyph("a", 10.0, 160.0, Direction::Upward),
        glyph("b", 110.0, 160.0, Direction::Upward),
    ];
    let blocks = lay_out(chars, &rulings);
    assert!(blocks.iter().all(|block| matches!(block, Block::Text(_))));
}
