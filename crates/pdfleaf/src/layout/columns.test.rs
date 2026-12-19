use super::*;
use crate::layout::Block;
use crate::layout::lay_out;
use std::sync::Arc;

fn cell(text: &str, x: f64, top: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: top - 9.6,
        x1: x + 10.0,
        y1: top,
        origin_x: x,
        origin_y: top - 8.0,
        size: 10.0,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn mark_of(text: &str, x: f64, top: f64) -> TextChar {
    TextChar {
        x0: x,
        x1: x + 10.0,
        y0: top - 10.0,
        origin_x: x + 5.0,
        origin_y: top,
        direction: Direction::Downward,
        vertical: true,
        ..cell(text, x, top)
    }
}

fn stack(texts: &str, x: f64, top: f64) -> Vec<TextChar> {
    texts
        .chars()
        .enumerate()
        .map(|(row, text)| cell(&text.to_string(), x, top - 10.0 * row as f64))
        .collect()
}

fn lines(mut chars: Vec<TextChar>) -> Vec<String> {
    lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    )
    .iter()
    .flat_map(|block| match block {
        Block::Text(text) => text.lines.iter().map(|line| line.text.clone()).collect(),
        Block::Table(_) | Block::Image(_) => Vec::new(),
    })
    .collect()
}

fn marked(chars: &[TextChar]) -> Vec<bool> {
    chars.iter().map(|char| char.vertical).collect()
}

#[test]
fn upright_glyphs_stacked_down_a_column_read_as_one_line() {
    assert_eq!(
        lines(stack("古池や蛙飛び", 100.0, 200.0)),
        vec!["古池や蛙飛び"]
    );
}

#[test]
fn vertical_mode_punctuation_joins_the_column_it_sits_in() {
    let mut chars = stack("古池や", 100.0, 200.0);
    chars.push(mark_of("、", 100.0, 170.0));
    chars.extend(stack("蛙飛び", 100.0, 160.0));
    chars.push(mark_of("。", 100.0, 130.0));

    assert_eq!(lines(chars), vec!["古池や、蛙飛び。"]);
}

#[test]
fn vertical_mode_glyphs_shown_later_join_the_column_in_order() {
    let mut chars = stack("古池や蛙飛", 100.0, 200.0);
    chars.extend(stack("びこむ水の", 100.0, 140.0));
    chars.push(mark_of("、", 100.0, 150.0));

    assert_eq!(lines(chars), vec!["古池や蛙飛、びこむ水の"]);
}

#[test]
fn columns_read_right_to_left() {
    let mut chars = stack("春の海日の出", 100.0, 200.0);
    chars.extend(stack("古池や蛙飛び", 130.0, 200.0));

    assert_eq!(lines(chars), vec!["古池や蛙飛び", "春の海日の出"]);
}

#[test]
fn a_horizontal_line_of_cjk_glyphs_stays_a_line() {
    let mut chars: Vec<TextChar> = "古池や蛙飛び"
        .chars()
        .enumerate()
        .map(|(column, text)| cell(&text.to_string(), 100.0 + 10.0 * column as f64, 200.0))
        .collect();
    chars.extend(stack("春の海", 300.0, 180.0));

    assert!(marked(&chars).iter().all(|vertical| !vertical));
    let mut copy = chars.clone();
    mark(&mut copy);
    assert!(marked(&copy).iter().all(|vertical| !vertical));
    assert_eq!(lines(chars)[0], "古池や蛙飛び");
}

#[test]
fn a_column_of_numbers_in_a_table_stays_apart() {
    let mut chars = Vec::new();
    for row in 0..8 {
        let top = 200.0 - 12.0 * row as f64;
        let mut digit = cell("7", 100.0, top);
        digit.x1 = digit.x0 + 5.0;
        chars.push(digit);
    }
    mark(&mut chars);

    assert!(marked(&chars).iter().all(|vertical| !vertical));
}

#[test]
fn single_character_lines_in_a_list_stay_apart() {
    let mut chars = Vec::new();
    for (row, text) in ["一", "二", "三"].into_iter().enumerate() {
        chars.push(cell(text, 100.0, 200.0 - 14.0 * row as f64));
    }
    mark(&mut chars);

    assert!(marked(&chars).iter().all(|vertical| !vertical));
}

