use std::collections::HashMap;
use std::ops::Range;

use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::median;
use crate::layout::tables::Cell;
use crate::layout::tables::Table;
use crate::list;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
const MAX_ROW_PITCH: f64 = 4.0;
const GAP_GROWTH: f64 = 1.5;
const MAX_LINE_PITCH: f64 = 1.55;
const MIN_LINE_PITCH: f64 = 0.9;
const MAX_SIZE_RATIO: f64 = 1.08;
const SAME_EDGE: f64 = 0.1;
const TIGHT_PITCH: f64 = 0.15;
const CHANNEL: f64 = 1.0;
const MIN_ROWS: usize = 3;
const MIN_COLUMNS: usize = 2;
const MAX_WORDS_PER_CELL: f64 = 4.0;
const MIN_UNEVEN_ROWS: usize = 3;
const MIN_AIR_GAPS: usize = 2;
const BRIDGE_SCAN: usize = 16;
const MIN_BRIDGES: usize = 2;
const SPACE_SLACK: f64 = 0.25;
const WIDE_GAP: f64 = 2.0;
const MIN_FLOWS: usize = 2;
const MIN_FLOW_WIDTH: f64 = 6.0;
const MIN_FLOW_WORDS: usize = 3;
const WORDY_SHARE: (usize, usize) = (3, 4);
const MAX_GUTTERS: usize = 1;
const FIGURES_SHARE: (usize, usize) = (1, 2);
const BREAK_SHARE: (usize, usize) = (1, 3);
const LEVEL_SHARE: (usize, usize) = (1, 3);
const MARKER_SHARE: (usize, usize) = (1, 2);
const STOP_SHARE: (usize, usize) = (1, 2);

#[derive(Clone, Copy, Debug)]
struct Band {
    x0: f64,
    x1: f64,
}

#[derive(Clone, Debug)]
struct Entry {
    members: Vec<usize>,
    baseline: f64,
    size: f64,
    is_row: bool,
}

#[derive(Debug, Default)]
struct Run {
    entries: Vec<Entry>,
    bands: Vec<Band>,
    settled: Vec<Band>,
    rows: usize,
    last_row: usize,
    gap_sum: f64,
    gaps: usize,
}

impl Band {
    fn center(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
}

fn touches(band: &Band, x0: f64, x1: f64) -> bool {
    let center = (x0 + x1) / 2.0;
    (center >= band.x0 && center <= band.x1) || (band.center() >= x0 && band.center() <= x1)
}

fn hits(bands: &[Band], x0: f64, x1: f64) -> Range<usize> {
    work::add(1);
    let below = bands.partition_point(|band| band.center() < x0);
    let above = bands.partition_point(|band| band.center() <= x1).max(below);
    let start = match below.checked_sub(1) {
        Some(near) if touches(&bands[near], x0, x1) => near,
        _ => below,
    };
    let end = match bands.get(above) {
        Some(near) if touches(near, x0, x1) => above + 1,
        _ => above,
    };
    start..end
}

fn widen(bands: &[Band], lines: &[&Line]) -> Option<Vec<Band>> {
    work::add(bands.len());
    let mut bands = bands.to_vec();
    let mut last: Option<usize> = None;
    for line in lines {
        let (x0, x1) = (line.rect.x0, line.rect.x1);
        let center = (x0 + x1) / 2.0;
        let crossed = hits(&bands, x0, x1);
        let slot = match crossed.len() {
            0 => {
                let at = bands.partition_point(|band| band.center() < center);
                bands.insert(at, Band { x0, x1 });
                at
            }
            1 => {
                let band = &mut bands[crossed.start];
                band.x0 = band.x0.min(x0);
                band.x1 = band.x1.max(x1);
                crossed.start
            }
            _ => return None,
        };
        if last.is_some_and(|last| slot <= last) {
            return None;
        }
        last = Some(slot);
    }
    Some(bands)
}

fn holds(band: &Band, at: f64) -> bool {
    at >= band.x0 && at <= band.x1
}

fn bands_around(bands: &[Band], at: f64) -> Range<usize> {
    work::add(1);
    let near = bands.partition_point(|band| band.center() < at);
    near.saturating_sub(1)..(near + 1).min(bands.len())
}

fn band_of(bands: &[Band], line: &Line) -> Option<usize> {
    let center = (line.rect.x0 + line.rect.x1) / 2.0;
    bands_around(bands, center)
        .filter(|index| holds(&bands[*index], center))
        .min_by(|a, b| {
            (center - bands[*a].center())
                .abs()
                .total_cmp(&(center - bands[*b].center()).abs())
        })
}

fn is_number(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let allowed = text.chars().all(|char| {
        char.is_ascii_digit() || "+-\u{2212}.,%$\u{20ac}\u{a3}\u{a5}\u{20a9} ".contains(char)
    });
    let marker = text
        .strip_suffix(['.', ')'])
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|char| char.is_ascii_digit()));
    digits > 0 && allowed && !marker
}

