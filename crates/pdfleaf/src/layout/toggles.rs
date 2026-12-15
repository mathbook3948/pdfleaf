use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use crate::hash::Seeded;
use crate::text::Direction;
use crate::text::TextChar;
use crate::text::Toggle;
use crate::work;

const SEATING_WORK_PER_GLYPH: usize = 32;

type Rows = BTreeMap<i64, Vec<(f64, usize)>>;

fn row_key(y: f64) -> i64 {
    y.floor() as i64
}

fn is_quarter_turn(direction: Direction) -> bool {
    !matches!(direction, Direction::Tilted(_))
}

fn drawn_by(ranges: &[Range<usize>], run: usize) -> bool {
    let at = ranges.partition_point(|range| range.end <= run);
    ranges.get(at).is_some_and(|range| range.contains(&run))
}

fn nearest(
    chars: &[TextChar],
    rows: &Rows,
    mark: &TextChar,
    steps: &mut usize,
) -> Option<(f64, usize, usize)> {
    let middle = (mark.x0 + mark.x1) / 2.0;
    let centre = (mark.y0 + mark.y1) / 2.0;
    let within = |at: &usize| {
        let char = &chars[*at];
        (mark.y0..=mark.y1).contains(&char.origin_y) && (char.y0..=char.y1).contains(&centre)
    };
    let mut best: Option<(f64, usize, usize)> = None;
    for (_, row) in rows.range(row_key(mark.y0)..=row_key(mark.y1)) {
        *steps += 1 + row.len().ilog2() as usize;
        let split = row.partition_point(|(x0, _)| *x0 < middle);
        let right = row[split..].iter().map(|item| item.1);
        let left = row[..split].iter().rev().map(|item| item.1);
        let right = right.inspect(|_| *steps += 1).find(within);
        let left = left.inspect(|_| *steps += 1).find(within);
        let candidates = [
            right.map(|at| (chars[at].x0 - mark.x1, at, at)),
            left.map(|at| (mark.x0 - chars[at].x1, at + 1, at)),
        ];
        for candidate in candidates.into_iter().flatten() {
            if best.is_none_or(|known| candidate.0 < known.0) {
                best = Some(candidate);
            }
        }
    }
    best
}

/// Puts the mark of each check box and radio button of a page beside the text on its line, and
/// leaves out what the appearance of a seated box drew.
///
/// Both the glyphs and the marks are in the frame where their own direction reads left to right.
/// A glyph is on the line of a mark when it runs the same way, its baseline lies within the
/// height of the mark's box, and its own box holds the middle of the mark's box. Of the inked
/// glyphs on that line the one whose edge is closest to the mark, on either side, takes it: the
/// mark goes right before that glyph when the glyph lies to the right and right after it when
/// the glyph lies to the left, with a space between them, and takes the glyph's annotation flag.
/// The glyphs of the appearance of a seated box are left out. A mark with no glyph on its line,
/// or one left once seating has cost a fixed multiple of the glyphs and marks of the page, is
/// left out instead, and its appearance stays. A seated mark also takes the glyph's tag of the
/// logical structure, and a second mark of the same state on the same box, as a field's widget
/// listed twice gives, is left out with its appearance.
pub(crate) fn seat(chars: &mut Vec<TextChar>, toggles: Vec<Toggle>) {
    if toggles.is_empty() {
        return;
    }
    work::add(chars.len() + toggles.len());
    let mut drawn: Vec<Range<usize>> = toggles
        .iter()
        .map(|toggle| toggle.appearance.clone())
        .filter(|range| !range.is_empty())
        .collect();
    drawn.sort_by_key(|range| range.start);
    let mut rows: HashMap<(Direction, bool), Rows, Seeded> = HashMap::with_hasher(Seeded::new());
    for toggle in &toggles {
        rows.entry((toggle.glyph.direction, toggle.glyph.vertical))
            .or_default();
    }
    for (at, char) in chars.iter().enumerate() {
        let inked = char.text.chars().any(|piece| !piece.is_whitespace());
        if !inked || !char.origin_y.is_finite() || drawn_by(&drawn, char.run) {
            continue;
        }
        if let Some(lines) = rows.get_mut(&(char.direction, char.vertical)) {
            lines
                .entry(row_key(char.origin_y))
                .or_default()
                .push((char.x0, at));
        }
    }
    for lines in rows.values_mut() {
        for row in lines.values_mut() {
            work::add(row.len());
            row.sort_by(|left, right| left.0.total_cmp(&right.0));
        }
    }
    let mut budget = SEATING_WORK_PER_GLYPH.saturating_mul(chars.len() + toggles.len());
    let mut seated: Vec<(usize, TextChar)> = Vec::with_capacity(toggles.len());
    let mut dropped: Vec<Range<usize>> = Vec::new();
    let mut shown: HashSet<([u64; 4], Arc<str>), Seeded> = HashSet::with_hasher(Seeded::new());
    for toggle in toggles {
        let mut mark = toggle.glyph;
        let lines = rows.get(&(mark.direction, mark.vertical));
        let found = match lines {
            Some(lines) if budget > 0 && is_quarter_turn(mark.direction) && mark.y0 <= mark.y1 => {
                let mut steps = 0;
                let found = nearest(chars, lines, &mark, &mut steps);
                work::add(steps);
                budget = budget.saturating_sub(steps);
                found
            }
            _ => None,
        };
        let Some((_, place, neighbour)) = found else {
            continue;
        };
        dropped.push(toggle.appearance);
        let bits = [mark.x0, mark.y0, mark.x1, mark.y1].map(f64::to_bits);
        if !shown.insert((bits, Arc::clone(&mark.text))) {
            continue;
        }
        mark.annotation = chars[neighbour].annotation;
        mark.tag = chars[neighbour].tag;
        mark.text = match place == neighbour {
            true => format!("{} ", mark.text),
            false => format!(" {}", mark.text),
        }
        .into();
        seated.push((place, mark));
    }
    dropped.retain(|range| !range.is_empty());
    dropped.sort_by_key(|range| range.start);
    seated.sort_by_key(|(place, _)| *place);
    let mut out = Vec::with_capacity(chars.len() + seated.len());
    let mut pending = seated.into_iter().peekable();
    for (at, char) in std::mem::take(chars).into_iter().enumerate() {
        while let Some((_, mark)) = pending.next_if(|(place, _)| *place == at) {
            out.push(mark);
        }
        if !drawn_by(&dropped, char.run) {
            out.push(char);
        }
    }
    out.extend(pending.map(|(_, mark)| mark));
    *chars = out;
}

#[cfg(test)]
#[path = "toggles.test.rs"]
mod tests;
