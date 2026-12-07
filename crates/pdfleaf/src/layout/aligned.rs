use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::tables::Cell;
use crate::layout::tables::Table;

const SAME_BASELINE: f64 = 0.4;
const MAX_ROW_PITCH: f64 = 2.5;
const MAX_LINE_PITCH: f64 = 1.55;
const MAX_SIZE_RATIO: f64 = 1.08;
const CHANNEL: f64 = 1.0;
const FULL_CELL: f64 = 0.25;
const MIN_ROWS: usize = 3;
const MIN_COLUMNS: usize = 2;
const MAX_WORDS_PER_CELL: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
struct Band {
    x0: f64,
    x1: f64,
}

#[derive(Debug)]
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
}

fn widen(bands: &[Band], lines: &[&Line]) -> Option<Vec<Band>> {
    let mut bands = bands.to_vec();
    let mut last: Option<usize> = None;
    for line in lines {
        let gap = CHANNEL * line.size;
        let (x0, x1) = (line.rect.x0, line.rect.x1);
        let near: Vec<usize> = bands
            .iter()
            .enumerate()
            .filter(|(_, band)| x1 > band.x0 - gap && x0 < band.x1 + gap)
            .map(|(index, _)| index)
            .collect();
        let slot = match near.as_slice() {
            [] => {
                let at = bands.partition_point(|band| band.x1 <= x0);
                bands.insert(at, Band { x0, x1 });
                at
            }
            [index] => {
                bands[*index].x0 = bands[*index].x0.min(x0);
                bands[*index].x1 = bands[*index].x1.max(x1);
                *index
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

fn band_of(bands: &[Band], line: &Line) -> Option<usize> {
    let center = (line.rect.x0 + line.rect.x1) / 2.0;
    bands
        .iter()
        .position(|band| center >= band.x0 && center <= band.x1)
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
    cols: usize,
    cells: Vec<Vec<Vec<usize>>>,
}

impl Run {
    fn push(&mut self, entry: Entry, bands: Vec<Band>) {
        self.bands = bands;
        if entry.is_row {
            self.rows += 1;
            self.last_row = self.entries.len();
            self.settled.clone_from(&self.bands);
        }
        self.entries.push(entry);
    }

    fn grid(&self, lines: &[Line]) -> Grid {
        let cols = self.settled.len();
        let mut cells: Vec<Vec<Vec<usize>>> = Vec::with_capacity(self.rows);
        for entry in &self.entries[..=self.last_row] {
            if entry.is_row {
                cells.push(vec![Vec::new(); cols]);
            }
            for index in &entry.members {
                if let (Some(row), Some(col)) =
                    (cells.last_mut(), band_of(&self.settled, &lines[*index]))
                {
                    row[col].push(*index);
                }
            }
        }
        if let Some(last) = cells.last_mut() {
            self.wrap_last_row(last, lines);
        }
        Grid {
            rows: self.rows,
            cols,
            cells,
        }
    }

    fn wrap_last_row(&self, last: &mut [Vec<usize>], lines: &[Line]) {
        for entry in &self.entries[self.last_row + 1..] {
            let [index] = entry.members.as_slice() else {
                return;
            };
            let Some(col) = band_of(&self.settled, &lines[*index]) else {
                return;
            };
            let Some(above) = last[col].last().map(|above| &lines[*above]) else {
                return;
            };
            if above.rect.x1 < self.settled[col].x1 - FULL_CELL * above.size {
                return;
            }
            last[col].push(*index);
        }
    }
}

impl Grid {
    fn is_table(&self, lines: &[Line]) -> bool {
        if self.rows < MIN_ROWS || self.cols < MIN_COLUMNS {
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
    let last = run.entries.last()?;
    let size = last.size.max(entry.size);
    let pitch = last.baseline - entry.baseline;
    let ratio = last.size.max(entry.size) / last.size.min(entry.size).max(0.01);
    let limit = if entry.is_row {
        MAX_ROW_PITCH
    } else {
        MAX_LINE_PITCH
    };
    if pitch <= 0.0 || pitch > limit * size || (!entry.is_row && ratio > MAX_SIZE_RATIO) {
        return None;
    }
    let members: Vec<&Line> = entry.members.iter().map(|index| &lines[*index]).collect();
    let bands = widen(&run.bands, &members)?;
    if entry.is_row {
        return Some(bands);
    }
    let line = members[0];
    let column = band_of(&bands, line)?;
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

fn finish(run: &Run, lines: &[Line]) -> Option<Grid> {
    if run.entries.is_empty() {
        return None;
    }
    let grid = run.grid(lines);
    grid.is_table(lines).then_some(grid)
}

/// Finds tables drawn without rulings from lines of text that sit apart on one baseline.
///
/// Returns the tables and the lines that belong to none of them, in their original order.
pub(crate) fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Line>) {
    let groups = row_groups(&lines);
    let mut grids: Vec<Grid> = Vec::new();
    let mut run = Run::default();
    for group in groups {
        let is_row = group.len() >= 2;
        let entry = entry_of(group, &lines, is_row);
        if let Some(bands) = continues(&run, &entry, &lines) {
            run.push(entry, bands);
            continue;
        }
        grids.extend(finish(&run, &lines));
        run = Run::default();
        if is_row
            && let Some(bands) = widen(
                &[],
                &entry
                    .members
                    .iter()
                    .map(|index| &lines[*index])
                    .collect::<Vec<_>>(),
            )
        {
            run.push(entry, bands);
        }
    }
    grids.extend(finish(&run, &lines));
    let mut slots: Vec<Option<Line>> = lines.into_iter().map(Some).collect();
    let tables = grids
        .iter()
        .map(|grid| build_table(grid, &mut slots))
        .collect();
    (tables, slots.into_iter().flatten().collect())
}

#[cfg(test)]
#[path = "aligned.test.rs"]
mod tests;
