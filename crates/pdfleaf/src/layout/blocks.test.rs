use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x0: f64, x1: f64, baseline: f64, size: f64) -> Line {
    Line {
        text: text.to_string(),
        runs: plain_runs(text),
        rect: Rect {
            x0,
            y0: baseline - size * 0.2,
            x1,
            y1: baseline + size * 0.8,
        },
        baseline,
        size,
        font: Arc::new(FontStyle::default()),
        first_word: (x1 - x0) * first_word_share(text),
        bullet: 0,
        words: Vec::new(),
    }
}

fn first_word_share(text: &str) -> f64 {
    let word = text.split(' ').next().unwrap_or("").chars().count();
    word as f64 / text.chars().count().max(1) as f64
}

fn texts(blocks: &[TextBlock]) -> Vec<Vec<&str>> {
    blocks
        .iter()
        .map(|block| block.lines.iter().map(|line| line.text.as_str()).collect())
        .collect()
}

#[test]
fn lines_close_in_baseline_and_overlapping_become_one_block() {
    let blocks = build(vec![
        line("one", 0.0, 100.0, 100.0, 10.0),
        line("two", 0.0, 100.0, 88.0, 10.0),
        line("three", 0.0, 100.0, 76.0, 10.0),
    ]);
    assert_eq!(texts(&blocks), vec![vec!["one", "two", "three"]]);
}

#[test]
fn the_lines_of_a_block_come_top_down_whatever_the_input_order() {
    let blocks = build(vec![
        line("three", 0.0, 100.0, 76.0, 10.0),
        line("one", 0.0, 100.0, 100.0, 10.0),
        line("two", 0.0, 100.0, 88.0, 10.0),
    ]);
    assert_eq!(texts(&blocks), vec![vec!["one", "two", "three"]]);
}

#[test]
fn the_rect_of_a_block_is_the_union_of_its_lines() {
    let blocks = build(vec![
        line("one", 0.0, 100.0, 100.0, 10.0),
        line("two", 5.0, 120.0, 88.0, 10.0),
    ]);
    assert_eq!(blocks[0].rect.x0, 0.0);
    assert_eq!(blocks[0].rect.x1, 120.0);
    assert_eq!(blocks[0].rect.y1, 108.0);
    assert_eq!(blocks[0].rect.y0, 86.0);
}

#[test]
fn a_line_far_below_starts_a_new_block() {
    let blocks = build(vec![
        line("above", 0.0, 100.0, 100.0, 10.0),
        line("below", 0.0, 100.0, 60.0, 10.0),
    ]);
    assert_eq!(texts(&blocks), vec![vec!["above"], vec!["below"]]);
}

#[test]
fn a_line_of_a_clearly_different_size_starts_a_new_block() {
    let blocks = build(vec![
        line("Heading", 0.0, 100.0, 100.0, 18.0),
        line("body text", 0.0, 100.0, 84.0, 10.0),
    ]);
    assert_eq!(texts(&blocks), vec![vec!["Heading"], vec!["body text"]]);
}

