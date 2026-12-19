use super::*;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::Style;
use crate::layout::lines;
use crate::text::FontStyle;

fn font(name: &str, monospace: bool) -> Arc<FontStyle> {
    Arc::new(FontStyle {
        name: name.to_string(),
        monospace,
        ..FontStyle::default()
    })
}

fn glyph(text: &str, x: f64, width: f64, font: &Arc<FontStyle>) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: 90.0,
        x1: x + width,
        y1: 110.0,
        origin_x: x,
        origin_y: 100.0,
        size: 10.0,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::clone(font),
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

fn typed(text: &str, font: &Arc<FontStyle>) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| glyph(&char.to_string(), at as f64 * 6.0, 6.0, font))
        .collect()
}

fn flags(chars: &[TextChar]) -> Vec<bool> {
    chars.iter().map(|char| char.fixed).collect()
}

#[test]
fn a_monospace_font_at_one_advance_is_fixed() {
    let courier = font("Courier", true);
    let mut chars = typed("a_b", &courier);

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![true; 3]);
}

#[test]
fn a_font_flagged_monospace_with_uneven_widths_is_not_fixed() {
    let arial = font("Arial", true);
    let mut chars = vec![
        glyph("m", 0.0, 8.0, &arial),
        glyph("i", 8.0, 2.5, &arial),
        glyph("1", 10.5, 5.0, &arial),
        glyph("2", 15.5, 5.0, &arial),
    ];

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![false; 4]);
}

#[test]
fn a_font_is_judged_on_all_its_glyphs_of_the_page_and_not_on_the_ones_in_a_span() {
    let sans = font("MonoTabular", true);
    let mut chars = typed("1234", &sans);
    chars.extend([glyph("i", 40.0, 2.5, &sans), glyph("m", 42.5, 8.0, &sans)]);

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![false; 6]);
}

#[test]
fn a_font_with_one_distinct_glyph_on_the_page_is_not_judged_fixed() {
    let courier = font("Courier", true);
    let mut chars = typed("....", &courier);

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![false; 4]);
}

#[test]
fn a_proportional_font_is_not_fixed() {
    let serif = font("Serif", false);
    let mut chars = typed("abc", &serif);

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![false; 3]);
}

#[test]
fn a_monospace_font_at_two_sizes_is_one_pitch_per_size() {
    let courier = font("Courier", true);
    let mut chars = typed("ab", &courier);
    chars.push(TextChar {
        size: 5.0,
        ..glyph("c", 20.0, 3.0, &courier)
    });

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![true; 3]);
}

#[test]
fn a_tilted_glyph_is_never_fixed() {
    let courier = font("Courier", true);
    let mut chars = typed("ab", &courier);
    chars.push(TextChar {
        direction: Direction::Upward,
        ..glyph("c", 20.0, 6.0, &courier)
    });

    mark(&mut chars);

    assert_eq!(flags(&chars), vec![true, true, false]);
}

fn row(prose: &str, value: &str, baseline: f64, value_x: f64) -> Line {
    let text = format!("{prose} {value}");
    let split = prose.len() + 1;
    let runs = vec![
        Run {
            range: 0..split,
            style: Style::default(),
        },
        Run {
            range: split..text.len(),
            style: Style {
                code: true,
                ..Style::default()
            },
        },
    ];
    let mut words = Vec::new();
    let mut at = 0.0;
    for word in prose.split(' ') {
        words.push((at, at + 5.0 * word.len() as f64));
        at += 5.0 * word.len() as f64 + 3.0;
    }
    let mut at = value_x;
    for word in value.split(' ') {
        words.push((at, at + 6.0 * word.len() as f64));
        at += 6.0 * word.len() as f64 + 6.0;
    }
    Line {
        text,
        runs,
        rect: Rect {
            x0: 0.0,
            y0: baseline - 2.0,
            x1: at,
            y1: baseline + 8.0,
        },
        baseline,
        size: 10.0,
        font: font("Serif", false),
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words,
        annotation: false,
        tag: crate::layout::LineTag::None,
        mono: None,
    }
}

fn coded(line: &Line) -> bool {
    line.runs.iter().any(|run| run.style.code)
}

#[test]
fn values_that_start_in_one_column_on_rows_under_each_other_are_not_code() {
    let mut lines = vec![
        row("Name", "JOHN Q SMITH", 100.0, 80.0),
        row("Street address", "123 MAIN ST", 88.0, 80.0),
    ];

    settle(&mut lines);

    assert!(!coded(&lines[0]) && !coded(&lines[1]));
    assert_eq!(lines[0].runs.len(), 1);
}

#[test]
fn a_span_with_no_span_in_its_column_on_the_next_row_stays_code() {
    let mut lines = vec![
        row("Call", "read_all()", 100.0, 60.0),
        row("Then call", "page_text()", 88.0, 80.0),
    ];

    settle(&mut lines);

    assert!(coded(&lines[0]) && coded(&lines[1]));
}

#[test]
fn spans_in_one_column_with_a_blank_row_between_stay_code() {
    let mut lines = vec![
        row("Name", "JOHN", 100.0, 80.0),
        row("Street", "MAIN", 60.0, 80.0),
    ];

    settle(&mut lines);

    assert!(coded(&lines[0]) && coded(&lines[1]));
}

#[test]
fn a_span_that_does_not_end_its_line_stays_code() {
    let mut first = row("Run", "make test", 100.0, 80.0);
    first.text.push_str(" first");
    first.runs.push(Run {
        range: first.text.len() - 6..first.text.len(),
        style: Style::default(),
    });
    first.words.push((150.0, 180.0));
    let mut lines = vec![first, row("Then", "make install", 88.0, 80.0)];

    settle(&mut lines);

    assert!(coded(&lines[0]) && coded(&lines[1]));
}

#[test]
fn glyphs_of_a_fixed_font_come_out_of_a_line_as_code() {
    let courier = font("Courier", true);
    let serif = font("Serif", false);
    let mut chars: Vec<TextChar> = Vec::new();
    let mut x = 0.0;
    for (text, face, fixed) in [("Call ", &serif, false), ("run()", &courier, true)] {
        for char in text.chars() {
            let width = if fixed { 6.0 } else { 4.0 };
            chars.push(TextChar {
                fixed,
                struck: false,
                ..glyph(&char.to_string(), x, width, face)
            });
            x += width;
        }
    }

    let lines = lines::build(&chars);

    assert_eq!(lines.len(), 1);
    let code: Vec<&str> = lines[0]
        .runs
        .iter()
        .filter(|run| run.style.code)
        .map(|run| &lines[0].text[run.range.clone()])
        .collect();
    assert_eq!(code, vec!["run()"]);
}
