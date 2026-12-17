use std::collections::HashMap;
use std::collections::HashSet;
use std::ops::Range;

use super::Band;
use super::Edges;
use super::Entry;
use super::Grid;
use super::HEADER_GAP;
use super::MAX_LINE_PITCH;
use super::MAX_SIZE_RATIO;
use super::MIN_COLUMNS;
use super::MIN_LINE_PITCH;
use super::Page;
use super::Run;
use super::SAME_BASELINE;
use super::SAME_EDGE;
use super::band_of;
use super::bands_around;
use super::classify::is_number;
use super::classify::is_wordy;
use super::classify::leads_on;
use super::hits;
use super::holds;
use super::row_limit;
use super::split_across;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::tables::Cell;
use crate::layout::tables::Table;
use crate::work;

const MAX_HEADER_WRAPS: usize = 3;
const MAX_CLUSTER_GROUPS: usize = 6;
const BAND_GAP: f64 = 0.4;
const HEADER_COVER: (usize, usize) = (1, 2);
const MAX_HEADER_NUMBERS: usize = 2;

fn wraps_header_row(
    above: &[Vec<usize>],
    below: &[Vec<usize>],
    lines: &[Line],
    figures: &[bool],
    over_words: bool,
) -> bool {
    work::add(below.len());
    let held = |row: &[Vec<usize>]| row.iter().filter(|cell| !cell.is_empty()).count();
    if held(below) == 0 || held(below) >= held(above) {
        return false;
    }
    let reaches_figures = over_words
        && figures
            .iter()
            .zip(below)
            .all(|(figure, cell)| !figure || !cell.is_empty());
    above
        .iter()
        .zip(below)
        .enumerate()
        .all(|(col, (upper, lower))| {
            let Some(line) = lower.first().map(|index| &lines[*index]) else {
                return true;
            };
            let Some(top) = upper.last().map(|index| &lines[*index]) else {
                return false;
            };
            let (x0, x1) = (top.rect.x0, top.rect.x1);
            let pitch = top.baseline - line.baseline;
            let (high, low) = (top.size.max(line.size), top.size.min(line.size));
            line.rect.x0 < x1
                && x0 < line.rect.x1
                && pitch > 0.0
                && pitch <= MAX_LINE_PITCH * high
                && high <= MAX_SIZE_RATIO * low
                && number_count(&line.text) == 0
                && (figures[col] || reaches_figures)
                && !(line.font.bold && !top.font.bold)
        })
}

fn is_text_row(row: &[Vec<usize>], lines: &[Line]) -> bool {
    row.iter()
        .flatten()
        .all(|index| number_count(&lines[*index].text) == 0)
}

fn figure_columns(body: &[Vec<Vec<usize>>], lines: &[Line], cols: usize) -> Vec<bool> {
    (0..cols)
        .map(|col| {
            let mut stand_ins: HashSet<&str> = HashSet::new();
            let (mut figures, mut others) = (0usize, 0usize);
            for cell in body
                .iter()
                .filter_map(|row| row.get(col))
                .filter(|cell| !cell.is_empty())
            {
                if cell
                    .iter()
                    .any(|index| number_count(&lines[*index].text) > 0)
                {
                    figures += 1;
                } else if let Some(token) = single_token(cell, lines) {
                    stand_ins.insert(token);
                } else {
                    others += 1;
                }
            }
            others == 0 && figures > stand_ins.len()
        })
        .collect()
}

fn filled_shape(row: &[Vec<usize>]) -> Vec<bool> {
    row.iter().map(|cell| !cell.is_empty()).collect()
}

fn body_shapes(body: &[Vec<Vec<usize>>], lines: &[Line]) -> HashSet<Vec<bool>> {
    work::add(body.len());
    body.iter()
        .filter(|row| is_text_row(row, lines))
        .map(|row| filled_shape(row))
        .collect()
}

fn single_token<'a>(cell: &[usize], lines: &'a [Line]) -> Option<&'a str> {
    let [only] = cell else { return None };
    let mut words = lines[*only].text.split_whitespace();
    words.next().filter(|_| words.next().is_none())
}

