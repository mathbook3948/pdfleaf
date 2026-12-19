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
        code: false,
        entry: None,
        right_margin: None,
        captions: false,
        lines: vec![Line {
            mono: None,
            annotation: false,
            tag: crate::layout::LineTag::None,
            text: text.into(),
            runs: plain_runs(text),
            rect,
            baseline: top - 8.0,
            size: 10.0,
            font: Arc::new(FontStyle::default()),
            first_word: 0.0,
            bullet: 0,
            splits_word: false,
            words: Vec::new(),
        }],
        rect,
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
    })
}

fn ordered(blocks: Vec<Block>) -> Vec<Block> {
    reading_order(blocks.into_iter().map(Item::Block).collect(), true)
        .into_iter()
        .filter_map(|item| match item {
            Item::Block(block) => Some(block),
            Item::Placed(_) | Item::Panels { .. } | Item::Obstacle(_) => None,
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
                mono: None,
                annotation: false,
                tag: crate::layout::LineTag::None,
                runs: plain_runs(&text),
                text,
                rect,
                baseline: line_top - 8.0,
                size: 10.0,
                font: Arc::new(FontStyle::default()),
                first_word: 20.0,
                bullet: 0,
                splits_word: false,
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
        code: false,
        lines,
        rect,
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
        entry: None,
        right_margin: None,
        captions: false,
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
fn a_heading_in_the_left_column_right_under_the_columns_heads_what_spans_them() {
    let mut blocks = staggered_columns(3);
    blocks.push(block("Heading", 0.0, 60.0, 9_660.0));
    blocks.push(figure(9_620.0));
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "R0", "R1", "R2", "Heading", "Figure"]
    );
}

#[test]
fn a_heading_in_the_left_column_above_more_of_both_columns_stays_in_its_column() {
    let mut blocks = staggered_columns(3);
    blocks.push(block("Heading", 0.0, 60.0, 9_660.0));
    blocks.push(paragraph("L3", 0.0, 200.0, 9_640.0, 4));
    blocks.push(paragraph("R3", 220.0, 420.0, 9_640.0, 4));
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "Heading", "L3", "R0", "R1", "R2", "R3"]
    );
}

#[test]
fn a_left_column_that_ends_below_the_right_one_stays_in_its_column() {
    let mut blocks = staggered_columns(3);
    blocks.push(paragraph("L3", 0.0, 200.0, 9_700.0, 4));
    blocks.push(block("L4", 0.0, 60.0, 9_640.0));
    blocks.push(figure(9_560.0));
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "L3", "L4", "R0", "R1", "R2", "Figure"]
    );
}

#[test]
fn paragraphs_at_the_foot_of_a_longer_left_column_stay_in_their_column() {
    let mut blocks = staggered_columns(3);
    blocks.push(paragraph("L3", 0.0, 200.0, 9_700.0, 4));
    blocks.push(paragraph("L4", 0.0, 200.0, 9_640.0, 4));
    blocks.push(figure(9_560.0));
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "L3", "L4", "R0", "R1", "R2", "Figure"]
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

fn grid(cells: &[&str], columns: usize) -> Vec<Block> {
    cells
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let left = 150.0 * (at % columns) as f64;
            block(
                text,
                left,
                left + 100.0,
                500.0 - 20.0 * (at / columns) as f64,
            )
        })
        .collect()
}

fn texts(blocks: Vec<Block>) -> Vec<String> {
    order(blocks)
}

#[test]
fn a_two_by_two_grid_of_circled_choices_reads_row_by_row() {
    let blocks = grid(
        &[
            "\u{2460} aaa",
            "\u{2461} bbb",
            "\u{2462} ccc",
            "\u{2463} ddd",
        ],
        2,
    );
    assert_eq!(
        texts(blocks),
        vec![
            "\u{2460} aaa",
            "\u{2461} bbb",
            "\u{2462} ccc",
            "\u{2463} ddd"
        ]
    );
}

