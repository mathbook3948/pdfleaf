use std::collections::HashMap;

use crate::text::Direction;
use crate::text::TextChar;

const SAME_SIZE: f64 = 0.95;
const OVERLAP: f64 = 0.75;
const SAME_ORIGIN: f64 = 0.12;
const SAME_ADVANCE: f64 = 0.5;
const OVERLAP_ORIGIN: f64 = 0.2;
const MAX_BUCKET: f64 = 200.0;

type Cell<'a> = (Direction, bool, &'a str, i32, i64, i64);

fn is_placed(char: &TextChar) -> bool {
    char.size > 0.0
        && [
            char.x0,
            char.y0,
            char.x1,
            char.y1,
            char.origin_x,
            char.origin_y,
            char.size,
        ]
        .iter()
        .all(|value| value.is_finite())
}

fn bucket(size: f64) -> i32 {
    size.log2().floor().clamp(-MAX_BUCKET, MAX_BUCKET) as i32
}

fn side(bucket: i32) -> f64 {
    2.0_f64.powi(bucket + 1)
}

fn cell_of(value: f64, side: f64) -> i64 {
    (value / side).floor() as i64
}

fn area(char: &TextChar) -> f64 {
    (char.x1 - char.x0).max(0.0) * (char.y1 - char.y0).max(0.0)
}

fn overlap(a: &TextChar, b: &TextChar) -> f64 {
    let width = a.x1.min(b.x1) - a.x0.max(b.x0);
    let height = a.y1.min(b.y1) - a.y0.max(b.y0);
    width.max(0.0) * height.max(0.0)
}

fn redraws(seen: &TextChar, next: &TextChar) -> bool {
    let size = seen.size.max(next.size);
    if seen.font != next.font || seen.size.min(next.size) < SAME_SIZE * size {
        return false;
    }
    let width = (seen.x1 - seen.x0).min(next.x1 - next.x0);
    let height = (seen.y1 - seen.y0).min(next.y1 - next.y0);
    let dx = (seen.origin_x - next.origin_x).abs();
    let dy = (seen.origin_y - next.origin_y).abs();
    if dx <= (SAME_ORIGIN * size).min(SAME_ADVANCE * width)
        && dy <= (SAME_ORIGIN * size).min(SAME_ADVANCE * height)
    {
        return true;
    }
    let smaller = area(seen).min(area(next));
    dx.max(dy) <= OVERLAP_ORIGIN * size && smaller > 0.0 && overlap(seen, next) >= OVERLAP * smaller
}

/// Leaves out every glyph that redraws an earlier one, keeping the order of the rest.
///
/// A glyph redraws an earlier one when it shows the same text in the same font, direction, and
/// writing mode at about the same size, and sits where the earlier one does, either with its
/// box mostly over the other's or with its origin a small fraction of the size away and of its own box. Fake
/// bold, drop shadows, and a string shown twice all come out as the glyphs shown first.
/// Glyphs are looked up by a grid whose cells grow with the size, so the work stays near
/// linear in the number of glyphs.
pub(super) fn dedupe(chars: Vec<TextChar>) -> Vec<TextChar> {
    let mut kept = vec![true; chars.len()];
    let mut grid: HashMap<Cell, Vec<usize>> = HashMap::new();
    for (index, char) in chars.iter().enumerate() {
        if !is_placed(char) {
            continue;
        }
        let here = bucket(char.size);
        let center = ((char.x0 + char.x1) / 2.0, (char.y0 + char.y1) / 2.0);
        let found = (here - 1..=here + 1).any(|near| {
            let (column, row) = (cell_of(center.0, side(near)), cell_of(center.1, side(near)));
            (column.saturating_sub(1)..=column.saturating_add(1)).any(|x| {
                (row.saturating_sub(1)..=row.saturating_add(1)).any(|y| {
                    let key = (
                        char.direction,
                        char.vertical,
                        char.text.as_str(),
                        near,
                        x,
                        y,
                    );
                    grid.get(&key)
                        .is_some_and(|seen| seen.iter().any(|at| redraws(&chars[*at], char)))
                })
            })
        });
        if found {
            kept[index] = false;
            continue;
        }
        let key = (
            char.direction,
            char.vertical,
            char.text.as_str(),
            here,
            cell_of(center.0, side(here)),
            cell_of(center.1, side(here)),
        );
        grid.entry(key).or_default().push(index);
    }
    let mut flags = kept.into_iter();
    chars
        .into_iter()
        .filter(|_| flags.next().unwrap_or(true))
        .collect()
}

#[cfg(test)]
#[path = "overprint.test.rs"]
mod tests;
