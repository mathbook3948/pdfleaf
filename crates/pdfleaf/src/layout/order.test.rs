use super::*;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn block(text: &str, x0: f64, x1: f64, top: f64) -> Block {
    let rect = Rect {
        x0,
        y0: top - 10.0,
        x1,
        y1: top,
    };
    Block::Text(TextBlock {
        lines: vec![Line {
            annotation: false,
            text: text.into(),
            runs: plain_runs(text),
            rect,
            baseline: top - 8.0,
            size: 10.0,
            font: Arc::new(FontStyle::default()),
            first_word: 0.0,
            bullet: 0,
            words: Vec::new(),
        }],
        rect,
        tilted: false,
        figure: false,
    })
}

fn ordered(blocks: Vec<Block>) -> Vec<Block> {
    reading_order(blocks.into_iter().map(Item::Block).collect(), true)
        .into_iter()
        .filter_map(|item| match item {
            Item::Block(block) => Some(block),
            Item::Panels { .. } => None,
        })
        .collect()
}

fn order(blocks: Vec<Block>) -> Vec<String> {
    ordered(blocks)
        .into_iter()
        .map(|block| block.lines()[0].text.clone())
        .collect()
}

#[test]
fn a_one_column_page_comes_out_top_to_bottom() {
    let blocks = vec![
        block("third", 0.0, 100.0, 60.0),
        block("first", 0.0, 100.0, 200.0),
        block("second", 0.0, 100.0, 120.0),
    ];
    assert_eq!(order(blocks), vec!["first", "second", "third"]);
}

#[test]
fn a_two_column_page_comes_out_down_the_left_column_then_down_the_right() {
    let blocks = vec![
        block("right one", 200.0, 300.0, 200.0),
        block("left one", 0.0, 100.0, 200.0),
        block("right two", 200.0, 300.0, 100.0),
        block("left two", 0.0, 100.0, 100.0),
    ];
    assert_eq!(
        order(blocks),
        vec!["left one", "left two", "right one", "right two"]
    );
}

#[test]
fn a_full_width_heading_above_two_columns_of_several_blocks_comes_first_and_columns_stay_whole() {
    let blocks = vec![
        block("right one", 200.0, 300.0, 200.0),
        block("left two", 0.0, 100.0, 100.0),
        block("Heading", 0.0, 300.0, 300.0),
        block("left one", 0.0, 100.0, 200.0),
        block("right two", 200.0, 300.0, 100.0),
    ];
    assert_eq!(
        order(blocks),
        vec!["Heading", "left one", "left two", "right one", "right two"]
    );
}

#[test]
fn a_full_width_heading_above_one_block_per_column_comes_first() {
    let tall = |block: Block| match block {
        Block::Text(mut block) => {
            block.rect.y0 = 50.0;
            Block::Text(block)
        }
        other => other,
    };
    let left = tall(block("left", 0.0, 100.0, 200.0));
    let right = tall(block("right", 200.0, 300.0, 200.0));
    let blocks = vec![right, block("Heading", 0.0, 300.0, 300.0), left];
    assert_eq!(order(blocks), vec!["Heading", "left", "right"]);
}

#[test]
fn three_columns_come_out_one_after_another() {
    let blocks = vec![
        block("c1", 400.0, 500.0, 200.0),
        block("a2", 0.0, 100.0, 100.0),
        block("b1", 200.0, 300.0, 200.0),
        block("c2", 400.0, 500.0, 100.0),
        block("a1", 0.0, 100.0, 200.0),
        block("b2", 200.0, 300.0, 100.0),
    ];
    assert_eq!(order(blocks), vec!["a1", "a2", "b1", "b2", "c1", "c2"]);
}

#[test]
fn a_page_whose_blocks_all_overlap_horizontally_comes_out_top_to_bottom() {
    let blocks = vec![
        block("middle", 20.0, 120.0, 150.0),
        block("bottom", 40.0, 140.0, 50.0),
        block("top", 0.0, 100.0, 250.0),
    ];
    assert_eq!(order(blocks), vec!["top", "middle", "bottom"]);
}

#[test]
fn blocks_that_overlap_vertically_and_horizontally_still_come_out_top_first() {
    let blocks = vec![
        block("lower", 0.0, 100.0, 95.0),
        block("upper", 50.0, 150.0, 100.0),
    ];
    assert_eq!(order(blocks), vec!["upper", "lower"]);
}

#[test]
fn an_empty_input_gives_nothing() {
    assert!(ordered(Vec::new()).is_empty());
}

#[test]
fn a_single_block_comes_back_unchanged() {
    let only = block("only", 5.0, 50.0, 70.0);
    assert_eq!(ordered(vec![only.clone()]), vec![only]);
}

const LEADING: f64 = 12.0;

fn paragraph(label: &str, x0: f64, x1: f64, top: f64, count: usize) -> Block {
    let lines: Vec<Line> = (0..count)
        .map(|n| {
            let line_top = top - LEADING * n as f64;
            let end = if n + 1 == count { x1 - 60.0 } else { x1 };
            let rect = Rect {
                x0,
                y0: line_top - 10.0,
                x1: end,
                y1: line_top,
            };
            let text = format!("{label} line {n}");
            Line {
                annotation: false,
                runs: plain_runs(&text),
                text,
                rect,
                baseline: line_top - 8.0,
                size: 10.0,
                font: Arc::new(FontStyle::default()),
                first_word: 20.0,
                bullet: 0,
                words: Vec::new(),
            }
        })
        .collect();
    let rect = Rect {
        x0,
        y0: top - LEADING * (count - 1) as f64 - 10.0,
        x1,
        y1: top,
    };
    Block::Text(TextBlock {
        lines,
        rect,
        tilted: false,
        figure: false,
    })
}

