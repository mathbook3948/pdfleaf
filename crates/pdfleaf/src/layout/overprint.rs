use std::collections::HashMap;
use std::collections::HashSet;

use crate::text::Direction;
use crate::text::TextChar;
use crate::work;

const SAME_SIZE: f64 = 0.95;
const OVERLAP: f64 = 0.75;
const SAME_ORIGIN: f64 = 0.12;
const SAME_ADVANCE: f64 = 0.5;
const OVERLAP_ORIGIN: f64 = 0.2;
const MAX_BUCKET: f64 = 200.0;
const MAX_SCANNED: usize = 48;
const MAX_VERIFIED: usize = 16;

type Cell<'a> = (Direction, bool, &'a str, i32, i64, i64);

#[derive(Default)]
struct Grid<'a> {
    cells: HashMap<Cell<'a>, Vec<usize>>,
    sizes: HashSet<i32>,
}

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

fn same_glyph(seen: &TextChar, next: &TextChar) -> bool {
    is_placed(seen)
        && is_placed(next)
        && seen.text == next.text
        && seen.direction == next.direction
        && seen.vertical == next.vertical
        && redraws(seen, next)
}

fn is_ink(char: &TextChar) -> bool {
    char.text.chars().any(|ch| !ch.is_whitespace())
}

fn run_ends(ink: &[&TextChar]) -> Vec<usize> {
    let mut ends = vec![ink.len(); ink.len()];
    for at in (0..ink.len().saturating_sub(1)).rev() {
        ends[at] = if ink[at].run == ink[at + 1].run {
            ends[at + 1]
        } else {
            at + 1
        };
    }
    ends
}

fn key_of(char: &TextChar, bucket: i32, column: i64, row: i64) -> Cell<'_> {
    (
        char.direction,
        char.vertical,
        char.text.as_str(),
        bucket,
        column,
        row,
    )
}

