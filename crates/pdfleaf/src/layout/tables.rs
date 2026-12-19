use std::cell::OnceCell;

use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::aligned::HEADER_GAP;
use crate::layout::aligned::MAX_LINE_PITCH;
use crate::layout::aligned::is_number;
use crate::layout::join_inline;
use crate::layout::lines;
use crate::layout::lines::LineCount;
use crate::layout::lines::Siblings;
use crate::layout::median;
use crate::layout::panels;
use crate::sets::Sets;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TableCell;
use crate::text::TextChar;
use crate::work;

mod spaced;

const TOLERANCE: f64 = 2.0;
const MIN_LINE_LENGTH: f64 = 2.0;
const PRESENT_SHARE: f64 = 0.5;
const MIN_ROWS: usize = 2;
const MIN_COLUMNS: usize = 2;
const MIN_SPLIT_ROWS: usize = 2;
const MAX_CELL_LINES: usize = 12;
const MAX_LATTICE_CELL_LINES: usize = 60;
const MIN_LATTICE_ROWS: usize = 3;
const MIN_LATTICE_TEXT_CELLS: usize = 6;
const LATTICE_TALL_SHARE: usize = 3;
const MAX_GRID_CELLS: usize = 10_000;
const MIN_STACKED_ROWS: usize = 3;
const MIN_ENTRY_ROWS: usize = 2;
const LEADER_RUN: usize = 4;
const SAME_LINE: f64 = 0.4;
const MIN_WRAP_WORDS: usize = 3;
const WRAP_PITCH: f64 = 0.8;
const OVERFLOW: f64 = 1.5;
const OVERFLOW_SHARE: (usize, usize) = (1, 2);
const MAX_CLAIM_TESTS: usize = 2_000_000;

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

/// What a table shows of itself where a page ends or starts, which tells whether the table of
/// the next page goes on from it: the left and right edge of the table, the horizontal extent of
/// the text of each column, and the text of the first row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spine {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    step: f64,
    columns: Vec<(f64, f64)>,
    header: Vec<String>,
}

impl Spine {
    /// Whether the table of `next` is the table of this one carried on to the next page: it has
    /// as many columns, set in order, and once its left edge is moved onto the left edge of this
    /// table each column lies over the column of the same place and no other, and the width of
    /// the table differs by less than the widest column does.
    pub(crate) fn continues(&self, next: &Spine) -> bool {
        let shift = self.left - next.left;
        let over = |ours: usize, theirs: usize| {
            let (a, b) = (self.columns[ours], next.columns[theirs]);
            a.1.min(b.1 + shift) - a.0.max(b.0 + shift) > 0.0
        };
        let widest = self
            .columns
            .iter()
            .map(|(x0, x1)| x1 - x0)
            .fold(0.0, f64::max);
        self.columns.len() == next.columns.len()
            && self.is_ordered()
            && next.is_ordered()
            && ((self.right - self.left) - (next.right - next.left)).abs() <= widest
            && (0..self.columns.len())
                .all(|at| over(at, at) && (at == 0 || !over(at - 1, at) && !over(at, at - 1)))
    }

    /// Whether the first row of `next` repeats the first row of this table, cell by cell.
    pub(crate) fn repeated_by(&self, next: &Spine) -> bool {
        self.header == next.header
    }

    /// Whether this table ran out of room at the foot of its page and `next` starts at the top
    /// of the next page, in a document whose text goes from the foot `area.0` to the top `area.1`
    /// of any of its pages: no other row of this table would have fit above that foot, and no
    /// row of `next` above that top.
    pub(crate) fn fills_page(&self, next: &Spine, area: (f64, f64)) -> bool {
        self.bottom - self.step < area.0 && next.top + next.step > area.1
    }

    /// The smallest step from one row of the table to the next.
    pub(crate) fn step(&self) -> f64 {
        self.step
    }

    /// This spine with the first row of `earlier`, the table it goes on from.
    pub(crate) fn headed_by(self, earlier: &Spine) -> Spine {
        Spine {
            header: earlier.header.clone(),
            ..self
        }
    }

    fn is_ordered(&self) -> bool {
        self.columns.windows(2).all(|pair| pair[0].1 <= pair[1].0)
    }
}

impl Table {
    /// The spine of the table, when no span joins its cells and every column holds text.
    pub(crate) fn spine(&self) -> Option<Spine> {
        let mut columns: Vec<Option<(f64, f64)>> = vec![None; self.cols];
        let mut header = vec![String::new(); self.cols];
        let mut tops = vec![f64::NEG_INFINITY; self.rows];
        for placement in self.placements() {
            if placement.row_span > 1 || placement.col_span > 1 {
                return None;
            }
            for line in &placement.lines {
                tops[placement.row] = tops[placement.row].max(line.rect.y1);
                let (x0, x1) = (line.rect.x0, line.rect.x1);
                let extent = columns[placement.col].get_or_insert((x0, x1));
                *extent = (extent.0.min(x0), extent.1.max(x1));
            }
            if placement.row == 0 {
                header[placement.col] = join_inline(placement.lines).text.trim().to_string();
            }
        }
        let step = tops
            .windows(2)
            .map(|pair| pair[0] - pair[1])
            .filter(|step| step.is_finite() && *step > 0.0)
            .fold(self.rect.height(), f64::min);
        Some(Spine {
            left: self.rect.x0,
            right: self.rect.x1,
            top: self.rect.y1,
            bottom: self.rect.y0,
            step,
            columns: columns.into_iter().collect::<Option<Vec<_>>>()?,
            header,
        })
    }

    /// Whether a cell covers more than one row or column once placed on the grid.
    pub(crate) fn has_spans(&self) -> bool {
        self.placements()
            .iter()
            .any(|placed| placed.row_span > 1 || placed.col_span > 1)
    }

