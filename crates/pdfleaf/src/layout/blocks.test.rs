use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x0: f64, x1: f64, baseline: f64, size: f64) -> Line {
    Line {
        mono: None,
        annotation: false,
        text: text.into(),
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

fn wrapped(lines: &[(&str, f64)], size: f64) -> Vec<Line> {
    lines
        .iter()
        .map(|(text, baseline)| line(text, 0.0, 300.0, *baseline, size))
        .collect()
}

const BODY: [&str; 5] = [
    "the quick brown fox jumps over the lazy dog",
    "pack my box with five dozen liquor jugs now",
    "how vexingly quick daft zebras do jump over",
    "sphinx of black quartz judge my vow of old",
    "the five boxing wizards jump quickly again",
];

fn page_at_pitch(pitch: f64) -> Vec<Line> {
    let rows: Vec<(&str, f64)> = BODY
        .iter()
        .enumerate()
        .map(|(at, text)| (*text, 700.0 - pitch * at as f64))
        .collect();
    wrapped(&rows, 9.0)
}

#[test]
fn lines_set_loosely_on_the_page_join_into_one_paragraph() {
    let blocks = build(page_at_pitch(14.0));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn lines_set_tightly_still_join() {
    assert_eq!(build(page_at_pitch(11.0)).len(), 1);
}

#[test]
fn lines_set_further_apart_than_any_leading_stay_apart() {
    assert_eq!(build(page_at_pitch(26.0)).len(), BODY.len());
}

#[test]
fn a_gap_wider_than_the_leading_of_the_page_breaks_the_paragraph() {
    let mut rows: Vec<(&str, f64)> = Vec::new();
    for (at, text) in BODY.iter().enumerate() {
        rows.push((*text, 700.0 - 14.0 * at as f64));
    }
    for (at, text) in BODY.iter().enumerate() {
        rows.push((*text, 560.0 - 14.0 * at as f64));
    }
    let blocks = build(wrapped(&rows, 9.0));
    assert_eq!(blocks.len(), 2, "{:?}", texts(&blocks));
    assert_eq!(blocks[0].lines.len(), 5);
}

#[test]
fn a_page_with_no_wrapped_lines_keeps_the_default_pitch() {
    let rows = [("short", 700.0), ("also short", 685.0), ("shorter", 670.0)];
    let blocks = build(wrapped(&rows, 9.0));
    assert_eq!(blocks.len(), 3);
}

#[test]
fn the_leading_of_one_style_does_not_loosen_another() {
    let mut lines = page_at_pitch(14.0);
    for (at, text) in BODY.iter().take(2).enumerate() {
        let mut caption = line(text, 400.0, 700.0, 400.0 - 14.0 * at as f64, 9.0);
        caption.font = Arc::new(FontStyle {
            italic: true,
            ..FontStyle::default()
        });
        lines.push(caption);
    }
    let blocks = build(lines);
    assert_eq!(blocks.len(), 3, "{:?}", texts(&blocks));
}

#[test]
fn a_line_that_starts_an_item_after_a_loose_gap_starts_a_block() {
    let mut rows: Vec<(&str, f64)> = BODY
        .iter()
        .enumerate()
        .map(|(at, text)| (*text, 700.0 - 14.0 * at as f64))
        .collect();
    rows.push(("2. the next item of a list of items", 700.0 - 14.0 * 5.0));
    let blocks = build(wrapped(&rows, 9.0));
    assert_eq!(blocks.len(), 2, "{:?}", texts(&blocks));
}

#[test]
fn a_contents_entry_closing_with_leaders_and_a_page_starts_the_next_entry_anew() {
    let entries = [
        "Author's Note to the Edition . . . . . . . . . . . . . ix",
        "Foreword to the Edition . . . . . . . . . . . . . . . xi",
        "Foreword and Acknowledgements . . . . . . . . . . . . xv",
        "A Fountain in the Square . . . . . . . . . . . . . . . . 1",
        "The Lost Homeland . . . . . . . . . . . . . . . . . . . 5",
        "Steinkirche . . . . . . . . . . . . . . . . . . . . . 13",
    ];
    let rows: Vec<(&str, f64)> = entries
        .iter()
        .enumerate()
        .map(|(at, text)| (*text, 700.0 - 15.8 * at as f64))
        .collect();
    let blocks = build(wrapped(&rows, 10.0));
    assert_eq!(blocks.len(), entries.len(), "{:?}", texts(&blocks));
}

#[test]
fn an_entry_that_wraps_before_its_leaders_stays_one_block() {
    let rows = [
        ("A Banquet of Life and the Long Road", 700.0),
        ("Home Again . . . . . . . . . . . . . . 223", 688.0),
        ("Marriage . . . . . . . . . . . . . . . . 231", 676.0),
    ];
    let blocks = build(wrapped(&rows, 10.0));
    assert_eq!(blocks.len(), 2, "{:?}", texts(&blocks));
}

#[test]
fn a_line_of_one_long_word_that_overruns_the_edge_still_continues_a_full_line() {
    let rows = [
        ("Open Licence: the text of the licence is found at", 700.0),
        (
            "https://www.example.org/en/reference/licence/open-government-licence",
            688.0,
        ),
    ];
    let mut lines = wrapped(&rows[..1], 9.0);
    let mut url = line(rows[1].0, 0.0, 380.0, rows[1].1, 9.0);
    url.first_word = url.rect.width();
    lines.push(url);
    assert_eq!(build(lines).len(), 1);
}

const CJK_LINE: &str = "\u{6d59}\u{6c5f}\u{7701}\u{4eba}\u{6c11}\u{653f}\u{5e9c}\u{5173}\u{4e8e}\u{52a0}\u{5feb}\u{4f9b}\u{7ed9}\u{4fa7}\u{7ed3}\u{6784}\u{6027}";

fn cjk_page(pitch: f64, from: f64) -> Vec<Line> {
    (0..4)
        .map(|at| line(CJK_LINE, 0.0, 300.0, from - pitch * at as f64, 10.0))
        .collect()
}

#[test]
fn lines_of_unspaced_script_set_loosely_join_when_each_fills_its_line() {
    let blocks = build(cjk_page(15.8, 700.0));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn pitches_that_straddle_two_steps_still_teach_the_loose_leading() {
    let lines: Vec<Line> = [700.0, 684.4, 668.5, 652.6]
        .iter()
        .map(|baseline| line(CJK_LINE, 0.0, 300.0, *baseline, 10.0))
        .collect();
    let blocks = build(lines);
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn one_stray_pitch_in_a_third_step_does_not_break_the_teaching() {
    let lines: Vec<Line> = [700.0, 684.4, 668.5, 652.6, 636.0]
        .iter()
        .map(|baseline| line(CJK_LINE, 0.0, 300.0, *baseline, 10.0))
        .collect();
    let blocks = build(lines);
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn one_step_that_holds_the_majority_is_the_limit_beside_a_neighbouring_step() {
    let lines: Vec<Line> = [700.0, 684.4, 668.8, 653.2, 637.6, 621.7, 592.0]
        .iter()
        .map(|baseline| line(CJK_LINE, 0.0, 300.0, *baseline, 10.0))
        .collect();
    let blocks = build(lines);
    assert_eq!(blocks.len(), 2, "{:?}", texts(&blocks));
    assert_eq!(blocks[0].lines.len(), 6);
}

#[test]
fn pitches_spread_over_three_steps_teach_nothing() {
    let lines: Vec<Line> = [700.0, 685.0, 669.5, 653.5, 637.0]
        .iter()
        .map(|baseline| line(CJK_LINE, 0.0, 300.0, *baseline, 10.0))
        .collect();
    let blocks = build(lines);
    assert!(blocks.len() > 1, "{:?}", texts(&blocks));
}

#[test]
fn a_line_that_starts_an_item_does_not_take_a_line_that_starts_left_of_its_marker() {
    let heading = "(\u{4e09}) \u{6709}\u{5173}\u{90e8}\u{95e8}\u{5c31}\u{5904}\u{7406}\u{4e0d}\u{826f}\u{8d37}\u{6b3e}";
    let mut lines = vec![line(heading, 2.0, 288.0, 715.8, 10.0)];
    lines.extend(cjk_page(15.8, 700.0));
    let blocks = build(lines);
    assert_eq!(blocks.len(), 2, "{:?}", texts(&blocks));
    assert_eq!(blocks[0].lines.len(), 1);
}

#[test]
fn a_wrapped_item_loosely_set_keeps_its_lines() {
    let heading = "(\u{4e09}) \u{6709}\u{5173}\u{90e8}\u{95e8}\u{5c31}\u{5904}\u{7406}\u{4e0d}\u{826f}\u{8d37}\u{6b3e}";
    let mut lines = vec![line(heading, 0.0, 298.0, 715.8, 10.0)];
    lines.extend(cjk_page(15.8, 700.0));
    let blocks = build(lines);
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_column_of_short_numbers_on_a_loosely_set_page_stays_apart() {
    let mut lines = page_at_pitch(14.0);
    for at in 0..13 {
        let number = (at + 1).to_string();
        lines.push(line(&number, 400.0, 405.0, 700.0 - 14.0 * at as f64, 9.0));
    }
    let blocks = build(lines);
    assert_eq!(blocks.len(), 14, "{:?}", texts(&blocks));
}

fn spaced(text: &str, x0: f64, x1: f64, baseline: f64) -> Line {
    let mut line = line(text, x0, x1, baseline, 9.0);
    let width = (x1 - x0) / text.chars().count() as f64;
    let mut at = 0.0;
    for word in text.split(' ') {
        let length = word.chars().count() as f64;
        line.words
            .push((x0 + at * width, x0 + (at + length) * width));
        at += length + 1.0;
    }
    line
}

fn set_loosely(ends: &[f64]) -> Vec<Line> {
    ends.iter()
        .enumerate()
        .map(|(at, end)| spaced(BODY[at % 5], 0.0, *end, 700.0 - 14.0 * at as f64))
        .collect()
}

#[test]
fn verse_with_ragged_line_ends_set_loosely_stays_in_lines() {
    let blocks = build(set_loosely(&[
        160.0, 170.0, 180.0, 210.0, 150.0, 260.0, 300.0, 180.0,
    ]));
    assert_eq!(blocks.len(), 8, "{:?}", texts(&blocks));
}

#[test]
fn verse_of_unspaced_script_with_ragged_line_ends_stays_in_lines() {
    let ends = [
        150.0, 170.0, 120.0, 140.0, 210.0, 200.0, 250.0, 240.0, 180.0,
    ];
    let lines: Vec<Line> = ends
        .iter()
        .enumerate()
        .map(|(at, end)| line(CJK_LINE, 0.0, *end, 700.0 - 15.8 * at as f64, 10.0))
        .collect();
    let blocks = build(lines);
    assert_eq!(blocks.len(), ends.len(), "{:?}", texts(&blocks));
}

#[test]
fn justified_prose_set_loosely_joins() {
    let blocks = build(set_loosely(&[300.0; 5]));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn ragged_right_prose_set_loosely_joins() {
    let blocks = build(set_loosely(&[300.0, 295.0, 290.0, 300.0, 292.0, 297.0]));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_page_whose_lines_do_not_agree_on_a_margin_learns_no_loose_pitch() {
    let blocks = build(set_loosely(&[300.0, 200.0, 250.0, 150.0, 280.0]));
    assert_eq!(blocks.len(), 5, "{:?}", texts(&blocks));
}

#[test]
fn finding_the_leading_costs_a_bounded_amount_of_work_per_line() {
    let many = |count: usize| {
        (0..count)
            .map(|at| line(BODY[at % 5], 0.0, 300.0, 100000.0 - 14.0 * at as f64, 9.0))
            .collect::<Vec<_>>()
    };
    let (_, small) = crate::work::measure(|| build(many(500)));
    let (_, large) = crate::work::measure(|| build(many(1000)));
    assert!(large * 100 <= small * 205, "{small} {large}");
}

const LONG_WORDS: [&str; 2] = [
    "internationalization characteristics responsibilities communications",
    "unconstitutional representations extraordinarily professionalism",
];

fn column_of_paragraphs(x0: f64, x1: f64, ends: &[f64]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut baseline = 760.0;
    for (at, end) in ends.iter().enumerate() {
        for end in [x1, x1, *end] {
            lines.push(spaced(LONG_WORDS[at % 2], x0, end, baseline));
            baseline -= 14.0;
        }
        baseline -= 14.0;
    }
    lines
}

#[test]
fn two_columns_of_dense_paragraph_ends_keep_their_paragraphs() {
    let right: Vec<f64> = (1..=18).map(|at| 570.0 - 12.0 * at as f64).collect();
    let mut lines = column_of_paragraphs(40.0, 300.0, &[200.0; 6]);
    lines.extend(column_of_paragraphs(302.0, 570.0, &right));
    let blocks = build(lines);
    assert_eq!(blocks.len(), 6 + 18, "{:?}", texts(&blocks));
}

fn settled_type(lines: &[Line]) -> Type {
    let mut kind = Type::new(&lines[0]);
    lines.iter().for_each(|line| kind.note(line));
    kind.settle();
    kind
}

#[test]
fn a_line_borrows_no_margin_from_a_column_beside_it() {
    let left: Vec<Line> = [150.0, 200.0, 250.0, 280.0]
        .iter()
        .enumerate()
        .map(|(at, end)| line(CJK_LINE, 40.0, *end, 700.0 - 15.8 * at as f64, 10.0))
        .collect();
    let right: Vec<Line> = (0..4)
        .map(|at| line(CJK_LINE, 310.0, 560.0, 700.0 - 15.8 * at as f64, 10.0))
        .collect();
    let kind = settled_type(&[left.clone(), right.clone()].concat());
    assert_eq!(kind.columns.len(), 2);
    assert!(kind.margin(&left[3]).is_none());
    assert_eq!(
        kind.margin(&right[0]).map(|margin| margin.edge),
        Some(560.0)
    );
    assert!(settled_type(&left).margin(&left[3]).is_none());
}

#[test]
fn lines_that_overlap_across_the_page_make_one_column() {
    let lines = [
        line(CJK_LINE, 40.0, 300.0, 700.0, 10.0),
        line(CJK_LINE, 290.0, 560.0, 684.0, 10.0),
    ];
    assert_eq!(settled_type(&lines).columns.len(), 1);
}

#[test]
fn blocks_stacked_in_one_style_chain_and_a_change_of_style_does_not() {
    let above = TextBlock::new(line("one two three", 0.0, 100.0, 700.0, 10.0));
    let below = TextBlock::new(line("four five six", 0.0, 100.0, 686.0, 10.0));
    let far = TextBlock::new(line("four five six", 0.0, 100.0, 600.0, 10.0));
    let beside = TextBlock::new(line("four five six", 200.0, 300.0, 686.0, 10.0));
    let mut bold = line("four five six", 0.0, 100.0, 686.0, 10.0);
    bold.font = Arc::new(FontStyle {
        bold: true,
        ..FontStyle::default()
    });
    assert!(below.stacks_under(&above));
    assert!(!above.stacks_under(&below));
    assert!(!far.stacks_under(&above));
    assert!(!beside.stacks_under(&above));
    assert!(!TextBlock::new(bold).stacks_under(&above));
}

#[test]
fn a_line_ending_in_a_set_apart_cell_does_not_join_the_next_at_loose_pitch() {
    let mut lines = page_at_pitch(14.0);
    lines[2].text = "pack my box with five dozen . . . . \u{25b6}".into();
    let blocks = build(lines);
    assert_eq!(
        blocks
            .iter()
            .map(|block| block.lines.len())
            .collect::<Vec<_>>(),
        vec![3, 2],
        "{:?}",
        texts(&blocks)
    );
}

#[test]
fn a_line_ending_in_a_set_apart_cell_still_joins_the_next_at_usual_pitch() {
    let mut lines = page_at_pitch(11.0);
    lines[2].text = "pack my box with five dozen . . . . \u{25b6}".into();
    assert_eq!(build(lines).len(), 1);
}

fn letter_with_address() -> Vec<Line> {
    let mut lines = vec![
        line("Mr J. Perkins", 0.0, 60.0, 700.0, 10.0),
        line("10 Mill Lane", 0.0, 58.0, 688.0, 10.0),
        line("Bristol", 0.0, 34.0, 676.0, 10.0),
        line("BS1 4QA", 0.0, 36.0, 664.0, 10.0),
    ];
    for (at, text) in BODY.iter().enumerate() {
        lines.push(line(text, 0.0, 300.0, 640.0 - 12.0 * at as f64, 10.0));
    }
    lines
}

#[test]
fn short_lines_above_prose_with_no_break_by_choice_inside_their_block_stay_joined() {
    let blocks = build(letter_with_address());
    assert_eq!(blocks.len(), 3, "{:?}", texts(&blocks));
    assert_eq!(blocks[0].lines.len(), 3);
}

#[test]
fn short_lines_beside_a_column_keep_one_block() {
    let mut lines = letter_with_address();
    for (at, text) in BODY.iter().enumerate() {
        lines.push(line(text, 320.0, 620.0, 702.0 - 12.0 * at as f64, 10.0));
    }
    let blocks = build(lines);
    assert!(blocks.iter().any(|block| block.lines.len() > 1));
}

#[test]
fn lines_that_fill_a_narrow_column_stay_one_paragraph_among_wider_prose() {
    let mut lines = letter_with_address();
    for (at, text) in BODY.iter().enumerate() {
        let x1 = 150.0 + (at % 2) as f64;
        lines.push(line(text, 0.0, x1, 500.0 - 12.0 * at as f64, 10.0));
    }
    let blocks = build(lines);
    assert!(blocks.iter().any(|block| block.lines.len() == BODY.len()));
}

fn prose_at(x1: f64, top: f64, count: usize) -> Vec<Line> {
    (0..count)
        .map(|at| line(BODY[at % BODY.len()], 0.0, x1, top - 12.0 * at as f64, 10.0))
        .collect()
}

#[test]
fn a_right_indented_paragraph_between_wide_ones_stays_whole() {
    let mut lines = prose_at(300.0, 700.0, 4);
    let narrow = [
        ("the quick brown fox", 150.0),
        ("pack my box with five", 141.0),
        ("dozen liquor", 90.0),
    ];
    for (at, (text, x1)) in narrow.into_iter().enumerate() {
        lines.push(line(text, 0.0, x1, 640.0 - 12.0 * at as f64, 10.0));
    }
    lines.extend(prose_at(300.0, 580.0, 4));
    let blocks = build(lines);
    assert_eq!(
        texts(&blocks).iter().map(Vec::len).collect::<Vec<_>>(),
        [4, 3, 4]
    );
}

#[test]
fn two_short_lines_with_no_break_by_choice_stay_joined() {
    let blocks = build(vec![
        line("10 Mill Lane", 0.0, 60.0, 700.0, 10.0),
        line("Bristol BS1", 0.0, 58.0, 688.0, 10.0),
    ]);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn a_list_item_after_a_short_line_is_not_a_break_by_choice() {
    let mut lines = prose_at(300.0, 700.0, 4);
    let items = [
        ("the quick brown fox jumps", 150.0),
        ("over the lazy dog", 90.0),
        ("1. pack my box with five", 144.0),
        ("dozen liquor jugs", 84.0),
    ];
    for (at, (text, x1)) in items.into_iter().enumerate() {
        lines.push(line(text, 0.0, x1, 640.0 - 12.0 * at as f64, 10.0));
    }
    let blocks = build(lines);
    assert_eq!(
        texts(&blocks).iter().map(Vec::len).collect::<Vec<_>>(),
        [4, 2, 2]
    );
}

#[test]
fn a_narrow_wrapped_paragraph_stacked_with_a_wider_line_on_its_edge_stays_whole() {
    let narrow = [
        ("the quick brown fox", 150.0),
        ("pack my box with five", 141.0),
        ("dozen liquor jugs now and then", 149.0),
    ];
    let mut lines: Vec<Line> = narrow
        .into_iter()
        .enumerate()
        .map(|(at, (text, x1))| line(text, 0.0, x1, 700.0 - 12.0 * at as f64, 10.0))
        .collect();
    lines.push(line(BODY[1], 0.0, 300.0, 663.0, 10.0));
    lines.extend(prose_at(400.0, 500.0, 4));
    let blocks = build(lines);
    assert_eq!(
        texts(&blocks).iter().map(Vec::len).collect::<Vec<_>>(),
        [3, 1, 4]
    );
}
