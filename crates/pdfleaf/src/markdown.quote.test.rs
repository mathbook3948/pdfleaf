use super::tests::block_of;
use super::tests::styled;
use super::*;
use crate::layout::Rect;

fn line(text: &str, x0: f64, x1: f64, y: f64) -> Line {
    let mut line = styled(text, 10.0, false);
    line.rect.x0 = x0;
    line.rect.x1 = x1;
    line.rect.y0 = y;
    line.rect.y1 = y + 10.0;
    line.first_word = 30.0;
    line
}

fn block(rows: &[(&str, f64, f64)], top: f64) -> Block {
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .map(|(at, (text, x0, x1))| line(text, *x0, *x1, top + 12.0 * at as f64))
        .collect();
    let rect = lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap();
    let Block::Text(mut text) = block_of(lines) else {
        unreachable!()
    };
    text.rect = rect;
    Block::Text(text)
}

fn body(top: f64) -> Block {
    block(
        &[
            ("The body text runs the full width", 90.0, 500.0),
            ("of the page and wraps here", 90.0, 500.0),
            ("and stops short.", 90.0, 200.0),
        ],
        top,
    )
}

fn set_in(top: f64, right: f64) -> Block {
    block(
        &[
            ("A quotation set in", 140.0, right),
            ("from both sides", 140.0, right),
            ("ends.", 140.0, 180.0),
        ],
        top,
    )
}

#[test]
fn a_paragraph_set_in_on_both_sides_is_a_block_quote() {
    let blocks = [body(0.0), set_in(50.0, 450.0), body(100.0)];
    assert_eq!(
        render(&blocks),
        "The body text runs the full width of the page and wraps here and stops short.\n\n\
         > A quotation set in from both sides ends.\n\n\
         The body text runs the full width of the page and wraps here and stops short.\n"
    );
}

#[test]
fn a_paragraph_set_in_only_on_the_left_stays_plain() {
    let blocks = [body(0.0), set_in(50.0, 500.0), body(100.0)];
    assert!(!render(&blocks).contains("> "));
}

#[test]
fn a_single_set_in_line_stays_plain() {
    let single = block(&[("A short line set in", 140.0, 450.0)], 50.0);
    let blocks = [body(0.0), single, body(100.0)];
    assert!(!render(&blocks).contains("> "));
}

#[test]
fn a_quote_that_starts_with_a_marker_character_is_escaped_inside_the_quote() {
    let quote = block(
        &[
            ("# not a heading but", 140.0, 450.0),
            ("a quotation that goes", 140.0, 450.0),
            ("on.", 140.0, 160.0),
        ],
        50.0,
    );
    let rendered = render(&[body(0.0), quote, body(100.0)]);
    assert!(rendered.contains("\n> \\# not a heading but a quotation that goes on.\n"));
}

#[test]
fn quote_paragraphs_in_a_row_stay_one_block_quote() {
    let blocks = [
        body(0.0),
        set_in(50.0, 450.0),
        set_in(90.0, 450.0),
        body(130.0),
    ];
    let rendered = render(&blocks);
    let quote = "> A quotation set in from both sides ends.";
    assert!(rendered.contains(&format!("{quote}\n>\n{quote}\n")));
}

#[test]
fn a_two_line_set_in_paragraph_stays_plain() {
    let two = block(
        &[
            ("A quotation set in", 140.0, 450.0),
            ("from both sides.", 140.0, 300.0),
        ],
        50.0,
    );
    assert!(!render(&[body(0.0), two, body(100.0)]).contains("> "));
}

#[test]
fn a_paragraph_set_in_more_on_one_side_stays_plain() {
    let blocks = [body(0.0), set_in(50.0, 400.0), body(100.0)];
    assert!(!render(&blocks).contains("> "));
}