    /// The text and styles of each grid cell, row by row, with the cells a spanning cell covers empty.
    pub(crate) fn rows(&self) -> Vec<Vec<Inline>> {
        let mut grid = vec![vec![Inline::default(); self.cols]; self.rows];
        for placement in self.placements() {
            grid[placement.row][placement.col] = join_inline(placement.lines);
        }
        grid
    }

    /// The cells as a grid every cell lies inside and no two cells share a slot. A span reaching
    /// past the grid stops at its edge, a cell that starts outside the grid is left out, and a
    /// cell that meets a slot another cell holds adds its lines to that cell.
    pub(crate) fn placements(&self) -> Vec<Placement<'_>> {
        let (rows, cols) = (self.rows, self.cols);
        work::add(rows.saturating_mul(cols).saturating_add(self.cells.len()));
        let mut owners: Vec<Option<usize>> = vec![None; rows * cols];
        let mut placements: Vec<Placement<'_>> = Vec::new();
        for cell in self
            .cells
            .iter()
            .filter(|cell| cell.row < rows && cell.col < cols)
        {
            let row_span = cell.row_span.clamp(1, rows - cell.row);
            let col_span = cell.col_span.clamp(1, cols - cell.col);
            let held = (cell.row..cell.row + row_span)
                .flat_map(|row| owners[row * cols + cell.col..][..col_span].iter())
                .find_map(|owner| *owner);
            let index = held.unwrap_or(placements.len());
            if held.is_none() {
                for row in cell.row..cell.row + row_span {
                    owners[row * cols + cell.col..][..col_span].fill(Some(index));
                }
                placements.push(Placement {
                    row: cell.row,
                    col: cell.col,
                    row_span,
                    col_span,
                    lines: Vec::new(),
                });
            }
            placements[index].lines.extend(&cell.lines);
        }
        placements
    }
}

/// A cell placed on a table's grid, with the lines of every cell that landed on it.
#[derive(Debug)]
pub(crate) struct Placement<'a> {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) row_span: usize,
    pub(crate) col_span: usize,
    pub(crate) lines: Vec<&'a Line>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) at: f64,
    pub(super) from: f64,
    pub(super) to: f64,
}

fn narrowest(chars: &[TextChar], span: fn(&TextChar) -> f64) -> f64 {
    chars
        .iter()
        .filter(|char| char.text.chars().any(|piece| !piece.is_whitespace()))
        .map(span)
        .filter(|span| *span > 0.0)
        .min_by(f64::total_cmp)
        .unwrap_or(0.0)
}

fn doubled_as_one<'a>(
    segments: Vec<Segment>,
    orientation: Orientation,
    centres: &dyn Fn() -> &'a Centres,
    gap: impl FnOnce() -> f64,
) -> Vec<Segment> {
    if segments.len() < 2 {
        return segments;
    }
    let gap = gap();
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by(|&a, &b| segments[a].at.total_cmp(&segments[b].at));
    let mut by_start = order.clone();
    by_start.sort_by(|&a, &b| segments[a].from.total_cmp(&segments[b].from));
    let mut slot = vec![0; segments.len()];
    for (place, &index) in by_start.iter().enumerate() {
        slot[index] = place;
    }
    let mut reach = Farthest::new(by_start.len());
    let mut live = vec![false; segments.len()];
    let mut sets = Sets::new(segments.len());
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut between: Vec<Between> = Vec::new();
    let (mut entered, mut left, mut held) = (0, 0, 0);
    for &index in &order {
        let here = segments[index];
        while entered < order.len() && segments[order[entered]].at < here.at - TOLERANCE {
            let next = order[entered];
            if segments[next].at > here.at - gap {
                reach.set(slot[next], segments[next].to);
                live[next] = true;
                held += 1;
            }
            entered += 1;
        }
        while left < entered && segments[order[left]].at <= here.at - gap {
            let gone = order[left];
            if live[gone] {
                reach.set(slot[gone], f64::NEG_INFINITY);
                live[gone] = false;
                held -= 1;
            }
            left += 1;
        }
        if held == 0 {
            continue;
        }
        let starts = by_start.partition_point(|&at| segments[at].from < here.to);
        let Some((_, place)) = reach.farthest_before(starts) else {
            continue;
        };
        let partner = by_start[place];
        let before = segments[partner];
        let along = (before.from.max(here.from), before.to.min(here.to));
        let longer = (before.to - before.from).max(here.to - here.from);
        if along.1 - along.0 >= PRESENT_SHARE * longer {
            pairs.push((index, partner));
            between.push(Between {
                across: (before.at, here.at),
                along,
            });
        }
    }
    if !between.is_empty() {
        let held = centres().held_in(orientation, &between);
        for (&(index, partner), held) in pairs.iter().zip(held) {
            if !held {
                sets.union(index, partner);
            }
        }
    }
    let mut spread = vec![(f64::INFINITY, f64::NEG_INFINITY); segments.len()];
    for (index, segment) in segments.iter().enumerate() {
        let root = sets.find(index);
        spread[root] = (
            spread[root].0.min(segment.at),
            spread[root].1.max(segment.at),
        );
    }
    let mut out = segments.clone();
    for (index, line) in out.iter_mut().enumerate() {
        let (low, high) = spread[sets.find(index)];
        if high - low < gap {
            line.at = low;
        }
    }
    merge_collinear(out)
}

struct Centres {
    points: Vec<(f64, f64)>,
}

struct Between {
    across: (f64, f64),
    along: (f64, f64),
}

impl Centres {
    fn of(chars: &[TextChar]) -> Centres {
        let points: Vec<(f64, f64)> = chars
            .iter()
            .map(|char| ((char.y0 + char.y1) / 2.0, (char.x0 + char.x1) / 2.0))
            .filter(|(y, x)| y.is_finite() && x.is_finite())
            .collect();
        Centres { points }
    }

