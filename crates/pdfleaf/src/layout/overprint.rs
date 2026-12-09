use std::collections::HashMap;
use std::collections::HashSet;

use crate::hash::Seeded;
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

const MEMO_CELLS: usize = 1 << 14;
const EMPTY_TEXT: u64 = 0x11_0000;
const MANY_TEXTS: u64 = EMPTY_TEXT + 1;
const NONE: usize = usize::MAX;
const BUCKETS: usize = 2 * MAX_BUCKET as usize + 1;

type Key = (u64, i64, i64, usize);

struct Grid {
    heads: HashMap<Key, usize, Seeded>,
    before: Vec<usize>,
    sizes: [bool; BUCKETS],
    scope: usize,
}

/// The tables the glyph grid of a page is built in, kept between pages so each page does not
/// allocate them again. They are cut back to a bounded size after a page, so one page with a
/// great many glyphs does not keep its memory for the rest of the document.
pub(crate) struct Memo {
    heads: HashMap<Key, usize, Seeded>,
    before: Vec<usize>,
}

impl Default for Memo {
    fn default() -> Self {
        Memo {
            heads: HashMap::with_hasher(Seeded::new()),
            before: Vec::new(),
        }
    }
}

impl Grid {
    fn from_memo(len: usize, memo: &mut Memo) -> Self {
        let mut heads = std::mem::replace(&mut memo.heads, HashMap::with_hasher(Seeded::new()));
        let mut before = std::mem::take(&mut memo.before);
        heads.clear();
        heads.reserve(len);
        before.clear();
        before.resize(len, NONE);
        Grid {
            heads,
            before,
            sizes: [false; BUCKETS],
            scope: 0,
        }
    }

    fn give_back(self, memo: &mut Memo) {
        memo.heads = self.heads;
        memo.heads.shrink_to(MEMO_CELLS);
        memo.before = self.before;
        memo.before.shrink_to(MEMO_CELLS);
    }

    fn enter(&mut self, scope: usize) {
        self.scope = scope;
        self.sizes = [false; BUCKETS];
    }

    fn has(&self, bucket: i32) -> bool {
        usize::try_from(bucket + MAX_BUCKET as i32)
            .is_ok_and(|at| self.sizes.get(at) == Some(&true))
    }
}

fn intern(chars: &[TextChar], seed: Seeded) -> Vec<u64> {
    let mut known: HashMap<&str, u64, Seeded> = HashMap::with_hasher(seed);
    chars
        .iter()
        .map(|char| {
            let mut letters = char.text.chars();
            let payload = match (letters.next(), letters.next()) {
                (None, _) => EMPTY_TEXT,
                (Some(letter), None) => u64::from(letter),
                _ => {
                    let next = MANY_TEXTS + known.len() as u64;
                    *known.entry(&*char.text).or_insert(next)
                }
            };
            (payload << 3) | (char.direction as u64) << 1 | u64::from(char.vertical)
        })
        .collect()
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
    let exponent = ((size.to_bits() >> 52) & 0x7ff) as i32 - 1023;
    exponent.clamp(-MAX_BUCKET as i32, MAX_BUCKET as i32)
}

fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(((exponent + 1023) as u64) << 52)
}

fn side(bucket: i32) -> f64 {
    power_of_two(bucket + 2)
}

fn lower(size: f64, bucket: i32) -> i32 {
    i32::from(size * 0.9 < power_of_two(bucket))
}

fn upper(size: f64, bucket: i32) -> i32 {
    i32::from(size / 0.9 >= power_of_two(bucket + 1))
}

fn near_cells(value: f64, side: f64) -> [i64; 2] {
    let at = value / side;
    let cell = at.floor();
    let step = if at - cell < 0.5 { -1 } else { 1 };
    let cell = cell as i64;
    [
        cell.min(cell.saturating_add(step)),
        cell.max(cell.saturating_add(step)),
    ]
}

