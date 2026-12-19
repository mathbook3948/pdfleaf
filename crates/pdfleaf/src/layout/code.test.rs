use super::*;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

const PITCH: f64 = 6.0;

fn line(text: &str, x0: f64, baseline: f64, mono: Option<Mono>) -> Line {
    let width = mono.as_ref().map_or(text.len() as f64 * 5.0, |mono| {
        mono.cells as f64 * mono.pitch
    });
    Line {
        mono: mono.map(Box::new),
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.into(),
        runs: plain_runs(text),
        rect: Rect {
            x0,
            y0: baseline - 2.0,
            x1: x0 + width,
            y1: baseline + 8.0,
        },
        baseline,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
        first_word: 10.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
    }
}

fn mono_at(text: &str, x0: f64) -> Mono {
    Mono {
        x0,
        pitch: PITCH,
        cells: text.chars().count(),
        text: text.into(),
        listed: false,
        wraps: false,
    }
}

fn code(text: &str, x0: f64, baseline: f64) -> Line {
    line(text, x0, baseline, Some(mono_at(text, x0)))
}

fn prose(text: &str, baseline: f64) -> Line {
    line(text, 50.0, baseline, None)
}

fn body(top: f64) -> Vec<Line> {
    vec![
        prose("The function below reads a page and returns its text.", top),
        prose(
            "It is called once for every page of the document.",
            top - 12.0,
        ),
    ]
}

fn texts(blocks: &[TextBlock]) -> Vec<Vec<String>> {
    blocks
        .iter()
        .map(|block| {
            block
                .lines
                .iter()
                .filter_map(|line| line.mono.as_ref().map(|mono| mono.text.clone()))
                .collect()
        })
        .collect()
}

fn listing() -> Vec<Line> {
    vec![
        code("fn main() {", 50.0, 600.0),
        code("let x = 1;", 50.0 + 4.0 * PITCH, 588.0),
        code("}", 50.0, 576.0),
    ]
}

fn comments(listed: bool) -> Vec<Line> {
    let rows = [
        "local x = 1          -- start",
        "local y = x + 2      -- add two",
        "for i = 1, 10 do     -- loop",
        "  y = y * i          -- scale",
        "end                  -- done",
    ];
    rows.iter()
        .enumerate()
        .map(|(at, text)| {
            let mut found = code(text, 50.0, 600.0 - 12.0 * at as f64);
            if let Some(mono) = found.mono.as_mut() {
                mono.listed = listed;
            }
            found
        })
        .collect()
}

#[test]
fn lines_the_column_pass_marked_as_code_are_a_listing_without_symbols_or_indent_tests() {
    let (blocks, rest) = detect(comments(true));
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].lines.len(), 5);
    assert!(blocks[0].code);
    assert!(rest.is_empty());
}

#[test]
fn the_same_lines_unmarked_stay_prose() {
    let (blocks, rest) = detect(comments(false));
    assert!(blocks.is_empty());
    assert_eq!(rest.len(), 5);
}

#[test]
fn consecutive_monospace_lines_among_prose_make_one_code_block() {
    let mut lines = body(700.0);
    lines.extend(listing());

    let (blocks, rest) = detect(lines);

    assert_eq!(texts(&blocks), vec![vec!["fn main() {", "let x = 1;", "}"]]);
    assert!(blocks[0].code);
    assert_eq!(rest.len(), 2);
}

