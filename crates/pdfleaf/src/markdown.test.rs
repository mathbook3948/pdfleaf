use super::*;
use crate::layout::Cell;
use crate::layout::Rect;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::text::FontStyle;
use std::sync::Arc;

const BODY: &str =
    "Plain running text that is long enough to be the body of the page and not a title.";

fn styled(text: &str, size: f64, bold: bool) -> Line {
    Line {
        text: text.to_string(),
        rect: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: size,
        },
        baseline: 0.0,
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
        .unwrap_or_default();
    Block::Text(TextBlock { lines, rect })
}

fn text_block(text: &str, size: f64) -> Block {
    block_of(vec![styled(text, size, false)])
}

fn bold_block(text: &str, size: f64) -> Block {
    block_of(vec![styled(text, size, true)])
}

fn body() -> Block {
    text_block(BODY, 10.0)
}

fn lines_block(texts: &[&str]) -> Block {
    block_of(texts.iter().map(|text| styled(text, 10.0, false)).collect())
}

fn page(blocks: Vec<Block>) -> String {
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
    let two = block_of(vec![
        styled("Bold one", 10.0, true),
        styled("Bold two", 10.0, true),
    ]);
    let rendered = render(&[body(), two]);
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
    let rendered = page(vec![lines_block(&[
        "\u{2022} first item that",
        "wraps onto a second line",
        "\u{2022} second",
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
    let rendered = page(vec![lines_block(&["1. first", "2) second"])]);
    assert_eq!(rendered, "1. first\n2. second\n");
}

#[test]
fn a_number_with_digits_after_the_dot_is_not_a_list_item() {
    let rendered = page(vec![lines_block(&["3.5 is a number"])]);
    assert_eq!(rendered, "3.5 is a number\n");
}

#[test]
fn consecutive_list_items_are_one_newline_apart_and_other_items_a_blank_line() {
    let rendered = page(vec![lines_block(&[
        "Intro text",
        "- one",
        "- two",
        "ignored by the list",
    ])]);
    assert_eq!(rendered, "Intro text\n\n- one\n- two ignored by the list\n");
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
        "a \\*star\\* \\`tick\\` \\<tag> \\[link\\](x) b\\\\c\n"
    );
}

#[test]
fn a_paragraph_starting_like_markdown_structure_is_escaped() {
    for (text, expected) in [
        ("# not a title", "\\# not a title\n"),
        ("> not a quote", "\\> not a quote\n"),
        ("| not a table |", "\\| not a table |\n"),
    ] {
        assert_eq!(page(vec![text_block(text, 10.0)]), expected);
    }
}

#[test]
fn a_dash_or_number_at_the_start_of_a_line_is_escaped_so_it_stays_text() {
    assert_eq!(escape_line_start("- x"), "\\- x");
    assert_eq!(escape_line_start("+ x"), "\\+ x");
    assert_eq!(escape_line_start("1. x"), "1\\. x");
    assert_eq!(escape_line_start("2) x"), "2\\) x");
}

#[test]
fn plain_text_is_not_escaped() {
    assert_eq!(escape_line_start("plain - text 1."), "plain - text 1.");
    assert_eq!(escape_inline("plain text"), "plain text");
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
    let rendered = render(&[text_block("Table below.", 14.0), body()]);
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
    assert_eq!(escape_line_start("2024. A year"), "2024\\. A year");
}

fn table_of(rows: &[&[&str]]) -> Block {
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
        "| a\\|b | \\*c\\* |\n| --- | --- |\n| \\[d\\] | e |\n"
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
