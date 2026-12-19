use crate::layout::lay_out;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use std::sync::Arc;

const SIZE: f64 = 10.0;
const CELL: f64 = 6.0;
const PITCH: f64 = 12.0;
const TOP: f64 = 760.0;
const LEFT: f64 = 72.0;
const CODE_X: f64 = 100.0;
const WORDS: [&str; 6] = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];
const CODE: [&str; 8] = [
    "fn main() {",
    "    let a = 1;",
    "    let b = a + 2;",
    "    println(b);",
    "    for i in 0..b {",
    "        println(i);",
    "    }",
    "}",
];

fn font(monospace: bool) -> Arc<FontStyle> {
    Arc::new(FontStyle {
        name: if monospace { "Mono" } else { "Serif" }.to_string(),
        monospace,
        ..FontStyle::default()
    })
}

fn glyph(text: &str, x: f64, baseline: f64, width: f64, style: Arc<FontStyle>) -> TextChar {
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
        font: style,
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

fn mono(text: &str, x: f64, row: usize) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .filter(|(_, piece)| *piece != ' ')
        .map(|(at, piece)| {
            let at = x + CELL * at as f64;
            glyph(&piece.to_string(), at, baseline(row), CELL, font(true))
        })
        .collect()
}

fn spaced(text: &str, x: f64, row: usize) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, piece)| {
            let at = x + CELL * at as f64;
            glyph(&piece.to_string(), at, baseline(row), CELL, font(true))
        })
        .collect()
}

fn padded(from: i64, code: &[&str], width: usize) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (at, line) in code.iter().enumerate() {
        let text = format!("{:>width$}  {line}", from + at as i64);
        chars.extend(spaced(&text, LEFT, 4 + at));
    }
    chars
}

fn frame(rows: &[&str], header: &str, spaces: bool) -> Vec<TextChar> {
    let write = if spaces { spaced } else { mono };
    let mut chars = prose(0..3);
    chars.extend(write(header, LEFT, 3));
    for (at, row) in rows.iter().enumerate() {
        chars.extend(write(row, LEFT, 4 + at));
    }
    chars
}

const FRAME: [&str; 5] = [
    "0  Alice   30  Paris",
    "1  Bob     25  Rome",
    "2  Carol   41  Oslo",
    "3  Dave    35  Lima",
    "4  Erin    29  Kyiv",
];

fn prose(rows: std::ops::Range<usize>) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for row in rows {
        let mut at = LEFT;
        for word in 0..9 {
            let text = WORDS[(row + word) % WORDS.len()];
            let width = 5.0 * text.len() as f64;
            chars.push(glyph(text, at, baseline(row), width, font(false)));
            at += width + 3.0;
        }
    }
    chars
}

fn number(value: i64, edge: f64, right: bool, row: usize) -> Vec<TextChar> {
    let text = value.to_string();
    let from = if right {
        edge - CELL * text.len() as f64
    } else {
        edge
    };
    mono(&text, from, row)
}

fn listing(from: i64, code: &[&str], first_row: usize, right: bool) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (at, line) in code.iter().enumerate() {
        let row = first_row + at;
        let edge = if right { LEFT + 3.0 * CELL } else { LEFT };
        chars.extend(number(from + at as i64, edge, right, row));
        chars.extend(mono(line, CODE_X, row));
    }
    chars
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

fn numbered(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|line| line.starts_with(|first: char| first.is_ascii_digit()))
        .count()
}

fn after_prose(code: Vec<TextChar>) -> Vec<TextChar> {
    let mut chars = prose(0..3);
    chars.extend(code);
    chars
}

#[test]
fn line_numbers_inside_a_listing_among_prose_are_left_out() {
    let lines = read(after_prose(listing(1, &CODE, 4, false)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("fn main() {")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("println(b);")),
        "{lines:?}"
    );
}