#[test]
fn a_line_a_gap_cut_in_two_is_whole_again_when_the_gap_fills_columns() {
    let mut lines = body(700.0);
    lines.extend([
        code("fn main() {", 50.0, 600.0),
        code("let x = 1;", 50.0 + 4.0 * PITCH, 588.0),
        code("// note", 50.0 + 20.0 * PITCH, 588.0),
        code("}", 50.0, 576.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(
        texts(&blocks),
        vec![vec!["fn main() {", "let x = 1;      // note", "}"]]
    );
}

#[test]
fn a_page_with_no_monospace_line_is_left_as_it_is() {
    let lines = body(700.0);

    let (blocks, rest) = detect(lines.clone());

    assert!(blocks.is_empty());
    assert_eq!(rest, lines);
}

fn typed(paragraphs: &[&str], width: usize, indent: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut baseline = 700.0;
    for paragraph in paragraphs {
        let mut row = String::new();
        let mut first = true;
        let mut rows: Vec<(String, bool)> = Vec::new();
        for word in paragraph.split(' ') {
            let room = width - if first { indent } else { 0 };
            if !row.is_empty() && row.chars().count() + 1 + word.chars().count() > room {
                rows.push((std::mem::take(&mut row), first));
                first = false;
            }
            if !row.is_empty() {
                row.push(' ');
            }
            row.push_str(word);
        }
        rows.push((row, first));
        for (text, opens) in rows {
            let x0 = 50.0 + if opens { indent as f64 * PITCH } else { 0.0 };
            lines.push(code(&text, x0, baseline));
            baseline -= 12.0;
        }
        baseline -= 12.0;
    }
    lines
}

const LETTER: [&str; 3] = [
    "Thank you for your letter of the fourth (received yesterday); we have looked into the \
     matter and confirm that the order was shipped on Monday by the usual carrier.",
    "Should the parcel not arrive by the end of the week (Saturday at the latest), please \
     write to us again; we will then trace it with the carrier = at no cost to you.",
    "We are sorry for the delay, and we hope to serve you again soon; your custom is valued, \
     and the shop (as always) stands behind what it sells.",
];

#[test]
fn a_page_with_no_prose_is_code_when_its_own_lines_break_where_the_writer_chose() {
    let (blocks, rest) = detect(listing());

    assert_eq!(texts(&blocks), vec![vec!["fn main() {", "let x = 1;", "}"]]);
    assert!(rest.is_empty());
}

#[test]
fn a_page_with_a_few_words_of_other_text_is_code_when_its_own_lines_say_so() {
    let mut lines = vec![prose("Page 1", 700.0), prose("Draft", 688.0)];
    lines.extend(listing());

    let (blocks, rest) = detect(lines);

    assert_eq!(blocks.len(), 1);
    assert_eq!(rest.len(), 2);
}

#[test]
fn a_page_of_typed_paragraphs_is_prose_though_it_is_indented_and_holds_brackets() {
    let lines = typed(&LETTER, 44, 5);

    let (blocks, rest) = detect(lines.clone());

    assert!(blocks.is_empty());
    assert_eq!(rest.len(), lines.len());
}

#[test]
fn a_plain_text_dump_of_paragraphs_is_prose() {
    let lines = typed(&LETTER, 44, 0);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_page_of_one_line_with_no_prose_is_not_code() {
    let (blocks, _) = detect(vec![code("let x = 1;", 50.0, 600.0)]);

    assert!(blocks.is_empty());
}

#[test]
fn a_listing_with_no_prose_at_a_smaller_size_than_a_footer_is_code() {
    let mut lines = listing();
    let mut footer = prose("Page 2", 40.0);
    footer.size = 8.0;
    lines.push(footer);

    let (blocks, _) = detect(lines);

    assert_eq!(blocks.len(), 1);
}

#[test]
fn monospace_lines_with_no_code_symbol_are_not_code() {
    let mut lines = body(700.0);
    lines.extend([
        code("MEMORANDUM", 50.0, 600.0),
        code("to the staff", 50.0, 588.0),
    ]);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_line_of_other_text_between_two_listings_keeps_them_apart() {
    let mut lines = body(700.0);
    lines.extend([
        code("a = 1;", 50.0, 600.0),
        code("b = 2;", 50.0, 588.0),
        prose("And then the next one.", 574.0),
        code("c = 3;", 50.0, 560.0),
        code("d = 4;", 50.0, 548.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(
        texts(&blocks),
        vec![vec!["a = 1;", "b = 2;"], vec!["c = 3;", "d = 4;"]]
    );
}

#[test]
fn one_monospace_line_under_a_paragraph_of_its_size_is_its_tail_not_code() {
    let mut lines = body(700.0);
    lines.push(code("page_text(x);", 50.0, 676.0));

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn one_monospace_line_set_apart_from_the_paragraph_is_code() {
    let mut lines = body(700.0);
    lines.push(code("$ cargo run", 50.0, 650.0));

    let (blocks, _) = detect(lines);

    assert_eq!(texts(&blocks), vec![vec!["$ cargo run"]]);
}

#[test]
fn monospace_items_of_a_list_are_not_code() {
    let mut lines = body(700.0);
    lines.extend([
        code("- first (a);", 50.0, 600.0),
        code("- second (b);", 50.0, 588.0),
    ]);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_listing_set_larger_than_the_body_is_not_code() {
    let mut lines = body(700.0);
    let mut big = code("main() {", 50.0, 600.0);
    big.size = 20.0;
    lines.push(big);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_monospace_line_beside_a_column_of_prose_does_not_join_its_block() {
    let mut lines = body(700.0);
    lines.extend([
        code("a = 1;", 50.0, 600.0),
        code("b = 2;", 50.0, 588.0),
        code("c = 3;", 300.0, 576.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(
        texts(&blocks),
        vec![vec!["a = 1;", "b = 2;"], vec!["c = 3;"]]
    );
}

#[test]
fn python_with_few_symbols_is_code_by_its_indentation() {
    let mut lines = body(700.0);
    lines.extend([
        code("def greet(name):", 50.0, 600.0),
        code("if name:", 50.0 + 4.0 * PITCH, 588.0),
        code("return name", 50.0 + 8.0 * PITCH, 576.0),
        code("for p in people:", 50.0, 552.0),
        code("show p", 50.0 + 4.0 * PITCH, 540.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].lines.len(), 5);
}

#[test]
fn imports_a_class_and_a_pass_are_code_by_their_indentation() {
    let mut lines = body(700.0);
    lines.extend([
        code("import os", 50.0, 600.0),
        code("import sys", 50.0, 588.0),
        code("class Loader:", 50.0, 576.0),
        code("pass", 50.0 + 4.0 * PITCH, 564.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(blocks.len(), 1);
}

#[test]
fn an_indented_line_after_a_colon_is_not_code_without_the_colon() {
    let mut lines = body(700.0);
    lines.extend([
        code("import os", 50.0, 600.0),
        code("import sys", 50.0, 588.0),
        code("pass", 50.0 + 4.0 * PITCH, 576.0),
    ]);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_single_indented_line_is_not_enough_for_code_with_no_symbol() {
    let mut lines = body(700.0);
    lines.extend([
        code("Usage here", 50.0, 600.0),
        code("and there", 50.0 + 4.0 * PITCH, 588.0),
    ]);

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_centered_formula_in_a_fixed_font_is_not_code() {
    let mut lines = body(700.0);
    lines.push(code("f(x) = x^2 + 2x + 1", 200.0, 650.0));

    let (blocks, _) = detect(lines);

    assert!(blocks.is_empty());
}

#[test]
fn a_single_line_at_the_left_edge_of_the_column_with_a_semicolon_is_code() {
    let mut lines = body(700.0);
    lines.push(code("let x = 1;", 50.0, 650.0));

    let (blocks, _) = detect(lines);

    assert_eq!(texts(&blocks), vec![vec!["let x = 1;"]]);
}

#[test]
fn a_centered_single_line_with_a_semicolon_is_code() {
    let mut lines = body(700.0);
    lines.push(code("let x = 1;", 200.0, 650.0));

    let (blocks, _) = detect(lines);

    assert_eq!(texts(&blocks), vec![vec!["let x = 1;"]]);
}

#[test]
fn lines_of_no_prose_that_share_one_baseline_are_not_code() {
    let lines = vec![
        code("fn main() {", 50.0, 600.0),
        code("let x = 1;", 50.0 + 4.0 * PITCH, 600.0),
        code("}", 50.0, 600.0),
    ];

    let (blocks, rest) = detect(lines);

    assert!(blocks.is_empty());
    assert_eq!(rest.len(), 3);
}

#[test]
fn a_listing_set_with_paragraph_spacing_keeps_a_blank_line_of_its_own_pitch() {
    let mut lines = body(700.0);
    lines.extend([
        code("def main():", 50.0, 600.0),
        code("x = load()", 50.0 + 4.0 * PITCH, 576.0),
        code("print(x)", 50.0 + 4.0 * PITCH, 552.0),
        code("main()", 50.0, 504.0),
    ]);

    let (blocks, _) = detect(lines);

    assert_eq!(
        texts(&blocks),
        vec![vec!["def main():", "x = load()", "print(x)", "main()"]]
    );
}
