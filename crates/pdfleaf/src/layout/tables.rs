use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::join_lines;
use crate::layout::lines;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;

const TOLERANCE: f64 = 2.0;
const MIN_LINE_LENGTH: f64 = 2.0;
const PRESENT_SHARE: f64 = 0.5;
const MIN_ROWS: usize = 2;
const MIN_COLUMNS: usize = 2;
const MIN_TEXT_CELLS: usize = 2;
const MAX_CELL_LINES: usize = 12;
const MAX_GRID_CELLS: usize = 10_000;

/// One cell of a table: the grid cell at `row` and `col`, extended over the cells it spans.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cell {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) row_span: usize,
    pub(crate) col_span: usize,
    pub(crate) lines: Vec<Line>,
}

/// A table found from the rulings of a page, with its cells in row-major order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Table {
    pub(crate) rect: Rect,
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) cells: Vec<Cell>,
}

impl Table {
    /// The text of each grid cell, row by row, with the cells a spanning cell covers empty.
    pub(crate) fn rows(&self) -> Vec<Vec<String>> {
        let mut grid = vec![vec![String::new(); self.cols]; self.rows];
        for cell in &self.cells {
            grid[cell.row][cell.col] = join_lines(&cell.lines);
        }
        grid
    }
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    at: f64,
    from: f64,
    to: f64,
}

fn joined(rulings: &[Ruling], orientation: Orientation) -> Vec<Segment> {
    let mut segments: Vec<Segment> = rulings
        .iter()
        .filter(|ruling| ruling.orientation == orientation)
        .map(|ruling| Segment {
            at: ruling.at,
            from: ruling.from,
            to: ruling.to,
        })
        .filter(|segment| segment.to - segment.from >= MIN_LINE_LENGTH)
        .collect();
    segments.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out = Vec::new();
    let mut index = 0;
    while index < segments.len() {
        let base = segments[index].at;
        let mut end = index;
        while end < segments.len() && segments[end].at - base <= TOLERANCE {
            end += 1;
        }
        let group = &mut segments[index..end];
        group.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut current = group[0];
        for segment in &group[1..] {
            if segment.from <= current.to + TOLERANCE {
                current.to = current.to.max(segment.to);
            } else {
                out.push(current);
                current = *segment;
            }
        }
        out.push(current);
        index = end;
    }
    out
}

struct Sets {
    parent: Vec<usize>,
}

impl Sets {
    fn new(len: usize) -> Sets {
        Sets {
            parent: (0..len).collect(),
        }
    }

    fn find(&mut self, mut item: usize) -> usize {
        while self.parent[item] != item {
            self.parent[item] = self.parent[self.parent[item]];
            item = self.parent[item];
        }
        item
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        self.parent[a.max(b)] = a.min(b);
        true
    }
}

fn components(horizontals: &[Segment], verticals: &[Segment]) -> Vec<(Vec<Segment>, Vec<Segment>)> {
    let mut sets = Sets::new(horizontals.len() + verticals.len());
    for (h, horizontal) in horizontals.iter().enumerate() {
        for (v, vertical) in verticals.iter().enumerate() {
            let meets = vertical.at >= horizontal.from - TOLERANCE
                && vertical.at <= horizontal.to + TOLERANCE
                && horizontal.at >= vertical.from - TOLERANCE
                && horizontal.at <= vertical.to + TOLERANCE;
            if meets {
                sets.union(h, horizontals.len() + v);
            }
        }
    }
    let mut roots: Vec<usize> = Vec::new();
    let mut groups: Vec<(Vec<Segment>, Vec<Segment>)> = Vec::new();
    for (item, segment) in horizontals.iter().chain(verticals).enumerate() {
        let root = sets.find(item);
        let slot = match roots.iter().position(|seen| *seen == root) {
            Some(slot) => slot,
            None => {
                roots.push(root);
                groups.push((Vec::new(), Vec::new()));
                roots.len() - 1
            }
        };
        if item < horizontals.len() {
            groups[slot].0.push(*segment);
        } else {
            groups[slot].1.push(*segment);
        }
    }
    groups
        .into_iter()
        .filter(|(hs, vs)| !hs.is_empty() && !vs.is_empty())
        .collect()
}