    fn held_in(&self, orientation: Orientation, between: &[Between]) -> Vec<bool> {
        let mut points: Vec<(f64, f64)> = match orientation {
            Orientation::Horizontal => self.points.clone(),
            Orientation::Vertical => self.points.iter().map(|&(y, x)| (x, y)).collect(),
        };
        work::add(points.len() + between.len());
        work::held(|| {
            points.len() * 3 * size_of::<f64>()
                + between.len() * (size_of::<Between>() + 3 * size_of::<usize>())
        });
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut alongs: Vec<f64> = points.iter().map(|point| point.1).collect();
        alongs.sort_by(f64::total_cmp);
        let mut edges: Vec<(f64, bool, usize)> = between
            .iter()
            .enumerate()
            .flat_map(|(at, pair)| [(pair.across.0, false, at), (pair.across.1, true, at)])
            .collect();
        edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut counts = Counts::new(alongs.len());
        let mut below = vec![0; between.len()];
        let mut held = vec![false; between.len()];
        let mut added = 0;
        for &(across, closing, at) in &edges {
            while added < points.len()
                && (points[added].0 < across || closing && points[added].0 <= across)
            {
                let rank = alongs.partition_point(|&along| along < points[added].1);
                counts.add(rank);
                added += 1;
            }
            let (from, to) = between[at].along;
            let start = alongs.partition_point(|&along| along <= from);
            let end = alongs.partition_point(|&along| along < to);
            let inside = if end > start {
                counts.before(end) - counts.before(start)
            } else {
                0
            };
            if closing {
                held[at] = inside > below[at];
            } else {
                below[at] = inside;
            }
        }
        held
    }
}

struct Counts {
    tree: Vec<usize>,
}

impl Counts {
    fn new(len: usize) -> Counts {
        Counts {
            tree: vec![0; len + 1],
        }
    }

    fn add(&mut self, rank: usize) {
        let mut node = rank + 1;
        while node < self.tree.len() {
            work::add(1);
            self.tree[node] += 1;
            node += node.isolate_lowest_one();
        }
    }

    fn before(&self, end: usize) -> usize {
        let mut node = end;
        let mut total = 0;
        while node > 0 {
            work::add(1);
            total += self.tree[node];
            node -= node.isolate_lowest_one();
        }
        total
    }
}

struct Farthest {
    leaves: usize,
    nodes: Vec<(f64, usize)>,
}

impl Farthest {
    fn new(count: usize) -> Farthest {
        let leaves = count.next_power_of_two();
        let nodes = (0..2 * leaves)
            .map(|node| (f64::NEG_INFINITY, node.saturating_sub(leaves)))
            .collect();
        Farthest { leaves, nodes }
    }

    fn set(&mut self, place: usize, to: f64) {
        let mut node = self.leaves + place;
        self.nodes[node].0 = to;
        while node > 1 {
            work::add(1);
            node /= 2;
            self.nodes[node] = farther(self.nodes[2 * node], self.nodes[2 * node + 1]);
        }
    }

    fn farthest_before(&self, end: usize) -> Option<(f64, usize)> {
        let (mut left, mut right) = (self.leaves, self.leaves + end);
        let mut best = (f64::NEG_INFINITY, usize::MAX);
        while left < right {
            work::add(1);
            if left % 2 == 1 {
                best = farther(best, self.nodes[left]);
                left += 1;
            }
            if right % 2 == 1 {
                right -= 1;
                best = farther(best, self.nodes[right]);
            }
            left /= 2;
            right /= 2;
        }
        best.0.is_finite().then_some(best)
    }
}

fn farther(a: (f64, usize), b: (f64, usize)) -> (f64, usize) {
    if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) {
        b
    } else {
        a
    }
}

pub(super) fn joined(rulings: &[Ruling], orientation: Orientation) -> Vec<Segment> {
    merge_collinear(
        rulings
            .iter()
            .filter(|ruling| ruling.orientation == orientation)
            .map(|ruling| Segment {
                at: ruling.at,
                from: ruling.from,
                to: ruling.to,
            })
            .filter(|segment| segment.to - segment.from >= MIN_LINE_LENGTH)
            .collect(),
    )
}

