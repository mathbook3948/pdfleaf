use super::*;
use crate::layout::Cell;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::Style;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::uniform_runs;
use crate::text::FontStyle;
use std::sync::Arc;

pub(super) const BODY: &str =
    "Plain running text that is long enough to be the body of the page and not a title.";

const COLUMN_EDGE: f64 = 400.0;

pub(super) fn styled(text: &str, size: f64, bold: bool) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.to_string(),
        runs: uniform_runs(text, bold),
        rect: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: size,
        },
        baseline: 0.0,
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

pub(super) type Part = (&'static str, bool, bool, Option<&'static str>);

pub(super) fn plain(text: &'static str) -> Part {
    (text, false, false, None)
}

fn bold(text: &'static str) -> Part {
    (text, true, false, None)
}

fn italic(text: &'static str) -> Part {
    (text, false, true, None)
}

pub(super) fn linked(text: &'static str, url: &'static str) -> Part {
    (text, false, false, Some(url))
}

pub(super) fn rich(parts: &[Part]) -> Line {
    let mut inline = Inline::default();
    for (text, bold, italic, link) in parts {
        inline.push(
            text,
            &Style {
                bold: *bold,
                italic: *italic,
                link: link.map(Arc::from),
                ..Style::default()
            },
        );
    }
    Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    }
}

fn rich_page(lines: &[&[Part]]) -> String {
    page(vec![block_of(
        lines.iter().map(|parts| rich(parts)).collect(),
    )])
}

pub(super) fn block_of(lines: Vec<Line>) -> Block {
    let mut rect = lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap_or_default();
    rect.x1 = rect.x1.max(COLUMN_EDGE);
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

pub(super) fn text_block(text: &str, size: f64) -> Block {
    block_of(vec![styled(text, size, false)])
}

fn bold_block(text: &str, size: f64) -> Block {
    block_of(vec![styled(text, size, true)])
}

fn escape_line_start(text: &str, dashes: usize) -> String {
    super::escape_line_start(
        Rendered {
            text: text.to_string(),
            slots: Vec::new(),
        },
        dashes,
    )
    .text
}

pub(super) fn heading_of(text: &str) -> String {
    render_page(&[text_block(text, 20.0)], &[Some(1)], &[], 1).0
}

pub(super) fn body() -> Block {
    text_block(BODY, 10.0)
}

pub(super) fn lines_block(texts: &[&str]) -> Block {
    block_of(texts.iter().map(|text| styled(text, 10.0, false)).collect())
}

pub(super) fn page(blocks: Vec<Block>) -> String {
    let mut all = vec![body(), body()];
    all.extend(blocks);
    let rendered = render(&all);
    let body_text = format!("{BODY}\n\n{BODY}\n\n");
    rendered
        .strip_prefix(&body_text)
        .unwrap_or(&rendered)
        .to_string()
}

#[test]
fn an_empty_page_renders_as_an_empty_string() {
    assert_eq!(render(&[]), "");
}

#[test]
fn a_paragraph_renders_with_a_trailing_newline() {
    assert_eq!(render(&[body()]), format!("{BODY}\n"));
}

#[test]
fn the_largest_size_becomes_h1_and_the_next_sizes_go_down_from_there() {
    let rendered = render(&[
        text_block("Big", 24.0),
        text_block("Medium", 18.0),
        text_block("Small", 14.0),
        body(),
    ]);
    assert_eq!(
        rendered,
        format!("# Big\n\n## Medium\n\n### Small\n\n{BODY}\n")
    );
}

#[test]
fn heading_levels_stay_contiguous_when_sizes_are_skipped() {
    let rendered = render(&[text_block("Big", 30.0), text_block("Small", 12.0), body()]);
    assert_eq!(rendered, format!("# Big\n\n## Small\n\n{BODY}\n"));
}

#[test]
fn blocks_of_one_size_share_one_heading_level() {
    let rendered = render(&[
        text_block("First", 20.0),
        body(),
        text_block("Second", 20.0),
    ]);
    assert_eq!(rendered, format!("# First\n\n{BODY}\n\n# Second\n"));
}

#[test]
fn a_bold_single_line_that_is_not_larger_is_a_heading_below_the_size_based_ones() {
    let rendered = render(&[
        text_block("Big", 20.0),
        bold_block("Bold title", 10.0),
        body(),
    ]);
    assert_eq!(rendered, format!("# Big\n\n## Bold title\n\n{BODY}\n"));
}

#[test]
fn a_bold_heading_is_level_one_when_nothing_is_larger() {
    let rendered = render(&[bold_block("Bold title", 10.0), body()]);
    assert_eq!(rendered, format!("# Bold title\n\n{BODY}\n"));
}

#[test]
fn the_body_size_is_never_a_heading() {
    let rendered = render(&[body(), text_block("Short line", 10.0), body()]);
    assert!(!rendered.contains('#'));
}

#[test]
fn a_slightly_larger_size_is_not_a_heading() {
    let rendered = render(&[body(), text_block("Almost body", 10.5)]);
    assert!(!rendered.contains('#'));
}

#[test]
fn a_long_block_of_body_text_is_a_paragraph_even_when_bold() {
    let long =
        "A bold sentence that keeps going well past what any title would ever be allowed to hold";
    let rendered = render(&[body(), bold_block(long, 10.0)]);
    assert!(!rendered.contains('#'));
    assert!(rendered.contains(long));
}

#[test]
fn a_bold_line_ending_like_a_sentence_is_a_paragraph() {
    let rendered = render(&[body(), bold_block("Warning.", 10.0)]);
    assert!(!rendered.contains('#'));
}

#[test]
fn a_bold_block_of_several_lines_is_a_paragraph() {
    let three = block_of(vec![
        styled("Bold one", 10.0, true),
        styled("Bold two", 10.0, true),
        styled("Bold three", 10.0, true),
    ]);
    let rendered = render(&[body(), three]);
    assert!(!rendered.contains('#'));
}

#[test]
fn a_larger_block_of_many_lines_is_a_paragraph() {
    let many = block_of(vec![
        styled("one", 20.0, false),
        styled("two", 20.0, false),
        styled("three", 20.0, false),
        styled("four", 20.0, false),
    ]);
    let rendered = render(&[body(), many]);
    assert!(!rendered.contains('#'));
}

#[test]
fn heading_levels_stop_at_six() {
    let sizes = [40.0, 36.0, 32.0, 28.0, 24.0, 20.0, 16.0];
    let mut blocks: Vec<Block> = sizes
        .iter()
        .map(|size| text_block(&format!("size {size}"), *size))
        .collect();
    blocks.push(body());
    let rendered = render(&blocks);
    assert!(rendered.contains("###### size 20"));
    assert!(rendered.contains("###### size 16"));
    assert!(!rendered.contains("#######"));
}

#[test]
fn bullet_markers_become_a_dash() {
    let rendered = page(vec![lines_block(&[
        "\u{2022} first",
        "- second",
        "* third",
    ])]);
    assert_eq!(rendered, "- first\n- second\n- third\n");
}

#[test]
fn a_bullet_keeps_its_wrapped_continuation_lines() {
    let rendered = page(vec![items_at(&[
        ("\u{2022} first item that", 10.0),
        ("wraps onto a second line", 24.0),
        ("\u{2022} second", 10.0),
    ])]);
    assert_eq!(
        rendered,
        "- first item that wraps onto a second line\n- second\n"
    );
}

#[test]
fn a_marker_without_a_following_space_is_not_a_bullet() {
    let rendered = page(vec![lines_block(&["-5 degrees"])]);
    assert_eq!(rendered, "-5 degrees\n");
}

#[test]
fn numbered_markers_become_numbered_items() {
    let rendered = page(vec![lines_block(&["1) first", "2) second"])]);
    assert_eq!(rendered, "1. first\n2. second\n");
}

#[test]
fn a_number_with_digits_after_the_dot_is_not_a_list_item() {
    let rendered = page(vec![lines_block(&["3.5 is a number"])]);
    assert_eq!(rendered, "3.5 is a number\n");
}

#[test]
fn consecutive_list_items_are_one_newline_apart_and_a_flush_line_ends_the_list() {
    let rendered = page(vec![lines_block(&[
        "Intro text",
        "- one",
        "- two",
        "ignored by the list",
    ])]);
    assert_eq!(
        rendered,
        "Intro text\n\n- one\n- two\n\nignored by the list\n"
    );
}

#[test]
fn a_paragraph_after_a_list_is_a_blank_line_away() {
    let rendered = page(vec![
        lines_block(&["- one", "- two"]),
        text_block("After the list", 10.0),
    ]);
    assert_eq!(rendered, "- one\n- two\n\nAfter the list\n");
}

#[test]
fn a_word_hyphenated_across_a_line_break_is_joined_without_the_hyphen() {
    let rendered = page(vec![lines_block(&["a very exam-", "ple of text"])]);
    assert_eq!(rendered, "a very example of text\n");
}

#[test]
fn a_hyphen_between_words_is_kept() {
    let rendered = page(vec![lines_block(&[
        "a well-known",
        "fact, state-of-the-art",
    ])]);
    assert_eq!(rendered, "a well-known fact, state-of-the-art\n");
}

#[test]
fn a_trailing_hyphen_before_a_capital_letter_is_kept() {
    let rendered = page(vec![lines_block(&["the pre-", "Raphaelite"])]);
    assert_eq!(rendered, "the pre- Raphaelite\n");
}

#[test]
fn inline_markdown_characters_are_escaped() {
    let rendered = page(vec![text_block(
        "a *star* `tick` <tag> [link](x) b\\c",
        10.0,
    )]);
    assert_eq!(
        rendered,
        "a \\*star\\* \\`tick` \\<tag> \\[link\\](x) b\\c\n"
    );
}

#[test]
fn a_paragraph_starting_like_markdown_structure_is_escaped() {
    for (text, expected) in [
        ("# not a title", "\\# not a title\n"),
        ("> not a quote", "\\> not a quote\n"),
    ] {
        assert_eq!(page(vec![text_block(text, 10.0)]), expected);
    }
}

#[test]
fn a_dash_or_number_at_the_start_of_a_line_is_escaped_so_it_stays_text() {
    assert_eq!(escape_line_start("- x", 3), "\\- x");
    assert_eq!(escape_line_start("+ x", 3), "\\+ x");
    assert_eq!(escape_line_start("1. x", 3), "1\\. x");
    assert_eq!(escape_line_start("2) x", 3), "2\\) x");
}

#[test]
fn plain_text_is_not_escaped() {
    assert_eq!(escape_line_start("plain - text 1.", 3), "plain - text 1.");
}

#[test]
fn heading_text_is_escaped() {
    let rendered = render(&[text_block("A *big* title", 20.0), body()]);
    assert!(rendered.starts_with("# A \\*big\\* title\n"));
}

#[test]
fn bullet_text_is_escaped() {
    let rendered = page(vec![lines_block(&["- a *starred* item"])]);
    assert_eq!(rendered, "- a \\*starred\\* item\n");
}

#[test]
fn a_larger_line_that_ends_a_sentence_stays_a_paragraph() {
    let rendered = render(&[text_block("Table below.", 11.5), body()]);
    assert!(rendered.starts_with("Table below.\n"), "{rendered}");
}

#[test]
fn a_larger_line_without_sentence_punctuation_is_a_heading() {
    let rendered = render(&[text_block("Table below", 14.0), body()]);
    assert!(rendered.starts_with("# Table below\n"), "{rendered}");
}

#[test]
fn a_bullet_list_and_a_numbered_list_are_kept_apart() {
    let rendered = page(vec![
        lines_block(&["- one"]),
        lines_block(&["- two"]),
        lines_block(&["1. first"]),
        lines_block(&["2. second"]),
    ]);
    assert_eq!(rendered, "- one\n- two\n\n1. first\n2. second\n");
}

#[test]
fn a_year_at_the_start_of_a_paragraph_is_escaped() {
    assert_eq!(escape_line_start("2024. A year", 3), "2024\\. A year");
}

pub(super) fn table_of(rows: &[&[&str]]) -> Block {
    let mut cells = Vec::new();
    for (row, texts) in rows.iter().enumerate() {
        for (col, text) in texts.iter().enumerate() {
            let lines = text.lines().map(|text| styled(text, 10.0, false)).collect();
            cells.push(Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
                lines,
            });
        }
    }
    Block::Table(Table {
        rect: Rect::default(),
        rows: rows.len(),
        cols: rows[0].len(),
        cells,
    })
}