fn cluster(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    let mut index = 0;
    while index < values.len() {
        let base = values[index];
        let mut end = index;
        let mut sum = 0.0;
        while end < values.len() && values[end] - base <= TOLERANCE {
            sum += values[end];
            end += 1;
        }
        out.push(sum / (end - index) as f64);
        index = end;
    }
    out
}

fn nearest(values: &[f64], target: f64) -> usize {
    values
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()))
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn coverage(lines: &[Segment], line_at: &[f64], across: &[f64]) -> Vec<f64> {
    let cells = across.len() - 1;
    let mut covered = vec![0.0; line_at.len() * cells];
    for segment in lines {
        let line = nearest(line_at, segment.at);
        let first = across.partition_point(|edge| *edge <= segment.from);
        for cell in first.saturating_sub(1)..cells {
            if across[cell] >= segment.to {
                break;
            }
            let overlap = segment.to.min(across[cell + 1]) - segment.from.max(across[cell]);
            if overlap > 0.0 {
                covered[line * cells + cell] += overlap;
            }
        }
    }
    covered
}

struct Grid {
    xs: Vec<f64>,
    ys: Vec<f64>,
    regions: Vec<Region>,
    owner: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Region {
    row: usize,
    col: usize,
    row_span: usize,
    col_span: usize,
}

impl Grid {
    fn rows(&self) -> usize {
        self.ys.len() - 1
    }

    fn cols(&self) -> usize {
        self.xs.len() - 1
    }

    fn area(&self) -> f64 {
        (self.xs[self.cols()] - self.xs[0]) * (self.ys[0] - self.ys[self.rows()])
    }