#[test]
fn a_two_by_two_grid_of_lettered_choices_reads_row_by_row() {
    let blocks = grid(&["(A) aaa", "(B) bbb", "(C) ccc", "(D) ddd"], 2);
    assert_eq!(
        texts(blocks),
        vec!["(A) aaa", "(B) bbb", "(C) ccc", "(D) ddd"]
    );
}

#[test]
fn a_three_row_grid_with_a_short_last_row_reads_row_by_row() {
    let blocks = grid(
        &[
            "\u{2460} a",
            "\u{2461} b",
            "\u{2462} c",
            "\u{2463} d",
            "\u{2464} e",
        ],
        2,
    );
    assert_eq!(
        texts(blocks),
        vec![
            "\u{2460} a",
            "\u{2461} b",
            "\u{2462} c",
            "\u{2463} d",
            "\u{2464} e"
        ]
    );
}

#[test]
fn a_three_row_grid_under_a_full_width_stem_reads_row_by_row() {
    let mut blocks = grid(&["1) a", "2) b", "3) c", "4) d", "5) e", "6) f"], 2);
    blocks.push(block(
        "Which one is right of all of these?",
        0.0,
        250.0,
        540.0,
    ));
    assert_eq!(
        texts(blocks),
        vec![
            "Which one is right of all of these?",
            "1) a",
            "2) b",
            "3) c",
            "4) d",
            "5) e",
            "6) f"
        ]
    );
}

#[test]
fn a_line_under_the_last_row_of_a_grid_stays_after_it() {
    let mut blocks = grid(&["(A) a", "(B) b", "(C) c", "(D) d"], 2);
    blocks.push(block("The end of the page.", 0.0, 100.0, 440.0));
    assert_eq!(
        texts(blocks),
        vec!["(A) a", "(B) b", "(C) c", "(D) d", "The end of the page."]
    );
}

#[test]
fn two_columns_each_with_its_own_numbered_list_read_column_by_column() {
    let blocks = grid(&["1. a", "1. x", "2. b", "2. y", "3. c", "3. z"], 2);
    assert_eq!(
        texts(blocks),
        vec!["1. a", "2. b", "3. c", "1. x", "2. y", "3. z"]
    );
}

#[test]
fn a_page_with_one_to_three_on_the_left_and_four_to_six_on_the_right_reads_by_column() {
    let blocks = grid(&["1. a", "4. d", "2. b", "5. e", "3. c", "6. f"], 2);
    assert_eq!(
        texts(blocks),
        vec!["1. a", "2. b", "3. c", "4. d", "5. e", "6. f"]
    );
}

#[test]
fn numbered_terms_with_unnumbered_descriptions_read_row_by_row_to_the_last_row() {
    let blocks = grid(
        &[
            "1. alpha",
            "the first thing",
            "2. beta",
            "the second thing",
            "3. gamma",
            "the third thing",
            "4. delta",
            "the fourth thing",
        ],
        2,
    );
    assert_eq!(
        texts(blocks),
        vec![
            "1. alpha",
            "the first thing",
            "2. beta",
            "the second thing",
            "3. gamma",
            "the third thing",
            "4. delta",
            "the fourth thing"
        ]
    );
}

#[test]
fn the_work_of_reading_grids_grows_in_step_with_the_choices() {
    let measure = |rows: usize| {
        let cells: Vec<String> = (0..rows * 2).map(|n| format!("{}. c", n + 1)).collect();
        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
        let blocks = grid(&refs, 2);
        crate::work::measure(|| ordered(blocks)).1
    };
    let small = measure(400);
    let large = measure(1_600);
    assert!(large <= 6 * small + 2_000, "{small} then {large}");
}
fn questions(sets: &[(&str, [&str; 4])]) -> (Vec<Block>, Vec<String>) {
    let mut blocks = Vec::new();
    let mut want = Vec::new();
    for (at, (stem, choices)) in sets.iter().enumerate() {
        let top = 700.0 - 100.0 * at as f64;
        blocks.push(block(stem, 0.0, 100.0, top));
        want.push(stem.to_string());
        for (cell, text) in choices.iter().enumerate() {
            let left = 150.0 * (cell % 2) as f64;
            blocks.push(block(
                text,
                left,
                left + 100.0,
                top - 30.0 - 20.0 * (cell / 2) as f64,
            ));
            want.push(text.to_string());
        }
    }
    (blocks, want)
}