fn merge_collinear(mut segments: Vec<Segment>) -> Vec<Segment> {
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

fn components(horizontals: &[Segment], verticals: &[Segment]) -> Vec<(Vec<Segment>, Vec<Segment>)> {
    let mut sets = Sets::new(horizontals.len() + verticals.len());
    work::add_product(horizontals.len(), verticals.len());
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
        work::add(roots.len() + 1);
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
    reach: Reach,
    seams: Seams,
    banded: bool,
}

#[derive(Default)]
struct Strip {
    cuts: Vec<bool>,
    hinges: Vec<bool>,
}

#[derive(Default)]
struct Seams {
    left: Strip,
    right: Strip,
    top: Strip,
}

#[derive(Clone, Copy, Default)]
struct Reach {
    left: Option<f64>,
    right: Option<f64>,
    top: Option<f64>,
    bottom: Option<f64>,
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
    let regions = rectangular_regions(&mut sets, rows, cols)?;
    let split_rows = regions
        .1
        .chunks(cols)
        .filter(|row| row.iter().any(|owner| *owner != row[0]))
        .count();
    if split_rows < MIN_SPLIT_ROWS {
        return None;
    }
    let reach = Reach {
        left: horizontals
            .iter()
            .map(|segment| segment.from)
            .reduce(f64::min)
            .filter(|from| *from < xs[0] - TOLERANCE),
        right: horizontals
            .iter()
            .map(|segment| segment.to)
            .reduce(f64::max)
            .filter(|to| *to > xs[cols] + TOLERANCE),
        top: verticals
            .iter()
            .map(|segment| segment.to)
            .reduce(f64::max)
            .filter(|to| *to > ys[0] + TOLERANCE),
        bottom: verticals
            .iter()
            .map(|segment| segment.from)
            .reduce(f64::min)
            .filter(|from| *from < ys[rows] - TOLERANCE),
    };
    let drawn = |covered: f64, length: f64| covered >= PRESENT_SHARE * length;
    let along_columns = |strip: Option<f64>, from: f64, to: f64, hinge: usize| {
        let (low, high) = (from.min(to), from.max(to));
        strip.map_or_else(Strip::default, |_| Strip {
            cuts: coverage(verticals, &xs, &[low, high])
                .iter()
                .map(|covered| drawn(*covered, high - low))
                .collect(),
            hinges: (0..cols)
                .map(|col| drawn(across_rows[hinge * cols + col], xs[col + 1] - xs[col]))
                .collect(),
        })
    };
    let along_rows = |strip: Option<f64>, from: f64, to: f64, hinge: usize| {
        let (low, high) = (from.min(to), from.max(to));
        strip.map_or_else(Strip::default, |_| Strip {
            cuts: coverage(horizontals, &ys, &[low, high])
                .iter()
                .map(|covered| drawn(*covered, high - low))
                .collect(),
            hinges: (0..rows)
                .map(|row| {
                    let from_bottom = rows - 1 - row;
                    drawn(
                        across_columns[hinge * rows + from_bottom],
                        ys[row] - ys[row + 1],
                    )
                })
                .collect(),
        })
    };
    let seams = Seams {
        top: along_columns(reach.top, ys[0], reach.top.unwrap_or(ys[0]), 0),
        left: along_rows(reach.left, xs[0], reach.left.unwrap_or(xs[0]), 0),
        right: along_rows(reach.right, xs[cols], reach.right.unwrap_or(xs[cols]), cols),
    };
    Some(Grid {
        xs,
        ys,
        regions: regions.0,
        owner: regions.1,
        reach,
        seams,
        banded: false,
    })
}

impl Grid {
    fn extended(&self, index: &GlyphIndex, tests: &mut usize, merge: bool) -> Option<Grid> {
        let (left, right) = (self.xs[0], self.xs[self.cols()]);
        let (bottom, top) = (self.ys[self.rows()], self.ys[0]);
        let holds = |window: Window, tests: &mut usize| index.count_text(&window, tests) > 0;
        let reach = Reach {
            left: self.reach.left.filter(|edge| {
                holds(
                    Window {
                        left: *edge,
                        right: left,
                        bottom,
                        top,
                    },
                    tests,
                )
            }),
            right: self.reach.right.filter(|edge| {
                holds(
                    Window {
                        left: right,
                        right: *edge,
                        bottom,
                        top,
                    },
                    tests,
                )
            }),
            top: self.reach.top.filter(|edge| {
                holds(
                    Window {
                        left,
                        right,
                        bottom: top,
                        top: *edge,
                    },
                    tests,
                )
            }),
            bottom: self.reach.bottom.filter(|edge| {
                holds(
                    Window {
                        left,
                        right,
                        bottom: *edge,
                        top: bottom,
                    },
                    tests,
                )
            }),
        };
        if reach.left.is_none()
            && reach.right.is_none()
            && reach.top.is_none()
            && reach.bottom.is_none()
        {
            return None;
        }
        let mut xs: Vec<f64> = reach.left.into_iter().collect();
        xs.extend(&self.xs);
        xs.extend(reach.right);
        let mut ys: Vec<f64> = reach.top.into_iter().collect();
        ys.extend(&self.ys);
        ys.extend(reach.bottom);
        let (shift_row, shift_col) = (
            usize::from(reach.top.is_some()),
            usize::from(reach.left.is_some()),
        );
        let (rows, cols) = (ys.len() - 1, xs.len() - 1);
        let mut sets = Sets::new(rows * cols);
        for row in 0..self.rows() {
            for col in 0..self.cols() {
                let region = &self.regions[self.owner[row * self.cols() + col]];
                sets.union(
                    (region.row + shift_row) * cols + region.col + shift_col,
                    (row + shift_row) * cols + col + shift_col,
                );
            }
        }
        let banded = merge && reach.top.is_some();
        if banded {
            let top = &self.seams.top;
            for col in 0..cols {
                if col + 1 < cols && !top.cuts[col + 1 - shift_col] {
                    sets.union(col, col + 1);
                }
                if col >= shift_col
                    && col - shift_col < top.hinges.len()
                    && !top.hinges[col - shift_col]
                {
                    sets.union(col, cols + col);
                }
            }
            let sides = [
                (reach.left.is_some(), &self.seams.left, 0),
                (reach.right.is_some(), &self.seams.right, cols - 1),
            ];
            for (present, side, at) in sides {
                if present && !side.cuts[0] {
                    sets.union(at, cols + at);
                }
            }
        }
        let (regions, owner) = rectangular_regions(&mut sets, rows, cols)?;
        Some(Grid {
            xs,
            ys,
            regions,
            owner,
            reach: Reach::default(),
            seams: Seams::default(),
            banded,
        })
    }
}

fn rectangular_regions(
    sets: &mut Sets,
    rows: usize,
    cols: usize,
) -> Option<(Vec<Region>, Vec<usize>)> {
    let mut bounds: Vec<Option<[usize; 5]>> = vec![None; rows * cols];
    for row in 0..rows {
        for col in 0..cols {
            let root = sets.find(row * cols + col);
            let entry = bounds[root].get_or_insert([row, col, row, col, 0]);
            entry[0] = entry[0].min(row);
            entry[1] = entry[1].min(col);
            entry[2] = entry[2].max(row);
            entry[3] = entry[3].max(col);
            entry[4] += 1;
        }
    }
    let mut regions = Vec::new();
    let mut slot_of = vec![usize::MAX; rows * cols];
    for (root, bound) in bounds.iter().enumerate() {
        if let Some([row0, col0, row1, col1, count]) = *bound {
            let (row_span, col_span) = (row1 - row0 + 1, col1 - col0 + 1);
            if count != row_span * col_span {
                return None;
            }
            slot_of[root] = regions.len();
            regions.push(Region {
                row: row0,
                col: col0,
                row_span,
                col_span,
            });
        }
    }
    let owner = (0..rows * cols)
        .map(|cell| slot_of[sets.find(cell)])
        .collect();
    Some((regions, owner))
}

/// Finds the tables the rulings of a page draw and takes their glyphs out of `chars`.
///
/// Returns the tables and the panels, and leaves in `chars` the glyphs that belong to none of
/// them, in their original order.
/// Detection stops once it has tested too many glyphs against grids, keeping the tables found
/// so far.
pub(crate) fn detect(
    rulings: &[Ruling],
    chars: &mut Vec<TextChar>,
    siblings: &Siblings,
    cells: &[TableCell],
) -> Found {
    let centres = OnceCell::new();
    let centres = || centres.get_or_init(|| Centres::of(chars));
    let horizontals = doubled_as_one(
        joined(rulings, Orientation::Horizontal),
        Orientation::Horizontal,
        &centres,
        || narrowest(chars, |char| char.y1 - char.y0),
    );
    let verticals = doubled_as_one(
        joined(rulings, Orientation::Vertical),
        Orientation::Vertical,
        &centres,
        || narrowest(chars, |char| char.x1 - char.x0),
    );
    let mut glyphs = Glyphs {
        chars,
        index: None,
        tests: 0,
    };
    let groups = spaced::frames_as_cells(components(&horizontals, &verticals), &mut glyphs);
    let Glyphs {
        index, mut tests, ..
    } = glyphs;
    let mut grids: Vec<Grid> = groups
        .iter()
        .filter_map(|(hs, vs)| grid_of(hs, vs))
        .collect();
    if grids.is_empty() {
        return Found::default();
    }
    grids.sort_by(|a, b| a.area().total_cmp(&b.area()));
    let mut index = index.unwrap_or_else(|| GlyphIndex::new(chars));
    let mut slots: Vec<Option<TextChar>> = chars.drain(..).map(Some).collect();
    let mut found = Found::default();
    for grid in &grids {
        if tests >= MAX_CLAIM_TESTS {
            break;
        }
        let wider = grid.extended(&index, &mut tests, true);
        let mut claimed = claim(
            wider.as_ref().unwrap_or(grid),
            (siblings, cells),
            &mut index,
            &mut slots,
            &mut tests,
        );
        if claimed.is_err() {
            let plain = grid.extended(&index, &mut tests, false);
            claimed = claim(
                plain.as_ref().unwrap_or(grid),
                (siblings, cells),
                &mut index,
                &mut slots,
                &mut tests,
            );
        }
        match claimed {
            Ok(Some(Claimed::Table(table))) => found.tables.push(table),
            Ok(Some(Claimed::Panels(panels))) => found.panels.push(panels),
            _ => {}
        }
    }
    chars.extend(slots.into_iter().flatten());
    found
}

/// What the grids of a page hold.
#[derive(Default)]
pub(crate) struct Found {
    pub(crate) tables: Vec<Table>,
    pub(crate) panels: Vec<Panels>,
}

/// A grid whose cells are panels and not the cells of a table.
pub(crate) struct Panels {
    pub(crate) rect: Rect,
    /// The lines of each panel, row by row and left to right.
    pub(crate) lines: Vec<Vec<Line>>,
    /// The depth of each panel as an entry of an index, when the panels are entries of one.
    pub(crate) depths: Option<Vec<usize>>,
}

enum Claimed {
    Table(Table),
    Panels(Panels),
}

#[derive(Clone, Copy)]
struct Node {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
    live: u32,
    text: u32,
}

const ABSENT: Node = Node {
    left: f64::INFINITY,
    right: f64::NEG_INFINITY,
    bottom: f64::INFINITY,
    top: f64::NEG_INFINITY,
    live: 0,
    text: 0,
};

#[derive(Clone, Copy)]
struct Window {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
}

impl Window {
    fn holds(&self, node: &Node) -> bool {
        node.left >= self.left
            && node.right < self.right
            && node.bottom > self.bottom
            && node.top <= self.top
    }

    fn misses(&self, node: &Node) -> bool {
        node.right < self.left
            || node.left >= self.right
            || node.top <= self.bottom
            || node.bottom > self.top
    }
}

#[derive(Clone, Copy)]
enum Wanted {
    Any,
    Text,
}

struct Glyphs<'a> {
    chars: &'a [TextChar],
    index: Option<GlyphIndex>,
    tests: usize,
}

