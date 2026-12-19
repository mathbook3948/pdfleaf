use super::*;
use crate::layout::Run;
use crate::layout::Style;
use crate::text::FontStyle;
use std::sync::Arc;

const PAGE: Rect = Rect {
    x0: 0.0,
    y0: 0.0,
    x1: 600.0,
    y1: 800.0,
};

const FILLER: &str = "Plain running text that is long enough to be the body of the page.";

fn line(parts: &[(&str, Script)], size: f64, y: f64) -> Line {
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
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        rect: Rect {
            x0: 72.0,
            y0: y,
            x1: 400.0,
            y1: y + size,
        },
        baseline: y,
        size,
        font: Arc::new(FontStyle::default()),
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
        text: inline.text,
        runs: inline.runs,
    }
}

fn block(lines: Vec<Line>) -> Block {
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

fn filler() -> Block {
    block(vec![line(&[(FILLER, Script::Normal)], 12.0, 600.0)])
}

fn citing(mark: &str) -> Block {
    block(vec![line(
        &[
            ("A claim that needs a note", Script::Normal),
            (mark, Script::Superscript),
            (" and the text after it.", Script::Normal),
        ],
        12.0,
        500.0,
    )])
}

fn raised_body(mark: &str, text: &str, y: f64) -> Block {
    block(vec![line(
        &[
            (mark, Script::Superscript),
            (" ", Script::Normal),
            (text, Script::Normal),
        ],
        9.0,
        y,
    )])
}

fn plain_body(mark_and_text: &str, y: f64) -> Block {
    block(vec![line(&[(mark_and_text, Script::Normal)], 9.0, y)])
}

fn definitions(resolved: &Resolved) -> Vec<(usize, String)> {
    resolved
        .definitions
        .iter()
        .map(|(label, text)| (*label, text.text.clone()))
        .collect()
}

fn notes_in(resolved: &Resolved) -> Vec<(usize, usize, Script)> {
    let mut found = Vec::new();
    for (block_at, block) in resolved.blocks.iter().enumerate() {
        for (line_at, line) in block.as_text().unwrap().lines.iter().enumerate() {
            for run in &line.runs {
                if matches!(run.style.script, Script::Note(_)) {
                    found.push((block_at, line_at, run.style.script));
                }
            }
        }
    }
    found
}

#[test]
fn a_reference_is_matched_to_the_body_with_the_same_mark() {
    let blocks = vec![
        filler(),
        citing("1"),
        raised_body("1", "The note text.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(resolved.blocks.len(), 2);
    assert_eq!(
        definitions(&resolved),
        vec![(1, "The note text.".to_string())]
    );
    assert_eq!(notes_in(&resolved), vec![(1, 0, Script::Note(1))]);
}

#[test]
fn a_body_that_starts_with_its_number_as_plain_text_matches_too() {
    let blocks = vec![
        filler(),
        citing("12"),
        plain_body("12 Plain note text.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![(1, "Plain note text.".to_string())]
    );
}

#[test]
fn a_superscript_without_a_body_stays_a_superscript() {
    let blocks = vec![filler(), citing("1")];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
    assert_eq!(resolved.blocks.len(), 2);
    assert!(notes_in(&resolved).is_empty());
}

#[test]
fn a_body_without_a_reference_stays_in_the_flow() {
    let blocks = vec![filler(), citing("2"), raised_body("1", "Stray note.", 80.0)];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
    assert_eq!(resolved.blocks.len(), 3);
}

#[test]
fn symbols_match_their_bodies() {
    for symbol in ["*", "\u{2020}", "\u{2021}", "\u{00A7}"] {
        let blocks = vec![
            filler(),
            citing(symbol),
            raised_body(symbol, "Symbol note.", 80.0),
        ];
        let resolved = resolve(&blocks, PAGE, 1);
        assert_eq!(
            definitions(&resolved),
            vec![(1, "Symbol note.".to_string())],
            "{symbol}"
        );
    }
}

#[test]
fn a_plain_symbol_body_matches_without_a_space_after_the_symbol() {
    let blocks = vec![
        filler(),
        citing("\u{2020}"),
        plain_body("\u{2020}Dagger note.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![(1, "Dagger note.".to_string())]
    );
}

#[test]
fn a_mark_of_four_digits_is_not_a_footnote_mark() {
    let blocks = vec![
        filler(),
        citing("2019"),
        plain_body("2019 was the year.", 80.0),
    ];
    assert!(resolve(&blocks, PAGE, 1).definitions.is_empty());
}

#[test]
fn two_footnotes_are_labeled_in_the_order_of_their_references() {
    let first = block(vec![line(
        &[
            ("Claim one", Script::Normal),
            ("2", Script::Superscript),
            (" and claim two", Script::Normal),
            ("1", Script::Superscript),
            (" end.", Script::Normal),
        ],
        12.0,
        500.0,
    )]);
    let blocks = vec![
        filler(),
        first,
        raised_body("1", "Second cited.", 90.0),
        raised_body("2", "First cited.", 78.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![
            (1, "First cited.".to_string()),
            (2, "Second cited.".to_string())
        ]
    );
}

#[test]
fn two_footnotes_in_one_block_split_at_the_lines_that_start_with_a_mark() {
    let notes = block(vec![
        line(
            &[
                ("1", Script::Superscript),
                (" First note that", Script::Normal),
            ],
            9.0,
            90.0,
        ),
        line(&[("wraps onto a second line.", Script::Normal)], 9.0, 80.0),
        line(
            &[
                ("2", Script::Superscript),
                (" Second note.", Script::Normal),
            ],
            9.0,
            70.0,
        ),
    ]);
    let both = block(vec![line(
        &[
            ("Claim", Script::Normal),
            ("1", Script::Superscript),
            (" and more", Script::Normal),
            ("2", Script::Superscript),
            (" end.", Script::Normal),
        ],
        12.0,
        500.0,
    )]);
    let blocks = vec![filler(), both, notes];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![
            (1, "First note that wraps onto a second line.".to_string()),
            (2, "Second note.".to_string())
        ]
    );
    assert_eq!(resolved.blocks.len(), 2);
}

#[test]
fn a_second_paragraph_right_below_a_body_joins_it() {
    let first = raised_body("1", "First paragraph.", 80.0);
    let second = plain_body("Second paragraph.", 69.0);
    let blocks = vec![filler(), citing("1"), first, second];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![(1, "First paragraph. Second paragraph.".to_string())]
    );
    assert_eq!(resolved.blocks.len(), 2);
}

#[test]
fn a_small_block_far_below_a_body_is_not_part_of_it() {
    let first = raised_body("1", "A note.", 80.0);
    let footer = plain_body("Confidential", 20.0);
    let blocks = vec![filler(), citing("1"), first, footer];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(resolved.blocks.len(), 3);
}

#[test]
fn a_small_block_that_starts_with_another_mark_does_not_join_a_body() {
    let first = raised_body("1", "A note.", 80.0);
    let other = plain_body("7 Not cited.", 69.0);
    let blocks = vec![filler(), citing("1"), first, other];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(definitions(&resolved), vec![(1, "A note.".to_string())]);
    assert_eq!(resolved.blocks.len(), 3);
}

#[test]
fn a_body_as_large_as_the_page_text_is_not_a_footnote() {
    let same_size = block(vec![line(
        &[("1", Script::Normal), (" Not small text.", Script::Normal)],
        12.0,
        80.0,
    )]);
    let blocks = vec![filler(), citing("1"), same_size];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
}

#[test]
fn a_small_block_in_the_upper_part_of_the_page_is_not_a_footnote() {
    let high = raised_body("1", "Note high on the page.", 700.0);
    let blocks = vec![filler(), citing("1"), high];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
}

#[test]
fn a_block_holding_only_the_mark_is_not_a_body() {
    let lone = block(vec![line(&[("1", Script::Normal)], 9.0, 30.0)]);
    let blocks = vec![filler(), citing("1"), lone];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
}

#[test]
fn a_superscript_not_attached_to_a_word_is_no_reference() {
    let loose = block(vec![line(
        &[
            ("A claim ", Script::Normal),
            ("1", Script::Superscript),
            (" and more.", Script::Normal),
        ],
        12.0,
        500.0,
    )]);
    let blocks = vec![filler(), loose, raised_body("1", "Note.", 80.0)];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(resolved.definitions.is_empty());
}

#[test]
fn labels_start_from_the_number_given() {
    let blocks = vec![filler(), citing("1"), raised_body("1", "Note.", 80.0)];
    let resolved = resolve(&blocks, PAGE, 7);
    assert_eq!(definitions(&resolved), vec![(7, "Note.".to_string())]);
    assert_eq!(notes_in(&resolved), vec![(1, 0, Script::Note(7))]);
}

fn raising(before: &str, mark: &str, y: f64) -> Block {
    block(vec![line(
        &[
            (before, Script::Normal),
            (mark, Script::Superscript),
            (" and more.", Script::Normal),
        ],
        12.0,
        y,
    )])
}

#[test]
fn an_exponent_before_a_reference_with_the_same_digit_stays_raised() {
    let blocks = vec![
        filler(),
        raising("Let x", "2", 520.0),
        raising("This was shown before", "2", 500.0),
        raised_body("2", "See the earlier paper.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(notes_in(&resolved), vec![(2, 0, Script::Note(1))]);
}

#[test]
fn a_reference_before_an_exponent_with_the_same_digit_is_the_note() {
    let blocks = vec![
        filler(),
        raising("This was shown before", "2", 520.0),
        raising("Let x", "2", 500.0),
        raised_body("2", "See the earlier paper.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(notes_in(&resolved), vec![(1, 0, Script::Note(1))]);
}

#[test]
fn an_exponent_is_the_note_when_nothing_better_cites_the_mark() {
    let blocks = vec![
        filler(),
        raising("Let x", "2", 520.0),
        raised_body("2", "A note.", 80.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(notes_in(&resolved), vec![(1, 0, Script::Note(1))]);
}

#[test]
fn two_notes_with_one_mark_take_the_best_references_in_reading_order() {
    let blocks = vec![
        filler(),
        raising("Let x", "1", 540.0),
        raising("First claim here", "1", 520.0),
        raising("Second claim here", "1", 500.0),
        raised_body("1", "First note.", 90.0),
        raised_body("1", "Second note.", 78.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        notes_in(&resolved),
        vec![(2, 0, Script::Note(1)), (3, 0, Script::Note(2))]
    );
}

#[test]
fn a_reference_after_the_previous_number_is_preferred_to_an_earlier_one() {
    let blocks = vec![
        filler(),
        raising("An early remark", "2", 540.0),
        raising("The first claim", "1", 520.0),
        raising("The second claim", "2", 500.0),
        raised_body("1", "First note.", 90.0),
        raised_body("2", "Second note.", 78.0),
    ];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        notes_in(&resolved),
        vec![(2, 0, Script::Note(1)), (3, 0, Script::Note(2))]
    );
}

#[test]
fn closing_punctuation_marks_a_reference_in_any_script() {
    for before in [
        "Ends here.",
        "Ends here)",
        "\u{6587}\u{7AE0}\u{3002}",
        "\u{6587}\u{7AE0}\u{FF09}",
        "\u{6587}\u{7AE0}",
    ] {
        let blocks = vec![
            filler(),
            raising("Let x", "3", 520.0),
            raising(before, "3", 500.0),
            raised_body("3", "A note.", 80.0),
        ];
        let resolved = resolve(&blocks, PAGE, 1);
        assert_eq!(
            notes_in(&resolved),
            vec![(2, 0, Script::Note(1))],
            "{before}"
        );
    }
}

#[test]
fn the_body_blocks_are_named_by_index() {
    let blocks = vec![filler(), citing("1"), raised_body("1", "Note.", 80.0)];
    assert_eq!(body_blocks(&blocks, PAGE), HashSet::from([2]));
}

#[test]
fn a_page_without_footnotes_is_not_copied() {
    let blocks = vec![filler(), citing("1")];
    assert!(matches!(resolve(&blocks, PAGE, 1).blocks, Cow::Borrowed(_)));
}

#[test]
fn a_hyphenated_word_across_note_lines_is_joined() {
    let notes = block(vec![
        line(
            &[("1", Script::Superscript), (" A hyphen-", Script::Normal)],
            9.0,
            80.0,
        ),
        line(&[("ated word.", Script::Normal)], 9.0, 70.0),
    ]);
    let blocks = vec![filler(), citing("1"), notes];
    let resolved = resolve(&blocks, PAGE, 1);
    assert_eq!(
        definitions(&resolved),
        vec![(1, "A hyphenated word.".to_string())]
    );
}

#[test]
fn runs_of_a_definition_keep_their_style() {
    let mut note = raised_body("1", "Plain ", 80.0);
    if let Block::Text(text) = &mut note {
        let line = &mut text.lines[0];
        let start = line.text.len();
        line.text.push_str("italic");
        line.runs.push(Run {
            range: start..line.text.len(),
            style: Style {
                italic: true,
                ..Style::default()
            },
        });
    }
    let blocks = vec![filler(), citing("1"), note];
    let resolved = resolve(&blocks, PAGE, 1);
    assert!(
        resolved.definitions[0]
            .1
            .runs
            .iter()
            .any(|run| run.style.italic)
    );
}
