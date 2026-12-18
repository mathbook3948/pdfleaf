use std::collections::HashMap;
use std::ops::Range;

use self::classify::leads_on;
use self::header::build_table;
use self::header::grow_upward;
use self::header::join_header_wraps;
use self::header::number_count;
use self::reading::Reading;
use self::reading::Reference;
use self::reading::mark_entries;
use self::reading::read_as_columns;
use self::reading::read_as_lines;
use self::reading::reference_kind;
use self::reading::take_columns;
use self::sheet::split_columns;
use crate::layout::Line;
use crate::layout::blocks::Leading;
use crate::layout::median;
use crate::layout::tables::Panels;
use crate::layout::tables::Table;
use crate::work;

pub(super) use self::classify::is_number;
pub(super) use self::classify::is_prose_column;
pub(super) use self::classify::is_wordy;
pub(super) use self::classify::runs_on;

mod classify;
mod header;
mod reading;
mod sheet;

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
const MIN_GROW_ROWS: usize = 2;
const MAX_GROWN_ROWS: usize = 16;
pub(super) const HEADER_GAP: f64 = 0.6;
const MIN_COLUMNS: usize = 2;
const MAX_WORDS_PER_CELL: f64 = 4.0;
const MIN_AIR_GAPS: usize = 2;
const BRIDGE_SCAN: usize = 16;
const MIN_BRIDGES: usize = 2;
const SPACE_SLACK: f64 = 0.25;
const WIDE_GAP: f64 = 2.0;
const MIN_FLOWS: usize = 2;
pub(super) const MIN_FLOW_WIDTH: f64 = 6.0;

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
            _ => {
                let at = starting_band(&bands, crossed, line).filter(|_| lines.len() == 1)?;
                let band = &mut bands[at];
                band.x1 = band.x1.max(x1);
                at
            }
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

fn starting_band(bands: &[Band], crossed: Range<usize>, line: &Line) -> Option<usize> {
    let [left, right] = [crossed.start, crossed.end.checked_sub(1)?];
    (right == left + 1
        && bands[left].x1 > bands[right].x0
        && (line.rect.x0 - bands[right].x0).abs() <= SAME_EDGE * line.size)
        .then_some(right)
}

fn band_of(bands: &[Band], line: &Line) -> Option<usize> {
    let center = (line.rect.x0 + line.rect.x1) / 2.0;
    let around = bands_around(bands, center);
    if let Some(at) = starting_band(bands, around.clone(), line)
        .filter(|at| holds(&bands[*at - 1], center) && holds(&bands[*at], center))
    {
        return Some(at);
    }
    around
        .filter(|index| holds(&bands[*index], center))
        .min_by(|a, b| {
            (center - bands[*a].center())
                .abs()
                .total_cmp(&(center - bands[*b].center()).abs())
        })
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

impl<'a> Run<'a> {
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

fn fits_figures(run: &Run, trial: &Entry, lines: &[Line]) -> Option<bool> {
    let figures = figure_bands(run, lines);
    let mut landed = trial
        .members
        .iter()
        .map(|index| &lines[*index])
        .filter(|line| hits(&run.bands, line.rect.x0, line.rect.x1).any(|band| figures[band]))
        .peekable();
    landed.peek()?;
    let (mut numbers, mut wordy) = (0usize, false);
    for line in landed {
        let figure = number_count(&line.text) > 0;
        numbers += usize::from(figure);
        wordy |= !figure && line.text.split_whitespace().nth(1).is_some();
    }
    Some(numbers > 0 && !wordy)
}

fn wraps_to_start(run: &Run, entry: &Entry, next: Option<&Vec<usize>>, lines: &[Line]) -> bool {
    let ([only], Some([below])) = (entry.members.as_slice(), next.map(Vec::as_slice)) else {
        return false;
    };
    let (line, below) = (&lines[*only], &lines[*below]);
    (below.rect.x0 - line.rect.x0).abs() <= SAME_EDGE * line.size
        && line.baseline - below.baseline <= run.leading.limit(line) * line.size.max(below.size)
        && leads_on(line, below, line.rect.x1.max(below.rect.x1))
        && {
            let mut pieces = Vec::new();
            split_across(below, &run.bands, &mut pieces);
            pieces.len() == 1
        }
}

fn mend(
    page: &mut Page,
    run: &Run,
    entry: &Entry,
    next: Option<&Vec<usize>>,
) -> Option<(Entry, Vec<Band>)> {
    let fixed = repaired(run, entry, &page.lines)?;
    let start = page.lines.len();
    let trial = page.put(entry, fixed);
    let fits = |trial: &Entry, lines: &[Line]| match fits_figures(run, trial, lines) {
        Some(fits) => fits,
        None => !wraps_to_start(run, entry, next, lines),
    };
    match continues(run, &trial, &page.lines).filter(|_| fits(&trial, &page.lines)) {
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
    recut(page, run, cut, Some(entry))
}

fn recut<'a>(
    page: &mut Page,
    run: &Run<'a>,
    cut: Vec<Option<Vec<Line>>>,
    last: Option<&Entry>,
) -> Option<Run<'a>> {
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
        && entries.iter().skip(1).chain(last).all(|next| {
            match continues(&rebuilt, next, &page.lines) {
                Some(bands) => {
                    rebuilt.push(next.clone(), bands);
                    true
                }
                None => false,
            }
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
            && let Some((fixed, fixed_bands)) =
                mend(&mut page, &run, &entry, groups.get(ordinal + 1))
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
        let ended = std::mem::replace(&mut run, Run::new(leading));
        let ended = split_columns(&mut page, &ended, &groups).unwrap_or(ended);
        grids.extend(finish(ended, &mut page, &groups, &mut floor));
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
    let run = split_columns(&mut page, &run, &groups).unwrap_or(run);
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
#[path = "mod.test.rs"]
mod tests;