impl Glyphs<'_> {
    fn count(&mut self, window: &Window) -> Option<usize> {
        if self.tests >= MAX_CLAIM_TESTS {
            return None;
        }
        let chars = self.chars;
        let index = self.index.get_or_insert_with(|| GlyphIndex::new(chars));
        Some(index.count_text(window, &mut self.tests))
    }
}

struct GlyphIndex {
    size: usize,
    nodes: Vec<Node>,
}

impl GlyphIndex {
    fn new(chars: &[TextChar]) -> GlyphIndex {
        work::add(chars.len());
        let size = chars.len().next_power_of_two().max(1);
        let mut nodes = vec![ABSENT; 2 * size];
        let anchors = word_centers(chars);
        for (index, char) in chars.iter().enumerate() {
            let (x, y) = anchors[index];
            if x.is_finite() && y.is_finite() {
                nodes[size + index] = Node {
                    left: x,
                    right: x,
                    bottom: y,
                    top: y,
                    live: 1,
                    text: u32::from(char.text.chars().any(|char| !char.is_whitespace())),
                };
            }
        }
        for node in (1..size).rev() {
            nodes[node] = merged(&nodes[2 * node], &nodes[2 * node + 1]);
        }
        GlyphIndex { size, nodes }
    }

    fn center_of(&self, index: usize) -> (f64, f64) {
        let node = &self.nodes[self.size + index];
        (node.left, node.bottom)
    }