const CIRCLED: [&str; 4] = ["\u{2460} a", "\u{2461} b", "\u{2462} c", "\u{2463} d"];
const LETTERED: [&str; 4] = ["(A) e", "(B) f", "(C) g", "(D) h"];
const PARENS: [&str; 4] = ["1) i", "2) j", "3) k", "4) l"];

#[test]
fn a_grid_of_circled_choices_above_a_grid_of_lettered_choices_reads_row_by_row() {
    let (blocks, want) = questions(&[("First stem", CIRCLED), ("Second stem", LETTERED)]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn three_grids_in_three_lanes_each_under_a_stem_read_row_by_row() {
    let (blocks, want) = questions(&[
        ("First stem", CIRCLED),
        ("Second stem", LETTERED),
        ("Third stem", PARENS),
    ]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn a_grid_of_lettered_choices_under_a_numbered_stem_reads_row_by_row() {
    let (blocks, want) = questions(&[("1. First stem", CIRCLED), ("2. Second stem", LETTERED)]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn a_prose_block_among_the_faced_blocks_of_two_lanes_reads_by_columns() {
    let blocks = vec![
        block("First stem", 0.0, 100.0, 500.0),
        block("\u{2460} a", 0.0, 100.0, 480.0),
        block("\u{2461} b", 150.0, 250.0, 480.0),
        block("\u{2462} c", 0.0, 100.0, 460.0),
        block("\u{2463} d", 150.0, 250.0, 460.0),
        block("Second stem", 0.0, 100.0, 440.0),
        block("(A) e", 0.0, 100.0, 420.0),
        block("(B) f", 150.0, 250.0, 420.0),
        block("plain words here", 0.0, 100.0, 400.0),
        block("(D) h", 150.0, 250.0, 400.0),
    ];
    assert_eq!(
        texts(blocks),
        vec![
            "First stem",
            "\u{2460} a",
            "\u{2462} c",
            "Second stem",
            "(A) e",
            "plain words here",
            "\u{2461} b",
            "\u{2463} d",
            "(B) f",
            "(D) h"
        ]
    );
}

#[test]
fn rows_whose_two_sides_are_in_different_lanes_read_by_columns() {
    let blocks = vec![
        block("First stem", 0.0, 100.0, 500.0),
        block("\u{2460} a", 0.0, 100.0, 480.0),
        block("(A) x", 150.0, 250.0, 480.0),
        block("\u{2461} b", 0.0, 100.0, 460.0),
        block("(B) y", 150.0, 250.0, 460.0),
        block("\u{2462} c", 0.0, 100.0, 440.0),
        block("(C) z", 150.0, 250.0, 440.0),
        block("Second stem", 0.0, 100.0, 420.0),
    ];
    assert_eq!(
        texts(blocks),
        vec![
            "First stem",
            "\u{2460} a",
            "\u{2461} b",
            "\u{2462} c",
            "Second stem",
            "(A) x",
            "(B) y",
            "(C) z"
        ]
    );
}

#[test]
fn a_numbered_list_beside_a_lettered_list_in_the_other_column_reads_by_columns() {
    let letters = ["a", "b", "c", "d"];
    let mut blocks = Vec::new();
    let mut want = Vec::new();
    for (at, letter) in letters.iter().enumerate() {
        let top = 700.0 - 40.0 * at as f64;
        blocks.push(block(&format!("{}. left item", at + 1), 0.0, 250.0, top));
        blocks.push(block(
            &format!("({letter}) right item"),
            300.0,
            550.0,
            top - 7.0,
        ));
        want.push(format!("{}. left item", at + 1));
    }
    want.extend(
        letters
            .iter()
            .map(|letter| format!("({letter}) right item")),
    );
    assert_eq!(texts(blocks), want);
}

fn offset_paper(heads: &[(&str, f64, &str)]) -> (Vec<Block>, Vec<String>) {
    let mut blocks = Vec::new();
    let mut want = Vec::new();
    for (x0, x1, start, tag) in [(0.0, 250.0, 700.0, "L"), (300.0, 550.0, 693.0, "R")] {
        let mut top: f64 = start;
        let mut n = 0;
        while top > 100.0 {
            let head = heads
                .iter()
                .find(|(t, at, _)| *t == tag && (*at - top).abs() < 10.0);
            let (text, at) = match head {
                Some((_, at, h)) => (h.to_string(), *at),
                None => {
                    n += 1;
                    (format!("{tag} prose line {n} of the column text here"), top)
                }
            };
            blocks.push(block(&text, x0, x1, at));
            want.push(text);
            top -= 20.0;
        }
    }
    (blocks, want)
}

#[test]
fn two_offset_prose_columns_read_column_by_column() {
    let (blocks, want) = offset_paper(&[]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn four_numbered_heads_across_offset_columns_read_column_by_column() {
    let (blocks, want) = offset_paper(&[
        ("L", 700.0, "1. Introduction"),
        ("L", 386.0, "2. Related work"),
        ("R", 386.0, "3. Method"),
        ("R", 193.0, "4. Results"),
    ]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn two_numbered_heads_on_one_baseline_across_offset_columns_read_column_by_column() {
    let (blocks, want) = offset_paper(&[
        ("L", 386.0, "1. Introduction"),
        ("R", 386.0, "2. Background"),
    ]);
    assert_eq!(texts(blocks), want);
}

#[test]
fn one_aligned_pair_of_numbers_above_an_unfaced_trailer_reads_by_columns() {
    let blocks = vec![
        block("(1) aaa", 0.0, 100.0, 500.0),
        block("(2) bbb", 150.0, 250.0, 500.0),
        block("trailer text", 0.0, 100.0, 480.0),
    ];
    assert_eq!(texts(blocks), vec!["(1) aaa", "trailer text", "(2) bbb"]);
}

#[test]
fn a_grid_of_two_full_rows_above_a_trailer_reads_by_rows() {
    let mut blocks = grid(&["(A) a", "(B) b", "(C) c", "(D) d"], 2);
    blocks.push(block("trailer text", 0.0, 100.0, 440.0));
    assert_eq!(
        texts(blocks),
        vec!["(A) a", "(B) b", "(C) c", "(D) d", "trailer text"]
    );
}

#[test]
fn a_lone_row_of_three_numbers_does_not_count_as_two_rows() {
    let blocks = vec![
        block("(1) aaa", 0.0, 100.0, 500.0),
        block("(2) bbb", 150.0, 250.0, 500.0),
        block("(3) ccc", 300.0, 400.0, 500.0),
        block("trailer text", 0.0, 100.0, 480.0),
    ];
    assert_eq!(
        texts(blocks),
        vec!["(1) aaa", "trailer text", "(2) bbb", "(3) ccc"]
    );
}

#[test]
fn a_two_by_two_grid_of_bare_numbered_choices_reads_row_by_row() {
    let blocks = grid(&["1 aaa", "2 bbb", "3 ccc", "4 ddd"], 2);
    assert_eq!(texts(blocks), vec!["1 aaa", "2 bbb", "3 ccc", "4 ddd"]);
}

#[test]
fn a_three_row_grid_of_bare_numbered_choices_under_a_stem_reads_row_by_row() {
    let mut blocks = grid(&["1 a", "2 b", "3 c", "4 d", "5 e", "6 f"], 2);
    blocks.push(block(
        "Which one is right of all of these?",
        0.0,
        250.0,
        540.0,
    ));
    assert_eq!(
        texts(blocks),
        vec![
            "Which one is right of all of these?",
            "1 a",
            "2 b",
            "3 c",
            "4 d",
            "5 e",
            "6 f"
        ]
    );
}

#[test]
fn two_columns_each_with_its_own_bare_numbered_entries_read_column_by_column() {
    let blocks = grid(&["1 a", "1 x", "2 b", "2 y", "3 c", "3 z"], 2);
    assert_eq!(
        texts(blocks),
        vec!["1 a", "2 b", "3 c", "1 x", "2 y", "3 z"]
    );
}

#[test]
fn a_figure_of_four_digits_before_a_word_is_no_bare_number_that_counts() {
    let blocks = grid(&["2019 a", "2020 b", "2021 c", "2022 d"], 2);
    assert_eq!(texts(blocks), vec!["2019 a", "2021 c", "2020 b", "2022 d"]);
}

#[test]
fn indented_quotes_in_the_right_column_do_not_hide_the_gutter_from_the_bands_above_a_footer() {
    let blocks = vec![
        paragraph("L0", 0.0, 200.0, 1_000.0, 4),
        paragraph("Q0", 260.0, 420.0, 990.0, 4),
        paragraph("L1", 0.0, 200.0, 900.0, 4),
        paragraph("R1", 220.0, 420.0, 890.0, 3),
        paragraph("L2", 0.0, 200.0, 800.0, 4),
        paragraph("Q2", 260.0, 420.0, 790.0, 8),
        block("Footer", 0.0, 380.0, 20.0),
    ];
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "Q0", "R1", "Q2", "Footer"]
    );
}

#[test]
fn a_quote_set_in_as_a_whole_does_not_count_against_the_gutter() {
    let blocks = vec![
        paragraph("L0", 0.0, 200.0, 1_000.0, 4),
        paragraph("Q0", 260.0, 420.0, 990.0, 12),
        paragraph("L1", 0.0, 200.0, 900.0, 4),
        paragraph("R1", 206.0, 420.0, 890.0, 3),
        paragraph("L2", 0.0, 200.0, 800.0, 4),
        paragraph("R2", 206.0, 420.0, 790.0, 3),
        paragraph("L3", 0.0, 200.0, 700.0, 4),
        paragraph("Q3", 260.0, 420.0, 690.0, 12),
    ];
    assert_eq!(
        labels(blocks),
        vec!["L0", "L1", "L2", "L3", "Q0", "R1", "R2", "Q3"]
    );
}

#[test]
fn a_table_across_two_columns_keeps_the_bands_around_it_apart() {
    let blocks = vec![
        paragraph("A1", 0.0, 200.0, 1_000.0, 4),
        paragraph("A2", 206.0, 400.0, 990.0, 4),
        paragraph("A3", 406.0, 600.0, 980.0, 9),
        paragraph("A4", 0.0, 200.0, 900.0, 4),
        paragraph("A5", 206.0, 400.0, 890.0, 4),
        paragraph("A6", 406.0, 600.0, 880.0, 9),
        block("Table", 206.0, 600.0, 800.0),
        paragraph("B1", 0.0, 200.0, 700.0, 4),
        paragraph("B2", 206.0, 400.0, 690.0, 4),
        paragraph("B3", 406.0, 600.0, 680.0, 9),
        paragraph("B4", 0.0, 200.0, 600.0, 4),
        paragraph("B5", 206.0, 400.0, 590.0, 4),
        paragraph("B6", 406.0, 600.0, 580.0, 9),
    ];
    assert_eq!(
        labels(blocks),
        vec![
            "A1", "A2", "A3", "A4", "A5", "A6", "Table", "B1", "B4", "B2", "B5", "B3", "B6"
        ]
    );
}

fn order_around(blocks: Vec<Block>, pictures: &[Rect]) -> Vec<String> {
    let items = blocks
        .into_iter()
        .map(Item::Block)
        .chain(pictures.iter().copied().map(Item::Obstacle))
        .collect();
    reading_order(items, true)
        .into_iter()
        .filter_map(|item| match item {
            Item::Block(block) => Some(block.lines()[0].text.clone()),
            _ => None,
        })
        .collect()
}

fn photo(y0: f64, y1: f64) -> Rect {
    Rect {
        x0: 0.0,
        y0,
        x1: 280.0,
        y1,
    }
}

fn run_of_blocks(label: &str, from: f64, to: f64) -> Vec<Block> {
    let mut top = from;
    let mut blocks = Vec::new();
    while top >= to {
        let x0 = if top - 10.0 < 160.0 && top > 100.0 {
            300.0
        } else {
            260.0
        };
        blocks.push(block(&format!("{label}{top}"), x0, x0 + 40.0, top));
        top -= 12.0;
    }
    blocks
}

#[test]
fn a_column_that_breaks_at_a_picture_across_the_gutter_is_read_around_it() {
    let mut blocks = vec![
        block("La", 0.0, 100.0, 200.0),
        block("Lb", 0.0, 100.0, 90.0),
    ];
    blocks.extend(run_of_blocks("R", 200.0, 176.0));
    blocks.extend(run_of_blocks("S", 80.0, 56.0));
    let read = order_around(blocks, &[photo(100.0, 160.0)]);
    assert_eq!(
        read,
        ["La", "R200", "R188", "R176", "Lb", "S80", "S68", "S56"]
    );
}

#[test]
fn a_column_that_runs_on_beside_a_picture_across_the_gutter_keeps_the_gap() {
    let mut blocks = vec![
        block("La", 0.0, 100.0, 200.0),
        block("Lb", 0.0, 100.0, 90.0),
    ];
    blocks.extend(run_of_blocks("R", 200.0, 56.0));
    let read = order_around(blocks, &[photo(100.0, 160.0)]);
    assert_eq!(read[..2], ["La", "Lb"]);
    assert_eq!(read.len(), 15);
}

#[test]
fn a_caption_beside_a_picture_across_the_gutter_does_not_run_through_its_level() {
    let blocks = vec![
        block("La", 0.0, 100.0, 90.0),
        block("Caption", 300.0, 340.0, 150.0),
        block("Ra", 260.0, 300.0, 90.0),
        block("Rb", 260.0, 300.0, 78.0),
    ];
    let read = order_around(blocks, &[photo(100.0, 160.0)]);
    assert_eq!(read, ["Caption", "La", "Ra", "Rb"]);
}

#[test]
fn a_picture_shorter_than_a_line_cannot_split_a_column() {
    let blocks = vec![
        block("La", 0.0, 100.0, 200.0),
        block("Lb", 0.0, 100.0, 100.0),
        block("Ra", 260.0, 300.0, 200.0),
        block("Rb", 260.0, 300.0, 100.0),
    ];
    let strip = Rect {
        x0: 0.0,
        y0: 140.0,
        x1: 280.0,
        y1: 142.0,
    };
    assert_eq!(order_around(blocks, &[strip]), ["La", "Lb", "Ra", "Rb"]);
}

#[test]
fn column_headings_under_a_centred_title_open_their_columns() {
    let blocks = vec![
        block("Title", 150.0, 270.0, 10_300.0),
        block("First author", 120.0, 170.0, 10_270.0),
        block("Second author", 250.0, 300.0, 10_270.0),
        block("Abstract", 0.0, 60.0, 10_230.0),
        block("Related", 220.0, 330.0, 10_230.0),
        paragraph("L0", 0.0, 200.0, 10_200.0, 4),
        paragraph("L1", 0.0, 200.0, 10_130.0, 4),
        paragraph("R0", 220.0, 420.0, 10_188.0, 4),
        paragraph("R1", 220.0, 420.0, 10_118.0, 4),
    ];
    assert_eq!(
        labels(blocks),
        vec![
            "Title",
            "First author",
            "Second author",
            "Abstract",
            "L0",
            "L1",
            "Related",
            "R0",
            "R1"
        ]
    );
}

#[test]
fn a_caption_over_one_column_stays_at_the_top_of_its_column() {
    let blocks = vec![
        block("Caption", 260.0, 380.0, 10_250.0),
        paragraph("L0", 0.0, 200.0, 10_200.0, 4),
        paragraph("L1", 0.0, 200.0, 10_130.0, 4),
        paragraph("R0", 220.0, 420.0, 10_188.0, 4),
        paragraph("R1", 220.0, 420.0, 10_118.0, 4),
    ];
    assert_eq!(labels(blocks), vec!["L0", "L1", "Caption", "R0", "R1"]);
}
