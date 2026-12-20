use super::*;
use crate::text::FontStyle;
use crate::text::Tag;
use std::sync::Arc;

const SIZE: f64 = 10.0;
const BASELINE: f64 = 700.0;
const AXIS: f64 = BASELINE + 2.5;

fn glyph(text: &str, x: f64, baseline: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: baseline - SIZE * 0.2,
        x1: x + SIZE * 0.5,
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
        tag: Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn run(text: &str, x: f64, baseline: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .filter(|(_, char)| *char != ' ')
        .map(|(at, char)| glyph(&char.to_string(), x + at as f64 * SIZE * 0.5, baseline))
        .collect()
}

fn lying(at: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Horizontal,
        at,
        from,
        to,
        width: 0.4,
    }
}

fn standing(at: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Vertical,
        at,
        from,
        to,
        width: 0.4,
    }
}

fn text(chars: &[TextChar]) -> String {
    chars.iter().map(|char| &*char.text).collect()
}

fn formula(over: &str, under: &str) -> (Vec<TextChar>, Ruling) {
    let width = over.len().max(under.len()) as f64 * SIZE * 0.5;
    let mut chars = run("K=", 100.0, BASELINE);
    chars.extend(run(over, 112.0, BASELINE + 7.0));
    chars.extend(run(under, 112.0, BASELINE - 8.0));
    chars.extend(run("mv", 114.0 + width, BASELINE));
    (chars, lying(AXIS, 111.0, 113.0 + width))
}

#[test]
fn a_fraction_in_a_formula_reads_inline_on_its_line() {
    let (mut chars, bar) = formula("1", "2");
    let kept = fold(&mut chars, &[bar]);
    assert_eq!(text(&chars), "K=1/2mv");
    assert_eq!(kept, Some(Vec::new()));
    assert!(
        chars
            .iter()
            .all(|char| char.origin_y == BASELINE && char.size == SIZE)
    );
}

#[test]
fn parts_of_more_than_one_word_take_parentheses() {
    let (mut chars, bar) = formula("a+b", "c  d");
    fold(&mut chars, &[bar]);
    assert_eq!(text(&chars), "K=(a+b)/(c d)mv");
}

#[test]
fn a_rule_with_nothing_standing_across_it_beside_it_stays() {
    let mut chars = run("1", 112.0, BASELINE + 7.0);
    chars.extend(run("2", 112.0, BASELINE - 8.0));
    let bars = [lying(AXIS, 111.0, 118.0)];
    assert_eq!(fold(&mut chars, &bars), None);
    assert_eq!(text(&chars), "12");
}

#[test]
fn a_rule_that_meets_another_rule_stays() {
    let (mut chars, bar) = formula("1", "2");
    let frame = standing(bar.to, AXIS - 20.0, AXIS + 20.0);
    assert_eq!(fold(&mut chars, &[bar, frame]), None);
}

#[test]
fn a_rule_under_part_of_a_longer_line_stays() {
    let (mut chars, bar) = formula("1", "2");
    chars.extend(run("345", 118.0, BASELINE - 8.0));
    assert_eq!(fold(&mut chars, &[bar]), None);
}

#[test]
fn a_rule_drawn_through_glyphs_stays() {
    let (mut chars, bar) = formula("1", "2");
    chars.push(glyph("x", 112.0, BASELINE));
    assert_eq!(fold(&mut chars, &[bar]), None);
}

#[test]
fn parts_spread_far_apart_or_far_short_of_the_rule_stay() {
    let (mut chars, _) = formula("1", "2");
    assert_eq!(fold(&mut chars.clone(), &[lying(AXIS, 111.0, 160.0)]), None);
    chars.extend(run("3", 140.0, BASELINE + 7.0));
    assert_eq!(fold(&mut chars, &[lying(AXIS, 111.0, 145.0)]), None);
}

fn page(count: usize) -> (Vec<TextChar>, Vec<Ruling>) {
    let (mut chars, mut rulings) = (Vec::new(), Vec::new());
    for at in 0..count {
        let (mut line, mut bar) = formula("1", "2");
        let shift = at as f64 * 3.0 * SIZE;
        for char in &mut line {
            char.y0 -= shift;
            char.y1 -= shift;
            char.origin_y -= shift;
        }
        bar.at -= shift;
        chars.extend(line);
        rulings.push(bar);
    }
    (chars, rulings)
}

fn work_of((mut chars, rulings): (Vec<TextChar>, Vec<Ruling>)) -> u64 {
    work::measure(|| fold(&mut chars, &rulings)).1
}

#[test]
fn many_fractions_cost_in_step_with_their_number() {
    let (small, large) = (work_of(page(1_000)), work_of(page(4_000)));
    assert!(large <= 5 * small + 1_000, "{small} -> {large}");
}

fn piled(count: usize) -> (Vec<TextChar>, Vec<Ruling>) {
    let (mut chars, bar) = formula("1", "2");
    let rulings = vec![bar; count];
    chars.extend((0..count).map(|_| glyph("1", 112.0, BASELINE + 7.0)));
    (chars, rulings)
}

#[test]
fn rules_and_glyphs_piled_on_one_spot_cost_in_step_with_their_number() {
    let (small, large) = (work_of(piled(1_000)), work_of(piled(4_000)));
    assert!(large <= 5 * small + 1_000, "{small} -> {large}");
}

#[test]
fn a_rule_reaching_far_past_text_spread_far_apart_costs_no_more_than_its_budget() {
    let (mut chars, mut bar) = formula("1", "2");
    bar.to = 1.0e12;
    chars.push(glyph("x", 1.0e9, BASELINE));
    let count = chars.len() + 1;
    let cost = work_of((chars, vec![bar]));
    assert!(cost <= 4 * 64 * count as u64 + 1_000, "{cost}");
}