    fn remove(&mut self, index: usize) {
        let mut node = self.size + index;
        self.nodes[node].live = 0;
        self.nodes[node].text = 0;
        while node > 1 {
            node /= 2;
            let (live, text) = (
                self.nodes[2 * node].live + self.nodes[2 * node + 1].live,
                self.nodes[2 * node].text + self.nodes[2 * node + 1].text,
            );
            self.nodes[node].live = live;
            self.nodes[node].text = text;
        }
    }

    fn count_text(&self, window: &Window, tests: &mut usize) -> usize {
        self.count_from(1, window, tests)
    }

    fn count_from(&self, at: usize, window: &Window, tests: &mut usize) -> usize {
        *tests += 1;
        work::add(1);
        let node = &self.nodes[at];
        if node.text == 0 || window.misses(node) {
            0
        } else if window.holds(node) {
            node.text as usize
        } else {
            self.count_from(2 * at, window, tests) + self.count_from(2 * at + 1, window, tests)
        }
    }

    fn walk(
        &self,
        window: &Window,
        wanted: Wanted,
        tests: &mut usize,
        visit: &mut impl FnMut(usize) -> bool,
    ) -> bool {
        self.walk_from(1, window, wanted, tests, visit)
    }

    fn walk_from(
        &self,
        at: usize,
        window: &Window,
        wanted: Wanted,
        tests: &mut usize,
        visit: &mut impl FnMut(usize) -> bool,
    ) -> bool {
        *tests += 1;
        work::add(1);
        let node = &self.nodes[at];
        let present = match wanted {
            Wanted::Any => node.live,
            Wanted::Text => node.text,
        };
        if present == 0 || window.misses(node) {
            return true;
        }
        if at >= self.size {
            return visit(at - self.size);
        }
        self.walk_from(2 * at, window, wanted, tests, visit)
            && self.walk_from(2 * at + 1, window, wanted, tests, visit)
    }
}

fn merged(a: &Node, b: &Node) -> Node {
    Node {
        left: a.left.min(b.left),
        right: a.right.max(b.right),
        bottom: a.bottom.min(b.bottom),
        top: a.top.max(b.top),
        live: a.live + b.live,
        text: a.text + b.text,
    }
}

fn word_centers(chars: &[TextChar]) -> Vec<(f64, f64)> {
    let mut centers = Vec::with_capacity(chars.len());
    let mut start = 0;
    for at in 1..=chars.len() {
        if at == chars.len() || !lines::glued(&chars[at - 1], &chars[at]) {
            let word = &chars[start..at];
            let bounds = word.iter().fold(
                (
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ),
                |(x0, y0, x1, y1), char| {
                    (
                        x0.min(char.x0),
                        y0.min(char.y0),
                        x1.max(char.x1),
                        y1.max(char.y1),
                    )
                },
            );
            let center = ((bounds.0 + bounds.2) / 2.0, (bounds.1 + bounds.3) / 2.0);
            centers.extend(word.iter().map(|_| center));
            start = at;
        }
    }
    centers
}

impl Region {
    fn window(&self, grid: &Grid) -> Window {
        Window {
            left: grid.xs[self.col],
            right: grid.xs[self.col + self.col_span],
            bottom: grid.ys[self.row + self.row_span],
            top: grid.ys[self.row],
        }
    }
}

fn plausible_cells(grid: &Grid, members: &[Vec<usize>], counts: &[LineCount]) -> bool {
    let tall = counts
        .iter()
        .filter(|count| count.lines() > MAX_CELL_LINES)
        .count();
    let filled = members.iter().filter(|cell| !cell.is_empty()).count();
    tall == 0
        || (grid.rows() >= MIN_LATTICE_ROWS
            && filled >= MIN_LATTICE_TEXT_CELLS
            && tall * LATTICE_TALL_SHARE <= filled)
}

fn overflows(grid: &Grid, members: &[Vec<usize>], slots: &[Option<TextChar>]) -> bool {
    let mut filled = 0;
    let mut over = 0;
    for (region, glyphs) in grid.regions.iter().zip(members) {
        let height = grid.ys[region.row] - grid.ys[region.row + region.row_span];
        let tallest = glyphs
            .iter()
            .filter_map(|glyph| slots[*glyph].as_ref())
            .filter(|char| char.text.chars().any(|char| !char.is_whitespace()))
            .map(|char| char.y1 - char.y0)
            .fold(0.0, f64::max);
        work::add(glyphs.len());
        filled += usize::from(tallest > 0.0);
        over += usize::from(tallest > OVERFLOW * height);
    }
    over * OVERFLOW_SHARE.1 > filled * OVERFLOW_SHARE.0
}

