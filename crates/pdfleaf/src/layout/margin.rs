use crate::layout::aligned::MIN_FLOW_WIDTH;
use crate::layout::lines::continues;
use crate::layout::median;
use crate::text::TextChar;
use crate::work;

const MIN_NUMBERS: usize = 3;
const MAX_DIGITS: usize = 4;
const SAME_BASELINE: f64 = 0.25;
const COLUMN_TOLERANCE: f64 = 0.5;
const LEADER_DOTS: usize = 4;

struct Run {
    first: usize,
    end: usize,
    x0: f64,
    x1: f64,
    baseline: f64,
    size: f64,
    number: Option<i64>,
    leaders: bool,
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

fn runs(chars: &[TextChar]) -> Vec<Run> {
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

fn chains(column: &[&Run]) -> Vec<(usize, usize)> {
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

/// Leaves out the numbers set down a margin to count the lines beside them, such as the 1 to 28
/// of a pleading or the 000 to 053 of a review copy.
///
/// A number is a run of glyphs that holds only digits. A column of them is a margin of line
/// numbers when at least three of them, from the top of the page down, rise by one fixed step,
/// are aligned on an edge, lie as many line pitches apart as the step, stand wholly left of the
/// leftmost or right of the rightmost run that is not a number, and for at least half of them
/// share a baseline with a wide run of the body. The line pitch is the median distance between
/// the baselines of the wide runs. Numbers inside the extent of the body, such as a column of a
/// table or the years that start a column of prose, and numbers that close leader dots stay.
pub(crate) fn drop_numbers(chars: &mut Vec<TextChar>) {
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
            if counts_the_lines(members, &wide, pitch) {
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
