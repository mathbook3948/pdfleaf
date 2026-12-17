use std::collections::HashMap;
use std::collections::HashSet;
use std::ops::Range;

use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::blocks::Leading;
use crate::layout::median;
use crate::layout::tables::Cell;
use crate::layout::tables::Panels;
use crate::layout::tables::Table;
use crate::list;
use crate::sentence::ends_sentence;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
const MAX_ROW_PITCH: f64 = 4.0;
const GAP_GROWTH: f64 = 1.5;
pub(super) const MAX_LINE_PITCH: f64 = 1.55;
const MIN_LINE_PITCH: f64 = 0.9;
const MAX_SIZE_RATIO: f64 = 1.08;
const SAME_EDGE: f64 = 0.1;
const TIGHT_PITCH: f64 = 0.15;
const CHANNEL: f64 = 1.0;
const MIN_ROWS: usize = 3;
const MIN_CHOICES: usize = 3;
const MIN_BARE_ROWS: usize = 2;
const MIN_BARE_COLUMNS: usize = 2;
const MAX_HEADER_WRAPS: usize = 3;
const MIN_GROW_ROWS: usize = 2;
const MAX_GROWN_ROWS: usize = 16;
const MAX_CLUSTER_GROUPS: usize = 6;
pub(super) const HEADER_GAP: f64 = 0.6;
const BAND_GAP: f64 = 0.4;
const HEADER_COVER: (usize, usize) = (1, 2);
const MAX_HEADER_NUMBERS: usize = 2;
const MIN_COLUMNS: usize = 2;
const MAX_WORDS_PER_CELL: f64 = 4.0;
const MIN_UNEVEN_ROWS: usize = 3;
const MIN_AIR_GAPS: usize = 2;
const BRIDGE_SCAN: usize = 16;
const MIN_BRIDGES: usize = 2;
const SPACE_SLACK: f64 = 0.25;
const WIDE_GAP: f64 = 2.0;
const MIN_FLOWS: usize = 2;
pub(super) const MIN_FLOW_WIDTH: f64 = 6.0;
const MIN_FLOW_WORDS: usize = 3;
const MIN_RUN_WORDS: usize = 2;
const WORDY_SHARE: (usize, usize) = (3, 4);
const MAX_GUTTERS: usize = 1;
const FIGURES_SHARE: (usize, usize) = (1, 2);
const BREAK_SHARE: (usize, usize) = (1, 3);
const LEVEL_SHARE: (usize, usize) = (1, 3);
const MARKER_SHARE: (usize, usize) = (1, 2);
const STOP_SHARE: (usize, usize) = (1, 2);
const MAX_PAGE_CHARS: usize = 4;
const PAGE_SHARE: (usize, usize) = (1, 2);
const SKIP_SHARE: (usize, usize) = (1, 2);
const ENTRY_SHARE: (usize, usize) = (1, 2);
const ORDER_SHARE: (usize, usize) = (4, 5);

#[derive(Clone, Copy, Debug)]
struct Band {
    x0: f64,
    x1: f64,
}

#[derive(Clone, Debug)]
struct Entry {
    group: usize,
    members: Vec<usize>,
    baseline: f64,
    size: f64,
    limit: f64,
    is_row: bool,
}

#[derive(Debug)]
struct Run<'a> {
    leading: &'a Leading,
    entries: Vec<Entry>,
    bands: Vec<Band>,
    settled: Vec<Band>,
    spans: HashMap<usize, usize>,
    groups: HashMap<usize, Range<usize>>,
    header: usize,
    rows: usize,
    last_row: usize,
    air_sum: f64,
    airs: usize,
    gaps: usize,
    scanned: std::cell::Cell<usize>,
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

pub(super) fn is_number(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let allowed = text.chars().all(|char| {
        char.is_ascii_digit() || "+-\u{2212}.,%$\u{20ac}\u{a3}\u{a5}\u{20a9} ".contains(char)
    });
    let marker = text
        .strip_suffix(['.', ')'])
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|char| char.is_ascii_digit()));
    digits > 0 && allowed && !marker
}

struct Grid<'a> {
    leading: &'a Leading,
    rows: usize,
    aligned: usize,
    cols: usize,
    set_apart: bool,
    header: usize,
    bands: Vec<Band>,
    groups: HashMap<usize, Range<usize>>,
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

impl<'a> Run<'a> {
    fn new(leading: &'a Leading) -> Self {
        Run {
            leading,
            entries: Vec::new(),
            bands: Vec::new(),
            settled: Vec::new(),
            spans: HashMap::new(),
            groups: HashMap::new(),
            header: 0,
            rows: 0,
            last_row: 0,
            air_sum: 0.0,
            airs: 0,
            gaps: 0,
            scanned: std::cell::Cell::new(0),
        }
    }