#[test]
fn a_table_renders_as_a_github_table_with_its_first_row_as_the_header() {
    let rendered = page(vec![table_of(&[&["Alpha", "Beta"], &["Delta", "Epsilon"]])]);
    assert_eq!(
        rendered,
        "| Alpha | Beta |\n| --- | --- |\n| Delta | Epsilon |\n"
    );
}

#[test]
fn a_table_is_set_apart_from_the_paragraphs_around_it() {
    let rendered = render(&[
        text_block("Before.", 10.0),
        table_of(&[&["a", "b"], &["c", "d"]]),
        text_block("After.", 10.0),
    ]);
    assert_eq!(
        rendered,
        "Before.\n\n| a | b |\n| --- | --- |\n| c | d |\n\nAfter.\n"
    );
}

#[test]
fn a_pipe_and_other_markup_in_a_cell_is_escaped() {
    let rendered = page(vec![table_of(&[&["a|b", "*c*"], &["[d]", "e"]])]);
    assert_eq!(
        rendered,
        "| a\\|b | \\*c\\* |\n| --- | --- |\n| [d] | e |\n"
    );
}

#[test]
fn the_lines_of_a_cell_are_joined_with_a_space_and_a_hyphen_between_them_is_dropped() {
    let rendered = page(vec![table_of(&[
        &["two\nlines", "inter-\nnational"],
        &["x", "y"],
    ])]);
    assert!(
        rendered.starts_with("| two lines | international |\n"),
        "{rendered}"
    );
}

#[test]
fn an_empty_cell_leaves_the_row_in_shape() {
    let rendered = page(vec![table_of(&[&["Title", ""], &["", "d"]])]);
    assert_eq!(rendered, "| Title | |\n| --- | --- |\n| | d |\n");
}

#[test]
fn a_table_does_not_decide_the_body_size_or_the_headings() {
    let heading = text_block("Heading", 14.0);
    let rows: Vec<Vec<&str>> = vec![vec!["a very long cell of text"; 2]; 30];
    let slices: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    let rendered = render(&[heading, body(), table_of(&slices)]);
    assert!(rendered.starts_with("# Heading\n"), "{rendered}");
}

#[test]
fn a_title_over_a_table_is_a_heading_since_table_text_is_body_text() {
    let rendered = render(&[
        text_block("Quarterly Results", 18.0),
        table_of(&[&["Region", "Revenue"], &["North", "120"], &["South", "95"]]),
        text_block("3", 10.0),
    ]);
    assert!(rendered.starts_with("# Quarterly Results\n"), "{rendered}");
}

#[test]
fn bold_italic_and_both_are_marked_inside_a_paragraph() {
    let rendered = rich_page(&[&[
        plain("a "),
        bold("b"),
        plain(" c "),
        italic("d"),
        plain(" e "),
        ("f", true, true, None),
        plain(" g"),
    ]]);
    assert_eq!(rendered, "a **b** c *d* e ***f*** g\n");
}

#[test]
fn spaces_at_the_edge_of_emphasis_move_outside_the_markers() {
    let rendered = rich_page(&[&[
        plain("a"),
        bold(" b "),
        plain("c"),
        italic(" d "),
        plain("e"),
    ]]);
    assert_eq!(rendered, "a **b** c *d* e\n");
}

#[test]
fn emphasis_of_only_white_space_or_punctuation_is_dropped() {
    let rendered = rich_page(&[&[
        plain("a"),
        bold(" "),
        plain("b"),
        italic(" - "),
        plain("c"),
        bold("..."),
    ]]);
    assert_eq!(rendered, "a b - c...\n");
}

#[test]
fn a_space_in_another_font_between_two_bold_words_does_not_split_them() {
    let rendered = rich_page(&[&[
        plain("x "),
        bold("one"),
        plain(" "),
        bold("two"),
        plain(" y"),
    ]]);
    assert_eq!(rendered, "x **one two** y\n");
}

#[test]
fn a_paragraph_that_is_all_bold_or_all_italic_renders_plain() {
    assert_eq!(
        rich_page(&[&[bold("all of it"), bold(" here")]]),
        "all of it here\n"
    );
    assert_eq!(rich_page(&[&[italic("all of it")]]), "all of it\n");
    let both = rich_page(&[&[("every word", true, true, None)]]);
    assert_eq!(both, "every word\n");
}

#[test]
fn a_paragraph_that_is_all_bold_but_for_a_link_keeps_the_link() {
    let rendered = rich_page(&[&[bold("see "), ("here", true, false, Some("https://a.test/"))]]);
    assert_eq!(rendered, "see [here][1]\n\n[1]: https://a.test/\n");
}

#[test]
fn bold_across_the_lines_of_a_paragraph_is_one_pair_of_markers() {
    let rendered = rich_page(&[&[plain("a "), bold("b")], &[bold("c"), plain(" d")]]);
    assert_eq!(rendered, "a **b c** d\n");
}

#[test]
fn a_link_renders_as_text_and_address() {
    let rendered = rich_page(&[&[
        plain("go "),
        linked("there", "https://a.test/x?y=1"),
        plain(" now"),
    ]]);
    assert_eq!(rendered, "go [there][1] now\n\n[1]: https://a.test/x?y=1\n");
}

#[test]
fn a_link_across_two_lines_is_one_link() {
    let rendered = rich_page(&[
        &[plain("go "), linked("to the", "https://a.test/")],
        &[linked("other place", "https://a.test/"), plain(" now")],
    ]);
    assert_eq!(
        rendered,
        "go [to the other place][1] now\n\n[1]: https://a.test/\n"
    );
}

