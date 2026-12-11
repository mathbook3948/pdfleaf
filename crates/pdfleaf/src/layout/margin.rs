use crate::layout::aligned::MIN_FLOW_WIDTH;
use crate::layout::lines::continues;
use crate::layout::median;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

pub(super) const MIN_NUMBERS: usize = 3;
pub(super) const MAX_DIGITS: usize = 4;
pub(super) const SAME_BASELINE: f64 = 0.25;
const COLUMN_TOLERANCE: f64 = 0.5;
const LEADER_DOTS: usize = 4;
const GUTTER: f64 = 0.75;
const RULED_SHARE: (usize, usize) = (1, 2);

pub(super) struct Run {
    pub(super) first: usize,
    pub(super) end: usize,
    pub(super) x0: f64,
    pub(super) x1: f64,
    pub(super) baseline: f64,
    pub(super) size: f64,
    pub(super) number: Option<i64>,
    pub(super) leaders: bool,
}

struct Reading {
    run: Run,
    digits: usize,
    other: bool,
    value: i64,
    trailing_dots: usize,
}

impl Reading {
    fn new(first: usize, char: &TextChar) -> Reading {
        Reading {
            run: Run {
                first,
                end: first,
                x0: char.x0,
                x1: char.x1,
                baseline: char.origin_y,
                size: char.size,
                number: None,
                leaders: false,
            },
            digits: 0,
            other: false,
            value: 0,
            trailing_dots: 0,
        }
    }

    fn push(&mut self, char: &TextChar) {
        self.run.end += 1;
        self.run.x0 = self.run.x0.min(char.x0);
        self.run.x1 = self.run.x1.max(char.x1);
        for piece in char.text.chars().filter(|piece| !piece.is_whitespace()) {
            if piece.is_ascii_digit() {
                self.digits += 1;
                self.value = self
                    .value
                    .saturating_mul(10)
                    .saturating_add(i64::from(piece as u8 - b'0'));
            } else {
                self.other = true;
            }
            match piece {
                '.' => self.trailing_dots += 1,
                '\u{2026}' => self.trailing_dots += LEADER_DOTS,
                _ => self.trailing_dots = 0,
            }
        }
    }

    fn finish(mut self) -> Option<Run> {
        if self.digits == 0 && !self.other {
            return None;
        }
        if !self.other && self.digits <= MAX_DIGITS {
            self.run.number = Some(self.value);
        }
        self.run.leaders = self.trailing_dots >= LEADER_DOTS;
        Some(self.run)
    }
}

pub(super) fn runs(chars: &[TextChar]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut open: Option<Reading> = None;
    for (at, char) in chars.iter().enumerate() {
        match open.as_mut() {
            Some(reading) if continues(&chars[at - 1], char) => reading.push(char),
            _ => {
                runs.extend(open.take().and_then(Reading::finish));
                let mut reading = Reading::new(at, char);
                reading.push(char);
                open = Some(reading);
            }
        }
    }
    runs.extend(open.and_then(Reading::finish));
    runs
}

fn pitch_between(above: &Run, below: &Run) -> Option<(i64, f64)> {
    let step = below.number? - above.number?;
    let drop = above.baseline - below.baseline;
    let tolerance = COLUMN_TOLERANCE * above.size.max(below.size).max(1.0);
    let aligned =
        (above.x0 - below.x0).abs() <= tolerance || (above.x1 - below.x1).abs() <= tolerance;
    let apart = drop > SAME_BASELINE * above.size.max(below.size);
    (step > 0 && aligned && apart).then(|| (step, drop / step as f64))
}

pub(super) fn chains(column: &[&Run]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut step: Option<(i64, f64)> = None;
    for at in 1..column.len() {
        let pair = pitch_between(column[at - 1], column[at]);
        let extends = match (step, pair) {
            (None, Some(_)) => {
                step = pair;
                true
            }
            (Some((known, pitch)), Some((next, _))) if next == known => {
                let drop = column[at - 1].baseline - column[at].baseline;
                (drop - known as f64 * pitch).abs() <= SAME_BASELINE * column[at].size
            }
            _ => false,
        };
        if extends {
            continue;
        }
        if at - start >= MIN_NUMBERS {
            found.push((start, at));
        }
        start = at - 1;
        step = pair;
        if pair.is_none() {
            start = at;
        }
    }
    if column.len() - start >= MIN_NUMBERS {
        found.push((start, column.len()));
    }
    found
}

fn line_pitch(wide: &[(f64, f64)]) -> Option<f64> {
    let slack = SAME_BASELINE * median(wide.iter().map(|line| line.1));
    let gaps = wide
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .filter(|gap| *gap > slack);
    let pitch = median(gaps);
    (pitch > 0.0).then_some(pitch)
}

fn shares_a_baseline(wide: &[(f64, f64)], run: &Run) -> bool {
    let slack = SAME_BASELINE * run.size;
    let from = wide.partition_point(|line| line.0 < run.baseline - slack);
    wide.get(from)
        .is_some_and(|line| line.0 <= run.baseline + slack)
}