struct Grid {
    rows: usize,
    aligned: usize,
    cols: usize,
    set_apart: bool,
    cells: Vec<Vec<Vec<usize>>>,
}

fn fold(finished: &mut [f64], cells: &[Vec<Vec<usize>>], folded: &mut usize, lines: &[Line]) {
    for row in &cells[*folded..] {
        for (col, cell) in row.iter().enumerate() {
            for index in cell {
                finished[col] = finished[col].max(lines[*index].rect.x1);
            }
        }
    }
    *folded = cells.len();
}

impl Run {
    fn push(&mut self, entry: Entry, bands: Vec<Band>) {
        work::add(bands.len() + 1);
        self.bands = bands;
        if entry.is_row {
            if let Some(last) = self.entries.last() {
                let pitch = last.baseline - entry.baseline;
                if pitch > MAX_LINE_PITCH * last.size.max(entry.size) {
                    self.gap_sum += pitch;
                    self.gaps += 1;
                }
            }
            self.rows += 1;
            self.last_row = self.entries.len();
            self.settled.clone_from(&self.bands);
        }
        self.entries.push(entry);
    }

    fn consolidate(&mut self, lines: &[Line]) {
        let count = self.settled.len();
        let mut together = vec![false; count];
        for entry in &self.entries {
            let mut last: Option<usize> = None;
            for index in &entry.members {
                work::add(1);
                if let Some(col) = band_of(&self.settled, &lines[*index]) {
                    if last.is_some_and(|last| last + 1 == col) {
                        together[col - 1] = true;
                    }
                    last = Some(col);
                }
            }
        }
        let mut merged: Vec<Band> = Vec::with_capacity(count);
        for (col, band) in self.settled.iter().enumerate() {
            let size = self.entries.first().map_or(1.0, |entry| entry.size);
            let near = col > 0
                && !together[col - 1]
                && band.x0 - self.settled[col - 1].x1 < CHANNEL * size;
            match merged.last_mut() {
                Some(last) if near => {
                    last.x0 = last.x0.min(band.x0);
                    last.x1 = last.x1.max(band.x1);
                }
                _ => merged.push(*band),
            }
        }
        self.settled = merged;
    }