#[test]
fn white_space_at_the_edge_of_a_link_moves_outside_it() {
    let rendered = rich_page(&[&[plain("a"), linked(" b ", "https://a.test/"), plain("c")]]);
    assert_eq!(rendered, "a [b][1] c\n\n[1]: https://a.test/\n");
}

#[test]
fn emphasis_inside_a_link_stays_inside_its_text() {
    let rendered = rich_page(&[&[
        plain("x "),
        linked("one ", "https://a.test/"),
        ("two", true, false, Some("https://a.test/")),
        plain(" y"),
    ]]);
    assert_eq!(rendered, "x [one **two**][1] y\n\n[1]: https://a.test/\n");
}

#[test]
fn an_address_with_spaces_or_parentheses_is_wrapped_in_angle_brackets() {
    let spaced = rich_page(&[&[linked("a", "https://a.test/x y")]]);
    assert_eq!(spaced, "[a][1]\n\n[1]: <https://a.test/x y>\n");
    let bracketed = rich_page(&[&[linked("b", "https://a.test/f_(g)")]]);
    assert_eq!(bracketed, "[b][1]\n\n[1]: <https://a.test/f_(g)>\n");
}

#[test]
fn an_address_never_holds_an_angle_bracket_or_a_line_break() {
    let rendered = rich_page(&[&[linked("a", "https://a.test/<x>\ny\\")]]);
    assert_eq!(rendered, "[a][1]\n\n[1]: https://a.test/%3Cx%3E%0Ay%5C\n");
}

#[test]
fn text_is_escaped_inside_markers_and_link_text() {
    let rendered = rich_page(&[&[
        bold("a*b"),
        plain(" "),
        linked("[c]", "https://a.test/"),
        plain(" d_e"),
    ]]);
    assert_eq!(rendered, "**a\\*b** [[c]][1] d_e\n\n[1]: https://a.test/\n");
}

#[test]
fn a_dropped_hyphen_leaves_no_stray_markers() {
    let rendered = rich_page(&[&[plain("a "), bold("exam-")], &[bold("ple"), plain(" b")]]);
    assert_eq!(rendered, "a **example** b\n");
}

#[test]
fn a_hyphen_between_bold_and_plain_text_drops_cleanly() {
    let rendered = rich_page(&[&[plain("a "), bold("exam-")], &[plain("ple b")]]);
    assert_eq!(rendered, "a **exam**ple b\n");
}

#[test]
fn a_list_item_renders_emphasis_and_links_after_its_marker() {
    let marker = rich(&[
        bold("\u{2022} "),
        plain("Read "),
        linked("this", "https://a.test/"),
    ]);
    let rendered = page(vec![block_of(vec![marker])]);
    assert_eq!(rendered, "- Read [this][1]\n\n[1]: https://a.test/\n");
}

#[test]
fn a_list_item_that_is_all_bold_after_its_marker_renders_plain() {
    let marker = rich(&[plain("1. "), bold("whole")]);
    let rendered = page(vec![block_of(vec![marker])]);
    assert_eq!(rendered, "1. whole\n");
}

#[test]
fn a_heading_carries_links_but_no_emphasis() {
    let title = {
        let mut line = rich(&[bold("Big "), linked("link", "https://a.test/")]);
        line.size = 24.0;
        line
    };
    let rendered = render(&[block_of(vec![title]), body()]);
    assert_eq!(
        rendered,
        format!("# Big [link][1]\n\n{BODY}\n\n[1]: https://a.test/\n")
    );
}

#[test]
fn a_table_cell_carries_links_but_no_emphasis() {
    let cell = |parts: &[Part]| Cell {
        row: 0,
        col: 0,
        row_span: 1,
        col_span: 1,
        lines: vec![rich(parts)],
    };
    let mut first = cell(&[bold("Name")]);
    first.col = 0;
    let mut second = cell(&[plain("a|b "), linked("site", "https://a.test/|x")]);
    second.col = 1;
    let table = Table {
        rect: Rect::default(),
        rows: 1,
        cols: 2,
        cells: vec![first, second],
    };
    let rendered = render(&[Block::Table(table)]);
    assert_eq!(
        rendered,
        "| Name | a\\|b [site][1] |\n| --- | --- |\n\n[1]: https://a.test/|x\n"
    );
}

#[test]
fn text_without_styles_or_links_renders_as_it_always_did() {
    let rendered = rich_page(&[&[plain("a * b [c] <d> `e` _f_")]]);
    assert_eq!(rendered, "a * b [c] \\<d> \\`e` \\_f\\_\n");
}

#[test]
fn a_bold_stretch_that_ends_in_punctuation_before_a_letter_moves_the_punctuation_out() {
    let rendered = rich_page(&[&[plain("a "), bold("(note)"), plain("s b")]]);
    assert_eq!(rendered, "a **(note**)s b\n");
}

#[test]
fn a_bold_stretch_that_starts_with_punctuation_after_a_letter_moves_the_punctuation_out() {
    let rendered = rich_page(&[&[plain("a"), bold("(note)"), plain(" b")]]);
    assert_eq!(rendered, "a(**note)** b\n");
}

#[test]
fn emphasis_next_to_punctuation_keeps_markers_where_they_can_open_and_close() {
    let rendered = rich_page(&[&[
        plain("a ("),
        bold("note"),
        plain("). "),
        italic("(it)"),
        plain(", "),
        bold("(x)"),
        plain("."),
    ]]);
    assert_eq!(rendered, "a (**note**). *(it)*, **(x)**.\n");
}

#[test]
fn differently_styled_runs_that_touch_never_share_a_delimiter_run() {
    let rendered = rich_page(&[&[plain("a "), italic("it"), bold("bold"), plain(" b")]]);
    assert_eq!(rendered, "a <em>it</em><strong>bold</strong> b\n");
    let both = rich_page(&[&[plain("a "), ("x", true, true, None), bold("y"), plain(" b")]]);
    assert_eq!(both, "a <strong><em>x</em></strong><strong>y</strong> b\n");
}

#[test]
fn emphasis_inside_a_word_keeps_its_markers_when_both_sides_are_letters() {
    let rendered = rich_page(&[&[plain("un"), bold("believ"), plain("able")]]);
    assert_eq!(rendered, "un**believ**able\n");
}

#[test]
fn emphasis_beside_a_link_edge_keeps_its_markers() {
    let rendered = rich_page(&[&[
        bold("see"),
        plain(" "),
        ("here", true, false, Some("https://a.test/")),
        plain(" and"),
    ]]);
    assert_eq!(
        rendered,
        "**see** [**here**][1] and\n\n[1]: https://a.test/\n"
    );
}

#[test]
fn emphasis_next_to_a_character_of_unknown_class_uses_html() {
    let rendered = rich_page(&[&[plain("a "), bold("x"), plain("\u{200b}b")]]);
    assert_eq!(rendered, "a <strong>x</strong>\u{200b}b\n");
}

#[test]
fn an_underscore_is_escaped_so_it_stays_text() {
    let rendered = rich_page(&[&[plain("_under_ and a_b "), bold("c_d")]]);
    assert_eq!(rendered, "\\_under\\_ and a_b **c_d**\n");
}

#[test]
fn a_bang_before_a_link_cannot_make_an_image() {
    let rendered = rich_page(&[&[plain("wow!"), linked("x", "https://a.test/")]]);
    assert_eq!(rendered, "wow\\![x][1]\n\n[1]: https://a.test/\n");
}

#[test]
fn an_entity_lookalike_is_escaped_in_text_and_in_an_address() {
    let rendered = rich_page(&[&[
        plain("a &amp; b "),
        linked("c", "https://a.test/?x=1&y=2&copy;"),
    ]]);
    assert_eq!(
        rendered,
        "a \\&amp; b [c][1]\n\n[1]: https://a.test/?x=1&y=2\\&copy;\n"
    );
}

#[test]
fn a_link_used_twice_is_defined_once_and_labels_follow_first_use() {
    let rendered = rich_page(&[&[
        linked("a", "https://a.test/one"),
        plain(" "),
        linked("b", "https://a.test/two"),
        plain(" "),
        linked("c", "https://a.test/one"),
    ]]);
    assert_eq!(
        rendered,
        "[a][1] [b][2] [c][1]\n\n[1]: https://a.test/one\n[2]: https://a.test/two\n"
    );
}

#[test]
fn labels_continue_from_the_number_a_page_is_given() {
    let block = block_of(vec![rich(&[linked("a", "https://a.test/")])]);
    let labels = Labels { link: 5, note: 1 };
    let (rendered, next) = render_from(&[block], Rect::default(), labels);
    assert_eq!(rendered, "[a][5]\n\n[5]: https://a.test/\n");
    assert_eq!(next, Labels { link: 6, note: 1 });
}

