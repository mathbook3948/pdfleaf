use crate::layout::Line;
use crate::layout::aligned::MAX_LINE_PITCH;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
const SAME_SIZE: f64 = 0.1;
const EDGE: f64 = 0.5;
const EVEN: f64 = 0.25;

/// Joins the pieces that a justified line was cut into at its stretched word gaps.
///
/// A line is cut where a gap between its words is wider than a word space can be, which a
/// justified line beside a drop cap or a picture may stretch past. Neighbouring pieces on one
/// baseline join when they are one size, every gap between their words is about as wide as the
/// gap between them, as the gaps of a justified line are, and the line under them, one line
/// pitch down, runs across that gap in one piece and ends where the last piece on the baseline
/// ends, since that is the measure the pieces fill. The lines are joined from the foot of the page
/// up, so a line that was cut itself joins first and then measures the line above it.
pub(super) fn join(lines: Vec<Line>) -> Vec<Line> {
    let mut lines = lines;
    lines.sort_by(|a, b| {
        a.baseline
            .total_cmp(&b.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut start = 0;
    while start < lines.len() {
        let size = lines[start].size.max(1.0);
        let end = start
            + lines[start..]
                .iter()
                .take_while(|line| line.baseline - lines[start].baseline <= SAME_BASELINE * size)
                .count();
        work::add(end - start);
        let mut row: Vec<Line> = lines[start..end].to_vec();
        row.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
        let reach = row.iter().map(|line| line.rect.x1).fold(f64::MIN, f64::max);
        let mut joined: Vec<Line> = Vec::with_capacity(row.len());
        for line in row {
            match joined.last_mut() {
                Some(last) if fills_with(last, &line, reach, &out) => {
                    *last = last.joined_with(&line)
                }
                _ => joined.push(line),
            }
        }
        out.extend(joined);
        start = end;
    }
    out
}

fn fills_with(left: &Line, right: &Line, end: f64, below: &[Line]) -> bool {
    let size = right.size.max(1.0);
    if right.rect.x0 <= left.rect.x1 {
        return false;
    }
    let overlaps = |line: &Line| line.rect.x0 < end && line.rect.x1 > left.rect.x0;
    let near: Vec<&Line> = below
        .iter()
        .rev()
        .take_while(|line| left.baseline - line.baseline <= MAX_LINE_PITCH * size)
        .filter(|line| line.baseline < left.baseline - SAME_BASELINE * size && overlaps(line))
        .collect();
    work::add(near.len());
    let Some(first) = near.first() else {
        return false;
    };
    let row: Vec<&&Line> = near
        .iter()
        .take_while(|line| first.baseline - line.baseline <= SAME_BASELINE * size)
        .collect();
    let [under] = row.as_slice() else {
        return false;
    };
    evenly_spaced(left, right, size)
        && (left.size - size).abs() <= SAME_SIZE * size
        && (under.size - size).abs() <= SAME_SIZE * size
        && under.rect.x0 <= left.rect.x1
        && under.rect.x1 >= right.rect.x0
        && (under.rect.x1 - end).abs() <= EDGE * size
}

fn evenly_spaced(left: &Line, right: &Line, size: f64) -> bool {
    let words: Vec<(f64, f64)> = left.words.iter().chain(&right.words).copied().collect();
    work::add(words.len());
    let gaps = words.windows(2).map(|pair| pair[1].0 - pair[0].1);
    let (low, high) = gaps.fold((f64::MAX, f64::MIN), |(low, high), gap| {
        (low.min(gap), high.max(gap))
    });
    high - low <= EVEN * size
}

#[cfg(test)]
#[path = "justified.test.rs"]
mod tests;