fn scan(
    glyphs: &[&TextChar],
    grid: &Grid,
    glyph: &TextChar,
    mut accepts: impl FnMut(usize) -> bool,
) -> bool {
    let here = bucket(glyph.size);
    let center = ((glyph.x0 + glyph.x1) / 2.0, (glyph.y0 + glyph.y1) / 2.0);
    work::add(1);
    let mut scanned = 0;
    let mut verified = 0;
    for near in (here - 1..=here + 1).filter(|near| grid.sizes.contains(near)) {
        let (column, row) = (cell_of(center.0, side(near)), cell_of(center.1, side(near)));
        for x in column.saturating_sub(1)..=column.saturating_add(1) {
            for y in row.saturating_sub(1)..=row.saturating_add(1) {
                let Some(seen) = grid.cells.get(&key_of(glyph, near, x, y)) else {
                    continue;
                };
                for &at in seen.iter().rev() {
                    if scanned >= MAX_SCANNED || verified >= MAX_VERIFIED {
                        return false;
                    }
                    scanned += 1;
                    work::add(1);
                    if !redraws(glyphs[at], glyph) {
                        continue;
                    }
                    verified += 1;
                    if accepts(at) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn put<'a>(grid: &mut Grid<'a>, char: &'a TextChar, index: usize) {
    work::add(1);
    let here = bucket(char.size);
    let key = key_of(
        char,
        here,
        cell_of((char.x0 + char.x1) / 2.0, side(here)),
        cell_of((char.y0 + char.y1) / 2.0, side(here)),
    );
    grid.sizes.insert(here);
    grid.cells.entry(key).or_default().push(index);
}

fn earlier_copy_of_run(
    ink: &[&TextChar],
    kept: &[bool],
    grid: &Grid,
    run: std::ops::Range<usize>,
) -> Option<usize> {
    let mut found = None;
    scan(ink, grid, ink[run.start], |at| {
        work::add(run.len());
        let matches = at + run.len() <= run.start
            && (1..run.len()).all(|offset| {
                kept[at + offset] && same_glyph(ink[at + offset], ink[run.start + offset])
            });
        if matches {
            found = Some(at);
        }
        matches
    });
    found
}

fn leave_out_overstruck(chars: &[TextChar], kept: &mut [bool]) {
    work::add(chars.len());
    let mut start = 0;
    while start < chars.len() {
        let run = chars[start].run;
        let end = start
            + chars[start..]
                .iter()
                .take_while(|char| char.run == run)
                .count();
        if end - start > 1 {
            let glyphs: Vec<&TextChar> = chars[start..end].iter().collect();
            let mut grid = Grid::default();
            for (at, glyph) in glyphs.iter().enumerate() {
                if !is_ink(glyph) || !is_placed(glyph) {
                    continue;
                }
                if scan(&glyphs, &grid, glyph, |_| true) {
                    kept[start + at] = false;
                } else {
                    put(&mut grid, glyph, at);
                }
            }
        }
        start = end;
    }
}

/// Leaves out the glyphs that redraw earlier ones, keeping the order of the rest.
///
/// A glyph redraws another when it shows the same text in the same font, direction, and writing
/// mode at about the same size, either with its box mostly over the other's or with its origin
/// a small fraction of the size away and of its own box. Glyphs that are only white space leave
/// no ink, so they are neither compared nor looked up, and go with their run.
///
/// A glyph that redraws an earlier glyph of its own run, as when one string backs up and shows a
/// letter over itself, is left out alone. Otherwise the unit is the run: the glyphs one
/// text-showing operator produces. A run is left out when each of its remaining glyphs, in
/// order, redraws the glyph of one stretch of consecutive kept glyphs shown before it. The
/// stretch may be part of a longer run or cross runs, because a copy of a word is often split by
/// its operators at other places than the first one. Fake bold, drop shadows, and a string or
/// block shown twice come out as the run shown first, and so does a string shown again over a
/// stretch of a longer string. A run that matches only in part keeps all its glyphs, so
/// different strings that happen to overlap lose nothing. The one exception is a glyph of such
/// a run that redraws a glyph some whole run has already redrawn: a block shown several times
/// with one copy joined to the text after it is still seen as a copy there.
/// Glyphs are looked up by a grid whose cells grow with the size, from the first glyph of the
/// run, and only a bounded number of candidates is read per lookup, so the work stays near
/// linear in the number of glyphs.
pub(super) fn dedupe(chars: Vec<TextChar>) -> Vec<TextChar> {
    work::add(chars.len());
    let mut alive = vec![true; chars.len()];
    leave_out_overstruck(&chars, &mut alive);
    let inked: Vec<usize> = (0..chars.len())
        .filter(|&at| alive[at] && is_ink(&chars[at]))
        .collect();
    let ink: Vec<&TextChar> = inked.iter().map(|&at| &chars[at]).collect();
    let ends = run_ends(&ink);
    let mut kept = vec![true; ink.len()];
    let mut confirmed = vec![false; ink.len()];
    let mut whole: HashSet<usize> = HashSet::new();
    let mut any_confirmed = false;
    let mut grid = Grid::default();
    let mut start = 0;
    while start < ink.len() {
        let end = ends[start];
        let run = start..end;
        start = end;
        if ink[run.clone()].iter().all(|char| is_placed(char))
            && let Some(at) = earlier_copy_of_run(&ink, &kept, &grid, run.clone())
        {
            kept[run.clone()].fill(false);
            confirmed[at..at + run.len()].fill(true);
            any_confirmed = true;
            whole.insert(ink[run.start].run);
            continue;
        }
        for index in run {
            if !is_placed(ink[index]) {
                continue;
            }
            if any_confirmed && scan(&ink, &grid, ink[index], |at| confirmed[at]) {
                kept[index] = false;
            } else {
                put(&mut grid, ink[index], index);
            }
        }
    }
    for (&at, &keep) in inked.iter().zip(&kept) {
        alive[at] = keep;
    }
    let mut flags = alive.into_iter();
    chars
        .into_iter()
        .filter(|char| flags.next().unwrap_or(true) && !whole.contains(&char.run))
        .collect()
}

#[cfg(test)]
#[path = "overprint.test.rs"]
mod tests;