    fn grid(&self, lines: &[Line]) -> Grid {
        let cols = self.settled.len();
        let edges = Edges::of(self, lines);
        let mut cells: Vec<Vec<Vec<usize>>> = Vec::with_capacity(self.rows);
        let mut finished = vec![f64::NEG_INFINITY; cols];
        let mut folded = 0;
        let mut direct: Vec<f64> = Vec::new();
        let mut inside: Vec<f64> = Vec::new();
        let mut row_pitch: Option<f64> = None;
        let mut aligned = 0;
        for (at, entry) in self.entries.iter().enumerate() {
            let above = at.checked_sub(1).map(|above| &self.entries[above]);
            let pitch = above.map_or(f64::INFINITY, |above| above.baseline - entry.baseline);
            if entry.is_row {
                let continues = pitch <= MAX_LINE_PITCH * entry.size
                    && cells.last().is_some_and(|cell| {
                        entry.members.iter().all(|index| {
                            band_of(&self.settled, &lines[*index]).is_some_and(|col| {
                                match self.gaps >= MIN_AIR_GAPS {
                                    true => {
                                        edges.wraps_inside(col, &cell[col], &lines[*index], lines)
                                    }
                                    false => edges.flows(col, &cell[col], &lines[*index], lines),
                                }
                            })
                        })
                    });
                if !continues {
                    if above.is_some() {
                        direct.push(pitch);
                    }
                    fold(&mut finished, &cells, &mut folded, lines);
                    cells.push(vec![Vec::new(); cols]);
                    aligned += 1;
                }
                if continues {
                    inside.push(pitch);
                }
                for index in &entry.members {
                    if let (Some(cell), Some(col)) =
                        (cells.last_mut(), band_of(&self.settled, &lines[*index]))
                    {
                        cell[col].push(*index);
                    }
                }
                continue;
            }
            let [index] = entry.members.as_slice() else {
                break;
            };
            let Some(col) = band_of(&self.settled, &lines[*index]) else {
                break;
            };
            let inner = at < self.last_row;
            let tight = !inner && {
                let typical = *row_pitch.get_or_insert_with(|| median(direct.iter().copied()));
                pitch < typical - TIGHT_PITCH * entry.size
            };
            let wraps = cells.last().is_some_and(|cell| match inner {
                true => edges.wraps_inside(col, &cell[col], &lines[*index], lines),
                false => wraps_after(finished[col], &cell[col], &lines[*index], lines, tight),
            });
            if let (true, Some(cell)) = (wraps, cells.last_mut()) {
                inside.push(pitch);
                cell[col].push(*index);
            } else if inner {
                fold(&mut finished, &cells, &mut folded, lines);
                let mut sparse = vec![Vec::new(); cols];
                sparse[col].push(*index);
                cells.push(sparse);
            } else {
                break;
            }
        }
        let size = self.entries.first().map_or(1.0, |entry| entry.size);
        let set_apart = !inside.is_empty()
            && !direct.is_empty()
            && median(direct.iter().copied()) > median(inside.iter().copied()) + TIGHT_PITCH * size;
        Grid {
            rows: cells.len(),
            aligned,
            cols,
            set_apart,
            cells,
        }
    }
}

struct Edges {
    reach: Vec<f64>,
}

impl Edges {
    fn of(run: &Run, lines: &[Line]) -> Self {
        let mut reach = vec![f64::NEG_INFINITY; run.settled.len()];
        for line in run.entries.iter().flat_map(|entry| &entry.members) {
            if let Some(col) = band_of(&run.settled, &lines[*line]) {
                reach[col] = reach[col].max(lines[*line].rect.x1);
            }
        }
        Edges { reach }
    }

    fn flows(&self, col: usize, cell: &[usize], next: &Line, lines: &[Line]) -> bool {
        cell.last()
            .map(|index| &lines[*index])
            .is_some_and(|above| {
                above.baseline - next.baseline <= MAX_LINE_PITCH * above.size.max(next.size)
                    && leads_on(above, next, self.reach[col])
            })
    }

    fn wraps_inside(&self, col: usize, cell: &[usize], next: &Line, lines: &[Line]) -> bool {
        cell.last()
            .map(|index| &lines[*index])
            .is_some_and(|above| above.reach_with_first_word_of(next) > self.reach[col])
    }
}

fn wraps_after(others: f64, cell: &[usize], next: &Line, lines: &[Line], tight: bool) -> bool {
    let Some(above) = cell.last().map(|index| &lines[*index]) else {
        return false;
    };
    if tight && leads_on(above, next, others.max(next.rect.x1)) {
        return true;
    }
    let others = if tight {
        others.max(above.rect.x1)
    } else {
        others
    };
    let reach = others + SAME_EDGE * above.size;
    if above.rect.x1 > reach || next.rect.x1 > reach {
        return false;
    }
    above.reach_with_first_word_of(next) > others
}