#[test]
fn lines_in_two_columns_do_not_join_each_other() {
    let blocks = build(vec![
        line("left one", 0.0, 100.0, 100.0, 10.0),
        line("right one", 200.0, 300.0, 100.0, 10.0),
        line("left two", 0.0, 100.0, 88.0, 10.0),
        line("right two", 200.0, 300.0, 88.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![vec!["left one", "left two"], vec!["right one", "right two"]]
    );
}

#[test]
fn a_short_last_line_followed_by_an_indented_line_starts_a_new_paragraph() {
    let blocks = build(vec![
        line("first line of text", 0.0, 100.0, 100.0, 10.0),
        line("second line of text", 0.0, 100.0, 88.0, 10.0),
        line("end.", 0.0, 40.0, 76.0, 10.0),
        line("Indented start", 20.0, 100.0, 64.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![
            vec!["first line of text", "second line of text", "end."],
            vec!["Indented start"]
        ]
    );
}

#[test]
fn a_short_last_line_followed_by_a_flush_line_starts_a_new_paragraph() {
    let blocks = build(vec![
        line("first line of text", 0.0, 100.0, 100.0, 10.0),
        line("second line of text", 0.0, 100.0, 88.0, 10.0),
        line("end.", 0.0, 40.0, 76.0, 10.0),
        line("Flush start", 0.0, 100.0, 64.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![
            vec!["first line of text", "second line of text", "end."],
            vec!["Flush start"]
        ]
    );
}

#[test]
fn a_ragged_line_whose_next_word_would_not_fit_keeps_the_paragraph() {
    let blocks = build(vec![
        line("first line of", 0.0, 80.0, 100.0, 10.0),
        line("extraordinarily long words", 0.0, 100.0, 88.0, 10.0),
    ]);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn a_hyphenated_line_keeps_the_paragraph() {
    let blocks = build(vec![
        line("first line of infor-", 0.0, 60.0, 100.0, 10.0),
        line("mation and more text", 0.0, 100.0, 88.0, 10.0),
    ]);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn a_centered_title_over_two_lines_stays_one_block() {
    let blocks = build(vec![
        line("Annual Report on the", 150.0, 270.0, 700.0, 18.0),
        line(
            "Regional Economic Development Programme",
            60.0,
            360.0,
            678.0,
            18.0,
        ),
    ]);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn a_centered_title_over_three_narrowing_lines_stays_one_block() {
    let blocks = build(vec![
        line(
            "A Study of Regional Economic Development",
            60.0,
            360.0,
            700.0,
            18.0,
        ),
        line("in the Northern", 150.0, 270.0, 678.0, 18.0),
        line("Provinces", 175.0, 245.0, 656.0, 18.0),
    ]);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn a_paragraph_indented_by_one_em_is_not_centered() {
    let blocks = build(vec![
        line(
            "first line of the opening paragraph",
            0.0,
            300.0,
            100.0,
            10.0,
        ),
        line("its last line.", 0.0, 120.0, 88.0, 10.0),
        line("Second paragraph starts here", 10.0, 300.0, 76.0, 10.0),
        line("and ends.", 0.0, 80.0, 64.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![
            vec!["first line of the opening paragraph", "its last line."],
            vec!["Second paragraph starts here", "and ends."]
        ]
    );
}

#[test]
fn a_quotation_indented_on_both_sides_is_its_own_block() {
    let blocks = build(vec![
        line(
            "body text that runs across the column",
            0.0,
            300.0,
            100.0,
            10.0,
        ),
        line("and stops a little short here", 0.0, 230.0, 88.0, 10.0),
        line(
            "A quoted passage set in on both sides",
            36.0,
            264.0,
            76.0,
            10.0,
        ),
        line("of the column.", 36.0, 120.0, 64.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![
            vec![
                "body text that runs across the column",
                "and stops a little short here"
            ],
            vec!["A quoted passage set in on both sides", "of the column."]
        ]
    );
}

#[test]
fn a_centered_last_line_does_not_pull_in_the_next_flush_paragraph() {
    let blocks = build(vec![
        line(
            "first line of the opening paragraph",
            0.0,
            300.0,
            100.0,
            10.0,
        ),
        line("ends here.", 110.0, 190.0, 88.0, 10.0),
        line("Second paragraph starts here", 0.0, 300.0, 76.0, 10.0),
    ]);
    assert_eq!(
        texts(&blocks),
        vec![
            vec!["first line of the opening paragraph", "ends here."],
            vec!["Second paragraph starts here"]
        ]
    );
}

#[test]
fn a_short_line_followed_by_an_indented_line_of_unspaced_script_starts_a_new_paragraph() {
    let blocks = build(vec![
        line(
            "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{7ae0}",
            0.0,
            100.0,
            100.0,
            10.0,
        ),
        line(
            "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{7ae0}",
            0.0,
            100.0,
            88.0,
            10.0,
        ),
        line("\u{7d42}\u{308f}\u{308a}", 0.0, 50.0, 76.0, 10.0),
        line("\u{6b21}\u{306e}\u{6bb5}\u{843d}", 20.0, 100.0, 64.0, 10.0),
    ]);
    assert_eq!(blocks.len(), 2);
}

#[test]
fn a_single_line_becomes_a_single_block() {
    let blocks = build(vec![line("alone", 10.0, 50.0, 100.0, 10.0)]);
    assert_eq!(texts(&blocks), vec![vec!["alone"]]);
    assert_eq!(blocks[0].rect, blocks[0].lines[0].rect);
}

#[test]
fn an_empty_input_gives_no_blocks() {
    assert!(build(Vec::new()).is_empty());
}