fn counts_the_lines(members: &[&Run], wide: &[(f64, f64)], pitch: f64) -> bool {
    let (Some(first), Some(last)) = (members.first(), members.last()) else {
        return false;
    };
    let steps = last.number.unwrap_or(0) - first.number.unwrap_or(0);
    let spacing = (first.baseline - last.baseline) / steps as f64;
    let aligned = members
        .iter()
        .filter(|run| shares_a_baseline(wide, run))
        .count();
    aligned * 2 >= members.len() && (spacing - pitch).abs() <= SAME_BASELINE * first.size
}

fn gutter_between(members: &[&Run], left: f64, right: f64) -> f64 {
    let on_left = members.iter().all(|run| run.x1 <= left);
    if on_left {
        left - members.iter().map(|run| run.x1).fold(f64::MIN, f64::max)
    } else {
        members.iter().map(|run| run.x0).fold(f64::MAX, f64::min) - right
    }
}

pub(super) fn rules_between(members: &[&Run], rules: &[Ruling], (left, right): (f64, f64)) -> bool {
    let size = members[0].size;
    let on_left = members.iter().all(|run| run.x1 <= left);
    let crossed = |pair: &[&Run]| {
        let (above, below) = (pair[0], pair[1]);
        let from = rules.partition_point(|rule| rule.at <= below.baseline);
        work::add(1);
        rules[from..]
            .iter()
            .take_while(|rule| rule.at < above.baseline)
            .inspect(|_| work::add(1))
            .any(|rule| match on_left {
                true => {
                    rule.from <= above.x0.min(below.x0) + COLUMN_TOLERANCE * size
                        && rule.to >= left + MIN_FLOW_WIDTH * size
                }
                false => {
                    rule.to >= above.x1.max(below.x1) - COLUMN_TOLERANCE * size
                        && rule.from <= right - MIN_FLOW_WIDTH * size
                }
            })
    };
    let ruled = members.windows(2).filter(|pair| crossed(pair)).count();
    ruled * RULED_SHARE.1 >= (members.len() - 1) * RULED_SHARE.0
}

pub(super) fn horizontal(rulings: &[Ruling]) -> Vec<Ruling> {
    let mut rules: Vec<Ruling> = rulings
        .iter()
        .filter(|rule| rule.orientation == Orientation::Horizontal)
        .copied()
        .collect();
    rules.sort_by(|a, b| a.at.total_cmp(&b.at));
    work::add(rules.len());
    rules
}

/// Leaves out the numbers set down a margin to count the lines beside them, such as the 1 to 28
/// of a pleading or the 000 to 053 of a review copy.
///
/// A number is a run of glyphs that holds only digits. A column of them is a margin of line
/// numbers when at least three of them, from the top of the page down, rise by one fixed step,
/// are aligned on an edge, lie as many line pitches apart as the step, stand wholly left of the
/// leftmost or right of the rightmost run that is not a number, and for at least half of them
/// share a baseline with a wide run of the body. They also stand across a gutter from the body, at
/// least three word spaces wide, and are no column of a ruled table, which is so when a horizontal
/// ruling between at least half of the pairs of neighbours spans the number and a wide stretch of
/// the body beside it. The line pitch is the median distance between
/// the baselines of the wide runs. Numbers inside the extent of the body, such as a column of a
/// table or the years that start a column of prose, and numbers that close leader dots stay.
pub(crate) fn drop_numbers(chars: &mut Vec<TextChar>, rulings: &[Ruling]) {
    work::add(chars.len());
    let runs = runs(chars);
    let mut body = runs.iter().filter(|run| run.number.is_none());
    let Some(first) = body.next() else {
        return;
    };
    let (left, right) = body.fold((first.x0, first.x1), |(left, right), run| {
        (left.min(run.x0), right.max(run.x1))
    });
    let mut wide: Vec<(f64, f64)> = runs
        .iter()
        .filter(|run| {
            run.number.is_none() && !run.leaders && run.x1 - run.x0 >= MIN_FLOW_WIDTH * run.size
        })
        .map(|run| (run.baseline, run.size))
        .collect();
    let mut sides: [Vec<&Run>; 2] = [Vec::new(), Vec::new()];
    for run in runs.iter().filter(|run| run.number.is_some()) {
        if run.x1 <= left {
            sides[0].push(run);
        } else if run.x0 >= right {
            sides[1].push(run);
        }
    }
    work::add(runs.len() + sides[0].len() + sides[1].len());
    if sides.iter().all(|side| side.len() < MIN_NUMBERS) {
        return;
    }
    wide.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rules = horizontal(rulings);
    let Some(pitch) = line_pitch(&wide) else {
        return;
    };
    let mut doomed = vec![false; chars.len()];
    let mut dropped = false;
    for side in &mut sides {
        side.sort_by(|a, b| {
            b.baseline
                .total_cmp(&a.baseline)
                .then(a.x0.total_cmp(&b.x0))
        });
        for (from, to) in chains(side) {
            let members = &side[from..to];
            if counts_the_lines(members, &wide, pitch)
                && gutter_between(members, left, right) >= GUTTER * members[0].size
                && !rules_between(members, &rules, (left, right))
            {
                for run in members {
                    doomed[run.first..run.end].fill(true);
                }
                dropped = true;
            }
        }
    }
    if dropped {
        let mut at = 0;
        chars.retain(|_| {
            at += 1;
            !doomed[at - 1]
        });
    }
}

#[cfg(test)]
#[path = "margin.test.rs"]
mod tests;