#[test]
fn a_ragged_quote_whose_longest_line_ends_a_word_short_of_the_measure_is_found() {
    let quote = block(
        &[
            ("A quotation set in", 140.0, 435.0),
            ("from both sides", 140.0, 430.0),
            ("ends.", 140.0, 180.0),
        ],
        50.0,
    );
    let rendered = render(&[body(0.0), quote, body(100.0)]);
    assert!(rendered.contains("> A quotation set in from both sides ends."));
}

#[test]
fn a_block_set_in_more_on_the_right_than_its_fit_allows_stays_plain() {
    let quote = block(
        &[
            ("A quotation set in", 140.0, 400.0),
            ("from both sides", 140.0, 395.0),
            ("ends.", 140.0, 180.0),
        ],
        50.0,
    );
    assert!(!render(&[body(0.0), quote, body(100.0)]).contains("> "));
}

#[test]
fn a_set_in_block_against_a_picture_stays_plain() {
    let Block::Text(mut caption) = set_in(50.0, 450.0) else {
        unreachable!()
    };
    caption.captions = true;
    let blocks = [body(0.0), Block::Text(caption), body(100.0)];
    assert!(!render(&blocks).contains("> "));
}

#[test]
fn a_quote_with_an_indented_first_line_is_a_block_quote() {
    let quote = block(
        &[
            ("A quotation set in", 175.0, 450.0),
            ("from both sides", 140.0, 450.0),
            ("ends.", 140.0, 180.0),
        ],
        50.0,
    );
    let blocks = [body(0.0), quote, body(100.0)];
    assert!(render(&blocks).contains("> A quotation set in from both sides ends."));
}

#[test]
fn a_second_line_that_starts_left_of_the_third_by_a_margin_stays_plain() {
    let quote = block(
        &[
            ("A quotation set in", 140.0, 450.0),
            ("from both sides", 140.0, 450.0),
            ("ends.", 180.0, 220.0),
        ],
        50.0,
    );
    let blocks = [body(0.0), quote, body(100.0)];
    assert!(!render(&blocks).contains("> "));
}

#[test]
fn a_quote_right_after_a_list_is_measured_against_the_body_before_the_list() {
    let item = block(&[("\u{2022} An item of the list", 100.0, 300.0)], 50.0);
    let blocks = [body(0.0), item, set_in(80.0, 450.0)];
    let rendered = render(&blocks);
    assert!(
        rendered.ends_with("> A quotation set in from both sides ends.\n"),
        "{rendered}"
    );
}

#[test]
fn a_paragraph_reaching_the_measure_after_a_list_stays_out_of_a_quote() {
    let item = block(&[("\u{2022} An item of the list", 100.0, 300.0)], 50.0);
    let blocks = [body(0.0), item, set_in(80.0, 500.0)];
    assert!(!render(&blocks).contains("> "));
}

fn item(text: &str, top: f64) -> Block {
    let mut block = block(&[(text, 100.0, 300.0)], top);
    if let Block::Text(text) = &mut block {
        text.lines[0].words = vec![(100.0, 105.0), (115.0, 130.0), (135.0, 160.0)];
    }
    block
}

fn set_in_from_item(top: f64) -> Block {
    block(
        &[
            ("A quotation set in", 165.0, 450.0),
            ("from both sides", 165.0, 450.0),
            ("ends.", 165.0, 200.0),
        ],
        top,
    )
}

#[test]
fn a_quote_between_two_items_set_in_from_the_item_text_is_quoted_in_the_item() {
    let blocks = [
        body(0.0),
        item("\u{2022} An item", 50.0),
        set_in_from_item(70.0),
        item("\u{2022} Another item", 110.0),
    ];
    let rendered = render(&blocks);
    assert!(
        rendered
            .contains("- An item\n\n  > A quotation set in from both sides ends.\n- Another item"),
        "{rendered}"
    );
}

#[test]
fn a_quote_set_in_from_the_item_text_after_the_last_item_stays_out_of_the_list() {
    let blocks = [
        body(0.0),
        item("\u{2022} An item", 50.0),
        set_in_from_item(70.0),
        body(110.0),
    ];
    let rendered = render(&blocks);
    assert!(!rendered.contains("  > "), "{rendered}");
}
