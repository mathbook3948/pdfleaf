use super::*;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const BODY: &str =
    "Plain running text that is long enough to be the body of the page and it goes on.";

fn line(text: &str, size: f64, bold: bool, x0: f64, baseline: f64) -> Line {
    Line {
        text: text.to_string(),
        runs: plain_runs(text),
        rect: Rect {
            x0,
            y0: baseline - 0.2 * size,
            x1: x0 + text.chars().count() as f64 * size * 0.5,
            y1: baseline + 0.8 * size,
        },
        baseline,
        first_word: 0.0,
        size,
        font: Arc::new(FontStyle {
            bold,
            ..FontStyle::default()
        }),
    }
}

fn block_of(lines: Vec<Line>) -> Block {
    let rect = lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap();
    Block::Text(TextBlock { lines, rect })
}

fn at(text: &str, size: f64, bold: bool, baseline: f64) -> Block {
    block_of(vec![line(text, size, bold, 50.0, baseline)])
}

fn body_at(baseline: f64) -> Block {
    at(BODY, 10.0, false, baseline)
}

fn page_of(extra: Vec<Block>) -> Vec<Block> {
    let mut blocks: Vec<Block> = (0..6).map(|n| body_at(700.0 - 200.0 * n as f64)).collect();
    blocks.extend(extra);
    blocks
}

fn levels_of(pages: Vec<Vec<Block>>) -> Vec<Vec<Option<usize>>> {
    let mut pages = pages;
    let model = HeadingModel::build(&mut pages);
    pages
        .iter()
        .enumerate()
        .map(|(index, blocks)| model.levels(index, blocks))
        .collect()
}

fn level_of_last(pages: Vec<Vec<Block>>) -> Option<usize> {
    levels_of(pages)
        .last()
        .and_then(|page| page.last().copied())
        .flatten()
}

#[test]
fn the_body_size_is_the_size_with_the_most_characters() {
    let blocks = vec![
        at("Title", 20.0, false, 700.0),
        body_at(600.0),
        body_at(500.0),
    ];
    assert_eq!(Mass::of(&blocks).body(), 10.0);
}

#[test]
fn a_slightly_larger_size_with_nearly_as_many_characters_joins_the_body() {
    let blocks = vec![
        at(&"a".repeat(300), 8.0, false, 700.0),
        at(&"b".repeat(250), 9.0, false, 600.0),
    ];
    assert_eq!(Mass::of(&blocks).body(), 9.0);
}

#[test]
fn a_much_larger_size_with_many_characters_stays_a_heading_size() {
    let blocks = vec![
        at(&"a".repeat(300), 9.0, false, 700.0),
        at(&"b".repeat(250), 14.0, false, 600.0),
    ];
    assert_eq!(Mass::of(&blocks).body(), 9.0);
}

#[test]
fn a_larger_block_is_a_heading() {
    let levels = levels_of(vec![page_of(vec![at("Findings", 14.0, false, 80.0)])]);
    assert_eq!(levels[0].last(), Some(&Some(1)));
}

#[test]
fn heading_levels_are_shared_by_every_page_of_the_document() {
    let first = page_of(vec![
        at("Report", 20.0, false, 90.0),
        at("Chapter", 16.0, false, 60.0),
    ]);
    let second = page_of(vec![at("Another chapter", 16.0, false, 80.0)]);
    let levels = levels_of(vec![first, second]);
    assert_eq!(levels[0][6..], [Some(1), Some(2)]);
    assert_eq!(levels[1].last(), Some(&Some(2)));
}

