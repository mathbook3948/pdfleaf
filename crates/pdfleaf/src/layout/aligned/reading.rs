use super::Grid;
use super::MAX_LINE_PITCH;
use super::MAX_SIZE_RATIO;
use super::SAME_BASELINE;
use super::SAME_EDGE;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::tables::Panels;
use crate::work;

pub(super) struct Item {
    pub(super) rank: usize,
    pub(super) initial: Option<char>,
    pub(super) kind: Reference,
}

#[derive(Clone, Copy)]
pub(super) enum Reading {
    Table,
    Contents,
    Index,
}

fn pull_tail(
    column: &mut Vec<Line>,
    (lo, hi): (f64, f64),
    slots: &mut [Option<Line>],
    order: &[(f64, usize)],
) {
    let Some(last) = column.last() else {
        return;
    };
    let (mut baseline, size) = (last.baseline, last.size);
    let mut at = order.partition_point(|(at, _)| *at > baseline - SAME_BASELINE * size);
    work::add(1);
    while let Some((below, index)) = order.get(at) {
        at += 1;
        work::add(1);
        if baseline - below > MAX_LINE_PITCH * size {
            break;
        }
        let Some(line) = slots[*index].as_ref() else {
            continue;
        };
        let center = (line.rect.x0 + line.rect.x1) / 2.0;
        let alike = line.size <= size * MAX_SIZE_RATIO && size <= line.size * MAX_SIZE_RATIO;
        if center < lo || center >= hi || !alike {
            continue;
        }
        baseline = line.baseline;
        column.extend(slots[*index].take());
    }
}

pub(super) fn take_columns(grid: &Grid, slots: &mut [Option<Line>]) -> Vec<Vec<Line>> {
    (0..grid.cols)
        .map(|col| {
            let mut column: Vec<Line> = grid
                .cells
                .iter()
                .flat_map(|row| &row[col])
                .filter_map(|index| slots[*index].take())
                .collect();
            work::add(column.len());
            column.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
            column
        })
        .collect()
}

pub(super) fn read_as_columns(
    mut columns: Vec<Vec<Line>>,
    slots: &mut [Option<Line>],
    order: &[(f64, usize)],
) -> Option<Panels> {
    let lefts: Vec<f64> = columns
        .iter()
        .map(|column| {
            column
                .iter()
                .map(|line| line.rect.x0)
                .fold(f64::INFINITY, f64::min)
        })
        .collect();
    for (col, column) in columns.iter_mut().enumerate() {
        let size = column.first().map_or(0.0, |line| line.size);
        let hi = lefts.get(col + 1).copied().unwrap_or(f64::INFINITY);
        pull_tail(column, (lefts[col] - SAME_EDGE * size, hi), slots, order);
    }
    let marks = {
        let refs: Vec<Vec<&Line>> = columns
            .iter()
            .map(|column| column.iter().collect())
            .collect();
        mark_entries(&refs)
    };
    let mut rect: Option<Rect> = None;
    let mut entries: Vec<Vec<Line>> = Vec::new();
    let mut depths: Vec<usize> = Vec::new();
    for (line, mark) in columns
        .into_iter()
        .flatten()
        .zip(marks.into_iter().flatten())
    {
        rect = Some(rect.map_or(line.rect, |held| held.union(line.rect)));
        match (mark.starts, entries.last_mut()) {
            (false, Some(entry)) => entry.push(line),
            _ => {
                depths.push(mark.rank);
                entries.push(vec![line]);
            }
        }
    }
    work::add(entries.len());
    let leading = depths.iter().take_while(|depth| **depth > 0).count();
    if let Some(floor) = depths[..leading].iter().copied().min() {
        for depth in &mut depths[..leading] {
            *depth -= floor;
        }
    }
    rect.map(|rect| Panels {
        rect,
        lines: entries,
        depths: Some(depths),
    })
}

pub(super) struct Mark {
    pub(super) starts: bool,
    pub(super) rank: usize,
}

