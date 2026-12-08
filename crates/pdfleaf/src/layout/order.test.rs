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
            text: text.to_string(),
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
    })
}

fn order(blocks: Vec<Block>) -> Vec<String> {
    reading_order(blocks, true)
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
    assert!(reading_order(Vec::new(), true).is_empty());
}

#[test]
fn a_single_block_comes_back_unchanged() {
    let only = block("only", 5.0, 50.0, 70.0);
    assert_eq!(reading_order(vec![only.clone()], true), vec![only]);
}