#[test]
fn sizes_within_a_twentieth_of_each_other_share_a_level() {
    let page = page_of(vec![
        at("First", 14.0, false, 90.0),
        at("Second", 14.5, false, 60.0),
        at("Third", 12.0, false, 30.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [Some(1), Some(1), Some(2)]);
}

#[test]
fn a_sparse_page_takes_the_body_size_most_full_pages_share() {
    let full = |n: f64| page_of(vec![at("Heading", 14.0, false, 90.0 + n)]);
    let sparse = vec![
        at("Notes", 14.0, false, 600.0),
        at("Short line", 10.0, false, 500.0),
    ];
    let levels = levels_of(vec![full(0.0), full(1.0), sparse]);
    assert_eq!(levels[2], [Some(1), None]);
}

#[test]
fn a_bold_block_at_the_body_size_ranks_below_every_larger_size() {
    let page = page_of(vec![
        at("Chapter", 14.0, false, 90.0),
        at("Section", 10.0, true, 60.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [Some(1), Some(2)]);
}

#[test]
fn the_depth_of_a_section_number_ranks_headings_of_one_style() {
    let page = page_of(vec![
        at("1 Introduction", 10.0, true, 120.0),
        at("2.1 Sampling Design", 10.0, true, 90.0),
        at("2.1.1 Site Selection", 10.0, true, 60.0),
        at("Abstract", 10.0, true, 30.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [Some(1), Some(2), Some(3), Some(1)]);
}

#[test]
fn a_section_number_set_apart_joins_its_title() {
    let number = block_of(vec![line("2.1", 10.0, true, 50.0, 90.0)]);
    let title = block_of(vec![line("Sampling Design", 10.0, true, 100.0, 90.0)]);
    let mut pages = vec![page_of(vec![number, title])];
    let model = HeadingModel::build(&mut pages);
    let blocks = &pages[0];
    assert_eq!(blocks.len(), 7);
    let joined = blocks[6].as_text().unwrap();
    assert_eq!(text_of(joined), "2.1 Sampling Design");
    assert_eq!(model.levels(0, blocks).last(), Some(&Some(1)));
}

#[test]
fn a_number_beside_text_that_is_no_heading_stays_apart() {
    let number = block_of(vec![line("12", 10.0, false, 50.0, 90.0)]);
    let text = block_of(vec![line("apples and pears", 10.0, false, 100.0, 90.0)]);
    let mut pages = vec![page_of(vec![number, text])];
    HeadingModel::build(&mut pages);
    assert_eq!(pages[0].len(), 8);
}

#[test]
fn a_roman_numeral_with_a_dot_is_a_section_number() {
    let number = block_of(vec![line("III.", 12.0, false, 50.0, 90.0)]);
    let title = block_of(vec![line(
        "Regulatory cholesterol",
        12.0,
        false,
        100.0,
        90.0,
    )]);
    let mut pages = vec![page_of(vec![number, title])];
    HeadingModel::build(&mut pages);
    assert_eq!(pages[0].len(), 7);
}

#[test]
fn a_figure_or_table_caption_is_not_a_heading() {
    for caption in [
        "Figure 4.5. Breakdown of fuel",
        "TABLE 22: COMMERCIAL LAWS",
        "Fig. 3 Layout",
    ] {
        let level = level_of_last(vec![page_of(vec![at(caption, 14.0, true, 80.0)])]);
        assert_eq!(level, None, "{caption}");
    }
}

#[test]
fn a_number_or_a_single_letter_is_not_a_heading() {
    for text in ["74", "34,3%", "T", "a b"] {
        let level = level_of_last(vec![page_of(vec![at(text, 20.0, true, 80.0)])]);
        assert_eq!(level, None, "{text}");
    }
}

#[test]
fn a_line_that_starts_with_a_bullet_is_not_a_heading() {
    let level = level_of_last(vec![page_of(vec![at(
        "- Compare the sizes",
        14.0,
        false,
        80.0,
    )])]);
    assert_eq!(level, None);
}

#[test]
fn a_much_larger_single_sentence_is_a_heading_even_with_its_full_stop() {
    let page = |text: &str, size: f64| vec![page_of(vec![at(text, size, false, 80.0)])];
    assert_eq!(
        level_of_last(page("Earth and Moon, Drawn to Scale.", 16.0)),
        Some(1)
    );
    assert_eq!(
        level_of_last(page("Earth and Moon, Drawn to Scale.", 11.5)),
        None
    );
    assert_eq!(
        level_of_last(page("It ended. Then it began again.", 16.0)),
        None
    );
}

#[test]
fn a_section_label_before_a_full_stop_does_not_end_the_sentence() {
    let text = "Activity 4. Determining CEC by replacing adsorbed cations.";
    assert_eq!(
        level_of_last(vec![page_of(vec![at(text, 16.0, true, 80.0)])]),
        Some(1)
    );
}

#[test]
fn bold_lines_set_one_under_another_are_a_paragraph() {
    let page = page_of(vec![
        at("There were instances when", 10.0, true, 90.0),
        at("women were humiliated in", 10.0, true, 78.0),
        at("public and on social media", 10.0, true, 66.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [None, None, None]);
}

#[test]
fn bold_cells_in_one_row_are_not_headings() {
    let row = |text: &str, x: f64| block_of(vec![line(text, 10.0, true, x, 90.0)]);
    let page = page_of(vec![
        row("Region", 50.0),
        row("Units", 200.0),
        row("Share", 350.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [None, None, None]);
}

#[test]
fn two_bold_lines_that_wrap_together_are_one_heading() {
    let block = block_of(vec![
        line(
            "9.5. Adapting to the New Normal: Changing",
            10.0,
            true,
            50.0,
            90.0,
        ),
        line("Business Models", 10.0, true, 50.0, 78.0),
    ]);
    assert_eq!(level_of_last(vec![page_of(vec![block])]), Some(1));
}

#[test]
fn levels_stop_at_the_sixth() {
    let sizes = [30.0, 27.0, 24.0, 21.0, 18.0, 15.0, 12.0];
    let extra = sizes
        .iter()
        .enumerate()
        .map(|(n, size)| at("Heading", *size, false, 100.0 - 10.0 * n as f64))
        .collect();
    let levels = levels_of(vec![page_of(extra)]);
    let last: Vec<usize> = levels[0][6..].iter().map(|level| level.unwrap()).collect();
    assert_eq!(last, [1, 2, 3, 4, 5, 6, 6]);
}

#[test]
fn work_grows_in_step_with_the_blocks_of_a_page() {
    let measure = |count: usize| {
        let blocks: Vec<Block> = (0..count)
            .map(|n| at("Heading", 14.0, n % 2 == 0, 10_000.0 - 12.0 * n as f64))
            .collect();
        work::measure(|| {
            let mut pages = vec![blocks.clone()];
            let model = HeadingModel::build(&mut pages);
            model.levels(0, &pages[0]);
        })
        .1
    };
    let small = measure(500);
    let large = measure(2_000);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}
