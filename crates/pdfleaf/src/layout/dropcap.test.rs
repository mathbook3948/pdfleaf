use super::*;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, x0: f64, word: f64, baseline: f64, size: f64) -> Line {
    let x1 = word + 8.0 * size;
    Line {
        mono: None,
        annotation: false,
        tag: LineTag::None,
        runs: plain_runs(text),
        text: text.into(),
        rect: Rect {
            x0,
            y0: baseline - size * 0.2,
            x1,
            y1: baseline + size * 0.8,
        },
        baseline,
        size,
        font: Arc::new(FontStyle::default()),
        first_word: size,
        bullet: 0,
        splits_word: false,
        words: vec![(word, x1)],
    }
}

fn cap(text: &str, baseline: f64) -> Line {
    let mut cap = line(text, 56.0, 56.0, baseline, 40.0);
    cap.rect.x1 = 92.0;
    cap.rect.y1 = baseline + 52.0;
    cap.words = vec![(56.0, 92.0)];
    cap
}

fn texts(lines: &[Line]) -> Vec<&str> {
    let mut lines: Vec<&Line> = lines.iter().collect();
    lines.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    lines.iter().map(|line| line.text.as_str()).collect()
}

fn paragraph() -> Vec<Line> {
    vec![
        line("his report", 95.0, 95.0, 774.0, 12.0),
        line("which sets", 95.0, 95.0, 760.0, 12.0),
        line("many parts", 95.0, 95.0, 746.0, 12.0),
        line("the load", 56.0, 56.0, 732.0, 12.0),
    ]
}

#[test]
fn a_drop_cap_starts_the_first_word_of_its_paragraph() {
    let mut lines = paragraph();
    lines.push(cap("T", 746.0));
    let lines = seat(lines);
    assert_eq!(
        texts(&lines),
        ["This report", "which sets", "many parts", "the load"]
    );
    assert_eq!(
        lines
            .iter()
            .find(|line| line.baseline == 774.0)
            .unwrap()
            .rect
            .x0,
        56.0
    );
}

#[test]
fn a_drop_cap_before_a_drawn_space_is_a_word_of_its_own() {
    let mut lines = paragraph();
    lines[0] = line("report", 95.0, 99.0, 774.0, 12.0);
    lines.push(cap("A", 746.0));
    let lines = seat(lines);
    assert_eq!(texts(&lines)[0], "A report");
}

#[test]
fn a_drop_cap_whose_box_touches_the_lines_beside_it_still_starts_them() {
    let mut lines = paragraph();
    let mut touching = cap("O", 746.0);
    touching.rect.x1 = 95.01;
    lines.push(touching);
    assert_eq!(texts(&seat(lines))[0], "Ohis report");
}

#[test]
fn a_large_letter_beside_one_line_stays_apart() {
    let lines = vec![line("his report", 95.0, 95.0, 746.0, 12.0), cap("T", 746.0)];
    assert_eq!(texts(&seat(lines)).len(), 2);
}

#[test]
fn a_large_letter_off_the_baseline_of_the_lines_beside_it_stays_apart() {
    let mut lines = paragraph();
    lines.push(cap("T", 752.0));
    assert_eq!(texts(&seat(lines)).len(), 5);
}

#[test]
fn a_large_logo_that_reaches_far_above_the_lines_beside_it_stays_apart() {
    let lines = vec![
        line("first line", 95.0, 95.0, 760.0, 12.0),
        line("second line", 95.0, 95.0, 746.0, 12.0),
        Line {
            size: 60.0,
            ..cap("AI", 746.0)
        },
    ];
    assert_eq!(texts(&seat(lines)).len(), 3);
}

#[test]
fn a_large_word_stays_apart() {
    let mut lines = paragraph();
    lines.push(cap("The", 746.0));
    assert_eq!(texts(&seat(lines)).len(), 5);
}

#[test]
fn a_letter_of_the_body_size_stays_apart() {
    let mut lines = paragraph();
    let mut small = line("T", 56.0, 56.0, 746.0, 12.0);
    small.rect.x1 = 92.0;
    small.rect.y1 = 798.0;
    lines.push(small);
    assert_eq!(texts(&seat(lines)).len(), 5);
}

#[test]
fn seating_grows_with_the_lines() {
    let page = |count: usize| -> Vec<Line> {
        (0..count)
            .flat_map(|index| {
                let base = 10_000.0 - 100.0 * index as f64;
                let mut lines: Vec<Line> = (0..3)
                    .map(|row| line("his", 95.0, 95.0, base + 14.0 * row as f64, 12.0))
                    .collect();
                lines.push(cap("T", base));
                lines
            })
            .collect()
    };
    let (small_lines, small) = work::measure(|| seat(page(100)));
    let (_, large) = work::measure(|| seat(page(400)));
    assert_eq!(small_lines.len(), 300);
    assert!(large <= 5 * small + 100, "{small} -> {large}");
}
