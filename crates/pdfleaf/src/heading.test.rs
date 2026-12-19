use super::*;
use crate::layout::Line;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::Style;
use crate::layout::uniform_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const BODY: &str =
    "Plain running text that is long enough to be the body of the page and it goes on.";

fn line(text: &str, size: f64, bold: bool, x0: f64, baseline: f64) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.to_string(),
        runs: uniform_runs(text, bold),
        rect: Rect {
            x0,
            y0: baseline - 0.2 * size,
            x1: x0 + text.chars().count() as f64 * size * 0.5,
            y1: baseline + 0.8 * size,
        },
        baseline,
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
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

fn model_of(pages: &mut [Vec<Block>]) -> HeadingModel {
    let mut survey = Survey::new(pages.len());
    for (index, blocks) in pages.iter_mut().enumerate() {
        survey.add(index, blocks);
    }
    let kept = pages.to_vec();
    survey.finish(|index| kept.get(index).cloned())
}

fn levels_in(model: &HeadingModel, index: usize, blocks: &[Block]) -> Vec<Option<usize>> {
    model.levels(&analyze(blocks, model.body_of(index)))
}

fn levels_of(pages: Vec<Vec<Block>>) -> Vec<Vec<Option<usize>>> {
    let mut pages = pages;
    let model = model_of(&mut pages);
    pages
        .iter()
        .enumerate()
        .map(|(index, blocks)| levels_in(&model, index, blocks))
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
    let model = model_of(&mut pages);
    let blocks = &pages[0];
    assert_eq!(blocks.len(), 7);
    let joined = blocks[6].as_text().unwrap();
    assert_eq!(text_of(joined), "2.1 Sampling Design");
    assert_eq!(levels_in(&model, 0, blocks).last(), Some(&Some(1)));
}

#[test]
fn a_number_beside_text_that_is_no_heading_stays_apart() {
    let number = block_of(vec![line("12", 10.0, false, 50.0, 90.0)]);
    let text = block_of(vec![line("apples and pears", 10.0, false, 100.0, 90.0)]);
    let mut pages = vec![page_of(vec![number, text])];
    model_of(&mut pages);
    assert_eq!(pages[0].len(), 8);
}

#[test]
fn a_section_number_set_above_its_title_joins_it() {
    let number = block_of(vec![line("III.", 36.0, false, 99.6, 716.0)]);
    let title = block_of(vec![
        line("Regulatory", 33.0, false, 99.0, 674.0),
        line("cholesterol", 33.0, false, 99.0, 632.0),
    ]);
    let mut pages = vec![page_of(vec![number, title])];
    model_of(&mut pages);
    let blocks = &pages[0];
    assert_eq!(blocks.len(), 7);
    assert_eq!(
        text_of(blocks[6].as_text().unwrap()),
        "III. Regulatory cholesterol"
    );
}

#[test]
fn a_section_number_centred_over_its_title_joins_it() {
    let number = block_of(vec![line("2", 20.0, true, 145.0, 300.0)]);
    let title = block_of(vec![line("Methods", 20.0, true, 115.0, 270.0)]);
    let mut pages = vec![page_of(vec![number, title])];
    model_of(&mut pages);
    assert_eq!(text_of(pages[0][6].as_text().unwrap()), "2 Methods");
}

#[test]
fn a_section_number_far_above_or_off_its_title_stays_apart() {
    let far = block_of(vec![line("III.", 36.0, false, 99.0, 716.0)]);
    let low = block_of(vec![line("Regulatory", 33.0, false, 99.0, 600.0)]);
    let mut pages = vec![page_of(vec![far, low])];
    model_of(&mut pages);
    assert_eq!(pages[0].len(), 8);
    let off = block_of(vec![line("III.", 36.0, false, 300.0, 716.0)]);
    let title = block_of(vec![line("Regulatory", 33.0, false, 99.0, 674.0)]);
    let mut pages = vec![page_of(vec![off, title])];
    model_of(&mut pages);
    assert_eq!(pages[0].len(), 8);
}

