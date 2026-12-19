use crate::layout::lay_out;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use std::sync::Arc;

const SIZE: f64 = 10.0;
const PITCH: f64 = 14.0;
const TOP: f64 = 760.0;
const BODY_X: f64 = 100.0;
const WORDS: [&str; 8] = [
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
];

fn glyph(text: &str, x: f64, baseline: f64) -> TextChar {
    let width = SIZE * 0.5 * text.chars().count() as f64;
    TextChar {
        text: text.into(),
        x0: x,
        y0: baseline - SIZE * 0.2,
        x1: x + width,
        y1: baseline + SIZE * 0.8,
        origin_x: x,
        origin_y: baseline,
        size: SIZE,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn baseline(row: usize) -> f64 {
    TOP - PITCH * row as f64
}

fn sentence(x: f64, row: usize, words: usize) -> Vec<TextChar> {
    let mut at = x;
    (0..words)
        .map(|word| {
            let text = WORDS[(row + word) % WORDS.len()];
            let char = glyph(text, at, baseline(row));
            at = char.x1 + 3.0;
            char
        })
        .collect()
}

fn prose(x: f64, rows: std::ops::Range<usize>) -> Vec<TextChar> {
    rows.flat_map(|row| sentence(x, row, 8)).collect()
}

fn numbers(x: f64, rows_and_values: &[(usize, i64)], width: usize) -> Vec<TextChar> {
    rows_and_values
        .iter()
        .map(|(row, value)| glyph(&format!("{value:0width$}"), x, baseline(*row)))
        .collect()
}

fn counting(from: i64, rows: usize) -> Vec<(usize, i64)> {
    (0..rows).map(|row| (row, from + row as i64)).collect()
}

fn read(chars: Vec<TextChar>) -> Vec<String> {
    read_ruled(chars, &[])
}

fn read_ruled(chars: Vec<TextChar>, rulings: &[Ruling]) -> Vec<String> {
    let mut chars = chars;
    let blocks = lay_out(
        &mut chars,
        rulings,
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    );
    blocks
        .iter()
        .flat_map(|block| block.lines().into_iter().map(|line| line.text.clone()))
        .collect()
}

fn bare_numbers(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.chars().all(|char| char.is_ascii_digit()))
        .collect()
}

#[test]
fn numbers_one_to_twenty_five_down_the_left_margin_are_left_out() {
    let mut chars = prose(BODY_X, 0..25);
    chars.extend(numbers(60.0, &counting(1, 25), 0));
    let lines = read(chars);
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
    assert_eq!(lines.len(), 25, "{lines:?}");
}

#[test]
fn numbers_in_both_margins_of_a_review_copy_are_left_out() {
    let mut chars = prose(BODY_X, 0..30);
    chars.extend(numbers(60.0, &counting(0, 30), 3));
    chars.extend(numbers(470.0, &counting(0, 30), 3));
    let lines = read(chars);
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
    assert_eq!(lines.len(), 30, "{lines:?}");
}

#[test]
fn numbers_every_fifth_line_are_left_out() {
    let marks: Vec<(usize, i64)> = (1..=6).map(|at| (at * 5 - 1, at as i64 * 5)).collect();
    let mut chars = prose(BODY_X, 0..30);
    chars.extend(numbers(60.0, &marks, 0));
    let lines = read(chars);
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
    assert_eq!(lines.len(), 30, "{lines:?}");
}

#[test]
fn numbers_set_right_aligned_are_left_out() {
    let mut chars = prose(BODY_X, 0..12);
    let marks: Vec<(usize, i64)> = counting(8, 12);
    chars.extend(marks.iter().map(|(row, value)| {
        let mut char = glyph(&value.to_string(), 0.0, baseline(*row));
        let width = char.x1 - char.x0;
        char.x0 = 80.0 - width;
        char.x1 = 80.0;
        char
    }));
    let lines = read(chars);
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
}

#[test]
fn two_numbers_in_the_margin_stay() {
    let mut chars = prose(BODY_X, 0..10);
    chars.extend(numbers(60.0, &[(0, 1), (1, 2)], 0));
    assert_eq!(bare_numbers(&read(chars)), vec!["1", "2"]);
}

#[test]
fn numbers_that_skip_a_value_do_not_make_a_sequence() {
    let mut chars = prose(BODY_X, 0..10);
    chars.extend(numbers(60.0, &[(0, 1), (1, 2), (2, 4), (3, 5)], 0));
    assert_eq!(bare_numbers(&read(chars)), vec!["1", "2", "4", "5"]);
}

#[test]
fn numbers_beside_the_first_line_of_each_paragraph_stay() {
    let mut chars = prose(BODY_X, 0..16);
    chars.extend(numbers(60.0, &[(0, 1), (4, 2), (8, 3), (12, 4)], 0));
    assert_eq!(bare_numbers(&read(chars)), vec!["1", "2", "3", "4"]);
}

#[test]
fn numbers_beside_every_other_line_stay() {
    let mut chars = prose(BODY_X, 0..16);
    let marks: Vec<(usize, i64)> = (0..8).map(|at| (at * 2, at as i64 + 1)).collect();
    chars.extend(numbers(60.0, &marks, 0));
    assert_eq!(bare_numbers(&read(chars)).len(), 8);
}

#[test]
fn numbers_beside_no_text_stay() {
    let mut chars = prose(BODY_X, 0..1);
    chars.extend(numbers(60.0, &counting(1, 6), 0));
    assert_eq!(bare_numbers(&read(chars)).len(), 6);
}

#[test]
fn list_markers_that_end_in_a_dot_stay() {
    let mut chars = Vec::new();
    for row in 0..6 {
        chars.push(glyph(&format!("{}.", row + 1), 72.0, baseline(row)));
        chars.extend(sentence(90.0, row, 8));
    }
    let lines = read(chars);
    let markers = lines
        .iter()
        .filter(|line| {
            line.trim_start()
                .starts_with(|char: char| char.is_ascii_digit())
        })
        .count();
    assert_eq!(markers, 6, "{lines:?}");
}

#[test]
fn a_column_of_numbers_under_a_header_that_reaches_over_it_stays() {
    let mut chars = sentence(60.0, 0, 1);
    chars[0].text = "No".into();
    chars.extend(sentence(100.0, 0, 1));
    chars.extend(sentence(260.0, 0, 1));
    for row in 1..8 {
        chars.extend(numbers(60.0, &[(row, row as i64)], 0));
        chars.extend(sentence(100.0, row, 3));
        chars.extend(numbers(260.0, &[(row, 100 + row as i64)], 0));
    }
    let lines = read(chars);
    for value in 1..8 {
        assert!(lines.contains(&value.to_string()), "{value} in {lines:?}");
    }
}

#[test]
fn a_page_number_alone_stays() {
    let mut chars = prose(BODY_X, 0..20);
    chars.extend(numbers(300.0, &[(24, 7)], 0));
    assert_eq!(bare_numbers(&read(chars)), vec!["7"]);
}

#[test]
fn years_that_start_a_column_of_prose_stay() {
    let mut chars = prose(72.0, 0..12);
    chars.extend(numbers(330.0, &[(0, 2019), (1, 2020), (2, 2021)], 0));
    chars.extend(prose(360.0, 0..12));
    let lines = read(chars);
    assert_eq!(
        bare_numbers(&lines),
        vec!["2019", "2020", "2021"],
        "{lines:?}"
    );
}

#[test]
fn entries_that_close_with_leader_dots_and_a_page_number_stay() {
    let mut chars = Vec::new();
    for row in 0..6 {
        chars.extend(sentence(100.0, row, 4));
        let end = chars.last().map_or(0.0, |char| char.x1);
        chars.push(glyph("........", end + 2.0, baseline(row)));
        chars.extend(numbers(400.0, &[(row, row as i64 + 1)], 0));
    }
    assert_eq!(bare_numbers(&read(chars)).len(), 6);
}

#[test]
fn page_numbers_of_contents_entries_that_rise_by_a_fixed_step_stay() {
    let mut chars = Vec::new();
    for row in 0..8 {
        chars.extend(sentence(100.0, row, 4));
        chars.extend(numbers(400.0, &[(row, 10 + 4 * row as i64)], 0));
    }
    assert_eq!(bare_numbers(&read(chars)).len(), 8);
}

#[test]
fn a_page_of_nothing_but_numbers_keeps_them() {
    let chars = numbers(60.0, &counting(1, 10), 0);
    assert_eq!(bare_numbers(&read(chars)).len(), 10);
}

#[test]
fn leaving_the_numbers_out_costs_in_step_with_the_glyphs() {
    let work_for = |rows: usize| {
        let mut chars = prose(BODY_X, 0..rows);
        chars.extend(numbers(60.0, &counting(1, rows), 0));
        crate::work::measure(|| {
            let mut chars = chars;
            super::drop_numbers(&mut chars, &[]);
        })
        .1
    };
    let small = work_for(200);
    let large = work_for(800);
    assert!(large <= 5 * small, "{small} then {large}");
}

#[test]
fn a_run_of_a_great_many_digits_is_no_number_and_stays() {
    let mut chars = prose(BODY_X, 0..6);
    chars.push(glyph(&"9".repeat(40), 20.0, baseline(0)));
    assert_eq!(bare_numbers(&read(chars)).len(), 1);
}

#[test]
fn a_dotless_numbered_list_of_one_line_items_keeps_its_numbers() {
    let mut chars = prose(80.0, 0..8);
    chars.extend(numbers(72.0, &counting(1, 8), 0));
    let lines = read(chars);
    for value in 1..=8 {
        let start = format!("{value} ");
        assert!(
            lines.iter().any(|line| line.starts_with(&start)),
            "{lines:?}"
        );
    }
}

#[test]
fn a_gutter_of_three_word_spaces_still_makes_a_margin() {
    let mut chars = prose(80.0, 0..8);
    chars.extend(numbers(65.0, &counting(1, 8), 0));
    let lines = read(chars);
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
}

fn row_rules(rows: usize, from: f64, to: f64) -> Vec<Ruling> {
    (0..=rows)
        .map(|row| Ruling {
            orientation: Orientation::Horizontal,
            at: baseline(row) + PITCH / 2.0 - 2.0,
            from,
            to,
            width: 0.0,
        })
        .collect()
}

#[test]
fn a_ruled_table_numbered_down_its_first_column_keeps_its_numbers() {
    let mut chars = prose(BODY_X, 0..8);
    chars.extend(numbers(60.0, &counting(1, 8), 0));
    let lines = read_ruled(chars, &row_rules(8, 50.0, 420.0));
    let kept = (1..=8)
        .filter(|value| lines.iter().any(|line| line.contains(&value.to_string())))
        .count();
    assert_eq!(kept, 8, "{lines:?}");
}

#[test]
fn a_rule_that_stops_short_of_the_text_beside_the_numbers_does_not_keep_them() {
    let mut chars = prose(BODY_X, 0..8);
    chars.extend(numbers(60.0, &counting(1, 8), 0));
    let lines = read_ruled(chars, &row_rules(8, 50.0, 90.0));
    assert_eq!(bare_numbers(&lines), Vec::<&str>::new(), "{lines:?}");
}