fn is_marker(text: &str) -> bool {
    let mut chars = text.chars();
    let single =
        matches!((chars.next(), chars.next()), (Some(only), None) if !only.is_alphanumeric());
    single || list::is_bare_marker(text)
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end_matches(|char: char| "\"')]}\u{201d}\u{2019}\u{300d}\u{300f}".contains(char))
        .ends_with(|char: char| {
            ".!?:;\u{2026}\u{3002}\u{ff01}\u{ff1f}\u{ff1a}\u{ff1b}".contains(char)
        })
}

fn starts_entry(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|char| char.is_uppercase() || char.is_numeric())
}

fn is_wordy(text: &str) -> bool {
    let words = text.split_whitespace().count();
    let (letters, marks) = text
        .chars()
        .filter(|char| !char.is_whitespace())
        .fold((0usize, 0usize), |(letters, marks), char| {
            (letters + usize::from(char.is_alphabetic()), marks + 1)
        });
    words >= MIN_FLOW_WORDS && letters * WORDY_SHARE.1 >= marks * WORDY_SHARE.0
}

fn leads_on(above: &Line, below: &Line, edge: f64) -> bool {
    above.rect.width() >= MIN_FLOW_WIDTH * above.size
        && is_wordy(&above.text)
        && (ends_sentence(&above.text) || !starts_entry(&below.text))
        && above.is_full_before(below, edge)
}

#[derive(Default)]
struct Flow {
    pairs: usize,
    flows: usize,
    stops: usize,
    breaks: usize,
    digits: usize,
    marks: usize,
}

impl Flow {
    fn is_stacked(&self) -> bool {
        self.breaks >= MIN_FLOWS && !self.is_figures()
    }

    fn is_figures(&self) -> bool {
        self.marks > 0 && self.digits * FIGURES_SHARE.1 >= self.marks * FIGURES_SHARE.0
    }

    fn is_prose(&self) -> bool {
        self.flows >= MIN_FLOWS
            && self.breaks * BREAK_SHARE.1 <= self.pairs * BREAK_SHARE.0
            && self.stops * STOP_SHARE.1 <= self.pairs * STOP_SHARE.0
    }
}

impl Grid {
    fn column_flow(&self, col: usize, lines: &[Line]) -> Flow {
        let column: Vec<&Line> = self
            .cells
            .iter()
            .flat_map(|row| row[col].iter())
            .map(|index| &lines[*index])
            .collect();
        work::add(self.cells.len() + column.len());
        let edge = column
            .iter()
            .map(|line| line.rect.x1)
            .fold(f64::NEG_INFINITY, f64::max);
        let widest = column
            .iter()
            .map(|line| line.rect.width())
            .fold(0.0, f64::max);
        let mut flow = Flow::default();
        for line in &column {
            for char in line.text.chars().filter(|char| !char.is_whitespace()) {
                flow.marks += 1;
                flow.digits += usize::from(char.is_numeric());
            }
        }
        let mut previous: Option<&Line> = None;
        for cell in self.cells.iter().map(|row| &row[col]) {
            let (Some(first), Some(last)) = (cell.first(), cell.last()) else {
                continue;
            };
            let (first, last) = (&lines[*first], &lines[*last]);
            if let Some(above) = previous {
                let pitch = above.baseline - first.baseline;
                if pitch > 0.0 && pitch <= MAX_LINE_PITCH * above.size.max(first.size) {
                    flow.pairs += 1;
                    let stops = ends_sentence(&above.text);
                    let leads = leads_on(above, first, edge);
                    let full = first.rect.width() * 2.0 >= widest;
                    flow.stops += usize::from(stops);
                    flow.flows += usize::from(leads && full);
                    flow.breaks += usize::from(!stops && !leads);
                }
            }
            previous = Some(last);
        }
        flow
    }