pub(super) fn mark_entries(columns: &[Vec<&Line>]) -> Vec<Vec<Mark>> {
    let mut head = 0;
    let mut above: Option<&Line> = None;
    columns
        .iter()
        .map(|column| {
            let edge = column
                .iter()
                .map(|line| line.rect.x1)
                .fold(f64::NEG_INFINITY, f64::max);
            let starts = edge_starts(column);
            column
                .iter()
                .map(|line| {
                    let rank = rank_of(&starts, line);
                    let continues = above.is_some_and(|above| {
                        rank > head
                            && !is_closed(&above.text)
                            && (reference_kind(&line.text) == Reference::Only
                                || above.is_full_before(line, edge))
                    });
                    if !continues {
                        head = rank;
                    }
                    above = Some(line);
                    Mark {
                        starts: !continues,
                        rank,
                    }
                })
                .collect()
        })
        .collect()
}

fn edge_starts(column: &[&Line]) -> Vec<f64> {
    work::add(column.len());
    let mut edges: Vec<(f64, f64)> = column
        .iter()
        .map(|line| (line.rect.x0, SAME_EDGE * line.size))
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut starts: Vec<(f64, f64)> = Vec::new();
    for (x, slack) in edges {
        if starts.last().is_none_or(|(start, slack)| x > start + slack) {
            starts.push((x, slack));
        }
    }
    starts.into_iter().map(|(start, _)| start).collect()
}

fn rank_of(starts: &[f64], line: &Line) -> usize {
    starts
        .iter()
        .filter(|start| line.rect.x0 > **start + SAME_EDGE * line.size)
        .count()
}

pub(super) fn read_as_lines(grid: &Grid, slots: &mut [Option<Line>]) -> Vec<Line> {
    let mut out = Vec::new();
    for row in &grid.cells {
        let mut taken: Vec<Line> = row
            .iter()
            .flatten()
            .filter_map(|index| slots[*index].take())
            .collect();
        work::add(taken.len());
        taken.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
        let mut rest = taken.into_iter().peekable();
        while let Some(first) = rest.next() {
            let size = first.size.max(1.0);
            let mut set = vec![first];
            while let Some(next) =
                rest.next_if(|next| (set[0].baseline - next.baseline).abs() <= SAME_BASELINE * size)
            {
                set.push(next);
            }
            set.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
            let mut set = set.into_iter();
            let Some(mut line) = set.next() else {
                continue;
            };
            for next in set {
                line = line.joined_with(&next);
            }
            out.push(line);
        }
    }
    out
}

fn is_reference(token: &str) -> bool {
    let token = token.trim_end_matches(',');
    let number = ["ff", "f", "n"]
        .iter()
        .find_map(|suffix| token.strip_suffix(suffix))
        .unwrap_or(token);
    number.starts_with(|char: char| char.is_ascii_digit())
        && number
            .chars()
            .all(|char| char.is_ascii_digit() || matches!(char, '-' | '\u{2013}' | '\u{2014}'))
}

pub(super) fn is_closed(text: &str) -> bool {
    text.trim_end().ends_with(':')
        || text.split_whitespace().next_back().is_some_and(|last| {
            is_reference(last) && !last.ends_with([',', '-', '\u{2013}', '\u{2014}'])
        })
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reference {
    Entry,
    Only,
    Other,
}

pub(super) fn reference_kind(text: &str) -> Reference {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let Some(last) = tokens.last() else {
        return Reference::Other;
    };
    if !is_reference(last) {
        return Reference::Other;
    }
    let mut start = tokens.len() - 1;
    while start > 0 && tokens[start - 1].ends_with(',') && is_reference(tokens[start - 1]) {
        start -= 1;
    }
    if start == 0 {
        return Reference::Only;
    }
    let titled = tokens[start - 1].ends_with(',')
        && tokens[..start]
            .iter()
            .any(|token| token.chars().any(char::is_alphabetic));
    match titled {
        true => Reference::Entry,
        false => Reference::Other,
    }
}

#[cfg(test)]
#[path = "reading.test.rs"]
mod tests;