fn claim(
    grid: &Grid,
    (siblings, cells): (&Siblings, &[TableCell]),
    index: &mut GlyphIndex,
    slots: &mut [Option<TextChar>],
    tests: &mut usize,
) -> Result<Option<Claimed>, Unblocked> {
    let (left, right) = (grid.xs[0], grid.xs[grid.cols()]);
    let whole = Window {
        left,
        right,
        bottom: grid.ys[grid.rows()],
        top: grid.ys[0],
    };
    let total = index.count_text(&whole, tests);
    if total == 0 {
        return Ok(None);
    }
    let mut first = None;
    index.walk(&whole, Wanted::Text, tests, &mut |glyph| {
        first = Some(glyph);
        false
    });
    let Some(first) = first else {
        return Ok(None);
    };
    let (x, y) = index.center_of(first);
    let Some(region) = grid.region_at(x, y) else {
        return Ok(None);
    };
    if index.count_text(&grid.regions[region].window(grid), tests) == total {
        return Ok(None);
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); grid.regions.len()];
    let mut counts: Vec<LineCount> = grid
        .regions
        .iter()
        .map(|_| LineCount::new(siblings))
        .collect();
    let mut tall = false;
    index.walk(&whole, Wanted::Any, tests, &mut |glyph| {
        let (x, y) = index.center_of(glyph);
        let (Some(region), Some(char)) = (grid.region_at(x, y), slots[glyph].as_ref()) else {
            return true;
        };
        members[region].push(glyph);
        counts[region].push(char);
        tall = counts[region].lines() > MAX_LATTICE_CELL_LINES;
        !tall
    });
    if tall || !plausible_cells(grid, &members, &counts) || overflows(grid, &members, slots) {
        return Ok(None);
    }
    let built: Vec<Vec<Line>> = members
        .iter()
        .map(|indices| {
            let chars: Vec<TextChar> = indices
                .iter()
                .filter_map(|index| slots[*index].clone())
                .filter(|char| !char.is_bullet())
                .collect();
            lines::build_with(&chars, siblings, cells)
        })
        .collect();
    if grid.splits_blocks(&built) {
        return Err(Unblocked);
    }
    for member in members.iter().flatten() {
        slots[*member] = None;
        index.remove(*member);
    }
    let held: Vec<(usize, usize, &[Line])> = grid
        .regions
        .iter()
        .zip(&built)
        .map(|(region, lines)| (region.row, region.col, lines.as_slice()))
        .collect();
    if panels::are_panels(&held, grid.rows()) {
        let mut order: Vec<usize> = (0..built.len()).collect();
        order.sort_by_key(|at| (grid.regions[*at].row, grid.regions[*at].col));
        let mut built: Vec<Option<Vec<Line>>> = built.into_iter().map(Some).collect();
        let lines = order
            .into_iter()
            .filter_map(|at| built[at].take())
            .filter(|lines| !lines.is_empty())
            .collect();
        return Ok(Some(Claimed::Panels(Panels {
            rect: Rect {
                x0: left,
                y0: grid.ys[grid.rows()],
                x1: right,
                y1: grid.ys[0],
            },
            lines,
            depths: None,
        })));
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
    let (rows, cells) = unstack(grid.rows(), cells, &grid.xs);
    let (rows, cells) = merge_empty_rows(rows, cells);
    let (cols, cells) = drop_empty_columns(grid.cols(), cells);
    Ok(Some(Claimed::Table(Table {
        rect: Rect {
            x0: left,
            y0: grid.ys[grid.rows()],
            x1: right,
            y1: grid.ys[0],
        },
        rows,
        cols,
        cells,
    })))
}

struct Unblocked;

impl Grid {
    fn splits_blocks(&self, built: &[Vec<Line>]) -> bool {
        work::add(built.len());
        self.regions.iter().zip(built).any(|(region, lines)| {
            let reached = self.banded && region.row == 0;
            reached
                && (region.row_span > 1 || region.col_span > 1)
                && (stands_apart(lines) || sets_columns_apart(lines))
        })
    }
}

fn stands_apart(lines: &[Line]) -> bool {
    let mut baselines: Vec<(f64, f64)> = lines
        .iter()
        .map(|line| (line.baseline, line.size))
        .collect();
    baselines.sort_by(|a, b| b.0.total_cmp(&a.0));
    baselines
        .windows(2)
        .any(|pair| pair[0].0 - pair[1].0 > MAX_LINE_PITCH * pair[0].1.max(pair[1].1))
}

fn sets_columns_apart(lines: &[Line]) -> bool {
    let mut words: Vec<(f64, f64, f64, f64)> = Vec::new();
    for line in lines {
        match line.word_spans() {
            Some(spans) => words.extend(
                spans
                    .iter()
                    .map(|(_, x0, x1)| (line.baseline, line.size, *x0, *x1)),
            ),
            None => words.push((line.baseline, line.size, line.rect.x0, line.rect.x1)),
        }
    }
    work::add(words.len());
    words.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut start = 0;
    while start < words.len() {
        let (first, first_size) = (words[start].0, words[start].1);
        let end = start
            + words[start..]
                .iter()
                .take_while(|word| first - word.0 <= SAME_LINE * first_size.max(word.1))
                .count();
        let group = &mut words[start..end];
        group.sort_by(|a, b| a.2.total_cmp(&b.2));
        if group
            .windows(2)
            .any(|pair| pair[1].2 - pair[0].3 >= HEADER_GAP * pair[0].1.max(pair[1].1))
        {
            return true;
        }
        start = end;
    }
    false
}

fn merge_empty_rows(rows: usize, cells: Vec<Cell>) -> (usize, Vec<Cell>) {
    let mut held = vec![false; rows];
    for cell in cells
        .iter()
        .filter(|cell| cell.lines.iter().any(|line| !line.text.trim().is_empty()))
    {
        held[cell.row..cell.row + cell.row_span].fill(true);
    }
    work::add(rows + cells.len());
    let mut new_row = Vec::with_capacity(rows);
    let mut count = 0;
    for row in 0..rows {
        if row == 0 || held[row] || held[row - 1] {
            count += 1;
        }
        new_row.push(count - 1);
    }
    let kept = cells
        .into_iter()
        .filter(|cell| held[cell.row] || cell.row == 0 || held[cell.row - 1])
        .map(|cell| {
            let last = new_row[cell.row + cell.row_span - 1];
            Cell {
                row: new_row[cell.row],
                row_span: last - new_row[cell.row] + 1,
                ..cell
            }
        })
        .collect();
    (count, kept)
}

