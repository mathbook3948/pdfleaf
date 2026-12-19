use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x0: f64, x1: f64, baseline: f64, size: f64) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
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
        splits_word: false,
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
fn prose_set_far_apart_that_runs_on_from_line_to_line_joins_into_one_paragraph() {
    assert_eq!(build(page_at_pitch(26.0)).len(), 1);
}

#[test]
fn lines_set_far_apart_that_do_not_run_on_stay_apart() {
    let rows: Vec<(String, f64)> = BODY
        .iter()
        .enumerate()
        .map(|(at, text)| (format!("{text}."), 700.0 - 26.0 * at as f64))
        .collect();
    let rows: Vec<(&str, f64)> = rows.iter().map(|(text, y)| (text.as_str(), *y)).collect();
    assert_eq!(build(wrapped(&rows, 9.0)).len(), BODY.len());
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

fn hanging_item(pitch: f64) -> Vec<Line> {
    let mut lines = vec![
        line(
            "• What the sources suggest about the level of",
            85.0,
            293.0,
            420.0,
            9.0,
        ),
        line(
            "research. Do sources like Wikipedia and Pinterest",
            97.0,
            307.0,
            420.0 - pitch,
            9.0,
        ),
        line(
            "indicate a deep engagement with the topic? What",
            97.0,
            307.0,
            406.25 - pitch,
            9.0,
        ),
    ];
    lines[0].words = vec![(85.0, 90.0), (97.0, 120.0)];
    for (at, text) in BODY.iter().enumerate() {
        lines.push(line(text, 97.0, 307.0, 200.0 - 14.0 * at as f64, 9.0));
    }
    lines
}

fn first_block(blocks: &[TextBlock]) -> Vec<&str> {
    texts(blocks).swap_remove(0)
}

#[test]
fn a_line_hanging_under_a_marker_line_continues_the_item_at_a_loose_pitch() {
    let blocks = build(hanging_item(15.0));
    assert_eq!(first_block(&blocks).len(), 3, "{:?}", texts(&blocks));
}

#[test]
fn a_line_hanging_under_a_marker_line_still_breaks_beyond_any_leading() {
    let blocks = build(hanging_item(26.0));
    assert_eq!(first_block(&blocks).len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_flush_line_below_a_marker_line_at_a_loose_pitch_stays_apart() {
    let mut lines = hanging_item(15.0);
    lines[1].rect.x0 = 85.0;
    let blocks = build(lines);
    assert_eq!(first_block(&blocks).len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_line_hanging_short_of_the_item_text_stays_apart() {
    let mut lines = hanging_item(15.0);
    lines[1].rect.x0 = 90.0;
    let blocks = build(lines);
    assert_eq!(first_block(&blocks).len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_line_hanging_under_a_marker_with_unknown_word_positions_stays_apart() {
    let mut lines = hanging_item(15.0);
    lines[0].words.clear();
    let blocks = build(lines);
    assert_eq!(first_block(&blocks).len(), 1, "{:?}", texts(&blocks));
}

const WRAPPED: &str = "alpha bravo charlie delta echo foxtrot golf";

fn header(x1: f64) -> Line {
    let mut header = line("MOHAVE COLLEGE BIO181", 72.0, x1, 100.0, 10.0);
    header.words = vec![(72.0, 120.0), (124.0, 180.0), (x1 - 40.0, x1)];
    header
}

fn header_block(lines: Vec<Line>) -> TextBlock {
    build(lines)
        .into_iter()
        .find(|block| block.lines[0].text.starts_with("MOHAVE"))
        .unwrap()
}

#[test]
fn a_set_apart_part_inside_the_band_of_full_lines_is_at_the_margin() {
    let mut lines = vec![header(535.3)];
    for (at, x1) in [540.7, 538.0, 540.7, 534.0, 540.7, 300.0]
        .into_iter()
        .enumerate()
    {
        lines.push(line(WRAPPED, 72.0, x1, 700.0 - 12.0 * at as f64, 10.0));
    }
    let block = header_block(lines);
    let margin = block.right_margin.unwrap();
    assert_eq!(margin.edge, 540.7);
    assert_eq!(margin.band, Some(534.0));
    assert!(535.3 < margin.edge - SAME_EDGE * 10.0);
    assert!(block.closes_with_part_at_margin());
}

#[test]
fn a_set_apart_part_short_of_the_band_of_full_lines_is_not_at_the_margin() {
    let mut lines = vec![header(520.0)];
    for (at, x1) in [540.7, 538.0, 540.7, 534.0, 540.7, 300.0]
        .into_iter()
        .enumerate()
    {
        lines.push(line(WRAPPED, 72.0, x1, 700.0 - 12.0 * at as f64, 10.0));
    }
    assert!(!header_block(lines).closes_with_part_at_margin());
}

#[test]
fn with_no_full_line_known_a_set_apart_part_is_never_at_the_margin() {
    let mut lines = vec![header(300.0)];
    for at in 0..3 {
        lines.push(line(
            WRAPPED,
            112.0 + 40.0 * at as f64,
            300.0,
            700.0 - 12.0 * at as f64,
            10.0,
        ));
    }
    let block = header_block(lines);
    let margin = block.right_margin.unwrap();
    assert_eq!(margin.edge, 300.0);
    assert_eq!(margin.band, None);
    assert!(!block.closes_with_part_at_margin());
}

fn double_spaced(lines: &[&str], top: f64) -> Vec<Line> {
    lines
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let x1 = if at + 1 == lines.len() { 120.0 } else { 300.0 };
            line(text, 0.0, x1, top - 24.0 * at as f64, 10.0)
        })
        .collect()
}

#[test]
fn a_double_spaced_paragraph_whose_lines_run_on_in_lower_case_stays_one_block() {
    let blocks = build(double_spaced(
        &[
            "the greengrocer displays a sign in his shop window,",
            "and for the writer the action undertaken without",
            "much thought gives insight into the rela-",
            "tionship of people to their surroundings and",
            "the essence of ideology itself.",
        ],
        500.0,
    ));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn double_spaced_labels_that_do_not_run_on_stay_apart() {
    let blocks = build(double_spaced(
        &[
            "crosshatch pattern drawn over the whole box:",
            "north east lines pattern over the whole box:",
            "north west lines pattern over the whole box:",
            "grid pattern drawn over the whole of the box:",
            "dots pattern drawn over the whole of the box:",
        ],
        500.0,
    ));
    assert_eq!(blocks.len(), 5, "{:?}", texts(&blocks));
}

#[test]
fn double_spaced_lines_that_start_in_capitals_stay_apart() {
    let blocks = build(double_spaced(
        &[
            "Shipping remains the only documented pathway and",
            "Manila Bay holds the first recorded cohort and",
            "Lingayen Gulf and Aparri follow in the record and",
            "Batangas Port is the last of the ports named and",
            "Singapore reported it later.",
        ],
        500.0,
    ));
    assert_eq!(blocks.len(), 5, "{:?}", texts(&blocks));
}

#[test]
fn a_double_spaced_hangul_paragraph_stays_one_block() {
    let blocks = build(double_spaced(
        &[
            "\u{c774} \u{bcf4}\u{ace0}\u{c11c}\u{b294} \u{c62c}\u{d574} \u{c0ac}\u{c5c5}\u{c758} \u{c9c4}\u{d589} \u{c0c1}\u{d669}\u{acfc}",
            "\u{c55e}\u{c73c}\u{b85c}\u{c758} \u{acc4}\u{d68d}\u{c744} \u{b2f4}\u{c544} \u{c815}\u{b9ac}\u{d55c} \u{ac83}\u{c73c}\u{b85c}",
            "\u{c608}\u{c0b0}\u{acfc} \u{c77c}\u{c815}\u{c744} \u{d568}\u{aed8} \u{b2e4}\u{b8e8}\u{ace0} \u{c788}\u{c73c}\u{ba70}",
            "\u{b2f4}\u{b2f9} \u{bd80}\u{c11c}\u{c758} \u{c758}\u{acac}\u{c744} \u{bc18}\u{c601}\u{d558}\u{c5ec} \u{c791}\u{c131}\u{d558}\u{c600}\u{b2e4}.",
        ],
        500.0,
    ));
    assert_eq!(blocks.len(), 1, "{:?}", texts(&blocks));
}

#[test]
fn a_short_single_spaced_quote_keeps_the_double_spaced_body_together() {
    let mut lines = double_spaced(
        &[
            "the greengrocer displays a sign in his shop window,",
            "and for the writer the action undertaken without",
            "much thought gives insight into the rela-",
            "tionship of people to their surroundings and",
            "the essence of ideology itself.",
        ],
        500.0,
    );
    lines.push(line(
        "the sign helps the greengrocer conceal",
        30.0,
        270.0,
        360.0,
        10.0,
    ));
    lines.push(line(
        "from himself the low foundations of",
        30.0,
        270.0,
        348.0,
        10.0,
    ));
    lines.push(line("his obedience.", 30.0, 120.0, 336.0, 10.0));
    let blocks = build(lines);
    assert_eq!(blocks[0].lines.len(), 5, "{:?}", texts(&blocks));
}

#[test]
fn lower_case_lines_set_further_apart_than_triple_spacing_stay_apart() {
    let blocks = build(
        [
            "first entry of a wide form with",
            "second entry of a wide form with",
            "third entry of a wide form with",
            "fourth entry of a wide form with",
            "fifth entry of a wide form with",
        ]
        .iter()
        .enumerate()
        .map(|(at, text)| line(text, 0.0, 300.0, 500.0 - 50.0 * at as f64, 10.0))
        .collect(),
    );
    assert_eq!(blocks.len(), 5, "{:?}", texts(&blocks));
}

fn set_at(rows: &[(&str, f64)], pitch: f64) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(at, (text, x0))| {
            let width = text.chars().count() as f64 * 4.5;
            line(text, *x0, x0 + width, 700.0 - pitch * at as f64, 9.0)
        })
        .collect()
}

const PITCH: f64 = 14.0;

#[test]
fn paragraphs_that_open_indented_and_run_on_flush_keep_their_lines_at_a_loose_pitch() {
    let rows = [
        (
            "This paragraph opens with an indent and carries on across",
            90.0,
        ),
        (
            "several lines that start at the margin the way book text",
            72.0,
        ),
        (
            "usually does when the leading is loose and airy enough.",
            72.0,
        ),
        (
            "A second paragraph opens indented as well and it also",
            90.0,
        ),
        ("runs on across two lines at the margin of the page.", 72.0),
    ];
    let blocks = build(set_at(&rows, PITCH));
    assert_eq!(
        texts(&blocks),
        vec![
            vec![rows[0].0, rows[1].0, rows[2].0],
            vec![rows[3].0, rows[4].0]
        ],
    );
}

#[test]
fn entries_that_open_flush_and_hang_indented_keep_apart_at_a_loose_pitch() {
    let entries = [
        (
            "Smith, J. and Brown, K. A study of tides along the northern",
            72.0,
        ),
        (
            "coast with notes on the harbour walls. Journal of Coasts 12.",
            90.0,
        ),
        (
            "Jones, P. Notes on wind and wave over a long winter season",
            72.0,
        ),
        ("in the south. Sea Review 4, pages 10 to 20.", 90.0),
    ];
    let mut lines = set_at(&entries, PITCH);
    lines.extend(BODY.iter().enumerate().map(|(at, text)| {
        line(
            text,
            72.0,
            72.0 + text.len() as f64 * 4.5,
            500.0 - PITCH * at as f64,
            9.0,
        )
    }));
    lines.extend(BODY.iter().enumerate().map(|(at, text)| {
        line(
            text,
            72.0,
            72.0 + text.len() as f64 * 4.5,
            800.0 - PITCH * at as f64,
            9.0,
        )
    }));
    let blocks = build(lines);
    let found: Vec<Vec<&str>> = texts(&blocks)
        .into_iter()
        .filter(|b| b[0].len() > 50)
        .collect();
    assert_eq!(
        found,
        vec![
            vec![entries[0].0, entries[1].0],
            vec![entries[2].0, entries[3].0]
        ],
    );
}

#[test]
fn a_question_above_indented_options_keeps_its_own_line_at_a_loose_pitch() {
    let rows = [
        (
            "How often do you read the news and the weekly reviews?",
            72.0,
        ),
        (
            "( ) Yes, every day of the week or on most of the days",
            90.0,
        ),
        ("( ) Most days", 90.0),
        ("( ) Some days", 90.0),
        ("( ) Rarely or never", 90.0),
    ];
    let blocks = build(set_at(&rows, PITCH));
    assert_eq!(texts(&blocks)[0], vec![rows[0].0]);
}

#[test]
fn a_flush_line_above_indented_lines_that_does_not_repeat_the_shape_stays_apart() {
    let rows = [
        (
            "How often do you read the news and the weekly reviews?",
            72.0,
        ),
        ("Yes, every day of the week or on most of the days we", 90.0),
        (
            "do read it from the first page to the last page of it",
            90.0,
        ),
    ];
    let blocks = build(set_at(&rows, PITCH));
    assert_eq!(texts(&blocks)[0], vec![rows[0].0]);
}

fn paragraph(rows: &[(&str, f64)], size: f64) -> TextBlock {
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .map(|(at, (text, x0))| line(text, *x0, 100.0, 300.0 - 12.0 * at as f64, size))
        .collect();
    let rect = lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap();
    TextBlock {
        code: false,
        lines,
        rect,
        tilted: false,
        direction: Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
        entry: None,
        right_margin: None,
        captions: false,
    }
}

fn foot_of(last: &str) -> Foot {
    paragraph(
        &[("one two three", 0.0), ("four five six", 0.0), (last, 0.0)],
        10.0,
    )
    .foot()
    .unwrap()
}

fn lead_of(first: &str, first_x0: f64, size: f64) -> Lead {
    paragraph(
        &[
            (first, first_x0),
            ("ten eleven twelve", 0.0),
            ("last one", 0.0),
        ],
        size,
    )
    .lead()
    .unwrap()
}

#[test]
fn a_full_last_line_goes_on_in_a_full_first_line_that_starts_flush() {
    assert!(foot_of("seven eight nine").goes_into(&lead_of("and ten eleven", 0.0, 10.0)));
}

#[test]
fn a_first_line_indented_past_the_line_under_it_opens_a_new_paragraph() {
    let foot = foot_of("seven eight nine");
    assert!(!foot.goes_into(&lead_of("and ten eleven", 15.0, 10.0)));
    assert!(foot.goes_into(&lead_of("and ten eleven", 0.5, 10.0)));
}

fn shifted(mut block: TextBlock, by: f64) -> TextBlock {
    block.rect.x0 += by;
    block.rect.x1 += by;
    for line in &mut block.lines {
        line.rect.x0 += by;
        line.rect.x1 += by;
        for word in &mut line.words {
            word.0 += by;
            word.1 += by;
        }
    }
    block
}

#[test]
fn a_last_line_of_a_right_column_goes_on_in_a_left_column() {
    let foot = shifted(
        paragraph(
            &[
                ("one two three", 0.0),
                ("four five six", 0.0),
                ("seven eight nine", 0.0),
            ],
            10.0,
        ),
        300.0,
    )
    .foot()
    .unwrap();
    assert!(foot.goes_into(&lead_of("and ten eleven", 0.0, 10.0)));
    assert!(!foot.goes_into(&lead_of("and ten eleven", 15.0, 10.0)));
}

#[test]
fn a_last_line_is_measured_from_the_left_edge_of_its_own_column() {
    let block = shifted(
        paragraph(
            &[
                ("one two three", 0.0),
                ("four five six", 0.0),
                ("seven eight nine", 30.0),
            ],
            10.0,
        ),
        300.0,
    );
    let lead = shifted(
        paragraph(
            &[
                ("and ten eleven", 0.0),
                ("ten eleven twelve", 0.0),
                ("last one", 0.0),
            ],
            10.0,
        ),
        320.0,
    )
    .lead()
    .unwrap();
    assert!(!block.foot().unwrap().goes_into(&lead));
}

#[test]
fn a_last_line_that_ends_a_sentence_is_not_gone_on_from() {
    assert!(!foot_of("seven eight nine.").goes_into(&lead_of("and ten eleven", 0.0, 10.0)));
    assert!(!foot_of("seven eight nine;").goes_into(&lead_of("and ten eleven", 0.0, 10.0)));
}

fn seat() -> Seat {
    Seat {
        kind: crate::list::Kind::Bullet,
        x: 0.0,
        size: 10.0,
        style: (false, false),
    }
}

fn short_lead_of(first: &str, first_x0: f64, lines: usize) -> Lead {
    let rows = [(first, first_x0), ("two", first_x0), ("three", first_x0)];
    let mut block = paragraph(&rows[..lines], 10.0);
    for line in &mut block.lines {
        line.rect.x1 = first_x0 + 20.0;
        line.first_word = 10.0;
    }
    block.lead().unwrap()
}

fn item_lead_of(first: &str, first_x0: f64) -> Lead {
    let rows = [
        (first, first_x0),
        ("ten eleven twelve", first_x0),
        ("last", first_x0),
    ];
    paragraph(&rows, 10.0).lead().unwrap()
}

#[test]
fn a_short_lead_at_the_text_of_an_item_goes_on_only_before_a_sibling_item() {
    let foot = foot_of("seven eight nine");
    for lines in 1..=3 {
        let lead = short_lead_of("and ten", 30.0, lines);
        assert!(!foot.goes_on_item(&seat(), 30.0, &lead), "{lines}");
        let sibling = Seat { x: 0.5, ..seat() };
        assert!(
            foot.goes_on_item(&seat(), 30.0, &lead.followed_by(sibling)),
            "{lines}"
        );
    }
}

#[test]
fn an_item_of_another_kind_style_size_or_place_is_no_sibling() {
    let foot = foot_of("seven eight nine");
    let lead = short_lead_of("and ten", 30.0, 2);
    let numbered = crate::list::Marker::parse("3. x").unwrap().kind();
    let others = [
        Seat {
            kind: numbered,
            ..seat()
        },
        Seat {
            style: (true, false),
            ..seat()
        },
        Seat {
            size: 14.0,
            ..seat()
        },
        Seat { x: 30.0, ..seat() },
    ];
    for other in others {
        assert!(
            !foot.goes_on_item(&seat(), 30.0, &lead.followed_by(other)),
            "{other:?}"
        );
    }
}

#[test]
fn the_number_after_the_item_is_its_sibling() {
    let foot = foot_of("seven eight nine");
    let lead = short_lead_of("and ten", 30.0, 1);
    let kind = |text: &str| crate::list::Marker::parse(text).unwrap().kind();
    let open = Seat {
        kind: kind("3. x"),
        ..seat()
    };
    let next = |text: &str| Seat {
        kind: kind(text),
        ..seat()
    };
    assert!(foot.goes_on_item(&open, 30.0, &lead.followed_by(next("4. y"))));
    assert!(!foot.goes_on_item(&open, 30.0, &lead.followed_by(next("7. y"))));
    assert!(!foot.goes_on_item(&open, 30.0, &lead.followed_by(next("4) y"))));
}

#[test]
fn a_full_lead_at_the_text_of_an_item_goes_on_without_a_sibling() {
    let foot = foot_of("seven eight nine");
    assert!(foot.goes_on_item(&seat(), 30.0, &item_lead_of("and ten eleven", 30.0)));
    assert!(foot.goes_on_item(&seat(), 30.0, &item_lead_of("and ten eleven", 30.5)));
}

#[test]
fn a_lead_flush_with_the_marker_of_an_item_is_not_its_continuation() {
    let foot = foot_of("seven eight nine");
    let sibling = seat();
    assert!(!foot.goes_on_item(&seat(), 30.0, &lead_of("and ten eleven", 0.0, 10.0)));
    assert!(!foot.goes_on_item(&seat(), 30.0, &lead_of("and ten eleven", 45.0, 10.0)));
    let flush = lead_of("and ten eleven", 0.0, 10.0).followed_by(sibling);
    assert!(!foot.goes_on_item(&seat(), 30.0, &flush));
}

#[test]
fn an_item_that_ends_a_sentence_is_not_gone_on_from() {
    let lead = lead_of("and ten eleven", 30.0, 10.0);
    assert!(!foot_of("seven eight nine.").goes_on_item(&seat(), 30.0, &lead));
    assert!(!foot_of("seven eight nine;").goes_on_item(&seat(), 30.0, &lead));
}

#[test]
fn a_lead_of_another_size_or_style_is_not_a_continuation() {
    let foot = foot_of("seven eight nine");
    assert!(!foot.goes_into(&lead_of("and ten eleven", 0.0, 14.0)));
    let mut bold = paragraph(&[("and ten eleven", 0.0), ("ten eleven twelve", 0.0)], 10.0);
    for line in &mut bold.lines {
        line.font = Arc::new(FontStyle {
            bold: true,
            ..FontStyle::default()
        });
    }
    assert!(!foot.goes_into(&bold.lead().unwrap()));
}

#[test]
fn a_block_that_wraps_against_its_edge_fewer_than_twice_has_no_foot() {
    let mut short = paragraph(
        &[("one two three", 0.0), ("four", 0.0), ("five", 0.0)],
        10.0,
    );
    short.lines[1].rect.x1 = 30.0;
    short.lines[2].rect.x1 = 30.0;
    short.lines[2].first_word = 10.0;
    assert!(short.foot().is_none());
    assert!(
        paragraph(&[("only", 0.0)], 10.0)
            .lead()
            .is_some_and(|lead| lead.second.is_none())
    );
}

#[test]
fn a_hyphen_at_the_end_of_the_foot_drops_when_the_lead_starts_in_lower_case() {
    let lead = lead_of("ght and ten", 0.0, 10.0);
    assert_eq!(foot_of("seven ei-").joint(&lead), Joint::Hyphen);
    assert_eq!(foot_of("seven eight").joint(&lead), Joint::Space);
    assert_eq!(
        foot_of("seven 10-").joint(&lead_of("12 and ten", 0.0, 10.0)),
        Joint::Tight
    );
}

fn spaced_paragraphs(paragraphs: &[&[(&str, f64)]], size: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut baseline = 700.0;
    for paragraph in paragraphs {
        for (text, x1) in *paragraph {
            lines.push(line(text, 0.0, *x1, baseline, size));
            baseline -= 2.0 * size;
        }
        baseline -= size;
    }
    lines
}

#[test]
fn two_line_paragraphs_on_a_short_double_spaced_page_keep_their_lines() {
    let blocks = build(spaced_paragraphs(
        &[
            &[(BODY[0], 300.0), ("and ends here.", 90.0)],
            &[(BODY[1], 300.0), ("and ends there.", 95.0)],
            &[("One more line.", 90.0)],
        ],
        12.0,
    ));
    assert_eq!(texts(&blocks).len(), 3, "{:?}", texts(&blocks));
    assert_eq!(blocks[0].lines.len(), 2);
    assert_eq!(blocks[1].lines.len(), 2);
}

#[test]
fn a_short_label_over_a_longer_line_on_a_double_spaced_page_stays_apart() {
    let blocks = build(spaced_paragraphs(
        &[&[("Link", 20.0), ("mozilla", 60.0)], &[("Text", 20.0)]],
        12.0,
    ));
    assert_eq!(texts(&blocks).len(), 3, "{:?}", texts(&blocks));
}

#[test]
fn double_spaced_lines_stay_apart_where_lines_that_do_not_run_on_share_their_pitch() {
    let blocks = build(spaced_paragraphs(
        &[
            &[
                (BODY[0], 300.0),
                ("and ends here.", 90.0),
                ("Then a line.", 90.0),
            ],
            &[(BODY[1], 300.0), ("and ends there.", 95.0)],
        ],
        12.0,
    ));
    assert_eq!(texts(&blocks).len(), 5, "{:?}", texts(&blocks));
}
