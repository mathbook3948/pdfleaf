use std::collections::HashMap;

use crate::text::Direction;
use crate::text::TextChar;
use crate::text::Tilt;
use crate::text::interpreter::QUARTER_TURN_TOLERANCE_DEGREES;
use crate::work;

const ANGLE_GRAIN: f64 = 1.0e9;
const JOIN_GAP: f64 = 0.15;
const WRITTEN_PRECISION: f64 = 0.001;

/// Settles which glyphs on a tilted baseline are text.
///
/// Glyphs whose baselines agree to within the rounding of the numbers that placed them share one
/// direction, which is the first of them, and a glyph whose direction no other glyph shares is
/// left out. Two glyphs that run the same way are evidence of a line, and a scatter of glyphs
/// that each turn their own way has none.
///
/// Before that, glyphs that follow one another in the content at one size, out of vertical
/// writing, each starting within 0.15 em of where the one before it ends, are one run. A glyph
/// set along a path starts on the path while the one before it ends on its tangent, which leaves
/// a gap of about the square of the glyph width times the curvature over two, near 0.06 em for
/// a 6 pt glyph on a seal of 30 pt radius, and the limit stays narrower than a word space, so
/// each word along a curve is a run of its own. Glyphs at either end of a run that run the same
/// way as their neighbour and sit on its baseline, to the thousandth of an em a written number
/// keeps, or that one text operator showed on one matrix, are already a line and are left as
/// they are, and the glyphs between
/// them, each turned another way, are text along a curve. Those are laid along the straight line
/// from the start of the first to the end of the last, each as far along as it lay from the
/// start of the one before it, so they read as one line in their order.
pub(crate) fn settle(chars: &mut Vec<TextChar>) {
    unroll(chars);
    if !chars.iter().any(|char| char.direction.is_tilted()) {
        return;
    }
    let mut seen: HashMap<i64, (Tilt, usize)> = HashMap::new();
    for char in chars.iter() {
        if let Direction::Tilted(tilt) = char.direction {
            seen.entry(grain(tilt))
                .and_modify(|(_, count)| *count += 1)
                .or_insert((tilt, 1));
        }
    }
    chars.retain_mut(|char| {
        let Direction::Tilted(tilt) = char.direction else {
            return true;
        };
        match seen.get(&grain(tilt)) {
            Some((first, count)) if *count >= 2 => {
                char.direction = Direction::Tilted(*first);
                true
            }
            _ => false,
        }
    });
}

fn unroll(chars: &mut [TextChar]) {
    work::add(chars.len());
    let mut start = 0;
    while start < chars.len() {
        let mut end = start + 1;
        while end < chars.len() && follows_round(&chars[end - 1], &chars[end]) {
            end += 1;
        }
        let same = |a: usize, b: usize| lined(&chars[a], &chars[b]);
        let mut low = start;
        while low + 1 < end && same(low, low + 1) {
            low += 1;
        }
        if low > start {
            low += 1;
        }
        let mut high = end - 1;
        while high > low && same(high, high - 1) {
            high -= 1;
        }
        if high + 1 < end {
            high = high.saturating_sub(1);
        }
        let turns = (low < high)
            && chars[low + 1..=high]
                .iter()
                .any(|char| char.direction != chars[low].direction);
        if turns {
            lay_straight(&mut chars[low..=high]);
        }
        start = end;
    }
}

fn lined(last: &TextChar, next: &TextChar) -> bool {
    if last.direction != next.direction {
        return false;
    }
    let (_, from) = last.direction.upright(last.origin_x, last.origin_y);
    let (_, to) = next.direction.upright(next.origin_x, next.origin_y);
    last.run == next.run || (to - from).abs() <= WRITTEN_PRECISION * last.size.max(next.size)
}

fn frame(char: &TextChar) -> [f64; 4] {
    if let Some(cell) = char.cell {
        return cell;
    }
    let (ox, oy) = char.direction.upright(char.origin_x, char.origin_y);
    let corners = [
        (char.x0, char.y0),
        (char.x1, char.y0),
        (char.x0, char.y1),
        (char.x1, char.y1),
    ]
    .map(|(x, y)| char.direction.upright(x, y));
    let low = |pick: fn(&(f64, f64)) -> f64| corners.iter().map(pick).fold(f64::INFINITY, f64::min);
    let high =
        |pick: fn(&(f64, f64)) -> f64| corners.iter().map(pick).fold(f64::NEG_INFINITY, f64::max);
    [
        low(|point| point.0) - ox,
        low(|point| point.1) - oy,
        high(|point| point.0) - ox,
        high(|point| point.1) - oy,
    ]
}