fn key_of(id: u64, bucket: i32, column: i64, row: i64, scope: usize) -> Key {
    (
        (id << 16) | (bucket + MAX_BUCKET as i32) as u64,
        column,
        row,
        scope,
    )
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

fn scan(
    glyphs: &[&TextChar],
    ids: &[u64],
    grid: &Grid,
    index: usize,
    mut accepts: impl FnMut(usize) -> bool,
) -> bool {
    let glyph = glyphs[index];
    let here = bucket(glyph.size);
    let center = ((glyph.x0 + glyph.x1) / 2.0, (glyph.y0 + glyph.y1) / 2.0);
    work::add(1);
    let mut scanned = 0;
    let mut verified = 0;
    let from = here - lower(glyph.size, here);
    let to = here + upper(glyph.size, here);
    for near in (from..=to).filter(|&near| grid.has(near)) {
        let columns = near_cells(center.0, side(near));
        let rows = near_cells(center.1, side(near));
        for x in columns {
            for y in rows {
                let mut at = grid
                    .heads
                    .get(&key_of(ids[index], near, x, y, grid.scope))
                    .copied()
                    .unwrap_or(NONE);
                while at != NONE {
                    if scanned >= MAX_SCANNED || verified >= MAX_VERIFIED {
                        return false;
                    }
                    scanned += 1;
                    work::add(1);
                    if redraws(glyphs[at], glyph) {
                        verified += 1;
                        if accepts(at) {
                            return true;
                        }
                    }
                    at = grid.before[at];
                }
            }
        }
    }
    false
}

fn put(grid: &mut Grid, glyphs: &[&TextChar], ids: &[u64], index: usize) {
    work::add(1);
    let char = glyphs[index];
    let here = bucket(char.size);
    let key = key_of(
        ids[index],
        here,
        cell_of((char.x0 + char.x1) / 2.0, side(here)),
        cell_of((char.y0 + char.y1) / 2.0, side(here)),
        grid.scope,
    );
    grid.sizes[(here + MAX_BUCKET as i32) as usize] = true;
    grid.before[index] = grid.heads.insert(key, index).unwrap_or(NONE);
}

fn earlier_copy_of_run(
    ink: &[&TextChar],
    ids: &[u64],
    kept: &[bool],
    grid: &Grid,
    run: std::ops::Range<usize>,
) -> Option<usize> {
    let mut found = None;
    scan(ink, ids, grid, run.start, |at| {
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

struct Reach {
    x: (f64, f64),
    y: (f64, f64),
    size: f64,
}

impl Reach {
    fn of(char: &TextChar) -> Self {
        Reach {
            x: (char.origin_x, char.origin_x),
            y: (char.origin_y, char.origin_y),
            size: char.size,
        }
    }

    fn apart_from(&self, char: &TextChar) -> bool {
        let slack = OVERLAP_ORIGIN * self.size.max(char.size);
        char.origin_x - self.x.1 > slack
            || self.x.0 - char.origin_x > slack
            || char.origin_y - self.y.1 > slack
            || self.y.0 - char.origin_y > slack
    }

    fn take(&mut self, char: &TextChar) {
        self.x = (self.x.0.min(char.origin_x), self.x.1.max(char.origin_x));
        self.y = (self.y.0.min(char.origin_y), self.y.1.max(char.origin_y));
        self.size = self.size.max(char.size);
    }
}

fn leave_out_overstruck(chars: &[TextChar], ids: &[u64], memo: &mut Memo, kept: &mut [bool]) {
    work::add(chars.len());
    let glyphs: Vec<&TextChar> = chars.iter().collect();
    let mut grid = Grid::from_memo(chars.len(), memo);
    let mut start = 0;
    while start < chars.len() {
        let run = chars[start].run;
        let end = start
            + chars[start..]
                .iter()
                .take_while(|char| char.run == run)
                .count();
        if end - start > 1 {
            leave_out_within_run(&glyphs, ids, &mut grid, start..end, kept);
        }
        start = end;
    }
    grid.give_back(memo);
}

fn leave_out_within_run(
    glyphs: &[&TextChar],
    ids: &[u64],
    grid: &mut Grid,
    run: std::ops::Range<usize>,
    kept: &mut [bool],
) {
    let drawn = |at: usize| is_ink(glyphs[at]) && is_placed(glyphs[at]);
    let mut reach: Option<Reach> = None;
    let mut open = false;
    for at in run.clone().filter(|&at| drawn(at)) {
        let apart = reach
            .as_ref()
            .is_none_or(|reach| reach.apart_from(glyphs[at]));
        match reach.as_mut() {
            Some(reach) => reach.take(glyphs[at]),
            None => reach = Some(Reach::of(glyphs[at])),
        }
        if apart && !open {
            work::add(1);
            continue;
        }
        if !open {
            open = true;
            grid.enter(run.start);
            for earlier in (run.start..at).filter(|&earlier| drawn(earlier)) {
                put(grid, glyphs, ids, earlier);
            }
        }
        if !apart && scan(glyphs, ids, grid, at, |_| true) {
            kept[at] = false;
        } else {
            put(grid, glyphs, ids, at);
        }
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
///
/// Glyphs are looked up by a grid whose cells grow with the size, from the first glyph of the
/// run, and only a bounded number of candidates is read per lookup, so the work stays near
/// linear in the number of glyphs. Within a run, a glyph whose origin lies farther than a fifth
/// of the larger size from the box of the origins before it cannot redraw any of them, as with
/// each glyph of a line shown from left to right, so such a run enters the grid only from its
/// first glyph that lies nearer.
pub(super) fn dedupe(chars: &mut Vec<TextChar>, memo: &mut Memo) {
    work::add(chars.len());
    let mut alive = vec![true; chars.len()];
    let seed = Seeded::new();
    let ids = intern(chars, seed);
    leave_out_overstruck(chars, &ids, memo, &mut alive);
    let inked: Vec<usize> = (0..chars.len())
        .filter(|&at| alive[at] && is_ink(&chars[at]))
        .collect();
    let ink: Vec<&TextChar> = inked.iter().map(|&at| &chars[at]).collect();
    let ink_ids: Vec<u64> = inked.iter().map(|&at| ids[at]).collect();
    let ends = run_ends(&ink);
    let mut kept = vec![true; ink.len()];
    let mut confirmed = vec![false; ink.len()];
    let mut whole: HashSet<usize> = HashSet::new();
    let mut any_confirmed = false;
    let mut grid = Grid::from_memo(ink.len(), memo);
    let mut start = 0;
    while start < ink.len() {
        let end = ends[start];
        let run = start..end;
        start = end;
        if ink[run.clone()].iter().all(|char| is_placed(char))
            && let Some(at) = earlier_copy_of_run(&ink, &ink_ids, &kept, &grid, run.clone())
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
            if any_confirmed && scan(&ink, &ink_ids, &grid, index, |at| confirmed[at]) {
                kept[index] = false;
            } else {
                put(&mut grid, &ink, &ink_ids, index);
            }
        }
    }
    for (&at, &keep) in inked.iter().zip(&kept) {
        alive[at] = keep;
    }
    grid.give_back(memo);
    let mut flags = alive.into_iter();
    chars.retain(|char| flags.next().unwrap_or(true) && !whole.contains(&char.run));
}

#[cfg(test)]
#[path = "overprint.test.rs"]
mod tests;