#[test]
fn right_aligned_line_numbers_that_pass_nine_are_left_out() {
    let code: Vec<&str> = CODE.iter().cycle().take(12).copied().collect();
    let lines = read(after_prose(listing(5, &code, 4, true)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn line_numbers_beside_blank_lines_of_code_are_left_out() {
    let code = ["fn main() {", "", "    run();", "", "}"];
    let lines = read(after_prose(listing(1, &code, 4, false)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn line_numbers_of_every_fifth_line_are_left_out() {
    let mut chars = prose(0..3);
    for (at, line) in CODE.iter().cycle().take(15).enumerate() {
        chars.extend(mono(line, CODE_X, 4 + at));
        if at % 5 == 4 {
            chars.extend(number(at as i64 + 1, LEFT, false, 4 + at));
        }
    }
    let lines = read(chars);
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn line_numbers_set_in_another_size_on_a_page_of_code_are_left_out() {
    let mut chars = mono("Listing 1: a total", LEFT, 2);
    for (at, line) in CODE.iter().enumerate() {
        let mut digits = number(at as i64 + 1, LEFT, false, 4 + at);
        digits.iter_mut().for_each(|char| char.size = 7.0);
        chars.extend(digits);
        chars.extend(mono(line, CODE_X, 4 + at));
    }
    let lines = read(chars);
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn a_numbered_list_of_prose_steps_keeps_its_numbers() {
    let mut chars = prose(0..3);
    for (at, step) in WORDS.iter().take(4).enumerate() {
        chars.push(glyph(
            &(at + 1).to_string(),
            LEFT,
            baseline(4 + at),
            5.0,
            font(false),
        ));
        chars.push(glyph(step, CODE_X, baseline(4 + at), 30.0, font(false)));
    }
    assert_eq!(numbered(&read(chars)), 4);
}

#[test]
fn numbered_steps_set_in_a_page_of_nothing_but_one_fixed_font_keep_their_numbers() {
    let mut chars = mono("Steps to follow", LEFT, 0);
    chars.extend(listing(1, &CODE, 2, false));
    let lines = read(chars);
    assert_eq!(numbered(&lines), CODE.len(), "{lines:?}");
}

#[test]
fn a_fixed_font_table_of_numbers_keeps_its_first_column() {
    let mut chars = prose(0..3);
    for row in 0..5 {
        chars.extend(number(row as i64 + 1, LEFT, false, 4 + row));
        for (column, value) in ["0.52", "1.30", "4.75"].iter().enumerate() {
            chars.extend(mono(value, CODE_X + 60.0 * column as f64, 4 + row));
        }
    }
    let lines = read(chars);
    for row in 1..=5 {
        assert!(lines.contains(&row.to_string()), "{lines:?}");
    }
}

#[test]
fn a_ruled_fixed_font_table_keeps_its_numbered_column() {
    let rulings: Vec<Ruling> = (0..=CODE.len())
        .map(|row| Ruling {
            orientation: Orientation::Horizontal,
            at: baseline(4 + row) + PITCH * 0.7,
            from: LEFT - 4.0,
            to: 400.0,
            width: 0.0,
        })
        .collect();
    let lines = read_ruled(after_prose(listing(1, &CODE, 4, false)), &rulings);
    assert_eq!(numbered(&lines), CODE.len(), "{lines:?}");
}

#[test]
fn numbers_that_skip_a_value_keep_their_place_in_code() {
    let mut chars = prose(0..3);
    for (at, value) in [1, 2, 4, 5, 9, 10, 12].iter().enumerate() {
        chars.extend(number(*value, LEFT, false, 4 + at));
        chars.extend(mono(CODE[at], CODE_X, 4 + at));
    }
    assert_eq!(numbered(&read(chars)), 7);
}

#[test]
fn zero_padded_addresses_that_count_on_keep_their_place() {
    let mut chars = prose(0..3);
    for (at, line) in ["push ebp", "mov ebp, esp", "sub esp, 8", "ret"]
        .iter()
        .enumerate()
    {
        chars.extend(mono(&format!("{:04}", 40 + at), LEFT, 4 + at));
        chars.extend(mono(line, CODE_X + 12.0, 4 + at));
    }
    assert_eq!(numbered(&read(chars)), 4);
}

#[test]
fn two_numbered_lines_of_code_are_no_listing() {
    let lines = read(after_prose(listing(1, &CODE[..2], 4, false)));
    assert_eq!(numbered(&lines), 2, "{lines:?}");
}

#[test]
fn a_font_flagged_fixed_whose_glyphs_vary_in_width_is_no_code() {
    let mut chars = prose(0..3);
    for (at, step) in WORDS.iter().take(4).enumerate() {
        chars.extend(number(at as i64 + 1, LEFT, false, 4 + at));
        let width = 5.0 * step.len() as f64;
        chars.push(glyph(step, CODE_X, baseline(4 + at), width, font(true)));
        chars.push(glyph(
            "i",
            CODE_X + width + 3.0,
            baseline(4 + at),
            3.0,
            font(true),
        ));
    }
    assert_eq!(numbered(&read(chars)), 4);
}

#[test]
fn leaving_the_numbers_out_costs_in_step_with_the_glyphs() {
    let work_for = |rows: usize| {
        let code: Vec<&str> = CODE.iter().cycle().take(rows).copied().collect();
        let mut chars = prose(0..1);
        chars.extend(listing(1, &code, 2, false));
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
fn line_numbers_padded_with_space_glyphs_are_left_out() {
    let lines = read(after_prose(padded(1, &CODE[..4], 2)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn twelve_padded_line_numbers_are_all_left_out() {
    let code: Vec<&str> = CODE.iter().cycle().take(12).copied().collect();
    let lines = read(after_prose(padded(1, &code, 2)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("fn main() {")),
        "{lines:?}"
    );
}

#[test]
fn a_printed_data_frame_keeps_its_index() {
    for spaces in [true, false] {
        let lines = read(frame(&FRAME, "   name   age  city", spaces));
        for index in 0..5 {
            assert!(
                lines
                    .iter()
                    .any(|line| line.starts_with(&index.to_string())),
                "{spaces} {lines:?}"
            );
        }
    }
}

#[test]
fn a_data_frame_without_a_header_keeps_its_index_by_its_columns() {
    let mut chars = prose(0..4);
    for (at, row) in FRAME.iter().enumerate() {
        chars.extend(spaced(row, LEFT, 4 + at));
    }
    assert_eq!(numbered(&read(chars)), 5);
}

#[test]
fn a_data_frame_of_one_column_keeps_its_index_under_its_header() {
    let rows = [
        "0  Alice  30",
        "1  Bob    25",
        "2  Carol  41",
        "3  Dave   35",
    ];
    let lines = read(frame(&rows, "   name   age", true));
    assert_eq!(numbered(&lines), 4, "{lines:?}");
}

#[test]
fn code_with_a_few_aligned_comments_loses_its_numbers() {
    let code = [
        "fn main() {",
        "    let a = 1;      // first",
        "    let b = a + 2;  // second",
        "    println(b);",
        "    for i in 0..b {",
        "        println(i); // third",
        "    }",
        "}",
    ];
    let lines = read(after_prose(listing(1, &code, 4, false)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn indented_code_with_spaced_numbers_loses_its_numbers() {
    let lines = read(after_prose(padded(1, &CODE, 2)));
    assert_eq!(numbered(&lines), 0, "{lines:?}");
}

#[test]
fn an_r_data_frame_with_one_space_between_columns_keeps_its_index() {
    let rows = ["1 Alice 30", "2 Bob 25", "3 Carol 41", "4 Dave 35"];
    let lines = read(frame(&rows, "  name age", true));
    assert_eq!(numbered(&lines), 4, "{lines:?}");
}

#[test]
fn a_run_of_digits_far_longer_than_a_line_number_reads_as_text() {
    let long = "9".repeat(40);
    let rows: Vec<String> = CODE.iter().map(|code| format!("{long} {code}")).collect();
    let chars = rows
        .iter()
        .enumerate()
        .flat_map(|(row, text)| mono(text, 0.0, row))
        .collect();
    let lines = read(chars);
    assert!(lines.iter().any(|line| line.contains(&long)), "{lines:?}");
}