fn drop_empty_columns(cols: usize, cells: Vec<Cell>) -> (usize, Vec<Cell>) {
    let mut used = vec![false; cols];
    let holds = |cell: &Cell| cell.lines.iter().any(|line| !line.text.trim().is_empty());
    for cell in cells.iter().filter(|cell| holds(cell)) {
        used[cell.col] = true;
    }
    let mut before = vec![0; cols + 1];
    for col in 0..cols {
        before[col + 1] = before[col] + usize::from(used[col]);
    }
    let kept = cells
        .into_iter()
        .filter_map(|cell| {
            let span = before[cell.col + cell.col_span] - before[cell.col];
            (span > 0).then_some(Cell {
                col: before[cell.col],
                col_span: span,
                ..cell
            })
        })
        .collect();
    (before[cols], kept)
}

fn has_leader(text: &str) -> bool {
    let mut run = 0;
    for char in text.chars().filter(|char| !char.is_whitespace()) {
        run = if char == '.' { run + 1 } else { 0 };
        if run >= LEADER_RUN {
            return true;
        }
    }
    false
}

fn stacked_lines(cells: &[&Cell], xs: &[f64]) -> Option<Vec<Vec<(usize, Line)>>> {
    let wraps = cells.iter().any(|cell| {
        cell.lines.windows(2).any(|pair| {
            pair[0].text.split_whitespace().count() >= MIN_WRAP_WORDS
                && pair[1].text.chars().next().is_some_and(char::is_lowercase)
        })
    });
    if wraps {
        return None;
    }
    let mut lines: Vec<(usize, &Line)> = cells
        .iter()
        .flat_map(|cell| cell.lines.iter().map(|line| (cell.col, line)))
        .collect();
    work::add(lines.len());
    lines.sort_by(|a, b| b.1.baseline.total_cmp(&a.1.baseline));
    let mut groups: Vec<Vec<(usize, Line)>> = Vec::new();
    let mut tops: Vec<f64> = Vec::new();
    for (col, line) in lines {
        let same = tops
            .last()
            .is_some_and(|top| top - line.baseline <= SAME_LINE * line.size);
        match groups.last_mut() {
            Some(group) if same => group.push((col, line.clone())),
            _ => {
                tops.push(line.baseline);
                groups.push(vec![(col, line.clone())]);
            }
        }
    }
    let columns = cells.len();
    let typical = median(tops.windows(2).map(|pair| pair[0] - pair[1]));
    let distinct = |group: &Vec<(usize, Line)>| {
        let mut cols: Vec<usize> = group.iter().map(|(col, _)| *col).collect();
        cols.sort_unstable();
        cols.dedup();
        cols.len()
    };
    let mut rows: Vec<Vec<(usize, Line)>> = Vec::new();
    let mut last_top = f64::NAN;
    let mut below = vec![f64::INFINITY; tops.len()];
    for at in (1..tops.len()).rev() {
        below[at - 1] = below[at].min(tops[at - 1] - tops[at]);
    }
    let mut heading = true;
    for ((group, top), body) in groups.into_iter().zip(tops).zip(below) {
        let closer = last_top - top < WRAP_PITCH * typical;
        let heads = heading && rows.len() == 1 && closer && last_top - top < body;
        heading = heading && (heads || rows.is_empty());
        let wraps = heads
            || distinct(&group) < columns
                && (closer
                    || rows.last().is_some_and(|row| {
                        group.iter().all(|(col, line)| {
                            row.iter()
                                .rev()
                                .find(|(above, _)| above == col)
                                .is_some_and(|(_, above)| above.is_full_before(line, xs[col + 1]))
                        })
                    }));
        match rows.last_mut() {
            Some(row) if wraps => row.extend(group),
            _ => rows.push(group),
        }
        last_top = top;
    }
    let whole = rows.iter().filter(|row| distinct(row) == columns).count();
    let partial = rows.iter().all(|row| distinct(row) >= MIN_COLUMNS);
    let entries = rows.iter().all(|row| {
        row.iter()
            .any(|(_, line)| has_leader(&line.text) || is_number(line.text.trim()))
    });
    let needed = match entries {
        true => MIN_ENTRY_ROWS,
        false => MIN_STACKED_ROWS,
    };
    (columns >= MIN_COLUMNS && whole >= needed && partial).then_some(rows)
}

fn unstack(rows: usize, cells: Vec<Cell>, xs: &[f64]) -> (usize, Vec<Cell>) {
    let mut out: Vec<Cell> = Vec::with_capacity(cells.len());
    let tall: Vec<&Cell> = cells.iter().filter(|cell| cell.row_span > 1).collect();
    let mut shift = 0;
    let mut at = 0;
    for row in 0..rows {
        let start = at;
        while at < cells.len() && cells[at].row == row {
            at += 1;
        }
        let band: Vec<&Cell> = cells[start..at]
            .iter()
            .filter(|cell| !cell.lines.is_empty())
            .collect();
        let spanned = band.iter().any(|cell| cell.col_span > 1)
            || tall
                .iter()
                .any(|cell| cell.row <= row && row < cell.row + cell.row_span);
        let split = match spanned {
            true => None,
            false => stacked_lines(&band, xs),
        };
        match split {
            Some(groups) => {
                let count = groups.len();
                for (k, group) in groups.into_iter().enumerate() {
                    let mut stacked: Vec<Cell> = Vec::new();
                    for (col, line) in group {
                        match stacked.iter_mut().find(|cell| cell.col == col) {
                            Some(cell) => cell.lines.push(line),
                            None => stacked.push(Cell {
                                row: row + shift + k,
                                col,
                                row_span: 1,
                                col_span: 1,
                                lines: vec![line],
                            }),
                        }
                    }
                    stacked.sort_by_key(|cell| cell.col);
                    out.extend(stacked);
                }
                shift += count - 1;
            }
            None => out.extend(cells[start..at].iter().map(|cell| Cell {
                row: cell.row + shift,
                ..cell.clone()
            })),
        }
    }
    (rows + shift, out)
}

#[cfg(test)]
#[path = "tables.test.rs"]
mod tests;