    fn reads_as_prose(&self, lines: &[Line]) -> bool {
        let mut prose = false;
        let mut gutters: Vec<usize> = Vec::new();
        for col in 0..self.cols {
            let flow = self.column_flow(col, lines);
            if flow.is_prose() {
                prose = true;
            } else if flow.is_figures() {
                gutters.push(col);
            } else if flow.is_stacked() {
                return false;
            }
        }
        if !prose || gutters.len() > MAX_GUTTERS {
            return false;
        }
        work::add(self.cells.len() * self.cols);
        let level = self
            .cells
            .iter()
            .filter(|row| {
                row.iter()
                    .enumerate()
                    .all(|(col, cell)| !cell.is_empty() || gutters.contains(&col))
            })
            .count();
        level * LEVEL_SHARE.1 >= self.cells.len() * LEVEL_SHARE.0
    }

    fn is_uneven(&self) -> bool {
        work::add(self.cells.len() * self.cols);
        let uneven = self
            .cells
            .iter()
            .filter(|row| {
                let mut counts = row.iter().filter(|cell| !cell.is_empty()).map(Vec::len);
                counts
                    .next()
                    .is_some_and(|first| counts.any(|count| count != first))
            })
            .count();
        uneven >= MIN_UNEVEN_ROWS
    }

    fn has_marker_column(&self, lines: &[Line]) -> bool {
        (0..self.cols).any(|col| {
            let cells = self
                .cells
                .iter()
                .map(|row| &row[col])
                .filter(|cell| !cell.is_empty());
            let (filled, markers) = cells.fold((0usize, 0usize), |(filled, markers), cell| {
                let marked = match cell.as_slice() {
                    [index] => is_marker(&lines[*index].text),
                    _ => false,
                };
                (filled + 1, markers + usize::from(marked))
            });
            markers >= MIN_ROWS && markers * MARKER_SHARE.1 > filled * MARKER_SHARE.0
        })
    }

    fn has_short_column(&self, lines: &[Line]) -> bool {
        (0..self.cols).any(|col| {
            let column = self
                .cells
                .iter()
                .map(|row| &row[col])
                .filter(|cell| !cell.is_empty());
            let (cells, words) = column.fold((0usize, 0usize), |(cells, words), cell| {
                let count = cell
                    .iter()
                    .map(|index| lines[*index].text.split_whitespace().count())
                    .sum::<usize>();
                (cells + 1, words + count)
            });
            cells >= MIN_ROWS && words as f64 / cells as f64 <= MAX_WORDS_PER_CELL
        })
    }

    fn repeats_a_row_shape(&self) -> bool {
        work::add(self.cells.len() * self.cols);
        let mut shapes: HashMap<Vec<bool>, usize> = HashMap::new();
        for row in &self.cells {
            *shapes
                .entry(row.iter().map(|cell| !cell.is_empty()).collect())
                .or_default() += 1;
        }
        shapes.values().any(|count| *count >= MIN_ROWS)
    }