fn along(char: &TextChar, offset: f64) -> (f64, f64) {
    let (dx, dy) = char.direction.onto_page(offset, 0.0);
    (char.origin_x + dx, char.origin_y + dy)
}

fn follows_round(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size);
    let ends = along(last, frame(last)[2]);
    let starts = along(next, frame(next)[0]);
    !last.vertical
        && !next.vertical
        && !last.mirrored
        && !next.mirrored
        && (last.size * 2.0).round() == (next.size * 2.0).round()
        && size.is_finite()
        && (starts.0 - ends.0).hypot(starts.1 - ends.1) <= JOIN_GAP * size
}

fn lay_straight(run: &mut [TextChar]) {
    let (Some(first), Some(last)) = (run.first(), run.last()) else {
        return;
    };
    let from = along(first, frame(first)[0]);
    let to = along(last, frame(last)[2]);
    let angle = (to.1 - from.1).atan2(to.0 - from.0);
    if !angle.is_finite() {
        return;
    }
    let direction = Direction::nearest(angle.to_degrees(), QUARTER_TURN_TOLERANCE_DEGREES)
        .unwrap_or(Direction::Tilted(Tilt::of(angle)));
    let mut distance = 0.0;
    let mut previous = from;
    for char in run.iter_mut() {
        let cell = frame(char);
        let starts = along(char, cell[0]);
        distance += (starts.0 - previous.0).hypot(starts.1 - previous.1);
        previous = starts;
        let (dx, dy) = direction.onto_page(distance - cell[0], 0.0);
        let origin = (from.0 + dx, from.1 + dy);
        let corners = [
            (cell[0], cell[1]),
            (cell[2], cell[1]),
            (cell[0], cell[3]),
            (cell[2], cell[3]),
        ]
        .map(|(x, y)| {
            let (dx, dy) = direction.onto_page(x, y);
            (origin.0 + dx, origin.1 + dy)
        });
        char.origin_x = origin.0;
        char.origin_y = origin.1;
        char.x0 = corners
            .iter()
            .map(|point| point.0)
            .fold(f64::INFINITY, f64::min);
        char.y0 = corners
            .iter()
            .map(|point| point.1)
            .fold(f64::INFINITY, f64::min);
        char.x1 = corners
            .iter()
            .map(|point| point.0)
            .fold(f64::NEG_INFINITY, f64::max);
        char.y1 = corners
            .iter()
            .map(|point| point.1)
            .fold(f64::NEG_INFINITY, f64::max);
        char.cell = direction.is_tilted().then_some(cell);
        char.direction = direction;
    }
}

fn grain(tilt: Tilt) -> i64 {
    (tilt.radians() * ANGLE_GRAIN).round() as i64
}

/// Puts the glyph in the frame where its direction reads left to right.
pub(crate) fn upright(char: &mut TextChar) {
    let direction = char.direction;
    let flip = |(x, y): (f64, f64)| if char.mirrored { (x, -y) } else { (x, y) };
    (char.origin_x, char.origin_y) = flip(direction.upright(char.origin_x, char.origin_y));
    if let (Direction::Tilted(_), Some([left, low, right, high])) = (direction, char.cell) {
        char.x0 = char.origin_x + left;
        char.y0 = char.origin_y + low;
        char.x1 = char.origin_x + right;
        char.y1 = char.origin_y + high;
    } else {
        (char.x0, char.y0) = flip(direction.upright(char.x0, char.y0));
        (char.x1, char.y1) = flip(direction.upright(char.x1, char.y1));
    }
    if char.x1 < char.x0 {
        std::mem::swap(&mut char.x0, &mut char.x1);
    }
    if char.y1 < char.y0 {
        std::mem::swap(&mut char.y0, &mut char.y1);
    }
}

#[cfg(test)]
#[path = "tilted.test.rs"]
mod tests;