    fn region_at(&self, x: f64, y: f64) -> Option<usize> {
        let (rows, cols) = (self.rows(), self.cols());
        if x < self.xs[0] || x >= self.xs[cols] || y > self.ys[0] || y <= self.ys[rows] {
            return None;
        }
        let col = self.xs.partition_point(|edge| *edge <= x) - 1;
        let row = self.ys.partition_point(|edge| *edge >= y) - 1;
        Some(self.owner[row * cols + col])
    }
}

fn grid_of(horizontals: &[Segment], verticals: &[Segment]) -> Option<Grid> {
    let xs = cluster(verticals.iter().map(|segment| segment.at).collect());
    let mut ys = cluster(horizontals.iter().map(|segment| segment.at).collect());
    ys.reverse();
    if xs.len() <= MIN_COLUMNS || ys.len() <= MIN_ROWS {
        return None;
    }
    let (rows, cols) = (ys.len() - 1, xs.len() - 1);
    if rows * cols > MAX_GRID_CELLS {
        return None;
    }
    let mut ascending = ys.clone();
    ascending.reverse();
    let across_rows = coverage(horizontals, &ys, &xs);
    let across_columns = coverage(verticals, &xs, &ascending);
    let mut sets = Sets::new(rows * cols);
    for row in 0..rows {
        for col in 0..cols {
            if row + 1 < rows {
                let width = xs[col + 1] - xs[col];
                if across_rows[(row + 1) * cols + col] < PRESENT_SHARE * width {
                    sets.union(row * cols + col, (row + 1) * cols + col);
                }
            }
            if col + 1 < cols {
                let height = ys[row] - ys[row + 1];
                let from_bottom = rows - 1 - row;
                if across_columns[(col + 1) * rows + from_bottom] < PRESENT_SHARE * height {
                    sets.union(row * cols + col, row * cols + col + 1);
                }
            }
        }
    }
    let regions = rectangular_regions(&mut sets, rows, cols);
    Some(Grid {
        xs,
        ys,
        regions: regions.0,
        owner: regions.1,
    })
}

fn rectangular_regions(sets: &mut Sets, rows: usize, cols: usize) -> (Vec<Region>, Vec<usize>) {
    loop {
        let mut bounds: Vec<Option<[usize; 4]>> = vec![None; rows * cols];
        for row in 0..rows {
            for col in 0..cols {
                let root = sets.find(row * cols + col);
                let entry = bounds[root].get_or_insert([row, col, row, col]);
                entry[0] = entry[0].min(row);
                entry[1] = entry[1].min(col);
                entry[2] = entry[2].max(row);
                entry[3] = entry[3].max(col);
            }
        }
        let mut changed = false;
        for (root, bound) in bounds.iter().enumerate() {
            let Some([row0, col0, row1, col1]) = *bound else {
                continue;
            };
            for row in row0..=row1 {
                for col in col0..=col1 {
                    changed |= sets.union(root, row * cols + col);
                }
            }
        }
        if !changed {
            let mut regions = Vec::new();
            let mut slot_of = vec![usize::MAX; rows * cols];
            for (root, bound) in bounds.iter().enumerate() {
                if let Some([row0, col0, row1, col1]) = *bound {
                    slot_of[root] = regions.len();
                    regions.push(Region {
                        row: row0,
                        col: col0,
                        row_span: row1 - row0 + 1,
                        col_span: col1 - col0 + 1,
                    });
                }
            }
            let owner = (0..rows * cols)
                .map(|cell| slot_of[sets.find(cell)])
                .collect();
            return (regions, owner);
        }
    }
}

/// Finds the tables the rulings of a page draw and takes their glyphs out of `chars`.
///
/// `chars` must read left to right on the page. Returns the tables and the glyphs that
/// belong to none of them, in their original order.
pub(crate) fn detect(rulings: &[Ruling], chars: Vec<TextChar>) -> (Vec<Table>, Vec<TextChar>) {
    let horizontals = joined(rulings, Orientation::Horizontal);
    let verticals = joined(rulings, Orientation::Vertical);
    let mut grids: Vec<Grid> = components(&horizontals, &verticals)
        .iter()
        .filter_map(|(hs, vs)| grid_of(hs, vs))
        .collect();
    if grids.is_empty() {
        return (Vec::new(), chars);
    }
    grids.sort_by(|a, b| a.area().total_cmp(&b.area()));
    let mut by_center: Vec<(f64, usize)> = chars
        .iter()
        .enumerate()
        .map(|(index, char)| (center(char).0, index))
        .collect();
    by_center.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut slots: Vec<Option<TextChar>> = chars.into_iter().map(Some).collect();
    let mut tables = Vec::new();
    for grid in &grids {
        if let Some(table) = claim(grid, &by_center, &mut slots) {
            tables.push(table);
        }
    }
    (tables, slots.into_iter().flatten().collect())
}

fn center(char: &TextChar) -> (f64, f64) {
    ((char.x0 + char.x1) / 2.0, (char.y0 + char.y1) / 2.0)
}

fn claim(grid: &Grid, by_center: &[(f64, usize)], slots: &mut [Option<TextChar>]) -> Option<Table> {
    let (left, right) = (grid.xs[0], grid.xs[grid.cols()]);
    let start = by_center.partition_point(|(x, _)| *x < left);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); grid.regions.len()];
    for (x, index) in &by_center[start..] {
        if *x >= right {
            break;
        }
        let Some(char) = slots[*index].as_ref() else {
            continue;
        };
        if let Some(region) = grid.region_at(*x, center(char).1) {
            members[region].push(*index);
        }
    }
    let built: Vec<Vec<Line>> = members
        .iter_mut()
        .map(|indices| {
            indices.sort_unstable();
            let chars = indices
                .iter()
                .filter_map(|index| slots[*index].clone())
                .collect();
            lines::build(chars)
        })
        .collect();
    let text_cells = built.iter().filter(|lines| !lines.is_empty()).count();
    let tall = built.iter().any(|lines| lines.len() > MAX_CELL_LINES);
    if text_cells < MIN_TEXT_CELLS || tall {
        return None;
    }
    for index in members.iter().flatten() {
        slots[*index] = None;
    }
    let mut cells: Vec<Cell> = grid
        .regions
        .iter()
        .zip(built)
        .map(|(region, lines)| Cell {
            row: region.row,
            col: region.col,
            row_span: region.row_span,
            col_span: region.col_span,
            lines,
        })
        .collect();
    cells.sort_by_key(|cell| (cell.row, cell.col));
    Some(Table {
        rect: Rect {
            x0: left,
            y0: grid.ys[grid.rows()],
            x1: right,
            y1: grid.ys[0],
        },
        rows: grid.rows(),
        cols: grid.cols(),
        cells,
    })
}

#[cfg(test)]
#[path = "tables.test.rs"]
mod tests;