#[test]
fn a_page_without_links_leaves_the_label_number_alone() {
    let labels = Labels { link: 3, note: 2 };
    let (rendered, next) = render_from(&[body()], Rect::default(), labels);
    assert_eq!(rendered, format!("{BODY}\n"));
    assert_eq!(next, labels);
}

#[test]
fn a_reference_lookalike_in_text_is_escaped() {
    let rendered = rich_page(&[&[plain("see [1] and [1]: x "), linked("y", "https://a.test/")]]);
    assert_eq!(
        rendered,
        "see \\[1\\] and \\[1\\]: x [y][1]\n\n[1]: https://a.test/\n"
    );
}

#[test]
fn many_runs_of_one_link_write_its_address_once() {
    let parts: Vec<Part> = (0..50)
        .flat_map(|_| [linked("a", "https://a.test/long"), plain("b")])
        .collect();
    let rendered = rich_page(&[&parts]);
    assert_eq!(rendered.matches("https://a.test/long").count(), 1);
}

#[test]
fn a_heading_that_ends_in_hashes_keeps_them() {
    for (text, expected) in [
        ("C#", "# C#\n"),
        ("Item ##", "# Item \\##\n"),
        ("#", "# \\#\n"),
        ("###", "# \\###\n"),
        ("a # b", "# a # b\n"),
    ] {
        assert_eq!(heading_of(text), expected, "{text}");
    }
}

#[test]
fn structure_in_the_middle_of_a_line_is_left_alone() {
    for text in [
        "a - b",
        "a # b",
        "x > y",
        "1.5 apples",
        "a ~~~ b",
        "v1. ok",
        "a+ b",
    ] {
        assert_eq!(escape_line_start(text, 3), text);
    }
}

#[test]
fn every_block_start_is_escaped_so_it_stays_text() {
    for (text, expected) in [
        ("-", "\\-"),
        ("+", "\\+"),
        ("- x", "\\- x"),
        ("-\tx", "\\-\tx"),
        ("---", "\\---"),
        ("- - -", "\\- - -"),
        ("-- -", "\\-- -"),
        ("~~~", "\\~~~"),
        ("~~~ruby", "\\~~~ruby"),
        ("1.", "1\\."),
        ("12)", "12\\)"),
        ("1.\tx", "1\\.\tx"),
        ("#", "\\#"),
        ("# tag", "\\# tag"),
        ("###### tag", "\\###### tag"),
        ("#\ttag", "\\#\ttag"),
        (">", "\\>"),
    ] {
        assert_eq!(escape_line_start(text, 3), expected);
    }
    for text in [
        "-5",
        "--",
        "~~",
        "1.5",
        "1234567890. x",
        "a",
        "#tag",
        "#b79",
        "####### x",
    ] {
        assert_eq!(escape_line_start(text, 3), text);
    }
}

#[test]
fn a_list_item_of_dashes_is_not_a_thematic_break() {
    let rendered = page(vec![lines_block(&["\u{2022} --", "\u{2022} - -"])]);
    assert_eq!(rendered, "- \\--\n- \\- -\n");
}

#[test]
fn leading_white_space_never_makes_code_or_structure() {
    assert_eq!(escape_line_start("    code", 3), "code");
    assert_eq!(escape_line_start(" > x", 3), "\\> x");
}

#[test]
fn a_list_item_starting_like_structure_is_escaped() {
    let rendered = page(vec![lines_block(&["\u{2022} # title", "\u{2022} 1. one"])]);
    assert_eq!(rendered, "- \\# title\n- 1\\. one\n");
}

#[test]
fn a_numbered_and_a_nested_item_starting_like_structure_are_escaped() {
    let rendered = page(vec![items_at(&[
        ("1. # title", 10.0),
        ("2. - x", 10.0),
        ("3. --", 10.0),
        ("4. ---", 10.0),
        ("- 5. five", 20.0),
    ])]);
    assert_eq!(
        rendered,
        "1. \\# title\n2. \\- x\n3. --\n4. \\---\n   - 5\\. five\n"
    );
}

#[test]
fn bold_text_between_cjk_punctuation_keeps_its_markers_and_leaves_the_brackets_out() {
    let rendered = rich_page(&[&[
        plain("\u{6587}"),
        bold("\u{300c}\u{5f37}\u{8abf}\u{300d}"),
        plain("\u{6587}"),
    ]]);
    assert_eq!(
        rendered,
        "\u{6587}\u{300c}**\u{5f37}\u{8abf}**\u{300d}\u{6587}\n"
    );
}

fn at(text: &str, x: f64) -> Line {
    let mut line = styled(text, 10.0, false);
    line.rect.x0 = x;
    line.rect.x1 = x + 100.0;
    line
}

thread_local! {
    static NEXT_BASELINE: std::cell::Cell<f64> = const { std::cell::Cell::new(10_000.0) };
}

fn items_at(items: &[(&str, f64)]) -> Block {
    block_of(
        items
            .iter()
            .map(|(text, x)| {
                let mut line = at(text, *x);
                line.baseline = NEXT_BASELINE.replace(NEXT_BASELINE.get() - 20.0);
                line
            })
            .collect(),
    )
}

#[test]
fn nested_bullets_indent_under_their_parent_across_blocks() {
    let rendered = page(vec![
        items_at(&[("\u{2022} one", 10.0)]),
        items_at(&[("\u{25E6} inner", 30.0), ("\u{25AA} deepest", 50.0)]),
        items_at(&[("\u{2022} two", 10.0)]),
    ]);
    assert_eq!(rendered, "- one\n  - inner\n    - deepest\n- two\n");
}

#[test]
fn backing_out_two_levels_at_once_returns_to_the_first_level() {
    let rendered = page(vec![items_at(&[
        ("- a", 10.0),
        ("- b", 30.0),
        ("- c", 50.0),
        ("- d", 10.0),
    ])]);
    assert_eq!(rendered, "- a\n  - b\n    - c\n- d\n");
}

#[test]
fn a_numbered_list_nests_in_bullets_and_bullets_in_a_numbered_list() {
    let rendered = page(vec![items_at(&[
        ("- fruit", 10.0),
        ("1. apple", 30.0),
        ("2. pear", 30.0),
        ("- vegetables", 10.0),
    ])]);
    assert_eq!(rendered, "- fruit\n  1. apple\n  2. pear\n- vegetables\n");
    let rendered = page(vec![items_at(&[
        ("9. one", 10.0),
        ("- inner", 30.0),
        ("10. two", 10.0),
        ("- inner", 30.0),
    ])]);
    assert_eq!(rendered, "9. one\n   - inner\n10. two\n    - inner\n");
}

#[test]
fn a_nested_numbered_list_that_starts_above_one_follows_a_blank_line() {
    let rendered = page(vec![items_at(&[
        ("7. one", 10.0),
        ("8. two", 30.0),
        ("9. three", 30.0),
        ("8. four", 10.0),
    ])]);
    assert_eq!(rendered, "7. one\n\n   8. two\n   9. three\n8. four\n");
}

#[test]
fn a_backslash_ends_flowing_text_escaped_and_ends_a_cell_or_heading_as_it_is() {
    assert_eq!(page(vec![text_block("No \\", 10.0)]), "No \\\\\n");
    assert_eq!(page(vec![lines_block(&["\u{2022} a\\"])]), "- a\\\\\n");
    assert_eq!(heading_of("a\\"), "# a\\\n");
    assert_eq!(
        page(vec![table_of(&[&["h"], &["a\\"]])]),
        "| h |\n| --- |\n| a\\ |\n"
    );
}

#[test]
fn a_line_start_that_is_no_structure_is_left_alone() {
    for text in ["=", "=5 + 3", "| a | b |", "||", "=Hunting="] {
        assert_eq!(page(vec![text_block(text, 10.0)]), format!("{text}\n"));
    }
}

#[test]
fn a_thematic_break_is_escaped_once() {
    assert_eq!(page(vec![text_block("______", 10.0)]), "\\______\n");
    assert_eq!(page(vec![text_block("***", 10.0)]), "\\***\n");
    assert_eq!(page(vec![text_block("_ _ _", 10.0)]), "\\_ _ _\n");
}

#[test]
fn nesting_stops_going_deeper_at_the_bound() {
    let texts: Vec<String> = (0..12).map(|depth| format!("- level {depth}")).collect();
    let items: Vec<(&str, f64)> = texts
        .iter()
        .enumerate()
        .map(|(depth, text)| (text.as_str(), 10.0 + 20.0 * depth as f64))
        .collect();
    let rendered = page(vec![items_at(&items)]);
    let deepest = rendered.lines().last().unwrap();
    assert_eq!(deepest, format!("{}- level 11", " ".repeat(14)));
}

#[test]
fn a_wrapped_line_indented_past_the_marker_joins_its_item() {
    let rendered = page(vec![items_at(&[
        ("- first item that", 10.0),
        ("wraps here", 24.0),
        ("- inner", 40.0),
    ])]);
    assert_eq!(
        rendered,
        "- first item that wraps here\n  -   inner\n".replace("  -   inner", "  - inner")
    );
}