    fn is_table(&self, lines: &[Line]) -> bool {
        if self.aligned < MIN_ROWS
            || !self.repeats_a_row_shape()
            || self.cols < MIN_COLUMNS
            || (self.cols == MIN_COLUMNS && self.has_marker_column(lines))
            || self.reads_as_prose(lines)
        {
            return false;
        }
        let text = |cell: &Vec<usize>| {
            cell.iter()
                .map(|index| lines[*index].text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let filled = self.cells.iter().flatten().filter(|cell| !cell.is_empty());
        let (cells, words) = filled.fold((0usize, 0usize), |(cells, words), cell| {
            (cells + 1, words + text(cell).split_whitespace().count())
        });
        if cells == 0 {
            return false;
        }
        if words as f64 / cells as f64 <= MAX_WORDS_PER_CELL {
            return true;
        }
        if self.is_uneven() && (self.set_apart || self.has_short_column(lines)) {
            return true;
        }
        (0..self.cols).any(|col| {
            let column: Vec<String> = self
                .cells
                .iter()
                .map(|row| text(&row[col]))
                .filter(|text| !text.is_empty())
                .collect();
            let numbers = column.iter().filter(|text| is_number(text)).count();
            numbers * 2 > column.len()
        })
    }
}

fn row_groups(lines: &[Line]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|a, b| {
        lines[*b]
            .baseline
            .total_cmp(&lines[*a].baseline)
            .then(lines[*a].rect.x0.total_cmp(&lines[*b].rect.x0))
    });
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut anchor = f64::NAN;
    for index in order {
        let line = &lines[index];
        let size = line.size.max(1.0);
        let same =
            groups.last().is_some() && (anchor - line.baseline).abs() <= SAME_BASELINE * size;
        match groups.last_mut() {
            Some(group) if same => group.push(index),
            _ => {
                anchor = line.baseline;
                groups.push(vec![index]);
            }
        }
    }
    for group in &mut groups {
        group.sort_by(|a, b| lines[*a].rect.x0.total_cmp(&lines[*b].rect.x0));
    }
    groups
}

fn entry_of(group: Vec<usize>, lines: &[Line], is_row: bool) -> Entry {
    let size = group
        .iter()
        .map(|index| lines[*index].size)
        .fold(1.0, f64::max);
    Entry {
        baseline: lines[group[0]].baseline,
        members: group,
        size,
        is_row,
    }
}

fn continues(run: &Run, entry: &Entry, lines: &[Line]) -> Option<Vec<Band>> {
    work::add(1);
    let last = run.entries.last()?;
    let size = last.size.max(entry.size);
    let pitch = last.baseline - entry.baseline;
    let ratio = last.size.max(entry.size) / last.size.min(entry.size).max(0.01);
    let air = match run.gaps {
        0 => MAX_ROW_PITCH * size,
        gaps => (GAP_GROWTH * run.gap_sum / gaps as f64).min(MAX_ROW_PITCH * size),
    };
    let limit = match entry.is_row {
        false => MAX_LINE_PITCH * size,
        true => air.max(MAX_LINE_PITCH * size),
    };
    if pitch < MIN_LINE_PITCH * size || pitch > limit || (!entry.is_row && ratio > MAX_SIZE_RATIO) {
        return None;
    }
    let members: Vec<&Line> = entry.members.iter().map(|index| &lines[*index]).collect();
    let bands = widen(&run.bands, &members)?;
    if entry.is_row {
        return Some(bands);
    }
    let line = members[0];
    let column = band_of(&bands, line)?;
    work::add_product(run.entries[run.last_row].members.len(), bands.len());
    let above = run.entries[run.last_row]
        .members
        .iter()
        .any(|index| band_of(&bands, &lines[*index]) == Some(column));
    above.then_some(bands)
}

fn build_table(grid: &Grid, lines: &mut [Option<Line>]) -> Table {
    let mut cells = Vec::new();
    let mut rect: Option<Rect> = None;
    for (row, columns) in grid.cells.iter().enumerate() {
        for (col, members) in columns.iter().enumerate() {
            let taken: Vec<Line> = members
                .iter()
                .filter_map(|index| lines[*index].take())
                .collect();
            if taken.is_empty() {
                continue;
            }
            for line in &taken {
                rect = Some(rect.map_or(line.rect, |rect| rect.union(line.rect)));
            }
            cells.push(Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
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

fn finish(mut run: Run, lines: &[Line]) -> Option<Grid> {
    if run.entries.is_empty() {
        return None;
    }
    run.consolidate(lines);
    let grid = run.grid(lines);
    grid.is_table(lines).then_some(grid)
}

fn split_across(line: &Line, bands: &[Band], pieces: &mut Vec<Line>) {
    let crossed = hits(bands, line.rect.x0, line.rect.x1);
    let spans = match line.word_spans() {
        Some(spans) if crossed.len() >= 2 => spans,
        _ => {
            pieces.push(line.clone());
            return;
        }
    };
    work::add(spans.len() + crossed.len());
    let slack = SPACE_SLACK * line.size;
    let typical = median(spans.windows(2).map(|pair| pair[1].1 - pair[0].2));
    let mut cuts: Vec<usize> = Vec::new();
    let mut word = 1;
    for left in crossed.start..crossed.end - 1 {
        let (left, right) = (&bands[left], &bands[left + 1]);
        while word < spans.len() && spans[word].1 <= left.center() {
            word += 1;
        }
        let first = word;
        while word < spans.len() && spans[word].1 < right.center() {
            word += 1;
        }
        let gaps = || (first..word).map(|word| (word, spans[word].1 - spans[word - 1].2));
        let at_edge = gaps()
            .find(|(word, _)| (spans[*word].1 - right.x0).abs() <= slack)
            .map(|(word, _)| word);
        let widest = gaps()
            .filter(|(_, gap)| *gap > WIDE_GAP * typical)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(word, _)| word);
        match at_edge.or(widest) {
            Some(cut) => cuts.push(cut),
            None => break,
        }
    }
    match cuts.is_empty() {
        true => pieces.push(line.clone()),
        false => pieces.extend(line.split_at_words(&spans, &cuts)),
    }
}

fn bridged(run: &Run, lines: &[Line], from: f64, to: f64) -> bool {
    let covering = run
        .entries
        .iter()
        .rev()
        .take(BRIDGE_SCAN)
        .filter(|entry| {
            work::add(entry.members.len());
            entry.members.iter().any(|index| {
                let rect = lines[*index].rect;
                rect.x0 <= from && rect.x1 >= to
            })
        })
        .count();
    covering >= MIN_BRIDGES
}

fn repaired(run: &Run, entry: &Entry, lines: &[Line]) -> Option<Vec<Line>> {
    let mut cut: Vec<Line> = Vec::new();
    for index in &entry.members {
        split_across(&lines[*index], &run.bands, &mut cut);
    }
    cut.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    let mut merged: Vec<Line> = Vec::with_capacity(cut.len());
    for line in cut {
        let center = (line.rect.x0 + line.rect.x1) / 2.0;
        let joins = merged.last().is_some_and(|last| {
            let last_center = (last.rect.x0 + last.rect.x1) / 2.0;
            bands_around(&run.bands, center).any(|index| {
                holds(&run.bands[index], center) && holds(&run.bands[index], last_center)
            }) && bridged(run, lines, last.rect.x1, line.rect.x0)
        });
        match merged.last_mut() {
            Some(last) if joins => *last = last.joined_with(&line),
            _ => merged.push(line),
        }
    }
    let changed = merged.len() != entry.members.len()
        || merged
            .iter()
            .zip(&entry.members)
            .any(|(line, index)| *line != lines[*index]);
    changed.then_some(merged)
}

struct Page {
    lines: Vec<Line>,
    dead: Vec<bool>,
    swaps: Vec<(Vec<usize>, Vec<usize>)>,
}

impl Page {
    fn put(&mut self, entry: &Entry, fixed: Vec<Line>) -> Entry {
        let start = self.lines.len();
        let members: Vec<usize> = (start..start + fixed.len()).collect();
        self.lines.extend(fixed);
        Entry {
            is_row: members.len() >= 2,
            members,
            ..entry.clone()
        }
    }

    fn replace(&mut self, old: &Entry, made: Vec<usize>) {
        self.dead.resize(self.lines.len(), false);
        for index in &old.members {
            self.dead[*index] = true;
        }
        self.swaps.push((made, old.members.clone()));
    }

    fn restore_unused(&mut self, grids: &[Grid]) {
        self.dead.resize(self.lines.len(), false);
        let mut used = vec![false; self.lines.len()];
        for grid in grids {
            for index in grid.cells.iter().flatten().flatten() {
                used[*index] = true;
            }
        }
        for (made, old) in self.swaps.iter().rev() {
            if made.iter().all(|index| !used[*index] && !self.dead[*index]) {
                for index in made {
                    self.dead[*index] = true;
                }
                for index in old {
                    self.dead[*index] = false;
                }
            }
        }
    }
}

fn mend(page: &mut Page, run: &Run, entry: &Entry) -> Option<(Entry, Vec<Band>)> {
    let fixed = repaired(run, entry, &page.lines)?;
    let start = page.lines.len();
    let trial = page.put(entry, fixed);
    match continues(run, &trial, &page.lines) {
        Some(bands) => {
            page.replace(entry, trial.members.clone());
            Some((trial, bands))
        }
        None => {
            page.lines.truncate(start);
            None
        }
    }
}

fn rebuilt(orphan: Entry, run: &Run, lines: &[Line]) -> Option<Run> {
    let members: Vec<&Line> = orphan.members.iter().map(|index| &lines[*index]).collect();
    let mut rebuilt = Run::default();
    rebuilt.push(orphan, widen(&[], &members)?);
    for entry in &run.entries {
        let bands = continues(&rebuilt, entry, lines)?;
        rebuilt.push(entry.clone(), bands);
    }
    Some(rebuilt)
}

fn adopt(page: &mut Page, run: &mut Run, orphan: &Entry) {
    let Some(fixed) = repaired(run, orphan, &page.lines) else {
        return;
    };
    let start = page.lines.len();
    let trial = page.put(orphan, fixed);
    let made = trial.members.clone();
    match rebuilt(trial, run, &page.lines) {
        Some(rebuilt) => {
            page.replace(orphan, made);
            *run = rebuilt;
        }
        None => page.lines.truncate(start),
    }
}

/// Finds tables drawn without rulings from lines of text that sit apart on one baseline.
///
/// Returns the tables and the lines that belong to none of them, in their original order.
pub(crate) fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Line>) {
    let groups = row_groups(&lines);
    let mut page = Page {
        dead: vec![false; lines.len()],
        lines,
        swaps: Vec::new(),
    };
    let mut grids: Vec<Grid> = Vec::new();
    let mut run = Run::default();
    let mut orphan: Option<Entry> = None;
    for group in groups {
        let is_row = group.len() >= 2;
        let mut entry = entry_of(group, &page.lines, is_row);
        let mut bands = continues(&run, &entry, &page.lines);
        if bands.is_none()
            && let Some((fixed, fixed_bands)) = mend(&mut page, &run, &entry)
        {
            entry = fixed;
            bands = Some(fixed_bands);
        }
        if let Some(bands) = bands {
            run.push(entry, bands);
            if run.entries.len() == 2
                && let Some(orphan) = orphan.take()
            {
                adopt(&mut page, &mut run, &orphan);
            }
            continue;
        }
        orphan = match run.entries.as_slice() {
            [only] if only.is_row => Some(only.clone()),
            _ => None,
        };
        grids.extend(finish(std::mem::take(&mut run), &page.lines));
        let members: Vec<&Line> = entry
            .members
            .iter()
            .map(|index| &page.lines[*index])
            .collect();
        match widen(&[], &members) {
            Some(bands) if is_row => run.push(entry, bands),
            _ => orphan = None,
        }
    }
    grids.extend(finish(run, &page.lines));
    page.restore_unused(&grids);
    let mut slots: Vec<Option<Line>> = page
        .lines
        .into_iter()
        .zip(page.dead)
        .map(|(line, dead)| (!dead).then_some(line))
        .collect();
    let tables = grids
        .iter()
        .map(|grid| build_table(grid, &mut slots))
        .collect();
    (tables, slots.into_iter().flatten().collect())
}

#[cfg(test)]
#[path = "aligned.test.rs"]
mod tests;