#[test]
fn a_large_chapter_number_over_its_title_joins_it() {
    let number = block_of(vec![line("4", 40.0, true, 50.0, 300.0)]);
    let title = block_of(vec![line("Basis Fields", 20.0, true, 50.0, 268.0)]);
    let mut pages = vec![page_of(vec![number, title])];
    model_of(&mut pages);
    assert_eq!(text_of(pages[0][6].as_text().unwrap()), "4 Basis Fields");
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
    model_of(&mut pages);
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
fn a_word_of_two_hangul_or_han_syllables_is_a_heading() {
    for text in ["1. \u{ac1c}\u{c694}", "\u{6982}\u{8981}"] {
        let level = level_of_last(vec![page_of(vec![at(text, 20.0, true, 80.0)])]);
        assert_eq!(level, Some(1), "{text}");
    }
}

#[test]
fn a_single_hangul_or_han_syllable_is_not_a_heading() {
    for text in ["\u{c548}", "1. \u{5b98}"] {
        let level = level_of_last(vec![page_of(vec![at(text, 20.0, true, 80.0)])]);
        assert_eq!(level, None, "{text}");
    }
}

#[test]
fn separate_han_characters_or_kana_or_fullwidth_letters_are_not_a_heading() {
    for text in [
        "\u{953a} \u{7ffb}",
        "2018 \u{5e74} 04 \u{6708}",
        "\u{3042}\u{301c}\u{3042}",
        "\u{ff29}\u{ff24}",
    ] {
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
            let model = model_of(&mut pages);
            levels_in(&model, 0, &pages[0]);
        })
        .1
    };
    let small = measure(500);
    let large = measure(2_000);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

fn run_in_block(bold: &str, rest: &str) -> Block {
    let text = format!("{bold}{rest}");
    let mut text_line = line(&text, 10.0, true, 50.0, 90.0);
    text_line.runs = vec![
        Run {
            range: 0..bold.len(),
            style: Style {
                bold: true,
                ..Style::default()
            },
        },
        Run {
            range: bold.len()..text.len(),
            style: Style::default(),
        },
    ];
    block_of(vec![text_line])
}

#[test]
fn bold_text_followed_by_regular_text_in_one_line_is_not_a_heading() {
    let run_in = run_in_block(
        "Line 29 Penalty on early withdrawal of savings",
        " The text goes on",
    );
    let levels = levels_of(vec![page_of(vec![run_in])]);
    assert_eq!(levels[0][6], None);
}

#[test]
fn bold_text_followed_by_a_bare_mark_or_a_raised_note_is_still_a_heading() {
    let text = "Methods: 1";
    let mut text_line = line(text, 10.0, true, 50.0, 90.0);
    text_line.runs = vec![
        Run {
            range: 0..7,
            style: Style {
                bold: true,
                ..Style::default()
            },
        },
        Run {
            range: 7..8,
            style: Style::default(),
        },
        Run {
            range: 8..10,
            style: Style {
                script: Script::Superscript,
                ..Style::default()
            },
        },
    ];
    let levels = levels_of(vec![page_of(vec![block_of(vec![text_line])])]);
    assert_eq!(levels[0][6], Some(1));
}

#[test]
fn a_title_that_ends_in_a_colon_or_a_question_mark_is_a_heading() {
    for text in ["Changing objectives:", "Why trace trees?"] {
        let levels = levels_of(vec![page_of(vec![at(text, 10.0, true, 90.0)])]);
        assert_eq!(levels[0][6], Some(1), "{text}");
    }
}

#[test]
fn a_chinese_or_japanese_sentence_is_not_a_heading() {
    for text in [
        "连带的法律责任\u{3002}",
        "本日は晴天なり\u{ff0c}",
        "注意事項\u{3001}",
    ] {
        let bold = levels_of(vec![page_of(vec![at(text, 10.0, true, 90.0)])]);
        assert_eq!(bold[0][6], None, "{text}");
        let larger = levels_of(vec![page_of(vec![at(text, 12.0, false, 90.0)])]);
        assert_eq!(larger[0][6], None, "{text}");
    }
    let title = levels_of(vec![page_of(vec![at("连带的法律责任", 12.0, false, 90.0)])]);
    assert_eq!(title[0][6], Some(1));
}