#[test]
fn curly_quotes_and_a_no_break_space_follow_the_unicode_flanking_rules() {
    let rendered = rich_page(&[&[plain("say\u{201c}"), bold("hi"), plain("\u{201d}now")]]);
    assert_eq!(rendered, "say\u{201c}**hi**\u{201d}now\n");
    let rendered = rich_page(&[&[plain("a\u{a0}"), bold("hi"), plain("\u{a0}b")]]);
    assert_eq!(rendered, "a\u{a0}**hi**\u{a0}b\n");
    let rendered = rich_page(&[&[plain("a"), bold("\u{201c}hi\u{201d}"), plain("b")]]);
    assert_eq!(rendered, "a\u{201c}**hi**\u{201d}b\n");
}

#[test]
fn punctuation_that_cannot_move_out_leaves_the_stretch_in_tags() {
    let rendered = rich_page(&[&[plain("a"), bold("(x\u{200b}"), plain("b")]]);
    assert_eq!(rendered, "a<strong>(x\u{200b}</strong>b\n");
}

#[test]
fn escaped_punctuation_moves_out_whole() {
    let rendered = rich_page(&[&[plain("a"), bold("*x*"), plain("b")]]);
    assert_eq!(rendered, "a\\***x**\\*b\n");
}

#[test]
fn a_neighboring_white_space_that_is_not_unicode_white_space_is_not_space() {
    let rendered = rich_page(&[&[plain("a "), bold("x"), plain("\u{85}b")]]);
    assert_eq!(rendered, "a <strong>x</strong>\u{85}b\n");
}

#[test]
fn a_line_at_or_left_of_the_marker_ends_the_list() {
    let rendered = page(vec![items_at(&[
        ("- first", 10.0),
        ("- second", 30.0),
        ("A plain line", 10.0),
        ("more of it", 10.0),
    ])]);
    assert_eq!(rendered, "- first\n  - second\n\nA plain line more of it\n");
}

#[test]
fn a_list_after_a_paragraph_starts_again_at_the_first_level() {
    let rendered = page(vec![
        items_at(&[("- a", 30.0)]),
        text_block("Break", 10.0),
        items_at(&[("- b", 10.0), ("- c", 30.0)]),
    ]);
    assert_eq!(rendered, "- a\n\nBreak\n\n- b\n  - c\n");
}

#[test]
fn every_marker_kind_renders_as_a_dash_or_a_counted_number() {
    let rendered = page(vec![items_at(&[("(a) first", 10.0), ("(b) second", 10.0)])]);
    assert_eq!(rendered, "- (a) first\n- (b) second\n");
    let rendered = page(vec![items_at(&[("i) first", 10.0), ("ii) second", 10.0)])]);
    assert_eq!(rendered, "- i) first\n- ii) second\n");
    let rendered = page(vec![items_at(&[("4) first", 10.0), ("5) second", 10.0)])]);
    assert_eq!(rendered, "4. first\n5. second\n");
    let rendered = page(vec![items_at(&[
        ("\u{F0B7} first", 10.0),
        ("\u{2013} second", 10.0),
        ("\u{25A1} third", 10.0),
    ])]);
    assert_eq!(rendered, "- first\n- second\n- third\n");
}

#[test]
fn a_sentence_that_starts_with_an_initial_stays_a_paragraph() {
    let rendered = page(vec![lines_block(&["A. Smith wrote the", "report in May."])]);
    assert_eq!(rendered, "A. Smith wrote the report in May.\n");
    let rendered = page(vec![lines_block(&["3) in prose is not an item"])]);
    assert_eq!(rendered, "3\\) in prose is not an item\n");
    let rendered = page(vec![lines_block(&["I. Introduction is short"])]);
    assert_eq!(rendered, "I. Introduction is short\n");
}

#[test]
fn an_initial_in_the_middle_of_a_paragraph_does_not_split_it() {
    let rendered = page(vec![lines_block(&["The paper by", "B. Jones and others"])]);
    assert_eq!(rendered, "The paper by B. Jones and others\n");
}

#[test]
fn consecutive_letters_are_a_list() {
    let rendered = page(vec![lines_block(&["A. Alpha", "B. Beta"])]);
    assert_eq!(rendered, "- A. Alpha\n- B. Beta\n");
}

#[test]
fn a_list_item_keeps_its_inline_styles_when_nested() {
    let parent = Line {
        baseline: 90.0,
        ..at("- parent", 10.0)
    };
    let child = Line {
        runs: rich(&[plain("- "), bold("one "), linked("two", "https://a.test/")]).runs,
        baseline: 70.0,
        ..at("- one two", 30.0)
    };
    let rendered = page(vec![block_of(vec![parent, child])]);
    assert_eq!(
        rendered,
        "- parent\n  - **one** [two][1]\n\n[1]: https://a.test/\n"
    );
}

pub(super) fn scripted(parts: &[(&str, Script)]) -> Line {
    let mut inline = Inline::default();
    for (text, script) in parts {
        inline.push(
            text,
            &Style {
                script: *script,
                ..Style::default()
            },
        );
    }
    Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    }
}

fn scripted_page(parts: &[(&str, Script)]) -> String {
    page(vec![block_of(vec![scripted(parts)])])
}

#[test]
fn an_unmatched_superscript_renders_as_sup() {
    let rendered = scripted_page(&[("E = mc", Script::Normal), ("2", Script::Superscript)]);
    assert_eq!(rendered, "E = mc<sup>2</sup>\n");
}

#[test]
fn a_subscript_renders_as_sub() {
    let rendered = scripted_page(&[
        ("H", Script::Normal),
        ("2", Script::Subscript),
        ("O", Script::Normal),
    ]);
    assert_eq!(rendered, "H<sub>2</sub>O\n");
}

#[test]
fn raised_text_is_escaped_inside_its_tag() {
    let rendered = scripted_page(&[("a", Script::Normal), ("<b>*", Script::Superscript)]);
    assert_eq!(rendered, "a<sup>\\<b>*</sup>\n");
}

#[test]
fn white_space_between_two_raised_stretches_stays_inside_one_tag() {
    let rendered = scripted_page(&[
        ("a", Script::Normal),
        ("1", Script::Superscript),
        (" ", Script::Normal),
        ("2", Script::Superscript),
    ]);
    assert_eq!(rendered, "a<sup>1 2</sup>\n");
}

#[test]
fn raised_text_takes_no_emphasis() {
    let mut inline = Inline::default();
    inline.push("a", &Style::default());
    inline.push(
        "1",
        &Style {
            bold: true,
            script: Script::Superscript,
            ..Style::default()
        },
    );
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    assert_eq!(page(vec![block_of(vec![line])]), "a<sup>1</sup>\n");
}

#[test]
fn struck_out_text_reads_between_tildes() {
    let mut inline = Inline::default();
    inline.push("was ", &Style::default());
    inline.push(
        "twenty dollars",
        &Style {
            struck: true,
            ..Style::default()
        },
    );
    inline.push(", now ten", &Style::default());
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    assert_eq!(
        page(vec![block_of(vec![line])]),
        "was ~~twenty dollars~~, now ten\n"
    );
}

#[test]
fn struck_out_bold_text_keeps_its_bold_inside_the_tildes() {
    let mut inline = Inline::default();
    inline.push("a ", &Style::default());
    inline.push(
        "word",
        &Style {
            bold: true,
            struck: true,
            ..Style::default()
        },
    );
    inline.push(" here", &Style::default());
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    assert_eq!(page(vec![block_of(vec![line])]), "a ~~**word**~~ here\n");
}

#[test]
fn struck_out_text_inside_a_word_reads_between_tildes() {
    let mut inline = Inline::default();
    inline.push("1", &Style::default());
    inline.push(
        "4",
        &Style {
            struck: true,
            ..Style::default()
        },
    );
    inline.push("2%", &Style::default());
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    assert_eq!(page(vec![block_of(vec![line])]), "1~~4~~2%\n");
}

#[test]
fn emphasis_next_to_a_raised_stretch_still_reads_as_emphasis() {
    let mut inline = Inline::default();
    inline.push("a ", &Style::default());
    inline.push(
        "word",
        &Style {
            italic: true,
            ..Style::default()
        },
    );
    inline.push(
        "1",
        &Style {
            script: Script::Superscript,
            ..Style::default()
        },
    );
    inline.push(" and more text", &Style::default());
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    assert_eq!(
        page(vec![block_of(vec![line])]),
        "a *word*<sup>1</sup> and more text\n"
    );
}

const SHEET: Rect = Rect {
    x0: 0.0,
    y0: 0.0,
    x1: 600.0,
    y1: 800.0,
};

fn citing_block(mark: &str) -> Block {
    block_of(vec![scripted(&[
        ("A claim", Script::Normal),
        (mark, Script::Superscript),
        (" with more words after it", Script::Normal),
    ])])
}

