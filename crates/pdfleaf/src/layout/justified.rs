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
    let mut rows: Vec<(f64, usize)> = Vec::new();
    let mut lines = lines.into_iter().peekable();
    while let Some(first) = lines.next() {
        let baseline = first.baseline;
        let size = first.size.max(1.0);
        let mut row = vec![first];
        while let Some(line) =
            lines.next_if(|line| line.baseline - baseline <= SAME_BASELINE * size)
        {
            row.push(line);
        }
        work::add(row.len());
        row.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
        let window = below(&out, &rows, baseline, size);
        let unders = unders(&row, &window, size);
        let reach = row.iter().map(|line| line.rect.x1).fold(f64::MIN, f64::max);
        let mut joined: Vec<(Line, Spacing)> = Vec::with_capacity(row.len());
        let mut start = 0;
        for (index, line) in row.into_iter().enumerate() {
            let spacing = Spacing::of(&line);
            if let Some((last, gaps)) = joined.last_mut()
                && let Some(under) = unders[start]
                && fills(last, &line, under, reach)
            {
                let spread = gaps.joined(last, &line, &spacing);
                if spread.high - spread.low <= EVEN * line.size.max(1.0) {
                    *gaps = spread;
                    last.join(&line);
                    continue;
                }
            }
            start = index;
            joined.push((line, spacing));
        }
        rows.push((baseline, out.len()));
        out.extend(joined.into_iter().map(|(line, _)| line));
    }
    out
}

fn below<'a>(out: &'a [Line], rows: &[(f64, usize)], baseline: f64, size: f64) -> Vec<&'a Line> {
    let low = baseline - MAX_LINE_PITCH * size;
    let high = baseline - SAME_BASELINE * size;
    let first = rows.partition_point(|row| row.0 < low);
    let mut window: Vec<&Line> = out[rows.get(first).map_or(out.len(), |row| row.1)..]
        .iter()
        .filter(|line| line.baseline >= low && line.baseline < high)
        .collect();
    work::add(window.len());
    window.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    window
}

fn unders<'a>(row: &[Line], window: &[&'a Line], size: f64) -> Vec<Option<&'a Line>> {
    let reach = row.iter().map(|line| line.rect.x1).fold(f64::MIN, f64::max);
    let mut unders: Vec<Option<&Line>> = vec![None; row.len()];
    let mut claimed = 0;
    let mut group = 0;
    while group < window.len() && claimed < row.len() {
        let top = window[group].baseline;
        let end = group
            + window[group..]
                .iter()
                .take_while(|line| top - line.baseline <= SAME_BASELINE * size)
                .count();
        let mut ends: Vec<&Line> = window[group..end]
            .iter()
            .filter(|line| line.rect.x0 < reach)
            .copied()
            .collect();
        ends.sort_by(|a, b| b.rect.x1.total_cmp(&a.rect.x1));
        let reached = |x1: f64| row.partition_point(|line| line.rect.x0 < x1);
        let first = ends.first().map_or(0, |line| reached(line.rect.x1));
        let second = ends.get(1).map_or(0, |line| reached(line.rect.x1));
        for (index, under) in unders.iter_mut().enumerate().take(first).skip(claimed) {
            *under = ends.first().copied().filter(|_| index >= second);
        }
        work::add(end - group + first.saturating_sub(claimed));
        claimed = claimed.max(first);
        group = end;
    }
    unders
}

fn fills(left: &Line, right: &Line, under: &Line, reach: f64) -> bool {
    let size = right.size.max(1.0);
    right.rect.x0 > left.rect.x1
        && (left.size - size).abs() <= SAME_SIZE * size
        && (under.size - size).abs() <= SAME_SIZE * size
        && under.rect.x0 <= left.rect.x1
        && under.rect.x1 >= right.rect.x0
        && (under.rect.x1 - reach).abs() <= EDGE * size
}

struct Spacing {
    low: f64,
    high: f64,
}

impl Spacing {
    fn of(line: &Line) -> Spacing {
        work::add(line.words.len());
        line.words
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].1)
            .fold(
                Spacing {
                    low: f64::MAX,
                    high: f64::MIN,
                },
                |spacing, gap| Spacing {
                    low: spacing.low.min(gap),
                    high: spacing.high.max(gap),
                },
            )
    }

    fn joined(&self, left: &Line, right: &Line, other: &Spacing) -> Spacing {
        let seam = Self::seam(left, right);
        Spacing {
            low: self.low.min(other.low).min(seam),
            high: self.high.max(other.high).max(seam),
        }
    }

    fn seam(left: &Line, right: &Line) -> f64 {
        let end = left.words.last().map_or(left.rect.x1, |word| word.1);
        let start = right.words.first().map_or(right.rect.x0, |word| word.0);
        start - end
    }
}

#[cfg(test)]
#[path = "justified.test.rs"]
mod tests;