#[test]
fn cjk_cells_with_text_beside_every_row_stay_a_table_column() {
    let mut chars = stack("男女男女男女", 100.0, 200.0);
    for row in 0..6 {
        chars.extend("山川".chars().enumerate().map(|(at, text)| {
            cell(
                &text.to_string(),
                115.0 + 10.0 * at as f64,
                200.0 - 10.0 * row as f64,
            )
        }));
    }
    let before = chars.clone();
    mark(&mut chars);

    assert_eq!(chars, before);
}

#[test]
fn a_few_glyphs_stacked_beside_nothing_else_need_a_longer_column_to_line_up_with() {
    let mut alone = stack("一二三", 100.0, 200.0);
    mark(&mut alone);
    assert!(marked(&alone).iter().all(|vertical| !vertical));

    let mut chars = stack("古池や蛙飛び", 130.0, 200.0);
    chars.extend(stack("春の", 130.0, 120.0));
    chars.extend(stack("山川", 60.0, 200.0));
    mark(&mut chars);
    let found = marked(&chars);
    assert!(found[..8].iter().all(|vertical| *vertical));
    assert!(found[8..].iter().all(|vertical| !vertical));
}

#[test]
fn a_glyph_drawn_four_times_is_not_a_column() {
    let mut chars = Vec::new();
    for copy in 0..4 {
        chars.push(cell(
            "年",
            100.0 + 0.2 * (copy % 2) as f64,
            200.0 - 0.2 * copy as f64,
        ));
    }
    mark(&mut chars);

    assert!(marked(&chars).iter().all(|vertical| !vertical));
}

#[test]
fn a_column_drawn_in_fake_bold_keeps_each_glyph_once() {
    let mut chars = Vec::new();
    for (row, text) in "古池や蛙飛び".chars().enumerate() {
        for copy in 0..2 {
            chars.push(TextChar {
                run: row * 2 + copy,
                ..cell(
                    &text.to_string(),
                    100.0 + 0.2 * copy as f64,
                    200.0 - 10.0 * row as f64,
                )
            });
        }
    }

    assert_eq!(lines(chars), vec!["古池や蛙飛び"]);
}

#[test]
fn a_space_wide_gap_in_a_column_still_breaks_the_line() {
    let mut chars = stack("古池や蛙", 100.0, 200.0);
    chars.extend(stack("飛びこむ", 100.0, 140.0));

    assert_eq!(lines(chars), vec!["古池や蛙", "飛びこむ"]);
}

#[test]
fn the_neighbour_search_finds_a_point_in_a_window_and_only_there() {
    let points = [(5.0, 5.0), (50.0, 50.0), (5.0, 50.0)];
    let windows = [
        Window {
            x0: 0.0,
            x1: 10.0,
            y0: 0.0,
            y1: 10.0,
        },
        Window {
            x0: 20.0,
            x1: 30.0,
            y0: 0.0,
            y1: 100.0,
        },
        Window {
            x0: 0.0,
            x1: 60.0,
            y0: 40.0,
            y1: 60.0,
        },
        Window {
            x0: 6.0,
            x1: 40.0,
            y0: 0.0,
            y1: 10.0,
        },
    ];

    assert_eq!(
        holds_a_point(&points, &windows),
        vec![true, false, true, false]
    );
    assert_eq!(holds_a_point(&[], &windows), vec![false; 4]);
}

fn crowd(scale: usize) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for column in 0..25 * scale {
        chars.extend(stack(
            &"古".repeat(250),
            100.0 + 0.01 * column as f64,
            5000.0,
        ));
    }
    for _ in 0..6_250 * scale {
        chars.push(cell("年", 100.0, 200.0));
    }
    chars
}

fn work_to_order(scale: usize) -> u64 {
    let mut chars = crowd(scale);
    let count = chars.len();
    let (ordered, counted) = crate::work::measure(|| {
        mark(&mut chars);
        in_columns(chars)
    });
    assert_eq!(ordered.len(), count);
    counted
}

#[test]
fn a_hostile_crowd_of_stacks_and_repeats_costs_in_step_with_its_size() {
    let small = work_to_order(1);
    let large = work_to_order(4);
    assert!(small > 0);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn glyphs_with_missing_coordinates_are_never_columns() {
    let mut chars = stack("古池や蛙飛び", 100.0, 200.0);
    chars[2].y1 = f64::NAN;
    chars[3].size = f64::INFINITY;
    mark(&mut chars);

    assert!(marked(&chars).iter().all(|vertical| !vertical));
}

fn paragraphs(mut chars: Vec<TextChar>) -> Vec<String> {
    lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    )
    .iter()
    .filter_map(Block::as_text)
    .map(|block| crate::layout::join_inline(&block.lines).text)
    .collect()
}

