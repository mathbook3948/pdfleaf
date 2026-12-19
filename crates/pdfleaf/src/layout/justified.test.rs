use super::*;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(words: &[(&str, f64, f64)], baseline: f64, size: f64) -> Line {
    let text = words
        .iter()
        .map(|word| word.0)
        .collect::<Vec<_>>()
        .join(" ");
    let x0 = words.first().map_or(0.0, |word| word.1);
    let x1 = words.last().map_or(0.0, |word| word.2);
    Line {
        mono: None,
        annotation: false,
        tag: LineTag::None,
        runs: plain_runs(&text),
        text,
        rect: Rect {
            x0,
            y0: baseline - size * 0.2,
            x1,
            y1: baseline + size * 0.8,
        },
        baseline,
        size,
        font: Arc::new(FontStyle::default()),
        first_word: words.first().map_or(0.0, |word| word.2 - word.1),
        bullet: 0,
        splits_word: false,
        words: words.iter().map(|word| (word.1, word.2)).collect(),
    }
}

fn under(baseline: f64) -> Line {
    line(
        &[("one", 72.0, 120.0), ("measure", 124.0, 300.0)],
        baseline,
        10.0,
    )
}

fn texts(lines: &[Line]) -> Vec<&str> {
    let mut lines: Vec<&Line> = lines.iter().collect();
    lines.sort_by(|a, b| {
        b.baseline
            .total_cmp(&a.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn a_line_cut_at_its_stretched_gaps_joins_over_the_measure_below() {
    let left = line(&[("we", 72.0, 100.0), ("set", 124.0, 160.0)], 700.0, 10.0);
    let right = line(
        &[("the", 184.0, 220.0), ("line", 244.0, 300.0)],
        700.0,
        10.0,
    );
    let lines = join(vec![right, under(688.0), left]);
    assert_eq!(texts(&lines), ["we set the line", "one measure"]);
}

#[test]
fn a_line_cut_twice_joins_into_one() {
    let a = line(&[("we", 72.0, 100.0)], 700.0, 10.0);
    let b = line(&[("set", 124.0, 160.0), ("the", 184.0, 220.0)], 700.0, 10.0);
    let c = line(&[("line", 244.0, 300.0)], 700.0, 10.0);
    let lines = join(vec![c, a, b, under(688.0)]);
    assert_eq!(texts(&lines), ["we set the line", "one measure"]);
}

#[test]
fn a_question_and_its_boxes_stay_apart() {
    let left = line(&[("did", 72.0, 90.0), ("you", 93.0, 110.0)], 700.0, 10.0);
    let right = line(&[("☐", 230.0, 238.0), ("Yes", 241.0, 300.0)], 700.0, 10.0);
    let lines = join(vec![left, right, under(688.0)]);
    assert_eq!(texts(&lines), ["did you", "☐ Yes", "one measure"]);
}

#[test]
fn a_smaller_margin_label_stays_apart() {
    let label = line(&[("CAUTION", 72.0, 100.0)], 700.0, 7.0);
    let right = line(
        &[("the", 124.0, 220.0), ("line", 244.0, 300.0)],
        700.0,
        10.0,
    );
    let lines = join(vec![label, right, under(688.0)]);
    assert_eq!(texts(&lines), ["CAUTION", "the line", "one measure"]);
}

#[test]
fn pieces_with_no_line_below_stay_apart() {
    let left = line(&[("we", 72.0, 100.0), ("set", 124.0, 160.0)], 700.0, 10.0);
    let right = line(
        &[("the", 184.0, 220.0), ("line", 244.0, 300.0)],
        700.0,
        10.0,
    );
    let lines = join(vec![left, right, under(600.0)]);
    assert_eq!(texts(&lines), ["we set", "the line", "one measure"]);
}

#[test]
fn pieces_over_a_shorter_line_stay_apart() {
    let left = line(&[("we", 72.0, 100.0), ("set", 124.0, 160.0)], 700.0, 10.0);
    let right = line(
        &[("the", 184.0, 220.0), ("line", 244.0, 300.0)],
        700.0,
        10.0,
    );
    let short = line(
        &[("one", 72.0, 120.0), ("short", 124.0, 250.0)],
        688.0,
        10.0,
    );
    let lines = join(vec![left, right, short]);
    assert_eq!(texts(&lines), ["we set", "the line", "one short"]);
}

#[test]
fn pieces_over_two_columns_stay_apart() {
    let left = line(&[("we", 72.0, 100.0), ("set", 124.0, 160.0)], 700.0, 10.0);
    let right = line(
        &[("the", 184.0, 220.0), ("line", 244.0, 300.0)],
        700.0,
        10.0,
    );
    let first = line(&[("one", 72.0, 150.0)], 688.0, 10.0);
    let second = line(&[("two", 180.0, 300.0)], 688.0, 10.0);
    let lines = join(vec![left, right, first, second]);
    assert_eq!(texts(&lines), ["we set", "the line", "one", "two"]);
}

#[test]
fn joining_grows_with_the_lines() {
    let page = |rows: usize| -> Vec<Line> {
        (0..rows)
            .flat_map(|row| {
                let baseline = 700.0 - 12.0 * row as f64;
                [
                    line(
                        &[("we", 72.0, 100.0), ("set", 124.0, 160.0)],
                        baseline,
                        10.0,
                    ),
                    line(
                        &[("the", 184.0, 220.0), ("line", 244.0, 300.0)],
                        baseline,
                        10.0,
                    ),
                ]
            })
            .collect()
    };
    let (_, small) = work::measure(|| join(page(200)));
    let (_, large) = work::measure(|| join(page(800)));
    assert!(large <= 5 * small + 100, "{small} -> {large}");
}

#[test]
fn many_pieces_over_many_lines_grow_with_the_pieces() {
    let page = |count: usize| -> Vec<Line> {
        (0..count)
            .flat_map(|index| {
                let x = 40.0 * index as f64;
                [
                    line(&[("a", x, x + 10.0)], 700.0, 10.0),
                    line(&[("b", x + 20.0, x + 30.0)], 688.0, 10.0),
                ]
            })
            .collect()
    };
    let (_, small) = work::measure(|| join(page(500)));
    let (_, large) = work::measure(|| join(page(2000)));
    assert!(large <= 5 * small + 100, "{small} -> {large}");
}

#[test]
fn a_long_chain_of_pieces_grows_with_the_pieces() {
    let page = |count: usize| -> Vec<Line> {
        let mut lines: Vec<Line> = (0..count)
            .map(|index| {
                let x = 30.0 * index as f64;
                line(&[("a", x, x + 10.0)], 700.0, 10.0)
            })
            .collect();
        let end = 30.0 * count as f64 - 20.0;
        lines.push(line(&[("under", 0.0, end)], 688.0, 10.0));
        lines
    };
    let (small_lines, small) = work::measure(|| join(page(500)));
    let (_, large) = work::measure(|| join(page(2000)));
    assert_eq!(small_lines.len(), 2);
    assert!(large <= 5 * small + 100, "{small} -> {large}");
}