fn note_block(mark: &str, text: &str) -> Block {
    let mut line = scripted(&[(mark, Script::Superscript), (" ", Script::Normal)]);
    line.text.push_str(text);
    line.runs.push(Run {
        range: line.text.len() - text.len()..line.text.len(),
        style: Style::default(),
    });
    line.size = 7.0;
    block_of(vec![line])
}

#[test]
fn a_footnote_renders_as_a_reference_and_a_definition_after_the_content() {
    let blocks = vec![body(), citing_block("1"), note_block("1", "The note.")];
    let (rendered, next) = render_from(&blocks, SHEET, Labels::default());
    assert_eq!(
        rendered,
        format!("{BODY}\n\nA claim[^1] with more words after it\n\n[^1]: The note.\n")
    );
    assert_eq!(next, Labels { link: 1, note: 2 });
}

#[test]
fn footnote_definitions_come_before_link_definitions() {
    let linked_block = block_of(vec![rich(&[
        plain("A claim"),
        linked(" site", "https://a.test/"),
    ])]);
    let mut cited = linked_block;
    if let Block::Text(text) = &mut cited {
        text.lines[0].text.push('1');
        let end = text.lines[0].text.len();
        text.lines[0].runs.push(Run {
            range: end - 1..end,
            style: Style {
                script: Script::Superscript,
                ..Style::default()
            },
        });
    }
    let blocks = vec![body(), cited, note_block("1", "Note.")];
    let rendered = render_from(&blocks, SHEET, Labels::default()).0;
    assert!(
        rendered.ends_with("\n\n[^1]: Note.\n\n[1]: https://a.test/\n"),
        "{rendered}"
    );
}

#[test]
fn footnote_labels_continue_from_the_number_a_page_is_given() {
    let blocks = vec![body(), citing_block("1"), note_block("1", "The note.")];
    let labels = Labels { link: 1, note: 4 };
    let (rendered, next) = render_from(&blocks, SHEET, labels);
    assert!(rendered.contains("claim[^4] with"), "{rendered}");
    assert!(rendered.contains("\n[^4]: The note.\n"), "{rendered}");
    assert_eq!(next.note, 5);
}

#[test]
fn an_unmatched_mark_on_a_page_with_footnotes_stays_a_superscript() {
    let blocks = vec![
        body(),
        citing_block("1"),
        citing_block("9"),
        note_block("1", "The note."),
    ];
    let rendered = render_from(&blocks, SHEET, Labels::default()).0;
    assert!(rendered.contains("A claim<sup>9</sup> with"), "{rendered}");
}

fn set(text: &str, x: f64) -> Line {
    let mut line = styled(text, 10.0, false);
    line.rect.x0 = x;
    line.rect.x1 = x + 5.0 * text.chars().count() as f64;
    line.first_word = 5.0
        * text
            .split(' ')
            .next()
            .map_or(0, |word| word.chars().count()) as f64;
    line
}

fn set_block(items: &[(&str, f64)]) -> Block {
    block_of(items.iter().map(|(text, x)| set(text, *x)).collect())
}

const FULL: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor";

#[test]
fn numbered_items_that_wrap_flush_with_their_marker_stay_one_list() {
    let first = format!("1. {FULL}");
    let second = format!("2. {FULL}");
    let rendered = page(vec![set_block(&[
        (&first, 36.0),
        ("ut labore et dolore magna", 36.0),
        (&second, 36.0),
        ("ut labore et dolore", 36.0),
        (
            "After the list a closing paragraph that is plain text and is long enough",
            36.0,
        ),
    ])]);
    assert_eq!(
        rendered,
        format!(
            "1. {FULL} ut labore et dolore magna\n2. {FULL} ut labore et dolore\n\n\
             After the list a closing paragraph that is plain text and is long enough\n"
        )
    );
}

#[test]
fn lettered_items_that_wrap_flush_with_their_marker_stay_one_list() {
    let first = format!("a) {FULL}");
    let second = format!("b) {FULL}");
    let third = format!("c) {FULL}");
    let rendered = page(vec![set_block(&[
        (&first, 36.0),
        ("ut labore", 36.0),
        (&second, 36.0),
        ("ut labore", 36.0),
        (&third, 36.0),
        ("ut labore", 36.0),
    ])]);
    assert_eq!(
        rendered,
        format!("- a) {FULL} ut labore\n- b) {FULL} ut labore\n- c) {FULL} ut labore\n")
    );
}

#[test]
fn a_flush_line_that_would_have_fitted_ends_the_list() {
    let first = format!("1. {FULL}");
    let rendered = page(vec![set_block(&[
        (&first, 36.0),
        ("ut labore", 36.0),
        ("It", 36.0),
    ])]);
    assert_eq!(rendered, format!("1. {FULL} ut labore\n\nIt\n"));
}

#[test]
fn a_flush_wrap_left_of_the_marker_ends_the_list() {
    let first = format!("1. {FULL}");
    let rendered = page(vec![set_block(&[(&first, 56.0), ("ut labore", 20.0)])]);
    assert_eq!(rendered, format!("1. {FULL}\n\nut labore\n"));
}

#[test]
fn two_lines_that_start_with_initials_stay_a_paragraph() {
    let rendered = page(vec![set_block(&[
        (
            "A. Smith wrote the first draft of this report in the spring of that year and",
            36.0,
        ),
        ("B. Jones replied with a long list of questions.", 36.0),
    ])]);
    assert_eq!(
        rendered,
        "A. Smith wrote the first draft of this report in the spring of that year and B. Jones \
         replied with a long list of questions.\n"
    );
}

#[test]
fn a_number_that_starts_a_wrapped_line_of_prose_stays_in_the_paragraph() {
    let rendered = page(vec![set_block(&[
        (
            "The committee met on several occasions and the vote was finally recorded on page",
            36.0,
        ),
        (
            "3. The result was then published for everyone to read.",
            36.0,
        ),
    ])]);
    assert_eq!(
        rendered,
        "The committee met on several occasions and the vote was finally recorded on page 3. \
         The result was then published for everyone to read.\n"
    );
}

#[test]
fn a_number_after_a_line_that_ends_a_sentence_still_starts_an_item() {
    let rendered = page(vec![set_block(&[
        (
            "The committee met on several occasions and recorded three outcomes below.",
            36.0,
        ),
        ("1. The first outcome.", 36.0),
        ("2. The second outcome.", 36.0),
    ])]);
    assert_eq!(
        rendered,
        "The committee met on several occasions and recorded three outcomes below.\n\n\
         1. The first outcome.\n2. The second outcome.\n"
    );
}

#[test]
fn short_numbered_items_of_equal_width_stay_a_list() {
    let rendered = page(vec![set_block(&[
        ("1. sub one", 36.0),
        ("2. sub two", 36.0),
    ])]);
    assert_eq!(rendered, "1. sub one\n2. sub two\n");
}

#[test]
fn a_list_of_letters_or_roman_numerals_keeps_its_markers_in_the_text() {
    let rendered = page(vec![lines_block(&["iii. third", "iv. fourth", "v. fifth"])]);
    assert_eq!(rendered, "- iii. third\n- iv. fourth\n- v. fifth\n");
    let rendered = page(vec![lines_block(&["c) third", "d) fourth"])]);
    assert_eq!(rendered, "- c) third\n- d) fourth\n");
    let rendered = page(vec![lines_block(&["B. second", "C. third"])]);
    assert_eq!(rendered, "- B. second\n- C. third\n");
}

#[test]
fn a_lettered_item_nests_under_a_numbered_one_and_keeps_its_marker() {
    let rendered = page(vec![items_at(&[
        ("1. first", 10.0),
        ("a. inner", 30.0),
        ("b. inner too", 30.0),
        ("2. second", 10.0),
    ])]);
    assert_eq!(
        rendered,
        "1. first\n   - a. inner\n   - b. inner too\n2. second\n"
    );
}

#[test]
fn circled_and_cjk_numerals_keep_their_markers_in_the_text() {
    let rendered = page(vec![lines_block(&["\u{2460} one", "\u{2461} two"])]);
    assert_eq!(rendered, "- \u{2460} one\n- \u{2461} two\n");
    let rendered = page(vec![lines_block(&[
        "\u{4E00}\u{3001}one",
        "\u{4E8C}\u{3001}two",
    ])]);
    assert_eq!(rendered, "- \u{4E00}\u{3001}one\n- \u{4E8C}\u{3001}two\n");
}

fn full(text: &str) -> Line {
    let mut line = styled(text, 10.0, false);
    line.rect.x1 = COLUMN_EDGE;
    line
}

#[test]
fn numbered_items_that_each_fill_a_line_stay_a_list_and_the_paragraph_after_stays_apart() {
    let rendered = page(vec![block_of(vec![
        full("1. first title"),
        full("2. second title"),
        full("3. third title"),
        full("After the list"),
    ])]);
    assert_eq!(
        rendered,
        "1. first title\n2. second title\n3. third title\n\nAfter the list\n"
    );
}