#[test]
fn a_sentence_running_into_the_next_column_joins_without_a_space() {
    let mut chars = stack("古池や蛙飛び", 130.0, 200.0);
    chars.extend(stack("込む水の音", 120.0, 200.0));

    assert_eq!(paragraphs(chars), vec!["古池や蛙飛び込む水の音"]);
}

fn slanted_column(texts: &str, x: f64, lean: f64) -> Vec<TextChar> {
    texts
        .chars()
        .enumerate()
        .map(|(row, text)| {
            let drift = lean * 10.0 * row as f64;
            mark_of(&text.to_string(), x + drift, 200.0 - 10.0 * row as f64)
        })
        .collect()
}

fn narrow_glyph(text: &str, x: f64, top: f64, width: f64) -> TextChar {
    TextChar {
        x1: x + width,
        origin_x: x + width / 2.0,
        ..mark_of(text, x, top)
    }
}

#[test]
fn two_adjacent_columns_that_lean_into_each_other_stay_two_lines() {
    let mut chars = slanted_column("古池や蛙飛びこむ水の音", 100.0, 0.1);
    chars.extend(slanted_column("春の海ひねもすのたりのたり", 112.0, 0.1));

    assert_eq!(
        lines(chars),
        vec!["春の海ひねもすのたりのたり", "古池や蛙飛びこむ水の音"]
    );
}

#[test]
fn a_column_whose_glyphs_differ_in_width_stays_one_line() {
    let widths = [10.0, 2.0, 10.0, 1.0, 10.0, 3.0];
    let chars: Vec<TextChar> = "古池や蛙飛び"
        .chars()
        .enumerate()
        .map(|(row, text)| {
            narrow_glyph(
                &text.to_string(),
                100.0,
                200.0 - 10.0 * row as f64,
                widths[row],
            )
        })
        .collect();

    assert_eq!(lines(chars), vec!["古池や蛙飛び"]);
}

#[test]
fn columns_with_narrow_glyphs_stay_apart() {
    let mut chars: Vec<TextChar> = "古池や蛙"
        .chars()
        .enumerate()
        .map(|(row, text)| narrow_glyph(&text.to_string(), 100.0, 200.0 - 10.0 * row as f64, 4.0))
        .collect();
    chars.extend(
        "春の海日".chars().enumerate().map(|(row, text)| {
            narrow_glyph(&text.to_string(), 106.0, 200.0 - 10.0 * row as f64, 4.0)
        }),
    );

    assert_eq!(lines(chars), vec!["春の海日", "古池や蛙"]);
}

fn leaning_crowd(scale: usize) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for column in 0..40 * scale {
        chars.extend(slanted_column(
            &"古".repeat(100),
            100.0 + 12.0 * column as f64,
            0.1,
        ));
    }
    chars
}

fn work_to_order_leaning(scale: usize) -> u64 {
    let chars = leaning_crowd(scale);
    let count = chars.len();
    let (ordered, counted) = crate::work::measure(|| in_columns(chars));
    assert_eq!(ordered.len(), count);
    counted
}

#[test]
fn a_crowd_of_leaning_columns_costs_in_step_with_its_size() {
    let small = work_to_order_leaning(1);
    let large = work_to_order_leaning(4);
    assert!(small > 0);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

fn sized_glyph(text: &str, x: f64, top: f64, size: f64) -> TextChar {
    TextChar {
        x1: x + size,
        y0: top - size,
        size,
        ..mark_of(text, x, top)
    }
}

#[test]
fn a_title_column_set_large_stays_apart_from_body_columns_at_its_top() {
    let title = "大見出し"
        .chars()
        .enumerate()
        .map(|(row, text)| sized_glyph(&text.to_string(), 100.0, 200.0 - 25.0 * row as f64, 25.0));
    let body = |texts: &str, x: f64| -> Vec<TextChar> {
        texts
            .chars()
            .enumerate()
            .map(|(row, text)| sized_glyph(&text.to_string(), x, 200.0 - 10.0 * row as f64, 10.0))
            .collect()
    };
    let mut chars: Vec<TextChar> = title.collect();
    chars.extend(body("古池や蛙飛びこむ", 118.0));
    chars.extend(body("春の海ひねもすの", 130.0));

    assert_eq!(
        lines(chars),
        vec!["春の海ひねもすの", "古池や蛙飛びこむ", "大見出し"]
    );
}
