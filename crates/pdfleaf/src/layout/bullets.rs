use std::collections::HashMap;
use std::sync::Arc;

use crate::heading::HEADING_RATIO;
use crate::layout::lines::MARKER_GAP;
use crate::layout::median;
use crate::text::Direction;
use crate::text::Dot;
use crate::text::FontStyle;
use crate::text::TextChar;
use crate::text::ink::Ink;
use crate::work;

const ROW_STEP: f64 = 0.25;
const MIN_SIDE: f64 = 0.12;
const MAX_SIDE: f64 = 0.75;
const MIN_RISE: f64 = 0.05;
const MAX_RISE: f64 = 0.8;
const MIN_GAP: f64 = 0.2;
const INLINE_GAP: f64 = 1.0;
const COLUMN_TOLERANCE: f64 = 0.5;
const NEST_CELL: f64 = 40.0;
const NEST_RATIO: f64 = 1.2;
const MAX_PER_CELL: usize = 8;
const DISC: &str = "\u{2022}";
const RING: &str = "\u{25E6}";
const SQUARE: &str = "\u{25AA}";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    Disc,
    Ring,
    Square,
}

impl Shape {
    fn of(dot: &Dot) -> Option<Shape> {
        match (dot.round, dot.filled) {
            (true, true) => Some(Shape::Disc),
            (true, false) => Some(Shape::Ring),
            (false, true) => Some(Shape::Square),
            (false, false) => None,
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Shape::Disc => DISC,
            Shape::Ring => RING,
            Shape::Square => SQUARE,
        }
    }
}

fn body_size(chars: &[TextChar]) -> f64 {
    let mut weights: HashMap<i64, usize> = HashMap::new();
    for char in chars.iter().filter(|char| can_anchor(char)) {
        *weights.entry((char.size * 2.0).round() as i64).or_default() += 1;
    }
    weights
        .into_iter()
        .max_by_key(|(size, weight)| (*weight, *size))
        .map_or(0.0, |(size, _)| size as f64 / 2.0)
}

struct Row {
    baseline: f64,
    members: Vec<usize>,
}

fn can_anchor(char: &TextChar) -> bool {
    char.direction == Direction::Rightward
        && !char.vertical
        && char.size > 0.0
        && [char.x0, char.x1, char.origin_y, char.size]
            .iter()
            .all(|value| value.is_finite())
        && char.text.chars().any(|char| !char.is_whitespace())
}

fn rows_of(chars: &[TextChar]) -> Vec<Row> {
    let mut order: Vec<usize> = (0..chars.len())
        .filter(|&at| can_anchor(&chars[at]))
        .collect();
    order.sort_by(|&a, &b| chars[a].origin_y.total_cmp(&chars[b].origin_y));
    work::add(order.len());
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for &at in &order {
        let starts = rows.last().and_then(|row| row.last()).is_none_or(|&last| {
            chars[at].origin_y - chars[last].origin_y > ROW_STEP * chars[last].size
        });
        if starts {
            rows.push(Vec::new());
        }
        if let Some(row) = rows.last_mut() {
            row.push(at);
        }
    }
    rows.into_iter()
        .map(|mut members| {
            work::add(members.len());
            members.sort_by(|&a, &b| chars[a].x0.total_cmp(&chars[b].x0));
            Row {
                baseline: median(members.iter().map(|&at| chars[at].origin_y)),
                members,
            }
        })
        .collect()
}

struct Candidate {
    shape: Shape,
    anchor: usize,
    dot: Dot,
    size: f64,
}

fn candidate(
    chars: &[TextChar],
    inks: &[Ink],
    rows: &[Row],
    body: f64,
    dot: &Dot,
) -> Option<Candidate> {
    let shape = Shape::of(dot)?;
    let side = side_of(dot);
    let center = (dot.y0 + dot.y1) / 2.0;
    if ![dot.x0, dot.x1, center]
        .iter()
        .all(|value| value.is_finite())
        || !dot.is_squarish()
    {
        return None;
    }
    let below = rows
        .partition_point(|row| row.baseline <= center)
        .checked_sub(1)?;
    let members = &rows[below].members;
    let first_right = members.partition_point(|&at| chars[at].x0 < dot.x1 - MIN_SIDE * side);
    let anchor = *members.get(first_right)?;
    let size = chars[anchor].size;
    if crate::list::is_marker_glyph(&chars[anchor].text) {
        return None;
    }
    let ink = inks.get(anchor)?;
    if !dot.ink.matches(*ink) {
        return None;
    }
    let rise = center - chars[anchor].origin_y;
    let gap = chars[anchor].x0 - dot.x1;
    let fits = size < HEADING_RATIO * body
        && (MIN_SIDE * size..=MAX_SIDE * size).contains(&side)
        && (MIN_RISE * size..=MAX_RISE * size).contains(&rise)
        && (MIN_GAP * size..=MARKER_GAP * size).contains(&gap);
    let starts_line = first_right
        .checked_sub(1)
        .is_none_or(|before| chars[members[before]].x1 < dot.x0 - INLINE_GAP * size);
    (fits && starts_line).then_some(Candidate {
        shape,
        anchor,
        dot: *dot,
        size,
    })
}

fn side_of(dot: &Dot) -> f64 {
    (dot.x1 - dot.x0).max(dot.y1 - dot.y0)
}