pub(super) fn join_header_wraps(
    cells: &mut Vec<Vec<Vec<usize>>>,
    lines: &[Line],
    cols: usize,
    header: &mut usize,
) {
    let text_rows = cells
        .iter()
        .enumerate()
        .take_while(|(at, row)| *at < *header || is_text_row(row, lines))
        .count();
    if text_rows < 2 || text_rows == cells.len() {
        return;
    }
    let figures = figure_columns(&cells[text_rows..], lines, cols);
    let over_words = figures.contains(&true) && cells.len() - text_rows > text_rows;
    let shapes = body_shapes(&cells[text_rows..], lines);
    work::add(text_rows);
    let sections: Vec<bool> = cells[..text_rows]
        .iter()
        .map(|row| shapes.contains(&filled_shape(row)))
        .collect();
    let before = *header;
    let mut joined: Vec<Vec<Vec<usize>>> = Vec::with_capacity(cells.len());
    let mut previous: Option<Vec<Vec<usize>>> = None;
    for (at, row) in cells.drain(..).enumerate() {
        let wraps = at < text_rows
            && !sections[at]
            && previous
                .as_ref()
                .is_some_and(|above| wraps_header_row(above, &row, lines, &figures, over_words));
        match joined.last_mut() {
            Some(top) if wraps => {
                for (cell, more) in top.iter_mut().zip(&row) {
                    cell.extend(more);
                }
                if at < before {
                    *header -= 1;
                }
            }
            _ => joined.push(row.clone()),
        }
        previous = Some(row);
    }
    *cells = joined;
}

type Members = Vec<Vec<Vec<usize>>>;

type Spans = HashMap<(usize, usize), (usize, usize)>;