fn labels(blocks: Vec<Block>) -> Vec<String> {
    ordered(blocks)
        .into_iter()
        .map(|block| block.lines()[0].text.replace(" line 0", ""))
        .collect()
}

fn staggered_columns(pairs: usize) -> Vec<Block> {
    let mut blocks = Vec::new();
    for pair in 0..pairs {
        let top = 10_000.0 - 100.0 * pair as f64;
        blocks.push(paragraph(&format!("L{pair}"), 0.0, 200.0, top, 4));
        blocks.push(paragraph(&format!("R{pair}"), 220.0, 420.0, top - 12.0, 4));
    }
    blocks
}

fn figure(top: f64) -> Block {
    block("Figure", 0.0, 420.0, top)
}

#[test]
fn two_columns_above_a_full_width_figure_read_column_by_column() {
    let mut blocks = staggered_columns(3);
    blocks.push(figure(9_600.0));
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "R0", "R1", "R2", "Figure"]
    );
}

#[test]
fn two_columns_below_a_full_width_figure_read_column_by_column() {
    let mut blocks = staggered_columns(3);
    blocks.push(figure(10_100.0));
    assert_eq!(
        labels(blocks),
        vec!["Figure", "L0", "L1", "L2", "R0", "R1", "R2"]
    );
}

#[test]
fn a_spanning_title_and_a_spanning_figure_bound_the_columns_between_them() {
    let mut blocks = staggered_columns(2);
    blocks.push(figure(10_150.0));
    let mut below = staggered_columns(2);
    for block in &mut below {
        if let Block::Text(text) = block {
            text.rect.y0 -= 1_000.0;
            text.rect.y1 -= 1_000.0;
            for line in &mut text.lines {
                line.rect.y0 -= 1_000.0;
                line.rect.y1 -= 1_000.0;
                line.baseline -= 1_000.0;
                line.text = line.text.replace('L', "M").replace('R', "N");
            }
        }
    }
    blocks.extend(below);
    blocks.push(figure(9_500.0));
    assert_eq!(
        labels(blocks),
        vec![
            "Figure", "L0", "L1", "R0", "R1", "Figure", "M0", "M1", "N0", "N1"
        ]
    );
}

#[test]
fn two_columns_with_a_six_point_gutter_read_column_by_column() {
    let mut blocks = Vec::new();
    for pair in 0..2 {
        let top = 10_000.0 - 100.0 * pair as f64;
        blocks.push(paragraph(&format!("L{pair}"), 0.0, 200.0, top, 4));
        blocks.push(paragraph(&format!("R{pair}"), 206.0, 406.0, top - 50.0, 4));
    }
    assert_eq!(labels(blocks), vec!["L0", "L1", "R0", "R1"]);
}

#[test]
fn a_six_point_gap_between_short_lines_is_no_gutter() {
    let blocks = vec![
        block("L0", 0.0, 100.0, 300.0),
        block("R0", 106.0, 200.0, 290.0),
        block("L1", 0.0, 100.0, 280.0),
        block("R1", 106.0, 200.0, 270.0),
    ];
    assert_eq!(labels(blocks), vec!["L0", "R0", "L1", "R1"]);
}

#[test]
fn a_form_of_label_and_value_rows_beside_a_full_width_note_stays_by_rows() {
    let mut blocks = Vec::new();
    for row in 0..4 {
        let top = 400.0 - 40.0 * row as f64;
        blocks.push(block(&format!("label {row}"), 0.0, 100.0, top));
        blocks.push(block(&format!("value {row}"), 120.0, 300.0, top));
    }
    blocks.push(block("note", 0.0, 300.0, 100.0));
    assert_eq!(
        labels(blocks),
        vec![
            "label 0", "value 0", "label 1", "value 1", "label 2", "value 2", "label 3", "value 3",
            "note"
        ]
    );
}

#[test]
fn rows_of_wrapped_cells_of_equal_height_stay_by_rows() {
    let mut blocks = Vec::new();
    for row in 0..2 {
        let top = 10_000.0 - 100.0 * row as f64;
        blocks.push(paragraph(&format!("A{row}"), 0.0, 200.0, top, 4));
        blocks.push(paragraph(&format!("B{row}"), 220.0, 420.0, top, 4));
    }
    blocks.push(figure(9_700.0));
    assert_eq!(labels(blocks), vec!["A0", "B0", "A1", "B1", "Figure"]);
}

#[test]
fn the_work_of_cutting_columns_above_a_figure_grows_in_step_with_the_blocks() {
    let measure = |pairs: usize| {
        let mut blocks = staggered_columns(pairs);
        blocks.push(figure(10_000.0 - 100.0 * pairs as f64 - 20.0));
        crate::work::measure(|| ordered(blocks)).1
    };
    let small = measure(400);
    let large = measure(1_600);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn a_block_reaching_infinity_opens_the_first_band_without_panicking() {
    let mut blocks = staggered_columns(3);
    blocks.push(block("Huge", 0.0, 420.0, f64::INFINITY));
    assert_eq!(labels(blocks).len(), 7);
}