    fn push(&mut self, entry: Entry, bands: Vec<Band>) {
        work::add(bands.len() + 1);
        self.bands = bands;
        if entry.is_row {
            if let Some(last) = self.entries.last() {
                let pitch = last.baseline - entry.baseline;
                let size = last.size.max(entry.size);
                if pitch > last.limit * size {
                    self.gaps += 1;
                }
                if pitch > MAX_LINE_PITCH * size {
                    self.air_sum += pitch;
                    self.airs += 1;
                }
            }
            self.rows += 1;
            self.last_row = self.entries.len();
            self.settled.clone_from(&self.bands);
        }
        self.entries.push(entry);
    }

    fn joined_bands(&self, lines: &[Line], next: &[&Line]) -> Option<Vec<Band>> {
        let count = self.bands.len();
        let overlap = self.bands.windows(2).any(|pair| pair[1].x0 < pair[0].x1);
        if !overlap || self.entries.len() < 2 * self.scanned.get() {
            return None;
        }
        self.scanned.set(self.entries.len() + 1);
        let mut together = vec![false; count];
        let mut held: Vec<Vec<&Line>> = vec![Vec::new(); count];
        for entry in &self.entries {
            let mut last: Option<usize> = None;
            for index in &entry.members {
                work::add(1);
                if let Some(col) = band_of(&self.bands, &lines[*index]) {
                    if last.is_some_and(|last| last + 1 == col) {
                        together[col - 1] = true;
                    }
                    last = Some(col);
                    held[col].push(&lines[*index]);
                }
            }
        }
        for line in next {
            if let Some(col) = band_of(&self.bands, line) {
                held[col].push(line);
            }
        }
        let crossing: Vec<bool> = (0..count)
            .map(|col| {
                col > 0
                    && self.bands[col].x0 < self.bands[col - 1].x1
                    && !together[col - 1]
                    && wraps_across(&held[col - 1], &held[col])
            })
            .collect();
        let mut merged: Vec<Band> = Vec::with_capacity(count);
        for (col, band) in self.bands.iter().enumerate() {
            let overlaps = crossing[col];
            match merged.last_mut() {
                Some(last) if overlaps => {
                    last.x0 = last.x0.min(band.x0);
                    last.x1 = last.x1.max(band.x1);
                }
                _ => merged.push(*band),
            }
        }
        (merged.len() < count).then_some(merged)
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

    fn heads_every_column(&self, lines: &[Line]) -> bool {
        let Some(head) = self.entries.first().filter(|head| head.is_row) else {
            return false;
        };
        let mut cols: Vec<usize> = head
            .members
            .iter()
            .filter_map(|index| self.col_of(*index, lines))
            .collect();
        cols.dedup();
        let words: usize = head
            .members
            .iter()
            .map(|index| lines[*index].text.split_whitespace().count())
            .sum();
        cols.len() == self.settled.len() && words as f64 <= MAX_WORDS_PER_CELL * cols.len() as f64
    }

    fn runs_on_between_rows(&self, lines: &[Line]) -> bool {
        let edges = Edges::of(self, lines);
        let mut above: Vec<Option<&Line>> = vec![None; self.settled.len()];
        let mut continuing = vec![0usize; self.settled.len()];
        for entry in &self.entries {
            let mut here: Vec<Option<&Line>> = vec![None; self.settled.len()];
            for index in &entry.members {
                work::add(1);
                let Some(col) = self.col_of(*index, lines) else {
                    continue;
                };
                let line = &lines[*index];
                if here[col].is_none() {
                    let flows =
                        above[col].is_some_and(|last| runs_on(last, line, edges.reach[col]));
                    continuing[col] += usize::from(flows);
                }
                here[col] = Some(line);
            }
            for (col, line) in here.into_iter().enumerate() {
                if line.is_some() {
                    above[col] = line;
                }
            }
        }
        continuing.iter().any(|count| *count >= MIN_FLOWS)
    }

    fn col_of(&self, index: usize, lines: &[Line]) -> Option<usize> {
        match self.spans.get(&index) {
            Some(col) => Some(*col),
            None => band_of(&self.settled, &lines[index]),
        }
    }

    fn grid(&self, lines: &[Line]) -> Grid<'a> {
        let cols = self.settled.len();
        let edges = Edges::of(self, lines);
        let mut cells: Vec<Vec<Vec<usize>>> = Vec::with_capacity(self.rows);
        let mut finished = vec![f64::NEG_INFINITY; cols];
        let mut folded = 0;
        let mut direct: Vec<f64> = Vec::new();
        let mut inside: Vec<f64> = Vec::new();
        let mut row_pitch: Option<f64> = None;
        let mut aligned = 0;
        let mut header = None;
        for (at, entry) in self.entries.iter().enumerate() {
            if at == self.header {
                header = Some(cells.len());
            }
            let above = at.checked_sub(1).map(|above| &self.entries[above]);
            let pitch = above.map_or(f64::INFINITY, |above| above.baseline - entry.baseline);
            if entry.is_row {
                let continues = pitch <= entry.limit * entry.size
                    && cells.last().is_some_and(|cell| {
                        entry.members.iter().all(|index| {
                            self.col_of(*index, lines).is_some_and(|col| {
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
                    if let (Some(cell), Some(col)) = (cells.last_mut(), self.col_of(*index, lines))
                    {
                        cell[col].push(*index);
                    }
                }
                continue;
            }
            let Some(members) = entry
                .members
                .iter()
                .map(|index| self.col_of(*index, lines).map(|col| (*index, col)))
                .collect::<Option<Vec<_>>>()
            else {
                break;
            };
            let inner = at < self.last_row;
            let tight = !inner && {
                let typical = *row_pitch.get_or_insert_with(|| median(direct.iter().copied()));
                pitch < typical - TIGHT_PITCH * entry.size
            };
            let loose = at < self.header && pitch > entry.limit * entry.size;
            let wraps = !members.is_empty()
                && cells.last().is_some_and(|cell| {
                    members.iter().all(|(index, col)| match inner {
                        true => {
                            !loose && edges.wraps_inside(*col, &cell[*col], &lines[*index], lines)
                        }
                        false => {
                            wraps_after(finished[*col], &cell[*col], &lines[*index], lines, tight)
                        }
                    })
                });
            if let (true, Some(cell)) = (wraps, cells.last_mut()) {
                inside.push(pitch);
                for (index, col) in &members {
                    cell[*col].push(*index);
                }
            } else if let (true, [(index, col)]) = (inner, members.as_slice()) {
                fold(&mut finished, &cells, &mut folded, lines);
                let mut sparse = vec![Vec::new(); cols];
                sparse[*col].push(*index);
                cells.push(sparse);
            } else {
                break;
            }
        }
        let mut header = header.unwrap_or(cells.len());
        join_header_wraps(&mut cells, lines, cols, &mut header);
        let size = self.entries.first().map_or(1.0, |entry| entry.size);
        let set_apart = !inside.is_empty()
            && !direct.is_empty()
            && median(direct.iter().copied()) > median(inside.iter().copied()) + TIGHT_PITCH * size;
        Grid {
            leading: self.leading,
            rows: cells.len(),
            aligned,
            cols,
            set_apart,
            header,
            bands: self.settled.clone(),
            groups: self.groups.clone(),
            cells,
        }
    }
}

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

fn join_header_wraps(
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

struct Edges<'a> {
    leading: &'a Leading,
    reach: Vec<f64>,
}

impl<'a> Edges<'a> {
    fn of(run: &Run<'a>, lines: &[Line]) -> Self {
        let mut reach = vec![f64::NEG_INFINITY; run.settled.len()];
        for line in run.entries.iter().flat_map(|entry| &entry.members) {
            if run.spans.contains_key(line) {
                continue;
            }
            if let Some(col) = band_of(&run.settled, &lines[*line]) {
                reach[col] = reach[col].max(lines[*line].rect.x1);
            }
        }
        Edges {
            leading: run.leading,
            reach,
        }
    }

    fn flows(&self, col: usize, cell: &[usize], next: &Line, lines: &[Line]) -> bool {
        cell.last()
            .map(|index| &lines[*index])
            .is_some_and(|above| {
                above.baseline - next.baseline
                    <= self.leading.limit(above) * above.size.max(next.size)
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
    if next.mono.as_ref().is_some_and(|mono| mono.wraps) {
        return true;
    }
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

fn is_bare_enumeration(rows: &[&Vec<Vec<usize>>], counted: &[(u32, &str)]) -> bool {
    let filled = |row: &&Vec<Vec<usize>>| row.iter().filter(|cell| !cell.is_empty()).count();
    let width = rows.first().map_or(0, filled);
    if rows.len() < MIN_BARE_ROWS
        || width < MIN_BARE_COLUMNS
        || !rows.iter().all(|row| filled(row) == width)
    {
        return false;
    }
    let mut seen: HashSet<String> = HashSet::with_capacity(counted.len());
    counted.iter().zip(1..).all(|((value, rest), at)| {
        *value == at && rest.chars().any(char::is_alphabetic) && seen.insert(rest.to_lowercase())
    })
}

fn is_marker(text: &str) -> bool {
    let mut chars = text.chars();
    let single =
        matches!((chars.next(), chars.next()), (Some(only), None) if !only.is_alphanumeric());
    single || list::is_bare_marker(text)
}

fn starts_entry(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|char| char.is_uppercase() || char.is_numeric())
}

fn is_lettered(text: &str) -> bool {
    let (letters, marks) = text
        .chars()
        .filter(|char| !char.is_whitespace())
        .fold((0usize, 0usize), |(letters, marks), char| {
            (letters + usize::from(char.is_alphabetic()), marks + 1)
        });
    letters * WORDY_SHARE.1 >= marks * WORDY_SHARE.0
}

pub(super) fn is_wordy(text: &str) -> bool {
    text.split_whitespace().count() >= MIN_FLOW_WORDS && is_lettered(text)
}

fn is_worded(text: &str) -> bool {
    text.split_whitespace().count() >= MIN_RUN_WORDS && is_lettered(text)
}

fn is_hyphenated(text: &str) -> bool {
    let mut chars = text.chars().rev();
    chars.next() == Some('-') && chars.next().is_some_and(char::is_alphabetic)
}

/// Whether `below` carries on the sentence of `above`, one line pitch under it, within a block of
/// text that reaches no further right than `edge`.
pub(super) fn runs_on(above: &Line, below: &Line, edge: f64) -> bool {
    above.baseline - below.baseline <= MAX_LINE_PITCH * above.size.max(below.size)
        && (is_hyphenated(&above.text) || leads_on(above, below, edge))
}

fn leads_on(above: &Line, below: &Line, edge: f64) -> bool {
    is_worded(&above.text)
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

fn flow_of(
    column: &[&Line],
    cells: impl Iterator<Item = (usize, usize)>,
    leading: &Leading,
) -> Flow {
    work::add(column.len());
    let edge = column
        .iter()
        .map(|line| line.rect.x1)
        .fold(f64::NEG_INFINITY, f64::max);
    let widest = column
        .iter()
        .map(|line| line.rect.width())
        .fold(0.0, f64::max);
    let mut flow = Flow::default();
    for line in column {
        for char in line.text.chars().filter(|char| !char.is_whitespace()) {
            flow.marks += 1;
            flow.digits += usize::from(char.is_numeric());
        }
    }
    let mut previous: Option<&Line> = None;
    for (first, last) in cells {
        let (first, last) = (column[first], column[last]);
        if let Some(above) = previous {
            let pitch = above.baseline - first.baseline;
            if pitch > 0.0 && pitch <= leading.limit(above) * above.size.max(first.size) {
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

/// Whether `column`, lines one under the other from the top, flow into each other as the lines
/// of a column of prose do.
pub(super) fn is_prose_column(column: &[&Line], leading: &Leading) -> bool {
    flow_of(column, (0..column.len()).map(|at| (at, at)), leading).is_prose()
}

impl Grid<'_> {
    fn column_flow(&self, col: usize, lines: &[Line]) -> Flow {
        let mut column: Vec<&Line> = Vec::new();
        let mut cells: Vec<(usize, usize)> = Vec::new();
        for cell in self.cells.iter().map(|row| &row[col]) {
            if !cell.is_empty() {
                cells.push((column.len(), column.len() + cell.len() - 1));
                column.extend(cell.iter().map(|index| &lines[*index]));
            }
        }
        work::add(self.cells.len());
        flow_of(&column, cells.into_iter(), self.leading)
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

    fn is_choices(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        let mut rows = self.cells.iter().peekable();
        while let Some(row) = rows.peek() {
            match row.iter().filter(|cell| !cell.is_empty()).count() {
                1 if row
                    .iter()
                    .flatten()
                    .next()
                    .is_some_and(|index| list::Marker::parse(&lines[*index].text).is_none())
                    && rows.len() > 1 =>
                {
                    rows.next();
                }
                _ => break,
            }
        }
        let rows: Vec<&Vec<Vec<usize>>> = rows.collect();
        let mut counted: Vec<(u32, &str)> = Vec::new();
        let mut marked = false;
        for cell in rows
            .iter()
            .flat_map(|row| row.iter().filter(|cell| !cell.is_empty()))
        {
            let text = lines[cell[0]].text.as_str();
            match list::Marker::parse(text) {
                Some(marker) if !marker.is_bare() => marked = true,
                Some(_) => return false,
                None => match list::bare_number(text) {
                    Some(number) => counted.push(number),
                    None => return false,
                },
            }
        }
        if !counted.is_empty() {
            return !marked && is_bare_enumeration(&rows, &counted);
        }
        let mut live: Vec<(list::Lane, u32)> = Vec::new();
        let mut spent: Vec<list::Lane> = Vec::new();
        let mut count = 0_u32;
        for row in rows {
            for (at, cell) in row.iter().filter(|cell| !cell.is_empty()).enumerate() {
                let lanes: Vec<(list::Lane, u32)> = match list::Marker::parse(&lines[cell[0]].text)
                {
                    Some(marker) if !marker.is_bare() => marker.lanes().collect(),
                    _ => return false,
                };
                if count == 0 {
                    live = lanes;
                } else {
                    let next = count;
                    let kept: Vec<(list::Lane, u32)> = live
                        .iter()
                        .copied()
                        .filter(|&(lane, first)| {
                            first
                                .checked_add(next)
                                .is_some_and(|value| lanes.contains(&(lane, value)))
                        })
                        .collect();
                    if !kept.is_empty() {
                        live = kept;
                    } else if at == 0 && count as usize >= MIN_CHOICES {
                        spent.extend(live.iter().map(|&(lane, _)| lane));
                        live = lanes
                            .into_iter()
                            .filter(|(lane, _)| !spent.contains(lane))
                            .collect();
                        count = 0;
                    } else {
                        return false;
                    }
                }
                if live.is_empty() {
                    return false;
                }
                count += 1;
            }
        }
        count as usize >= MIN_CHOICES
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

fn entry_of(
    ordinal: usize,
    group: Vec<usize>,
    lines: &[Line],
    leading: &Leading,
    is_row: bool,
) -> Entry {
    let size = group
        .iter()
        .map(|index| lines[*index].size)
        .fold(1.0, f64::max);
    Entry {
        group: ordinal,
        baseline: lines[group[0]].baseline,
        limit: leading.limit(&lines[group[0]]),
        members: group,
        size,
        is_row,
    }
}

fn wraps_across(left: &[&Line], right: &[&Line]) -> bool {
    work::add(left.len() + right.len());
    let mut column: Vec<(&Line, bool)> = Vec::with_capacity(left.len() + right.len());
    let (mut a, mut b) = (0, 0);
    while a < left.len() || b < right.len() {
        let from_right = match (left.get(a), right.get(b)) {
            (Some(l), Some(r)) => r.baseline > l.baseline,
            (None, _) => true,
            _ => false,
        };
        if from_right {
            column.push((right[b], true));
            b += 1;
        } else {
            column.push((left[a], false));
            a += 1;
        }
    }
    let lines: Vec<&Line> = column.iter().map(|(line, _)| *line).collect();
    let marks = mark_entries(&[lines]);
    let mut head: Option<usize> = None;
    for (at, mark) in marks[0].iter().enumerate() {
        let (line, side) = column[at];
        let orphan = at == 0 && mark.rank > 0 && reference_kind(&line.text) == Reference::Only;
        if orphan && column.iter().any(|(_, other)| *other != side) {
            return true;
        }
        if mark.starts {
            head = Some(at);
            continue;
        }
        let same_row = at > 0
            && (column[at - 1].0.baseline - line.baseline).abs() <= SAME_BASELINE * line.size;
        if !same_row && head.is_some_and(|head| column[head].1 != side) {
            return true;
        }
    }
    false
}

fn row_limit(run: &Run, size: f64) -> f64 {
    let air = match run.airs {
        0 => MAX_ROW_PITCH * size,
        airs => (GAP_GROWTH * run.air_sum / airs as f64).min(MAX_ROW_PITCH * size),
    };
    air.max(run.entries.last().map_or(MAX_LINE_PITCH, |last| last.limit) * size)
}

fn continues(run: &Run, entry: &Entry, lines: &[Line]) -> Option<Vec<Band>> {
    work::add(1);
    let last = run.entries.last()?;
    let size = last.size.max(entry.size);
    let pitch = last.baseline - entry.baseline;
    let ratio = last.size.max(entry.size) / last.size.min(entry.size).max(0.01);
    let limit = match entry.is_row {
        false => entry.limit * size,
        true => row_limit(run, size),
    };
    if pitch < MIN_LINE_PITCH * size || pitch > limit || (!entry.is_row && ratio > MAX_SIZE_RATIO) {
        return None;
    }
    let members: Vec<&Line> = entry.members.iter().map(|index| &lines[*index]).collect();
    let bands = widen(&run.bands, &members).or_else(|| {
        let joined = run.joined_bands(lines, &members)?;
        widen(&joined, &members)
    })?;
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

fn header_rows(grid: &Grid) -> usize {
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

fn build_table(grid: &Grid, lines: &mut [Option<Line>]) -> Table {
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

fn page_number(text: &str) -> Option<(bool, u32)> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_PAGE_CHARS {
        return None;
    }
    if text.chars().all(|char| char.is_ascii_digit()) {
        return text.parse().ok().map(|value| (false, value));
    }
    list::roman_value(text).map(|value| (true, value))
}

impl Grid<'_> {
    fn reads_as_contents(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        if self.cols < MIN_COLUMNS {
            return false;
        }
        let last = self.cols - 1;
        let mut pages: Vec<(bool, u32)> = Vec::new();
        for row in &self.cells {
            for index in &row[last] {
                match page_number(&lines[*index].text) {
                    Some(page) => pages.push(page),
                    None => return false,
                }
            }
        }
        let titled = self.cells.iter().all(|row| {
            row[..last]
                .iter()
                .flatten()
                .any(|index| lines[*index].text.chars().any(char::is_alphabetic))
        });
        let runs_back = pages
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[1].1 < pair[0].1);
        let steps = pages
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0)
            .count();
        let skips = pages
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0 && pair[1].1 > pair[0].1 + 1)
            .count();
        titled
            && pages.len() >= MIN_ROWS
            && pages.len() * PAGE_SHARE.1 >= self.cells.len() * PAGE_SHARE.0
            && !runs_back
            && skips * SKIP_SHARE.1 >= steps * SKIP_SHARE.0
    }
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

fn is_closed(text: &str) -> bool {
    text.trim_end().ends_with(':')
        || text.split_whitespace().next_back().is_some_and(|last| {
            is_reference(last) && !last.ends_with([',', '-', '\u{2013}', '\u{2014}'])
        })
}

#[derive(Clone, Copy, PartialEq)]
enum Reference {
    Entry,
    Only,
    Other,
}

fn reference_kind(text: &str) -> Reference {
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

impl Grid<'_> {
    fn is_kept(&self, lines: &[Line]) -> bool {
        self.is_table(lines) || self.reads_as_index(lines)
    }

    fn has_header_row(&self, lines: &[Line]) -> bool {
        self.cells.first().is_some_and(|row| {
            row.iter().all(|cell| {
                !cell.is_empty()
                    && cell
                        .iter()
                        .all(|index| reference_kind(&lines[*index].text) == Reference::Other)
            })
        })
    }

    fn items(&self, lines: &[Line]) -> Vec<Vec<Item>> {
        let columns: Vec<Vec<&Line>> = (0..self.cols)
            .map(|col| {
                let mut column: Vec<&Line> = self
                    .cells
                    .iter()
                    .flat_map(|row| &row[col])
                    .map(|index| &lines[*index])
                    .collect();
                work::add(column.len());
                column.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
                column
            })
            .collect();
        let marks = mark_entries(&columns);
        columns
            .iter()
            .zip(&marks)
            .map(|(column, marks)| {
                let mut heads: Vec<(usize, Option<char>, String)> = Vec::new();
                for (line, mark) in column.iter().zip(marks) {
                    match (mark.starts, heads.last_mut()) {
                        (false, Some((_, _, text))) => {
                            text.push(' ');
                            text.push_str(&line.text);
                        }
                        _ => heads.push((
                            mark.rank,
                            line.text.chars().find(|char| char.is_alphabetic()),
                            line.text.clone(),
                        )),
                    }
                }
                heads
                    .into_iter()
                    .map(|(rank, initial, text)| Item {
                        rank,
                        initial,
                        kind: reference_kind(&text),
                    })
                    .collect()
            })
            .collect()
    }

    fn reads_as_index(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        if self.cols < MIN_COLUMNS {
            return false;
        }
        let columns = self.items(lines);
        let flush = columns
            .iter()
            .all(|column| column.first().is_some_and(|item| item.rank == 0));
        if flush && self.has_header_row(lines) {
            return false;
        }
        let letters: Vec<char> = columns
            .iter()
            .flatten()
            .filter(|item| item.rank == 0 && item.kind == Reference::Entry)
            .filter_map(|item| item.initial)
            .flat_map(char::to_lowercase)
            .collect();
        work::add(letters.len());
        let pairs = letters.len().saturating_sub(1);
        let rising = letters.windows(2).filter(|pair| pair[0] <= pair[1]).count();
        rising * ORDER_SHARE.1 >= pairs * ORDER_SHARE.0
            && columns.iter().all(|column| {
                let entries = column.iter().filter(|item| item.kind == Reference::Entry);
                let others = column
                    .iter()
                    .filter(|item| item.rank == 0 && item.kind == Reference::Other);
                let (entries, others) = (entries.count(), others.count());
                entries >= MIN_ROWS && entries * ENTRY_SHARE.1 >= (entries + others) * ENTRY_SHARE.0
            })
    }
}

struct Item {
    rank: usize,
    initial: Option<char>,
    kind: Reference,
}

#[derive(Clone, Copy)]
enum Reading {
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

fn take_columns(grid: &Grid, slots: &mut [Option<Line>]) -> Vec<Vec<Line>> {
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

fn read_as_columns(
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

struct Mark {
    starts: bool,
    rank: usize,
}

fn mark_entries(columns: &[Vec<&Line>]) -> Vec<Vec<Mark>> {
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

fn read_as_lines(grid: &Grid, slots: &mut [Option<Line>]) -> Vec<Line> {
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

impl<'a> Run<'a> {
    fn header_rows(&self, lines: &[Line]) -> usize {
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

    fn below(&self, lead: usize, lines: &[Line]) -> Option<Run<'a>> {
        let mut body = Run::new(self.leading);
        body.spans.clone_from(&self.spans);
        body.groups.clone_from(&self.groups);
        for entry in &self.entries[lead..] {
            let members: Vec<&Line> = entry.members.iter().map(|index| &lines[*index]).collect();
            let bands = widen(&body.bands, &members)?;
            body.push(entry.clone(), bands);
        }
        body.entries.first().filter(|first| first.is_row)?;
        Some(body)
    }
}

fn finish<'a>(
    run: Run<'a>,
    page: &mut Page,
    groups: &[Vec<usize>],
    floor: &mut usize,
) -> Option<Grid<'a>> {
    if run.entries.is_empty() {
        return None;
    }
    let lead = run.header_rows(&page.lines);
    if lead > 0
        && let Some(mut body) = run.below(lead, &page.lines)
    {
        body.consolidate(&page.lines);
        let end = body.entries.last().map_or(0, |entry| entry.group + 1);
        let mark = (page.lines.len(), page.swaps.len());
        if grow_upward(page, &mut body, groups, *floor, MAX_GROWN_ROWS) {
            let grown = body.grid(&page.lines);
            if grown.is_kept(&page.lines) {
                *floor = end;
                return Some(grown);
            }
        }
        page.rewind(mark);
    }
    finish_run(run, page, groups, floor)
}

fn finish_run<'a>(
    mut run: Run<'a>,
    page: &mut Page,
    groups: &[Vec<usize>],
    floor: &mut usize,
) -> Option<Grid<'a>> {
    run.consolidate(&page.lines);
    let grid = run.grid(&page.lines);
    if grid.is_choices(&page.lines) {
        return None;
    }
    let table = grid.is_kept(&page.lines);
    if !table && run.rows < MIN_GROW_ROWS {
        return None;
    }
    let end = run.entries.last().map_or(0, |entry| entry.group + 1);
    let limit = if table { MAX_GROWN_ROWS } else { 1 };
    let above = grow_upward(page, &mut run, groups, *floor, limit);
    if above {
        let grown = run.grid(&page.lines);
        if grown.is_kept(&page.lines)
            && (table || (grid.aligned < MIN_ROWS && run.heads_every_column(&page.lines)))
        {
            *floor = end;
            return Some(grown);
        }
    }
    if table {
        *floor = end;
    }
    table.then_some(grid)
}

struct Piece {
    lines: Vec<Line>,
    cols: Vec<usize>,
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

fn settle_strays(members: &[(Line, Option<usize>)], bands: &[Band]) -> Option<Vec<(Line, usize)>> {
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

fn is_spread(piece: &Piece, bands: &[Band], stacked: bool) -> bool {
    let reach: Vec<usize> = piece
        .lines
        .iter()
        .map(|line| hits(bands, line.rect.x0, line.rect.x1).len())
        .collect();
    reaches_across(piece, &reach, bands.len(), stacked)
}

fn reaches_across(piece: &Piece, reach: &[usize], bands: usize, stacked: bool) -> bool {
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

struct Below {
    col: usize,
    line: Line,
}

fn number_count(text: &str) -> usize {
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

fn run_reach(piece: &Piece, bands: &[Band], below: &[Below], over: &[&Line]) -> Vec<usize> {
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

fn grow_upward(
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

    fn rewind(&mut self, (lines, swaps): (usize, usize)) {
        for (_, old) in self.swaps.drain(swaps..) {
            for index in old {
                self.dead[index] = false;
            }
        }
        self.lines.truncate(lines);
        self.dead.truncate(lines);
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

fn figure_bands(run: &Run, lines: &[Line]) -> Vec<bool> {
    let mut counts = vec![(0usize, 0usize); run.bands.len()];
    let recent = run.entries.iter().rev().take(BRIDGE_SCAN);
    for index in recent.flat_map(|entry| &entry.members) {
        work::add(1);
        if let Some(band) = band_of(&run.bands, &lines[*index]) {
            match number_count(&lines[*index].text) > 0 {
                true => counts[band].0 += 1,
                false => counts[band].1 += 1,
            }
        }
    }
    counts
        .into_iter()
        .map(|(figures, others)| figures > others)
        .collect()
}

fn fits_figures(run: &Run, trial: &Entry, lines: &[Line]) -> bool {
    let figures = figure_bands(run, lines);
    let mut landed = trial
        .members
        .iter()
        .map(|index| &lines[*index])
        .filter(|line| hits(&run.bands, line.rect.x0, line.rect.x1).any(|band| figures[band]))
        .peekable();
    if landed.peek().is_none() {
        return true;
    }
    let (mut numbers, mut wordy) = (0usize, false);
    for line in landed {
        let figure = number_count(&line.text) > 0;
        numbers += usize::from(figure);
        wordy |= !figure && line.text.split_whitespace().nth(1).is_some();
    }
    numbers > 0 && !wordy
}

fn mend(page: &mut Page, run: &Run, entry: &Entry) -> Option<(Entry, Vec<Band>)> {
    let fixed = repaired(run, entry, &page.lines)?;
    let start = page.lines.len();
    let trial = page.put(entry, fixed);
    match continues(run, &trial, &page.lines).filter(|_| fits_figures(run, &trial, &page.lines)) {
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

fn fused_gaps(run: &Run, entry: &Entry, lines: &[Line]) -> Vec<(f64, f64)> {
    let mut gaps = Vec::new();
    for pair in entry.members.windows(2) {
        let (left, right) = (&lines[pair[0]], &lines[pair[1]]);
        let (a, b) = (band_of(&run.bands, left), band_of(&run.bands, right));
        if a.is_some() && a == b {
            gaps.push((left.rect.x1, right.rect.x0));
        }
    }
    gaps
}

fn cut_at_gaps(line: &Line, gaps: &[(f64, f64)]) -> Option<Vec<Line>> {
    let covering: Vec<&(f64, f64)> = gaps
        .iter()
        .filter(|(from, to)| line.rect.x0 <= *from && line.rect.x1 >= *to)
        .collect();
    if covering.is_empty() {
        return Some(vec![line.clone()]);
    }
    let spans = line.word_spans()?;
    let slack = SPACE_SLACK * line.size;
    let mut cuts = Vec::with_capacity(covering.len());
    for (_, to) in covering {
        let word = (1..spans.len()).find(|word| (spans[*word].1 - to).abs() <= slack)?;
        cuts.push(word);
    }
    cuts.sort_unstable();
    cuts.dedup();
    Some(line.split_at_words(&spans, &cuts))
}

fn reopen<'a>(page: &mut Page, run: &Run<'a>, entry: &Entry) -> Option<Run<'a>> {
    let gaps = fused_gaps(run, entry, &page.lines);
    if gaps.is_empty() {
        return None;
    }
    let mut cut: Vec<Option<Vec<Line>>> = Vec::with_capacity(run.entries.len());
    for earlier in &run.entries {
        work::add(earlier.members.len());
        let mut pieces: Vec<Line> = Vec::with_capacity(earlier.members.len());
        for index in &earlier.members {
            pieces.extend(cut_at_gaps(&page.lines[*index], &gaps)?);
        }
        let changed = pieces.len() != earlier.members.len();
        cut.push(changed.then_some(pieces));
    }
    let start = page.lines.len();
    let mut entries: Vec<Entry> = Vec::with_capacity(run.entries.len());
    let mut swaps: Vec<(usize, Vec<usize>)> = Vec::new();
    for (at, (earlier, pieces)) in run.entries.iter().zip(cut).enumerate() {
        match pieces {
            Some(pieces) => {
                let made = page.put(earlier, pieces);
                swaps.push((at, made.members.clone()));
                entries.push(made);
            }
            None => entries.push(earlier.clone()),
        }
    }
    let first = entries.first()?;
    let members: Vec<&Line> = first
        .members
        .iter()
        .map(|index| &page.lines[*index])
        .collect();
    let mut rebuilt = Run::new(run.leading);
    let opened = match widen(&[], &members) {
        Some(bands) if first.is_row => {
            rebuilt.push(first.clone(), bands);
            true
        }
        _ => false,
    };
    let kept = opened
        && entries
            .iter()
            .skip(1)
            .chain(std::iter::once(entry))
            .all(|next| match continues(&rebuilt, next, &page.lines) {
                Some(bands) => {
                    rebuilt.push(next.clone(), bands);
                    true
                }
                None => false,
            });
    if !kept {
        page.lines.truncate(start);
        return None;
    }
    for (at, made) in swaps {
        page.replace(&run.entries[at], made);
    }
    Some(rebuilt)
}

fn rebuilt<'a>(orphan: Entry, run: &Run<'a>, lines: &[Line]) -> Option<Run<'a>> {
    let members: Vec<&Line> = orphan.members.iter().map(|index| &lines[*index]).collect();
    let mut rebuilt = Run::new(run.leading);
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
pub(crate) fn detect(lines: Vec<Line>, leading: &Leading) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    let groups = row_groups(&lines);
    let mut page = Page {
        dead: vec![false; lines.len()],
        lines,
        swaps: Vec::new(),
    };
    let mut grids: Vec<Grid> = Vec::new();
    let mut run = Run::new(leading);
    let mut orphan: Option<Entry> = None;
    let mut floor = 0;
    for (ordinal, group) in groups.iter().enumerate() {
        let is_row = group.len() >= 2;
        let mut entry = entry_of(ordinal, group.clone(), &page.lines, leading, is_row);
        let mut bands = continues(&run, &entry, &page.lines);
        if bands.is_none()
            && let Some(reopened) = reopen(&mut page, &run, &entry)
        {
            run = reopened;
            continue;
        }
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
        grids.extend(finish(
            std::mem::replace(&mut run, Run::new(leading)),
            &mut page,
            &groups,
            &mut floor,
        ));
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
    grids.extend(finish(run, &mut page, &groups, &mut floor));
    page.restore_unused(&grids);
    let kinds: Vec<Reading> = grids
        .iter()
        .map(|grid| match grid.reads_as_contents(&page.lines) {
            true => Reading::Contents,
            false if grid.reads_as_index(&page.lines) => Reading::Index,
            false => Reading::Table,
        })
        .collect();
    let mut slots: Vec<Option<Line>> = page
        .lines
        .into_iter()
        .zip(page.dead)
        .map(|(line, dead)| (!dead).then_some(line))
        .collect();
    let mut tables = Vec::new();
    let mut indexes = Vec::new();
    let mut read = Vec::new();
    for (grid, kind) in grids.iter().zip(&kinds) {
        match kind {
            Reading::Contents => read.extend(read_as_lines(grid, &mut slots)),
            Reading::Table => tables.push(build_table(grid, &mut slots)),
            Reading::Index => {}
        }
    }
    let held: Vec<Vec<Vec<Line>>> = grids
        .iter()
        .zip(&kinds)
        .filter(|(_, kind)| matches!(kind, Reading::Index))
        .map(|(grid, _)| take_columns(grid, &mut slots))
        .collect();
    if !held.is_empty() {
        let mut order: Vec<(f64, usize)> = slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.as_ref().map(|line| (line.baseline, index)))
            .collect();
        work::add_product(
            order.len(),
            (usize::BITS - order.len().leading_zeros()) as usize + 1,
        );
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for columns in held {
            indexes.extend(read_as_columns(columns, &mut slots, &order));
        }
    }
    read.extend(slots.into_iter().flatten());
    (tables, indexes, read)
}

#[cfg(test)]
#[path = "aligned.test.rs"]
mod tests;