fn holds(outer: &Dot, inner: &Dot) -> bool {
    outer.x0 <= inner.x0
        && outer.y0 <= inner.y0
        && outer.x1 >= inner.x1
        && outer.y1 >= inner.y1
        && side_of(outer) > NEST_RATIO * side_of(inner)
}

fn hollow(outer: &Dot, inner: &Dot) -> bool {
    outer.filled && !outer.stroked && inner.filled && !inner.stroked && inner.ink.is_white()
}

fn cell_of(dot: &Dot) -> (i64, i64) {
    (
        ((dot.x0 + dot.x1) / (2.0 * NEST_CELL)).floor() as i64,
        ((dot.y0 + dot.y1) / (2.0 * NEST_CELL)).floor() as i64,
    )
}

fn nested(dots: &[Dot]) -> Vec<bool> {
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (at, dot) in dots.iter().enumerate() {
        if [dot.x0, dot.y0, dot.x1, dot.y1]
            .iter()
            .all(|value| value.is_finite())
        {
            let cell = cells.entry(cell_of(dot)).or_default();
            if cell.len() < MAX_PER_CELL {
                cell.push(at);
            }
        }
    }
    work::add(dots.len() * 9);
    let mut marks = vec![false; dots.len()];
    for (at, dot) in dots.iter().enumerate() {
        let (column, row) = cell_of(dot);
        for near in (column - 1..=column + 1).flat_map(|c| (row - 1..=row + 1).map(move |r| (c, r)))
        {
            for &other in cells.get(&near).into_iter().flatten() {
                if !holds(&dots[other], dot) {
                    continue;
                }
                if hollow(&dots[other], dot) {
                    marks[at] = true;
                } else {
                    marks[at] = true;
                    marks[other] = true;
                }
            }
        }
    }
    marks
}

fn in_columns(candidates: &mut [Candidate]) -> Vec<bool> {
    candidates.sort_by(|a, b| a.shape.cmp(&b.shape).then(a.dot.x0.total_cmp(&b.dot.x0)));
    let mut keep = vec![false; candidates.len()];
    let mut start = 0;
    while start < candidates.len() {
        let mut end = start + 1;
        while end < candidates.len()
            && candidates[end].shape == candidates[start].shape
            && candidates[end].dot.x0 - candidates[end - 1].dot.x0
                <= COLUMN_TOLERANCE * candidates[end].size
        {
            end += 1;
        }
        if end - start >= 2 {
            keep[start..end].fill(true);
        }
        start = end;
    }
    keep
}

/// Puts the bullet glyph a list item is marked with in front of the text of its line when the
/// page draws that bullet as a small shape instead of a glyph, as browsers do for the bullets of
/// a list. A shape counts as a bullet when it is about as high as the middle of a letter, sits
/// just left of the first glyph of a line with nothing near it on its left, is painted in the
/// color of that glyph, and shares its column with another shape of its kind on the page. A
/// shape in front of text larger than the body of the page leads a heading and is no bullet, and
/// neither is a shape in front of a glyph that is a list marker already. A shape that holds a
/// smaller one or sits inside a larger one is a check box or a radio button, not a bullet, unless
/// it is only filled and the smaller one is only filled in white, the color of the paper, which
/// makes a hollow bullet that counts as the one bullet of the larger shape.
/// `inks` holds the color of each glyph of `chars`.
pub(crate) fn insert(chars: Vec<TextChar>, inks: &[Ink], dots: &[Dot]) -> Vec<TextChar> {
    work::add(dots.len());
    if dots.is_empty() {
        return chars;
    }
    let rows = rows_of(&chars);
    let body = body_size(&chars);
    let boxed = nested(dots);
    let mut found: Vec<Candidate> = dots
        .iter()
        .zip(boxed)
        .filter(|(_, boxed)| !boxed)
        .filter_map(|(dot, _)| candidate(&chars, inks, &rows, body, dot))
        .collect();
    work::add(found.len());
    found.sort_by_key(|found| found.anchor);
    found.dedup_by_key(|found| found.anchor);
    let keep = in_columns(&mut found);
    let mut placed: Vec<Candidate> = found
        .into_iter()
        .zip(keep)
        .filter_map(|(found, keep)| keep.then_some(found))
        .collect();
    if placed.is_empty() {
        return chars;
    }
    placed.sort_by_key(|found| found.anchor);
    work::add(chars.len() + placed.len());
    let font = Arc::new(FontStyle::bullet());
    let mut out = Vec::with_capacity(chars.len() + placed.len());
    let mut next = placed.iter().peekable();
    for (at, char) in chars.into_iter().enumerate() {
        while let Some(found) = next.next_if(|found| found.anchor == at) {
            out.push(TextChar {
                text: found.shape.glyph().into(),
                x0: found.dot.x0,
                y0: found.dot.y0,
                x1: found.dot.x1,
                y1: found.dot.y1,
                origin_x: found.dot.x0,
                origin_y: char.origin_y,
                size: char.size,
                direction: Direction::Rightward,
                vertical: false,
                font: Arc::clone(&font),
                link: None,
                run: char.run,
                apart: false,
                cell: None,
                annotation: char.annotation,
            });
        }
        out.push(char);
    }
    out
}

#[cfg(test)]
#[path = "bullets.test.rs"]
mod tests;