#[test]
fn a_cjk_sentence_is_no_heading_however_large() {
    for text in [
        "连带的法律责任\u{3002}",
        "所有董事均已出席了审议本次季报的董事会会议\u{3002}",
        "頻度の少ない表現を学ぶことが不可欠\u{3002}",
        "连带的法律责任\u{3002}第二条\u{3002}",
    ] {
        let larger = levels_of(vec![page_of(vec![at(text, 14.0, false, 90.0)])]);
        assert_eq!(larger[0][6], None, "{text}");
    }
}

#[test]
fn a_heading_far_from_a_row_of_cells_on_its_baseline_is_not_in_the_row() {
    let heading = block_of(vec![line("5.1 Optimizations", 10.0, true, 50.0, 90.0)]);
    let cell = |text: &str, x: f64| block_of(vec![line(text, 10.0, true, x, 90.0)]);
    let page = page_of(vec![
        heading,
        cell("Tag", 400.0),
        cell("Description", 450.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6], Some(1));
    assert_eq!(levels[0][7..], [None, None]);
}

#[test]
fn joining_section_numbers_twice_changes_nothing() {
    let number = block_of(vec![line("2.1", 10.0, true, 50.0, 90.0)]);
    let title = block_of(vec![line("Sampling Design", 10.0, true, 70.0, 90.0)]);
    let mut pages = vec![page_of(vec![number, title])];
    let model = model_of(&mut pages);
    let once = pages[0].clone();
    assert!(matches!(
        joined(&pages[0], model.body_of(0)),
        Cow::Borrowed(_)
    ));
    assert_eq!(pages[0], once);
    assert_eq!(pages[0].len(), 7);
}

#[test]
fn larger_lines_of_one_size_set_one_under_another_are_a_paragraph() {
    let page = page_of(vec![
        at("Connected legal liability for the whole", 14.0, false, 90.0),
        at("of the content stated here and so on", 14.0, false, 76.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [None, None]);
}

#[test]
fn a_larger_line_beside_a_bold_line_of_its_size_is_still_a_heading() {
    let page = page_of(vec![
        at("Annual Report", 14.0, false, 90.0),
        at("Edition for the year", 14.0, true, 76.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6], Some(1));
}

#[test]
fn only_a_page_with_enough_text_has_a_body_size_of_its_own() {
    let few = [body_at(700.0)];
    let (sparse, analysis) = Stats::of(&few);
    assert_eq!(sparse.own(), None);
    assert!(analysis.is_none());
    let many = page_of(Vec::new());
    let (full, analysis) = Stats::of(&many);
    assert_eq!(full.own(), Some(10.0));
    assert!(analysis.is_some());
}

#[test]
fn reading_a_page_joins_its_section_numbers_without_changing_the_blocks_read() {
    let number = block_of(vec![line("2.1", 10.0, true, 50.0, 90.0)]);
    let title = block_of(vec![line("Sampling Design", 10.0, true, 70.0, 90.0)]);
    let blocks = page_of(vec![number, title]);
    let analysis = analyze(&blocks, 10.0);
    assert_eq!(blocks.len(), 8);
    assert_eq!(analysis.blocks.len(), 7);
    assert!(matches!(analysis.blocks, Cow::Owned(_)));
    assert_eq!(analysis.styles().len(), 1);
    assert!(analysis.shapes[6].is_some());
}

#[test]
fn a_page_without_section_numbers_is_read_in_place() {
    let blocks = page_of(vec![at("Findings", 14.0, false, 90.0)]);
    let analysis = analyze(&blocks, 10.0);
    assert!(matches!(analysis.blocks, Cow::Borrowed(_)));
    assert_eq!(analysis.styles().len(), 1);
}

#[test]
fn a_sparse_page_adds_its_shapes_at_the_end_with_the_body_size_of_the_document() {
    let mut pages = vec![
        page_of(Vec::new()),
        vec![body_at(700.0), at("Short Title", 14.0, false, 600.0)],
    ];
    let model = model_of(&mut pages);
    assert_eq!(model.body_of(1), 10.0);
    assert_eq!(levels_in(&model, 1, &pages[1]), [None, Some(1)]);
}

#[test]
fn a_bold_entry_of_a_table_of_contents_is_not_a_heading() {
    let mut entry = line(
        "Part I: New Children, Different Toys 21",
        10.0,
        true,
        50.0,
        90.0,
    );
    entry.text = "Part I New Different 21".to_string();
    entry.words = vec![
        (50.0, 70.0),
        (75.0, 80.0),
        (85.0, 100.0),
        (105.0, 150.0),
        (400.0, 410.0),
    ];
    let page = page_of(vec![
        block_of(vec![entry]),
        at("Part I: New Children, Different Toys", 10.0, true, 60.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [None, Some(1)]);
}

#[test]
fn a_tilted_block_is_never_a_heading() {
    let Block::Text(title) = at("DRAFT", 40.0, true, 700.0) else {
        unreachable!();
    };
    let upright = Block::Text(title.clone());
    let tilted = Block::Text(TextBlock {
        tilted: true,
        direction: crate::text::Direction::Rightward,
        figure: false,
        vertical: false,
        ..title
    });
    assert_eq!(level_of_last(vec![page_of(vec![upright])]), Some(1));
    assert_eq!(level_of_last(vec![page_of(vec![tilted])]), None);
}

fn from_annotation(mut line: Line) -> Line {
    line.annotation = true;
    line
}

#[test]
fn a_larger_block_of_annotation_text_is_never_a_heading() {
    let large = || at("Abstract", 20.0, false, 650.0);
    let marked = Block::Text(TextBlock {
        code: false,
        lines: vec![from_annotation(line("Abstract", 20.0, false, 50.0, 650.0))],
        rect: large().rect(),
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        entry: None,
        right_margin: None,
        captions: false,
        vertical: false,
    });
    assert_eq!(
        levels_of(vec![page_of(vec![large()])])[0].last(),
        Some(&Some(1))
    );
    assert_eq!(
        levels_of(vec![page_of(vec![marked])])[0].last(),
        Some(&None)
    );
}

#[test]
fn annotation_text_does_not_set_the_body_size() {
    let blocks: Vec<Block> = (0..8)
        .map(|n| {
            block_of(vec![from_annotation(line(
                BODY,
                24.0,
                false,
                50.0,
                700.0 - 80.0 * n as f64,
            ))])
        })
        .chain((0..2).map(|n| body_at(60.0 - 20.0 * n as f64)))
        .collect();
    assert_eq!(Mass::of(&blocks).body(), 10.0);
}

#[test]
fn a_large_tilted_watermark_does_not_set_the_body_size() {
    let watermark = |baseline: f64| {
        let Block::Text(block) = at(BODY, 48.0, false, baseline) else {
            unreachable!();
        };
        Block::Text(TextBlock {
            tilted: true,
            direction: crate::text::Direction::Rightward,
            figure: false,
            vertical: false,
            ..block
        })
    };
    let marks: Vec<Block> = (0..8).map(|n| watermark(700.0 - 80.0 * n as f64)).collect();
    let mut blocks = page_of(vec![at("Overview", 14.0, true, 40.0)]);
    let plain = levels_of(vec![blocks.clone()]);
    blocks.extend(marks);
    assert_eq!(Mass::of(&blocks).body(), 10.0);
    assert_eq!(levels_of(vec![blocks])[0][..7], plain[0][..]);
}

#[test]
fn tilted_blocks_on_the_baseline_of_a_bold_line_do_not_make_it_a_row_cell() {
    let cell = |text: &str, x: f64, tilted: bool| {
        let Block::Text(block) = block_of(vec![line(text, 10.0, true, x, 90.0)]) else {
            unreachable!();
        };
        Block::Text(TextBlock { tilted, ..block })
    };
    let page = |tilted: bool| {
        page_of(vec![
            cell("Overview", 50.0, false),
            cell("Units", 200.0, tilted),
            cell("Share", 350.0, tilted),
        ])
    };
    assert_eq!(levels_of(vec![page(false)])[0][6], None);
    assert_eq!(levels_of(vec![page(true)])[0][6], Some(1));
}

fn figure_of(size: f64) -> Block {
    let lines = vec![
        line("12", size, false, 300.0, 500.0),
        line("10", size, false, 300.0, 460.0),
        line("Jan", size, false, 340.0, 420.0),
    ];
    let Block::Text(block) = block_of(lines) else {
        unreachable!();
    };
    Block::Text(TextBlock {
        figure: true,
        vertical: false,
        ..block
    })
}

#[test]
fn a_page_of_a_title_and_a_figure_ranks_the_title_against_the_labels() {
    let page = vec![at("Test of figures", 18.0, false, 700.0), figure_of(8.0)];
    assert_eq!(level_of_last(vec![vec![page[0].clone()]]), None);
    assert_eq!(levels_of(vec![page])[0], [Some(1), None]);
}

#[test]
fn a_page_of_a_title_and_a_figure_takes_the_body_of_the_other_pages_before_the_labels() {
    let sparse = vec![at("Overview", 12.0, false, 700.0), figure_of(20.0)];
    let levels = levels_of(vec![page_of(Vec::new()), sparse]);
    assert_eq!(levels[1], [Some(1), None]);
}

fn turned(block: Block, direction: crate::text::Direction) -> Block {
    let Block::Text(block) = block else {
        unreachable!();
    };
    Block::Text(TextBlock { direction, ..block })
}

#[test]
fn a_turned_stamp_beside_upright_text_is_never_a_heading() {
    let stamp = || at("arXiv:2101.00001v1 [cs.CL] 1 Jan 2021", 20.0, false, 80.0);
    let turned_stamp = turned(stamp(), crate::text::Direction::Upward);
    assert_eq!(level_of_last(vec![page_of(vec![stamp()])]), Some(1));
    assert_eq!(level_of_last(vec![page_of(vec![turned_stamp])]), None);
}

#[test]
fn a_page_set_on_its_side_keeps_its_turned_headings() {
    let direction = crate::text::Direction::Upward;
    let mut page: Vec<Block> = (0..6)
        .map(|n| turned(body_at(700.0 - 200.0 * n as f64), direction))
        .collect();
    page.push(turned(at("Findings", 14.0, false, 80.0), direction));
    assert_eq!(level_of_last(vec![page]), Some(1));
}

#[test]
fn a_title_in_vertical_writing_beside_upright_text_is_still_a_heading() {
    let Block::Text(title) = turned(
        at("Findings", 14.0, false, 80.0),
        crate::text::Direction::Downward,
    ) else {
        unreachable!();
    };
    let vertical = Block::Text(TextBlock {
        vertical: true,
        ..title
    });
    assert_eq!(level_of_last(vec![page_of(vec![vertical])]), Some(1));
}

fn tagged(mut block: Block, tag: LineTag) -> Block {
    if let Block::Text(text) = &mut block {
        text.lines.iter_mut().for_each(|line| line.tag = tag);
    }
    block
}

#[test]
fn a_block_at_the_body_size_that_the_tags_make_a_heading_is_one() {
    let heading = tagged(at("CHAPTER 7.", 10.0, false, 80.0), LineTag::Heading(3));
    assert_eq!(level_of_last(vec![page_of(vec![heading])]), Some(1));
    let untagged = at("CHAPTER 7.", 10.0, false, 80.0);
    assert_eq!(level_of_last(vec![page_of(vec![untagged])]), None);
}

#[test]
fn a_tagged_heading_that_ends_like_a_statement_or_stands_beside_one_is_a_heading() {
    let page = page_of(vec![
        tagged(at("CHAPTER 7.", 10.0, false, 80.0), LineTag::Heading(1)),
        tagged(at("CALIFORNIA", 10.0, false, 70.0), LineTag::Heading(1)),
        tagged(
            at("Methods of the study.", 14.0, false, 40.0),
            LineTag::Heading(2),
        ),
    ]);
    let levels = levels_of(vec![page]);
    assert!(levels[0][6..].iter().all(Option::is_some), "{levels:?}");
}

#[test]
fn a_tagged_heading_that_is_a_long_statement_is_no_heading() {
    let long = "A sentence of body text that a careless tagger put in a heading element, which runs on and on.";
    let page = page_of(vec![tagged(
        at(long, 10.0, false, 80.0),
        LineTag::Heading(1),
    )]);
    assert_eq!(level_of_last(vec![page]), None);
}

#[test]
fn a_tagged_heading_that_runs_over_lines_and_characters_without_ending_a_statement_is_a_heading() {
    let wrapped = block_of(vec![
        line(
            "The first line of a long tagged heading that runs on past eighty characters",
            10.0,
            false,
            50.0,
            80.0,
        ),
        line("onto a second line of it", 10.0, false, 50.0, 68.0),
        line("and a third line of it", 10.0, false, 50.0, 56.0),
    ]);
    let page = page_of(vec![tagged(wrapped, LineTag::Heading(1))]);
    assert!(level_of_last(vec![page]).is_some());
}

#[test]
fn a_block_only_partly_tagged_as_a_heading_is_no_heading() {
    let mixed = block_of(vec![
        Line {
            tag: LineTag::Heading(1),
            ..line("Tagged part", 10.0, false, 50.0, 80.0)
        },
        line("Untagged part", 10.0, false, 50.0, 68.0),
    ]);
    assert_eq!(level_of_last(vec![page_of(vec![mixed])]), None);
}

#[test]
fn a_tag_never_turns_a_caption_or_a_bullet_into_a_heading() {
    let caption = tagged(
        at("Figure 3. Enrolment by campus", 10.0, false, 80.0),
        LineTag::Heading(2),
    );
    assert_eq!(level_of_last(vec![page_of(vec![caption])]), None);
    let bullet = tagged(
        at("\u{2022} First finding of the survey", 10.0, false, 80.0),
        LineTag::Heading(2),
    );
    assert_eq!(level_of_last(vec![page_of(vec![bullet])]), None);
}

#[test]
fn tagged_heading_numbers_rank_below_every_size_and_bold() {
    let page = page_of(vec![
        at("Report", 20.0, false, 120.0),
        at("Section", 10.0, true, 100.0),
        tagged(at("Methods", 10.0, false, 80.0), LineTag::Heading(1)),
        tagged(
            at("Findings by campus", 10.0, false, 60.0),
            LineTag::Heading(2),
        ),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [Some(1), Some(2), Some(3), Some(4)]);
}

#[test]
fn a_larger_block_stays_a_heading_when_its_tags_say_paragraph() {
    let block = tagged(at("Findings", 14.0, false, 80.0), LineTag::Paragraph);
    assert_eq!(level_of_last(vec![page_of(vec![block])]), Some(1));
}

#[test]
fn a_tagged_heading_at_the_body_size_takes_the_level_of_larger_headings_with_its_tag() {
    let page = page_of(vec![
        tagged(at("Report", 20.0, false, 120.0), LineTag::Heading(1)),
        tagged(at("Chapter", 14.0, false, 100.0), LineTag::Heading(3)),
        tagged(at("Some other part", 10.0, true, 80.0), LineTag::Heading(5)),
        tagged(at("CHAPTER 7.", 10.0, false, 60.0), LineTag::Heading(3)),
        tagged(at("Methods", 10.0, false, 40.0), LineTag::Heading(5)),
        tagged(at("Findings", 10.0, false, 20.0), LineTag::Heading(6)),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(
        levels[0][6..],
        [Some(1), Some(2), Some(3), Some(2), Some(3), Some(4)]
    );
}

#[test]
fn bold_terms_each_beside_a_plain_description_are_not_headings() {
    let term = |text: &str, baseline: f64| block_of(vec![line(text, 10.0, true, 50.0, baseline)]);
    let says = |text: &str, baseline: f64| block_of(vec![line(text, 10.0, false, 150.0, baseline)]);
    let page = page_of(vec![
        term("Anchor", 160.0),
        says("A fixed point that a link can jump to", 160.0),
        term("Baseline", 140.0),
        says("The line most letters sit on", 140.0),
    ]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6..], [None, None, None, None]);
}

#[test]
fn a_bold_heading_beside_the_start_of_a_paragraph_in_the_next_column_stays_a_heading() {
    let heading = block_of(vec![line("Methods", 10.0, true, 50.0, 160.0)]);
    let beside = block_of(vec![line(
        "Plain text of the next column",
        10.0,
        false,
        150.0,
        160.0,
    )]);
    let below = block_of(vec![line(
        "Plain text under the heading",
        10.0,
        false,
        50.0,
        140.0,
    )]);
    let page = page_of(vec![heading, beside, below]);
    let levels = levels_of(vec![page]);
    assert_eq!(levels[0][6], Some(1));
}