#[test]
fn a_number_in_a_full_line_of_prose_stays_in_it_without_a_sibling_before_it() {
    let rendered = page(vec![block_of(vec![
        full("Recorded on page"),
        full("3. The result"),
    ])]);
    assert_eq!(rendered, "Recorded on page 3. The result\n");
}

#[test]
fn lettered_items_that_each_fill_a_line_stay_prose() {
    let rendered = page(vec![block_of(vec![
        full("A. Smith wrote"),
        full("B. Jones replied"),
    ])]);
    assert_eq!(rendered, "A. Smith wrote B. Jones replied\n");
}

fn written(
    rendered: &Rendered,
    cuts: &[Range<usize>],
    first_note: usize,
    first_link: usize,
    levels: &[usize],
) -> String {
    let mut out = String::new();
    rendered.write(
        cuts,
        &mut out,
        first_note,
        &mut Links::new(first_link),
        levels,
    );
    out
}

#[test]
fn a_page_leaves_its_link_and_note_labels_to_be_filled_in() {
    let block = block_of(vec![rich(&[plain("see "), linked("a", "https://a.test/")])]);
    let (rendered, spans, _) = render_marked(&[block], &[None], &[]);
    assert_eq!(rendered.text, "see [a][]\n");
    assert_eq!(
        rendered.slots,
        vec![(8, Slot::Link(Arc::from("https://a.test/")))]
    );
    assert_eq!(spans, vec![0..9]);
    assert_eq!(
        written(&rendered, &[], 1, 5, &[]),
        "see [a][5]\n\n[5]: https://a.test/\n"
    );
}

#[test]
fn a_heading_of_a_shape_waits_for_its_level() {
    let blocks = vec![text_block("Heading text", 20.0), body()];
    let analysis = crate::heading::analyze(&blocks, 10.0);
    let shape = analysis.shapes[0].unwrap();
    let levels = [Some(Level::Shape(shape)), None];
    let (rendered, spans, _) = render_marked(&blocks, &levels, &[]);
    assert_eq!(rendered.slots, vec![(0, Slot::Level(shape))]);
    assert_eq!(spans[0], 0..13);
    assert_eq!(
        written(&rendered, &[], 1, 1, &[3]),
        format!("### Heading text\n\n{BODY}\n")
    );
    let span = 0..13;
    assert_eq!(rendered.levels(&[], |_| Some(2)), Some(vec![2]));
    assert_eq!(rendered.levels(&[], |_| None), None);
    assert_eq!(
        rendered.levels(std::slice::from_ref(&span), |_| None),
        Some(Vec::new())
    );
}

#[test]
fn footnote_labels_start_where_the_pages_before_left_off() {
    let rendered = Rendered {
        text: "word[^] more\n\n[^]: the note\n".to_string(),
        slots: vec![(6, Slot::Note(0)), (16, Slot::Note(0))],
    };
    assert_eq!(
        written(&rendered, &[], 4, 1, &[]),
        "word[^4] more\n\n[^4]: the note\n"
    );
}

#[test]
fn cutting_a_page_leaves_out_the_stretches_and_the_slots_in_them() {
    let url: Arc<str> = Arc::from("https://a.test/");
    let rendered = Rendered {
        text: "one\n\ntwo [x][]\n\nthree [y][]\n".to_string(),
        slots: vec![
            (13, Slot::Link(Arc::clone(&url))),
            (26, Slot::Link(Arc::from("https://b.test/"))),
        ],
    };
    let middle = 3..14;
    let cuts = std::slice::from_ref(&middle);
    let cut = rendered.cut(cuts);
    assert_eq!(cut.text, "one\n\nthree [y][]\n");
    assert_eq!(
        cut.slots,
        vec![(15, Slot::Link(Arc::from("https://b.test/")))]
    );
    assert_eq!(
        written(&rendered, cuts, 1, 1, &[]),
        "one\n\nthree [y][1]\n\n[1]: https://b.test/\n"
    );
    assert_eq!(
        written(&rendered, cuts, 1, 1, &[]),
        written(&cut, &[], 1, 1, &[])
    );
    assert_eq!(rendered.cut(&[]), rendered);
}

#[test]
fn many_brackets_and_underscores_cost_in_step_with_their_number() {
    let line = |count: usize| "a_b [c] _d_ ]x[ `e` ".repeat(count);
    let work_for = |count: usize| {
        let text = line(count);
        crate::work::measure(|| render(&[body(), text_block(&text, 10.0)])).1
    };
    let (small, large) = (work_for(300), work_for(2_400));
    assert!(large <= 10 * small, "{small} then {large}");
}

fn column_of(items: &[(&str, f64, f64)]) -> Block {
    block_of(
        items
            .iter()
            .map(|(text, x, baseline)| {
                let mut line = at(text, *x);
                line.baseline = *baseline;
                line
            })
            .collect(),
    )
}

#[test]
fn a_list_that_goes_on_in_the_next_column_starts_over_at_the_first_level() {
    let rendered = page(vec![
        column_of(&[("- one", 10.0, 90.0), ("- two", 10.0, 70.0)]),
        column_of(&[("- three", 210.0, 90.0), ("- four", 210.0, 70.0)]),
    ]);
    assert_eq!(rendered, "- one\n- two\n\n- three\n- four\n");
}

#[test]
fn a_numbered_list_keeps_its_numbers_into_the_next_column() {
    let rendered = page(vec![
        column_of(&[("1. one", 10.0, 90.0), ("2. two", 10.0, 70.0)]),
        column_of(&[("3. three", 210.0, 90.0), ("4. four", 210.0, 70.0)]),
    ]);
    assert_eq!(rendered, "1. one\n2. two\n\n3. three\n4. four\n");
}

#[test]
fn nesting_inside_a_column_still_follows_the_markers_of_that_column() {
    let rendered = page(vec![
        column_of(&[("- one", 10.0, 90.0), ("- two", 10.0, 70.0)]),
        column_of(&[
            ("- three", 210.0, 90.0),
            ("- inner", 230.0, 70.0),
            ("- four", 210.0, 50.0),
        ]),
    ]);
    assert_eq!(rendered, "- one\n- two\n\n- three\n  - inner\n- four\n");
}

#[test]
fn numbered_items_set_side_by_side_in_a_row_are_one_flat_list() {
    let rendered = page(vec![column_of(&[
        ("1. k", 100.0, 90.0),
        ("2. 2k", 170.0, 90.0),
        ("3. 3k", 240.0, 89.9),
    ])]);
    assert_eq!(rendered, "1. k\n2. 2k\n3. 3k\n");
}

#[test]
fn items_each_lower_than_the_one_before_nest_by_their_markers_alone() {
    let rendered = page(vec![
        column_of(&[("- one", 10.0, 90.0)]),
        column_of(&[("- inner", 30.0, 70.0)]),
    ]);
    assert_eq!(rendered, "- one\n  - inner\n");
}

#[test]
fn a_fill_in_blank_that_ends_an_item_or_a_paragraph_is_left_out() {
    let rendered = page(vec![
        lines_block(&["1. Record the question being investigated. ________________"]),
        text_block("Name of the student ________", 10.0),
    ]);
    assert_eq!(
        rendered,
        "1. Record the question being investigated.\n\nName of the student\n"
    );
}

#[test]
fn an_item_that_is_only_a_blank_keeps_it() {
    let rendered = page(vec![lines_block(&["\u{2022} ________"])]);
    assert_eq!(rendered, "- \\________\n");
}

fn stacked(parts: &[Part], baseline: f64) -> Block {
    let mut line = rich(parts);
    line.baseline = baseline;
    line.font = Arc::new(FontStyle {
        bold: parts.iter().any(|part| part.1),
        ..FontStyle::default()
    });
    block_of(vec![line])
}

const QUOTE: [&str; 3] = [
    "There were instances when women were humiliated in public and on",
    "social media after they were labelled as part of the community",
    "of condemning the act",
];

#[test]
fn a_bold_quotation_broken_into_stacked_blocks_keeps_its_bold() {
    let rendered = page(vec![
        stacked(&[bold(QUOTE[0])], 500.0),
        stacked(&[bold(QUOTE[1])], 488.0),
        stacked(&[bold(QUOTE[2]), plain(" .")], 476.0),
    ]);
    assert_eq!(
        rendered,
        format!(
            "**{}**\n\n**{}**\n\n**{}** .\n",
            QUOTE[0], QUOTE[1], QUOTE[2]
        )
    );
}

#[test]
fn stacked_blocks_that_are_bold_throughout_render_plain() {
    let rendered = page(vec![
        stacked(&[bold(QUOTE[0])], 500.0),
        stacked(&[bold(QUOTE[1])], 488.0),
    ]);
    assert_eq!(rendered, format!("{}\n\n{}\n", QUOTE[0], QUOTE[1]));
}

#[test]
fn a_bold_block_apart_from_a_mixed_one_renders_plain() {
    let rendered = page(vec![
        stacked(&[bold(QUOTE[0])], 500.0),
        stacked(&[bold(QUOTE[2]), plain(" .")], 300.0),
    ]);
    assert_eq!(rendered, format!("{}\n\n**{}** .\n", QUOTE[0], QUOTE[2]));
}

