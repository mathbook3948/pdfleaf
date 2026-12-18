use crate::layout::Inline;
use crate::layout::Line;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
const SAME_SIZE: f64 = 0.1;
const MAX_CAP_LETTERS: usize = 2;
const MIN_BESIDE: usize = 2;
const WORD_GAP: f64 = 1.0 / 6.0;
const CAP_HEIGHT: f64 = 0.7;

/// Sets a drop cap at the start of the line it begins.
///
/// A drop cap is a word of at most two letters that sits in the margin of the first lines of a
/// paragraph and reaches down beside them, set on the baseline of the lowest of them. Lines of
/// one size, at most half the cap's, whose start lies within one of their size right of the cap
/// and whose baselines run from the cap's baseline up to its top sit beside it, and when at least
/// two do, the lowest shares the cap's baseline, and the cap's capitals reach the top of the top
/// one to within its size, the cap's text joins the start of the top one.
/// The cap is the first letter of that line's first word unless the line starts with a drawn
/// space wider than a word gap, which parts a cap that is a word of its own from the rest.
pub(super) fn seat(lines: Vec<Line>) -> Vec<Line> {
    if !lines.iter().any(is_cap) {
        return lines;
    }
    let mut lines = lines;
    lines.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let mut rows: Vec<(f64, usize, usize)> = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let first = &lines[start];
        let end = start
            + lines[start..]
                .iter()
                .take_while(|line| line.baseline - first.baseline <= SAME_BASELINE * first.size)
                .count();
        rows.push((first.baseline, start, end));
        lines[start..end].sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
        work::add(end - start);
        start = end;
    }
    let mut caps: Vec<(usize, usize, bool)> = Vec::new();
    for (index, cap) in lines.iter().enumerate() {
        if !is_cap(cap) {
            continue;
        }
        let low = cap.baseline - SAME_BASELINE * cap.size;
        let from = rows.partition_point(|row| row.0 < low);
        let to = rows.partition_point(|row| row.0 <= cap.rect.y1);
        let left = cap.rect.x1 - WORD_GAP * cap.size;
        let beside: Vec<usize> = rows[from..to.max(from)]
            .iter()
            .filter_map(|&(_, start, end)| {
                let at = start + lines[start..end].partition_point(|line| line.rect.x0 < left);
                (at < end).then_some(at)
            })
            .filter(|&at| {
                let line = &lines[at];
                line.baseline >= cap.baseline - SAME_BASELINE * line.size
                    && line.rect.x0 >= cap.rect.x1 - WORD_GAP * line.size
                    && line.rect.x0 - cap.rect.x1 <= line.size
                    && line.size * 2.0 <= cap.size
            })
            .collect();
        work::add(to.saturating_sub(from) + 1);
        if let Some(top) = seated(&lines, cap, &beside) {
            let spaced = spaced(&lines[top]);
            caps.push((index, top, spaced));
        }
    }
    let mut capped = vec![false; lines.len()];
    let mut slots: Vec<Option<Line>> = lines.into_iter().map(Some).collect();
    for (cap, top, spaced) in caps {
        if capped[top] || capped[cap] || slots[top].is_none() {
            continue;
        }
        if let Some(cap) = slots[cap].take()
            && let Some(line) = slots[top].as_mut()
        {
            prefix(line, &cap, spaced);
            capped[top] = true;
        }
    }
    slots.into_iter().flatten().collect()
}

fn is_cap(line: &Line) -> bool {
    let letters = line.text.chars().take(MAX_CAP_LETTERS + 1).count();
    (1..=MAX_CAP_LETTERS).contains(&letters) && line.text.chars().all(char::is_alphabetic)
}

fn seated(lines: &[Line], cap: &Line, beside: &[usize]) -> Option<usize> {
    let size = lines[*beside.first()?].size;
    let one_size = beside
        .iter()
        .all(|&at| (lines[at].size - size).abs() <= SAME_SIZE * size);
    let lowest = beside
        .iter()
        .map(|&at| lines[at].baseline)
        .fold(f64::MAX, f64::min);
    let top = beside
        .iter()
        .copied()
        .max_by(|&a, &b| lines[a].baseline.total_cmp(&lines[b].baseline))?;
    let cap_top = cap.baseline + CAP_HEIGHT * cap.size;
    let line_top = lines[top].baseline + CAP_HEIGHT * size;
    (one_size
        && beside.len() >= MIN_BESIDE
        && (lowest - cap.baseline).abs() <= SAME_BASELINE * size
        && (cap_top - line_top).abs() <= size)
        .then_some(top)
}

fn spaced(line: &Line) -> bool {
    line.words
        .first()
        .is_some_and(|word| word.0 - line.rect.x0 > WORD_GAP * line.size)
}

fn prefix(line: &mut Line, cap: &Line, spaced: bool) {
    let mut text = Inline {
        text: cap.text.clone(),
        runs: cap.runs.clone(),
    };
    if spaced {
        text.push_space();
    }
    text.append(&line.text, &line.runs);
    line.text = text.text;
    line.runs = text.runs;
    match (spaced, line.words.first_mut()) {
        (false, Some(first)) => first.0 = cap.rect.x0,
        _ => line.words.insert(0, (cap.rect.x0, cap.rect.x1)),
    }
    line.rect.x0 = cap.rect.x0;
}

#[cfg(test)]
#[path = "dropcap.test.rs"]
mod tests;