fn extent_of(cell: &[usize], lines: &[Option<Line>]) -> Option<(f64, f64)> {
    cell.iter()
        .filter_map(|index| lines[*index].as_ref())
        .map(|line| (line.rect.x0, line.rect.x1))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

fn continues_above(upper: &[usize], lower: &[usize], lines: &[Option<Line>]) -> bool {
    let (Some(top), Some(first)) = (
        upper.last().and_then(|index| lines[*index].as_ref()),
        lower.first().and_then(|index| lines[*index].as_ref()),
    ) else {
        return false;
    };
    let (Some(above), Some(below)) = (extent_of(upper, lines), extent_of(lower, lines)) else {
        return false;
    };
    let pitch = top.baseline - first.baseline;
    let centered = |inner: (f64, f64), outer: (f64, f64)| {
        let center = (inner.0 + inner.1) / 2.0;
        outer.0 <= center && center <= outer.1
    };
    centered(above, below)
        && centered(below, above)
        && pitch > 0.0
        && pitch <= MAX_LINE_PITCH * top.size.max(first.size)
}

pub(super) fn header_rows(grid: &Grid) -> usize {
    let sparse = grid
        .cells
        .iter()
        .take(grid.header)
        .take_while(|row| row.iter().any(Vec::is_empty))
        .count();
    match sparse {
        0 => 0,
        sparse => (sparse + 1).min(grid.header),
    }
}

fn centred_run(
    members: &Members,
    row: usize,
    col: usize,
    lines: &[Option<Line>],
) -> Option<Range<usize>> {
    let (x0, x1) = extent_of(&members[row][col], lines)?;
    let size = members[row][col]
        .iter()
        .filter_map(|index| lines[*index].as_ref())
        .map(|line| line.size)
        .fold(0.0, f64::max);
    let below = members.get(row + 1)?;
    let free = |at: usize| at == col || members[row][at].is_empty();
    let lo = (0..col)
        .rev()
        .take_while(|at| free(*at))
        .last()
        .unwrap_or(col);
    let hi = (col..members[row].len())
        .take_while(|at| free(*at))
        .last()
        .unwrap_or(col);
    centred_over((x0 + x1) / 2.0, size, col, lo..hi + 1, |at| {
        extent_of(&below[at], lines)
    })
}

fn centred_over(
    centre: f64,
    size: f64,
    col: usize,
    free: Range<usize>,
    extent: impl Fn(usize) -> Option<(f64, f64)>,
) -> Option<Range<usize>> {
    let (lo, hi) = (free.start, free.end.checked_sub(1)?);
    work::add(free.len());
    let mut best: Option<Range<usize>> = None;
    for start in lo..=col {
        for end in (col.max(start + 1)..=hi).rev() {
            if best
                .as_ref()
                .is_some_and(|best| best.len() >= end + 1 - start)
            {
                break;
            }
            work::add(end + 1 - start);
            let Some(left) = extent(start) else {
                break;
            };
            let Some(right) = extent(end) else {
                continue;
            };
            if (start..=end).any(|at| extent(at).is_none()) {
                continue;
            }
            let middle = (left.0 + right.1) / 2.0;
            if (middle - centre).abs() <= SAME_EDGE * size {
                best = Some(start..end + 1);
            }
        }
    }
    best
}

fn header_spans(grid: &Grid, lines: &[Option<Line>]) -> (Members, Spans) {
    let header = header_rows(grid);
    work::add(header * grid.cols);
    let mut members = grid.cells.clone();
    let mut spans = HashMap::new();
    let mut runs: HashMap<(usize, usize), usize> = HashMap::new();
    for row in 0..header.saturating_sub(1) {
        for col in 0..grid.cols {
            let Some((x0, x1)) = extent_of(&members[row][col], lines) else {
                continue;
            };
            if hits(&grid.bands, x0, x1).len() > 1 {
                continue;
            }
            let carried = members[row][col]
                .iter()
                .find_map(|index| grid.groups.get(index).cloned());
            if let Some(run) = carried.or_else(|| centred_run(&members, row, col, lines)) {
                let moved = std::mem::take(&mut members[row][col]);
                members[row][run.start] = moved;
                runs.insert((row, run.start), run.len());
            }
        }
    }
    let reach = |members: &Members, row: usize, col: usize| {
        let (x0, x1) = extent_of(&members[row][col], lines)?;
        if let Some(run) = runs.get(&(row, col)) {
            return Some(*run);
        }
        let reach = hits(&grid.bands, x0, x1).end.saturating_sub(col).max(1);
        work::add(reach);
        let free = members[row][col + 1..]
            .iter()
            .take(reach - 1)
            .take_while(|cell| cell.is_empty())
            .count();
        Some(1 + free)
    };
    let groups = (0..header.saturating_sub(1)).any(|row| {
        (0..grid.cols).any(|col| {
            reach(&members, row, col).is_some_and(|span| {
                span > 1
                    && members[row + 1][col..col + span]
                        .iter()
                        .filter(|cell| !cell.is_empty())
                        .count()
                        >= MIN_COLUMNS
            })
        })
    });
    if !groups {
        return (members, spans);
    }
    for row in 1..header {
        let continuing: Vec<usize> = (0..grid.cols)
            .filter(|col| continues_above(&members[row - 1][*col], &members[row][*col], lines))
            .collect();
        let held = members[row].iter().filter(|cell| !cell.is_empty()).count();
        if continuing.len() == held {
            continue;
        }
        for col in continuing {
            let moved = std::mem::take(&mut members[row][col]);
            members[row - 1][col].extend(moved);
        }
    }
    for row in 0..header {
        for col in 0..grid.cols {
            let Some(col_span) = reach(&members, row, col) else {
                continue;
            };
            let row_span = 1 + members[row + 1..header]
                .iter()
                .take_while(|below| {
                    work::add(col_span);
                    below[col..col + col_span].iter().all(Vec::is_empty)
                })
                .count();
            if col_span > 1 || row_span > 1 {
                spans.insert((row, col), (row_span, col_span));
            }
        }
    }
    (members, spans)
}

pub(super) fn build_table(grid: &Grid, lines: &mut [Option<Line>]) -> Table {
    let (members, spans) = header_spans(grid, lines);
    let mut cells = Vec::new();
    let mut rect: Option<Rect> = None;
    for (row, columns) in members.iter().enumerate() {
        for (col, members) in columns.iter().enumerate() {
            let taken: Vec<Line> = members
                .iter()
                .filter_map(|index| lines[*index].take())
                .map(Line::without_bullet)
                .filter(|line| !line.text.is_empty())
                .collect();
            if taken.is_empty() {
                continue;
            }
            for line in &taken {
                rect = Some(rect.map_or(line.rect, |rect| rect.union(line.rect)));
            }
            let (row_span, col_span) = spans.get(&(row, col)).copied().unwrap_or((1, 1));
            cells.push(Cell {
                row,
                col,
                row_span,
                col_span,
                lines: taken,
            });
        }
    }
    Table {
        rect: rect.unwrap_or_default(),
        rows: grid.rows,
        cols: grid.cols,
        cells,
    }
}

impl<'a> Run<'a> {
    pub(super) fn header_rows(&self, lines: &[Line]) -> usize {
        if self.header > 0 {
            return 0;
        }
        let mut only: Vec<Option<usize>> = vec![None; self.bands.len()];
        let mut shared = vec![false; self.bands.len()];
        for (at, entry) in self.entries.iter().enumerate() {
            for index in &entry.members {
                work::add(1);
                if let Some(col) = band_of(&self.bands, &lines[*index]) {
                    match only[col] {
                        Some(first) if first != at => shared[col] = true,
                        _ => only[col] = Some(at),
                    }
                }
            }
        }
        let total = self.entries.len();
        only.into_iter()
            .zip(shared)
            .filter_map(|(at, shared)| at.filter(|_| !shared))
            .filter(|at| at + 1 < total - (at + 1))
            .max()
            .map_or(0, |at| at + 1)
    }
}

pub(super) struct Piece {
    pub(super) lines: Vec<Line>,
    pub(super) cols: Vec<usize>,
}

fn cut_wide(line: &Line, bands: &[Band], pieces: &mut Vec<Line>) {
    let Some(spans) = line.word_spans() else {
        pieces.push(line.clone());
        return;
    };
    work::add(spans.len());
    let wide = HEADER_GAP * line.size;
    let near = BAND_GAP * line.size;
    let band_at = |word: usize| {
        let center = (spans[word].1 + spans[word].2) / 2.0;
        bands_around(bands, center).find(|index| holds(&bands[*index], center))
    };
    let cuts: Vec<usize> = (1..spans.len())
        .filter(|word| {
            let gap = spans[*word].1 - spans[*word - 1].2;
            gap >= wide
                || (gap >= near && band_at(*word - 1) != band_at(*word) && band_at(*word).is_some())
        })
        .collect();
    match cuts.is_empty() {
        true => pieces.push(line.clone()),
        false => pieces.extend(line.split_at_words(&spans, &cuts)),
    }
}

fn most_overlapped(bands: &[Band], line: &Line) -> Option<usize> {
    let center = (line.rect.x0 + line.rect.x1) / 2.0;
    bands_around(bands, center)
        .map(|index| {
            let band = &bands[index];
            (index, line.rect.x1.min(band.x1) - line.rect.x0.max(band.x0))
        })
        .filter(|(_, shared)| *shared > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

fn pieces_in_bands(
    group: &[usize],
    lines: &[Line],
    bands: &[Band],
) -> Option<Vec<(Line, Option<usize>)>> {
    let mut edged: Vec<Line> = Vec::new();
    for index in group {
        split_across(&lines[*index], bands, &mut edged);
    }
    let mut cut: Vec<Line> = Vec::with_capacity(edged.len());
    for line in &edged {
        cut_wide(line, bands, &mut cut);
    }
    cut.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    let mut pieces: Vec<(Line, Option<usize>)> = Vec::with_capacity(cut.len());
    let mut last: Option<usize> = None;
    for line in cut {
        let crossed = hits(bands, line.rect.x0, line.rect.x1);
        let col = match crossed.is_empty() {
            false => Some(crossed.start),
            true => most_overlapped(bands, &line),
        };
        if let Some(col) = col {
            if last.is_some_and(|last| col < last) {
                return None;
            }
            if last == Some(col)
                && let Some((piece, _)) = pieces.last_mut()
            {
                *piece = piece.joined_with(&line);
                continue;
            }
            last = Some(col);
        }
        pieces.push((line, col));
    }
    Some(pieces)
}

fn in_gutter(bands: &[Band], line: &Line) -> Option<usize> {
    let right = bands.partition_point(|band| band.x1 < line.rect.x0);
    let left = right.checked_sub(1)?;
    let next = bands.get(right).filter(|band| line.rect.x1 < band.x0)?;
    match next.x0 - line.rect.x1 < line.rect.x0 - bands[left].x1 {
        true => Some(right),
        false => Some(left),
    }
}

pub(super) fn settle_strays(
    members: &[(Line, Option<usize>)],
    bands: &[Band],
) -> Option<Vec<(Line, usize)>> {
    let mut settled: Vec<(Line, usize)> = Vec::with_capacity(members.len());
    for at in 0..members.len() {
        let col = match members[at].1 {
            Some(col) => col,
            None => {
                work::add(members.len());
                let stray = &members[at].0;
                let near = members
                    .iter()
                    .filter_map(|(line, col)| col.map(|col| (line, col)))
                    .map(|(line, col)| {
                        let apart =
                            (line.rect.x0 - stray.rect.x1).max(stray.rect.x0 - line.rect.x1);
                        (apart, col)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .filter(|near| near.0 <= stray.size);
                match near {
                    Some(near) => near.1,
                    None => {
                        work::add(members.len());
                        let col = in_gutter(bands, stray)?;
                        let beside = members.iter().enumerate().any(|(other, (line, _))| {
                            other != at
                                && (line.baseline - stray.baseline).abs()
                                    <= SAME_BASELINE * stray.size
                                && match members[other].1 {
                                    Some(taken) => taken == col,
                                    None => in_gutter(bands, line) == Some(col),
                                }
                        });
                        if beside {
                            return None;
                        }
                        col
                    }
                }
            }
        };
        settled.push((members[at].0.clone(), col));
    }
    Some(settled)
}

struct Seed {
    baseline: f64,
    size: f64,
    lines: Vec<usize>,
    members: Vec<(Line, Option<usize>)>,
}

fn staggered_seed(page: &Page, run: &Run, groups: &[Vec<usize>], floor: usize) -> Option<Seed> {
    let first = run
        .entries
        .first()
        .filter(|first| first.is_row && first.group > floor)?;
    let above = &groups[first.group - 1];
    let size = above
        .iter()
        .map(|index| page.lines[*index].size)
        .fold(first.size, f64::max);
    let pitch = page.lines[above[0]].baseline - first.baseline;
    if run.entries.len() < 2 || pitch <= 0.0 || pitch >= MIN_LINE_PITCH * size {
        return None;
    }
    let mut members = Vec::with_capacity(first.members.len());
    for index in &first.members {
        members.push((
            page.lines[*index].clone(),
            Some(run.col_of(*index, &page.lines)?),
        ));
    }
    Some(Seed {
        baseline: first.baseline,
        size: first.size,
        lines: first.members.clone(),
        members,
    })
}

struct Above {
    groups: Range<usize>,
    seed: Vec<usize>,
    piece: Piece,
    baseline: f64,
    size: f64,
    row: bool,
    runs: Vec<Range<usize>>,
}

fn above_cluster(
    page: &Page,
    run: &Run,
    groups: &[Vec<usize>],
    from: usize,
    floor: usize,
    seed: Option<&Seed>,
) -> Option<Above> {
    let mut top = from;
    let (mut baseline, mut size, mut members) = match seed {
        Some(seed) => (seed.baseline, seed.size, seed.members.clone()),
        None => (f64::NAN, 1.0, Vec::new()),
    };
    let mut last = baseline;
    let seeded = !members.is_empty();
    let mut lines: Vec<Line> = Vec::new();
    let mut cols: Vec<usize> = Vec::new();
    while top > floor && from - top < MAX_CLUSTER_GROUPS {
        let group = &groups[top - 1];
        work::add(group.len());
        if group.iter().any(|index| page.dead[*index]) {
            break;
        }
        let group_baseline = page.lines[group[0]].baseline;
        let group_size = group
            .iter()
            .map(|index| page.lines[*index].size)
            .fold(1.0, f64::max);
        if (seeded || top < from) && group_baseline - last >= MIN_LINE_PITCH * size.max(group_size)
        {
            break;
        }
        if !members.is_empty() && size.max(group_size) > MAX_SIZE_RATIO * size.min(group_size) {
            break;
        }
        let Some(piece) = pieces_in_bands(group, &page.lines, &run.settled) else {
            break;
        };
        if top == from && !seeded {
            baseline = group_baseline;
        }
        last = group_baseline;
        size = size.max(group_size);
        members.extend(piece);
        top -= 1;
    }
    if top == from {
        return None;
    }
    let mut members = settle_strays(&members, &run.settled)?;
    members.sort_by(|a, b| a.1.cmp(&b.1).then(b.0.baseline.total_cmp(&a.0.baseline)));
    for (line, col) in members {
        lines.push(line);
        cols.push(col);
    }
    Some(Above {
        seed: seed.map_or_else(Vec::new, |seed| seed.lines.clone()),
        groups: top..from,
        piece: Piece { lines, cols },
        baseline,
        size,
        row: false,
        runs: Vec::new(),
    })
}

pub(super) fn is_spread(piece: &Piece, bands: &[Band], stacked: bool) -> bool {
    let reach: Vec<usize> = piece
        .lines
        .iter()
        .map(|line| hits(bands, line.rect.x0, line.rect.x1).len())
        .collect();
    reaches_across(piece, &reach, bands.len(), stacked)
}

pub(super) fn reaches_across(piece: &Piece, reach: &[usize], bands: usize, stacked: bool) -> bool {
    let mut cols = piece.cols.clone();
    cols.dedup();
    work::add(piece.lines.len());
    let covered: usize = reach.iter().sum();
    let single = reach.iter().all(|count| *count == 1);
    let reaches = covered * HEADER_COVER.1 >= bands * HEADER_COVER.0;
    match cols.len() {
        0 | 1 => false,
        2 => single && (stacked || covered == bands) || (stacked && reaches),
        _ => reaches,
    }
}

pub(super) struct Below {
    pub(super) col: usize,
    pub(super) line: Line,
}

pub(super) fn number_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| is_number(word))
        .count()
}

fn is_numeric_row(piece: &Piece, below: &[Below]) -> bool {
    piece.lines.len() >= MIN_COLUMNS
        && piece.lines.iter().zip(&piece.cols).all(|(line, col)| {
            is_number(&line.text)
                && below
                    .iter()
                    .any(|next| next.col == *col && is_number(&next.line.text))
        })
}

fn is_prose_cell(line: &Line, col: usize, below: &[Below], edges: &Edges) -> bool {
    let reach = edges.reach.get(col).copied().unwrap_or(f64::NEG_INFINITY);
    is_wordy(&line.text)
        && below.iter().filter(|next| next.col == col).any(|next| {
            let pitch = line.baseline - next.line.baseline;
            pitch > 0.0
                && pitch <= edges.leading.limit(line) * line.size.max(next.line.size)
                && leads_on(line, &next.line, reach)
        })
}

fn reads_as_body(piece: &Piece, wraps: &[Above], below: &[Below], edges: &Edges) -> bool {
    work::add(piece.lines.len() * (below.len() + 1));
    is_numeric_row(piece, below)
        || piece.lines.iter().zip(&piece.cols).any(|(line, col)| {
            let stacked: usize = wraps
                .iter()
                .flat_map(|wrap| wrap.piece.lines.iter().zip(&wrap.piece.cols))
                .filter(|(_, wrap_col)| *wrap_col == col)
                .map(|(wrap, _)| number_count(&wrap.text))
                .sum();
            number_count(&line.text) + stacked >= MAX_HEADER_NUMBERS
                || is_prose_cell(line, *col, below, edges)
        })
}

fn is_bold(piece: &Piece) -> bool {
    piece.lines.iter().all(|line| line.font.bold)
}

fn wraps_in_style(wraps: &[Above], top: &Above) -> bool {
    wraps.iter().all(|wrap| {
        let (high, low) = (wrap.size.max(top.size), wrap.size.min(top.size));
        high <= MAX_SIZE_RATIO * low && !(is_bold(&wrap.piece) && !is_bold(&top.piece))
    })
}

fn completes(rows: &[Above], above: &Above, bands: usize) -> bool {
    work::add(bands);
    let mut covered = vec![false; bands];
    for row in rows.iter().chain(std::iter::once(above)) {
        let mut cols = row.piece.cols.clone();
        cols.dedup();
        if cols.len() < MIN_COLUMNS {
            return false;
        }
        for col in cols {
            covered[col] = true;
        }
    }
    !rows.is_empty() && covered.iter().all(|col| *col)
}

fn stacked_under(wrap: &Piece, above: &Piece, bands: &[Band]) -> Option<Piece> {
    work::add(wrap.lines.len() * above.lines.len());
    let within: Option<Vec<usize>> = wrap
        .lines
        .iter()
        .map(|line| {
            above
                .lines
                .iter()
                .position(|over| over.rect.x0 <= line.rect.x0 && line.rect.x1 <= over.rect.x1)
        })
        .collect();
    let Some(within) = within else {
        let root = wrap.cols[0];
        let one_band = hits(bands, wrap.lines[0].rect.x0, wrap.lines[0].rect.x1).len() == 1;
        let rooted =
            wrap.cols.iter().all(|col| *col == root) && one_band && above.cols.contains(&root);
        return rooted.then(|| Piece {
            lines: wrap.lines.clone(),
            cols: wrap.cols.clone(),
        });
    };
    let mut lines: Vec<Line> = Vec::with_capacity(wrap.lines.len());
    let mut cols: Vec<usize> = Vec::with_capacity(wrap.lines.len());
    let mut last: Option<usize> = None;
    for (line, at) in wrap.lines.iter().zip(within) {
        match lines.last_mut() {
            Some(piece) if last == Some(at) => *piece = piece.joined_with(line),
            _ => {
                lines.push(line.clone());
                cols.push(above.cols[at]);
            }
        }
        last = Some(at);
    }
    Some(Piece { lines, cols })
}

fn extents_of(below: &[Below], cols: usize) -> Vec<Option<(f64, f64)>> {
    work::add(below.len() + cols);
    let mut extents: Vec<Option<(f64, f64)>> = vec![None; cols];
    for cell in below {
        let (x0, x1) = (cell.line.rect.x0, cell.line.rect.x1);
        let extent = extents[cell.col].get_or_insert((x0, x1));
        *extent = (extent.0.min(x0), extent.1.max(x1));
    }
    extents
}

fn centred_runs(piece: &Piece, extents: &[Option<(f64, f64)>]) -> Vec<Option<Range<usize>>> {
    work::add(piece.lines.len());
    let cols = extents.len();
    if piece.cols.windows(2).any(|pair| pair[0] >= pair[1]) {
        return vec![None; piece.lines.len()];
    }
    piece
        .lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let col = piece.cols[at];
            let lo = at.checked_sub(1).map_or(0, |left| piece.cols[left] + 1);
            let hi = piece.cols.get(at + 1).copied().unwrap_or(cols);
            let centre = (line.rect.x0 + line.rect.x1) / 2.0;
            centred_over(centre, line.size, col, lo..hi, |at| extents[at])
                .filter(|run| run.len() < cols)
        })
        .collect()
}

fn group_runs(piece: &Piece, below: &[Below], cols: usize) -> Option<Vec<Range<usize>>> {
    if piece.lines.len() < MIN_COLUMNS {
        return None;
    }
    let extents = extents_of(below, cols);
    let in_gutters = piece.lines.iter().all(|line| {
        let centre = (line.rect.x0 + line.rect.x1) / 2.0;
        !extents
            .iter()
            .flatten()
            .any(|extent| extent.0 <= centre && centre <= extent.1)
    });
    if !in_gutters {
        return None;
    }
    centred_runs(piece, &extents).into_iter().collect()
}

fn piece_cells(piece: &Piece) -> Vec<Below> {
    piece
        .lines
        .iter()
        .zip(&piece.cols)
        .map(|(line, col)| Below {
            col: *col,
            line: line.clone(),
        })
        .collect()
}

pub(super) fn run_reach(
    piece: &Piece,
    bands: &[Band],
    below: &[Below],
    over: &[&Line],
) -> Vec<usize> {
    let runs = centred_runs(piece, &extents_of(below, bands.len()));
    work::add(piece.lines.len() * (over.len() + 1));
    piece
        .lines
        .iter()
        .zip(runs)
        .map(|(line, run)| {
            let hit = hits(bands, line.rect.x0, line.rect.x1).len();
            let centre = (line.rect.x0 + line.rect.x1) / 2.0;
            let wrapped = over.iter().any(|top| {
                let pitch = top.baseline - line.baseline;
                pitch > 0.0
                    && pitch <= MAX_LINE_PITCH * top.size.max(line.size)
                    && ((top.rect.x0 + top.rect.x1) / 2.0 - centre).abs() <= SAME_EDGE * line.size
            });
            match (run, wrapped) {
                (Some(run), false) => run.len().max(hit),
                _ => hit,
            }
        })
        .collect()
}

pub(super) fn grow_upward(
    page: &mut Page,
    run: &mut Run,
    groups: &[Vec<usize>],
    floor: usize,
    limit: usize,
) -> bool {
    if run.runs_on_between_rows(&page.lines) {
        return false;
    }
    let mut accepted: Vec<Vec<Above>> = Vec::new();
    let mut pending: Vec<Above> = Vec::new();
    let mut cursor = run.entries[0].group;
    let mut below = (run.entries[0].baseline, run.entries[0].size);
    let body = run.entries.last().map_or(below.1, |last| last.size);
    let mut seed = staggered_seed(page, run, groups, floor);
    let mut under = run.entries.first();
    if let (Some(_), Some(next)) = (&seed, run.entries.get(1)) {
        below = (next.baseline, next.size);
        under = Some(next);
    }
    let edges = Edges::of(run, &page.lines);
    let body_cells: Vec<Below> = under.map_or_else(Vec::new, |entry| {
        entry
            .members
            .iter()
            .filter_map(|index| {
                Some(Below {
                    col: run.col_of(*index, &page.lines)?,
                    line: page.lines[*index].clone(),
                })
            })
            .collect()
    });
    let mut seeded = false;
    let mut grouping = false;
    while cursor > floor && accepted.len() < limit {
        let Some(above) = above_cluster(page, run, groups, cursor, floor, seed.as_ref()) else {
            break;
        };
        if above.size > MAX_SIZE_RATIO * body
            || reads_as_body(&above.piece, &pending, &body_cells, &edges)
        {
            break;
        }
        let pitch = above.baseline - below.0;
        let gap = above.size.max(below.1);
        if pitch < MIN_LINE_PITCH * gap || pitch > row_limit(run, gap) {
            break;
        }
        seeded |= seed.take().is_some();
        cursor = above.groups.start;
        below = (above.baseline, above.size);
        let runs = match accepted.is_empty() && pending.is_empty() {
            true => group_runs(&above.piece, &body_cells, run.settled.len()),
            false => None,
        };
        if let Some(runs) = runs {
            accepted.push(vec![Above {
                row: true,
                runs,
                ..above
            }]);
            grouping = true;
            continue;
        }
        let under = pending
            .last()
            .or_else(|| accepted.last().and_then(|stack| stack.first()))
            .map(|row| piece_cells(&row.piece));
        let over: Vec<&Line> = above
            .groups
            .start
            .checked_sub(1)
            .filter(|top| *top >= floor)
            .map_or(&[][..], |top| groups[top].as_slice())
            .iter()
            .map(|index| &page.lines[*index])
            .collect();
        let reach = run_reach(
            &above.piece,
            &run.settled,
            under.as_deref().unwrap_or(&body_cells),
            &over,
        );
        if !reaches_across(
            &above.piece,
            &reach,
            run.settled.len(),
            !accepted.is_empty(),
        ) {
            if completes(&pending, &above, run.settled.len()) {
                accepted.extend(
                    pending
                        .drain(..)
                        .map(|row| vec![Above { row: true, ..row }]),
                );
                accepted.push(vec![Above { row: true, ..above }]);
                continue;
            }
            pending.push(above);
            if pending.len() > MAX_HEADER_WRAPS {
                break;
            }
            continue;
        }
        let stacked: Option<Vec<Piece>> = pending
            .iter()
            .map(|wrap| stacked_under(&wrap.piece, &above.piece, &run.settled))
            .collect();
        let Some(stacked) = stacked.filter(|_| wraps_in_style(&pending, &above)) else {
            pending.clear();
            break;
        };
        for (wrap, piece) in pending.iter_mut().zip(stacked) {
            wrap.piece = piece;
        }
        let mut stack = vec![Above { row: true, ..above }];
        stack.extend(pending.drain(..).rev());
        accepted.push(stack);
    }
    if accepted.is_empty() {
        return false;
    }
    let mut entries: Vec<Entry> = Vec::new();
    for stack in accepted.into_iter().rev() {
        for above in stack {
            let mut members: Vec<usize> = above
                .groups
                .clone()
                .rev()
                .flat_map(|at| groups[at].iter().copied())
                .collect();
            members.extend(&above.seed);
            let is_row = above.row || is_spread(&above.piece, &run.settled, true);
            let old = Entry {
                group: above.groups.start,
                members,
                baseline: above.baseline,
                size: above.size,
                limit: run.leading.limit(&above.piece.lines[0]),
                is_row,
            };
            let mut made = page.put(&old, above.piece.lines);
            made.is_row = is_row;
            page.replace(&old, made.members.clone());
            for (index, col) in made.members.iter().zip(above.piece.cols) {
                run.spans.insert(*index, col);
            }
            for (index, cover) in made.members.iter().zip(above.runs) {
                run.groups.insert(*index, cover);
            }
            entries.push(made);
        }
    }
    if seeded {
        run.entries.remove(0);
        run.rows -= 1;
        run.last_row -= 1;
    }
    let rows = entries.iter().filter(|entry| entry.is_row).count();
    run.rows += rows;
    run.last_row += entries.len();
    run.header += entries.len() + usize::from(grouping);
    run.entries.splice(0..0, entries);
    true
}