pub(super) fn code_block(rows: &[(&str, f64, f64)], size: f64) -> Block {
    let lines = rows
        .iter()
        .map(|&(text, x0, baseline)| {
            let mut line = styled(text, size, false);
            line.baseline = baseline;
            line.rect.x0 = x0;
            line.rect.x1 = x0 + 6.0 * text.len() as f64;
            line.mono = Some(Box::new(crate::layout::Mono {
                x0,
                pitch: 6.0,
                cells: text.len(),
                text: text.to_string(),
                listed: false,
                wraps: false,
            }));
            line
        })
        .collect();
    let Block::Text(block) = block_of(lines) else {
        unreachable!()
    };
    Block::Text(TextBlock {
        code: true,
        ..block
    })
}

#[test]
fn a_code_block_is_fenced_with_each_line_on_its_own_line_and_its_indentation() {
    let block = code_block(
        &[
            ("fn main() {", 50.0, 100.0),
            ("let x = 1;", 74.0, 88.0),
            ("}", 50.0, 76.0),
        ],
        10.0,
    );

    assert_eq!(
        page(vec![block]),
        "```\nfn main() {\n    let x = 1;\n}\n```\n"
    );
}

#[test]
fn a_code_block_keeps_a_gap_of_a_line_pitch_as_a_blank_line() {
    let block = code_block(&[("a();", 50.0, 100.0), ("b();", 50.0, 76.0)], 10.0);

    assert_eq!(page(vec![block]), "```\na();\n\nb();\n```\n");
}

#[test]
fn a_code_block_set_with_paragraph_spacing_takes_its_own_step_for_one_line() {
    let block = code_block(
        &[
            ("a();", 50.0, 100.0),
            ("b();", 50.0, 76.0),
            ("c();", 50.0, 52.0),
            ("d();", 50.0, 4.0),
        ],
        10.0,
    );

    assert_eq!(page(vec![block]), "```\na();\nb();\nc();\n\nd();\n```\n");
}

#[test]
fn a_code_block_is_not_escaped() {
    let block = code_block(&[("# not *a* _head_ [x](y) 1. <b>", 50.0, 100.0)], 10.0);

    assert_eq!(
        page(vec![block]),
        "```\n# not *a* _head_ [x](y) 1. <b>\n```\n"
    );
}

#[test]
fn the_fence_is_longer_than_any_run_of_backticks_in_the_block() {
    let block = code_block(&[("echo ```x``` `y`", 50.0, 100.0)], 10.0);

    assert_eq!(page(vec![block]), "````\necho ```x``` `y`\n````\n");
}

#[test]
fn a_code_block_is_never_a_heading_or_a_list_item() {
    let block = code_block(
        &[("- item (a);", 50.0, 100.0), ("- more (b);", 50.0, 88.0)],
        24.0,
    );

    assert_eq!(page(vec![block]), "```\n- item (a);\n- more (b);\n```\n");
}

#[test]
fn prose_after_a_code_block_is_not_joined_to_it() {
    let block = code_block(&[("go();", 50.0, 100.0)], 10.0);

    assert_eq!(
        page(vec![block, text_block("After it.", 10.0)]),
        "```\ngo();\n```\n\nAfter it.\n"
    );
}

fn picture(alt: &str) -> Block {
    Block::Image(crate::layout::Picture {
        rect: Rect::default(),
        alt: alt.to_string(),
    })
}

#[test]
fn a_picture_is_an_image_with_no_target_between_its_blocks() {
    let page = [
        text_block(BODY, 10.0),
        picture("A chart"),
        text_block(BODY, 10.0),
    ];
    let (out, _) = render_page(&page, &[None, None, None], &[], 1);
    assert_eq!(out, format!("{BODY}\n\n![A chart]()\n\n{BODY}\n"));
}

#[test]
fn text_that_starts_like_an_image_is_still_escaped_beside_a_picture() {
    let page = [picture("A chart"), text_block("![a](b) and more", 10.0)];
    let (out, _) = render_page(&page, &[None, None], &[], 1);
    assert_eq!(out, "![A chart]()\n\n!\\[a\\](b) and more\n");
}

#[test]
fn a_picture_never_takes_a_heading_level_or_a_list_marker() {
    let page = [picture("1. first"), picture("# title")];
    let (out, _) = render_page(&page, &[None, None], &[], 1);
    assert_eq!(out, "![1. first]()\n\n![# title]()\n");
}

fn column_line(text: &str, x0: f64, x1: f64, baseline: f64) -> Line {
    let mut line = styled(text, 10.0, false);
    line.rect = Rect {
        x0,
        y0: baseline - 2.0,
        x1,
        y1: baseline + 8.0,
    };
    line.baseline = baseline;
    line.first_word = 30.0;
    line
}

fn column(texts: &[&str], x0: f64, top: f64, last_x1: f64) -> Block {
    let count = texts.len();
    let lines: Vec<Line> = texts
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let x1 = if at + 1 == count { last_x1 } else { x0 + 200.0 };
            column_line(text, x0, x1, top - 12.0 * at as f64)
        })
        .collect();
    let Block::Text(mut block) = block_of(lines) else {
        unreachable!()
    };
    block.rect.x1 = x0 + 200.0;
    Block::Text(block)
}

fn two_columns(left_end: &str, right_start: &str) -> String {
    let left = column(
        &["one two three", "four five six", left_end],
        50.0,
        300.0,
        250.0,
    );
    let right = column(
        &[right_start, "ten eleven twelve", "thirteen."],
        300.0,
        300.0,
        380.0,
    );
    render(&[left, right])
}

#[test]
fn a_paragraph_that_runs_on_past_a_column_break_is_one_paragraph() {
    assert_eq!(
        two_columns("seven eight", "nine and ten"),
        "one two three four five six seven eight nine and ten ten eleven twelve thirteen.\n"
    );
}

#[test]
fn a_column_that_ends_a_sentence_leaves_the_next_paragraph_apart() {
    assert_eq!(
        two_columns("seven eight.", "Nine and ten"),
        "one two three four five six seven eight.\n\nNine and ten ten eleven twelve thirteen.\n"
    );
}

#[test]
fn a_word_hyphenated_across_a_column_break_is_joined() {
    assert!(two_columns("seven ei-", "ght and ten").contains("seven eight and ten"));
}

fn worded(text: &str, x: f64, baseline: f64) -> Line {
    let mut line = set(text, x);
    line.baseline = baseline;
    let mut left = x;
    line.words = text
        .split(' ')
        .map(|word| {
            let width = 5.0 * word.chars().count() as f64;
            let span = (left, left + width);
            left += width + 5.0;
            span
        })
        .collect();
    line
}

#[test]
fn a_lone_line_between_an_item_and_the_next_one_reads_as_part_of_the_item() {
    let rendered = page(vec![
        block_of(vec![worded("1. First item", 36.0, 500.0)]),
        block_of(vec![worded("A note on the first item.", 51.0, 480.0)]),
        block_of(vec![worded("2. Second item", 36.0, 460.0)]),
    ]);
    assert_eq!(
        rendered,
        "1. First item\n\n   A note on the first item.\n2. Second item\n"
    );
    let rendered = page(vec![
        block_of(vec![worded("1. First item", 36.0, 500.0)]),
        block_of(vec![worded("A note after the list.", 51.0, 480.0)]),
    ]);
    assert_eq!(rendered, "1. First item\n\nA note after the list.\n");
}

#[test]
fn a_sub_item_right_under_a_short_item_in_its_block_nests_under_it() {
    let Block::Text(mut pair) = block_of(vec![
        worded("1. Prepare the room", 36.0, 500.0),
        worded("1.1. Clear floor", 54.0, 486.0),
    ]) else {
        unreachable!()
    };
    pair.rect.x1 = pair.lines[1].rect.x1;
    let rendered = page(vec![
        Block::Text(pair),
        block_of(vec![worded("1.2. Cover the furniture", 54.0, 472.0)]),
        block_of(vec![worded("2. Paint the walls", 36.0, 458.0)]),
    ]);
    assert_eq!(
        rendered,
        "1. Prepare the room\n   - 1.1. Clear floor\n   - 1.2. Cover the furniture\n2. Paint the walls\n"
    );
}

#[test]
fn an_initial_opening_the_wrapped_line_of_an_item_stays_in_its_text() {
    let Block::Text(mut item) = block_of(vec![
        worded(
            "1. Results were reported in the survey carried out by",
            36.0,
            500.0,
        ),
        worded("A. Smith and the team.", 48.0, 486.0),
    ]) else {
        unreachable!()
    };
    item.rect.x1 = item.lines[0].rect.x1;
    let rendered = page(vec![
        Block::Text(item),
        block_of(vec![worded("2. Paint the walls", 36.0, 472.0)]),
    ]);
    assert_eq!(
        rendered,
        "1. Results were reported in the survey carried out by A. Smith and the team.\n2. Paint the walls\n"
    );
}
