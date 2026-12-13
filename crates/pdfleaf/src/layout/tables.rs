use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::aligned::MAX_LINE_PITCH;
use crate::layout::aligned::number_count;
use crate::layout::join_inline;
use crate::layout::lines;
use crate::layout::lines::LineCount;
use crate::layout::lines::Siblings;
use crate::layout::median;
use crate::layout::panels;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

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
const MIN_LEADER_ROWS: usize = 2;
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

impl Table {
    /// The text and styles of each grid cell, row by row, with the cells a spanning cell covers empty.
    pub(crate) fn rows(&self) -> Vec<Vec<Inline>> {
        let mut grid = vec![vec![Inline::default(); self.cols]; self.rows];
        for cell in &self.cells {
            grid[cell.row][cell.col] = join_inline(&cell.lines);
        }
        grid
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) at: f64,
    pub(super) from: f64,
    pub(super) to: f64,
}

pub(super) fn joined(rulings: &[Ruling], orientation: Orientation) -> Vec<Segment> {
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
    Some(Grid {
        xs,
        ys,
        regions: regions.0,
        owner: regions.1,
        reach,
    })
}

impl Grid {
    fn extended(&self, index: &GlyphIndex, tests: &mut usize) -> Option<Grid> {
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
        let mut regions: Vec<Region> = self
            .regions
            .iter()
            .map(|region| Region {
                row: region.row + shift_row,
                col: region.col + shift_col,
                ..*region
            })
            .collect();
        let mut owner = vec![usize::MAX; rows * cols];
        for row in 0..self.rows() {
            for col in 0..self.cols() {
                owner[(row + shift_row) * cols + col + shift_col] =
                    self.owner[row * self.cols() + col];
            }
        }
        for row in 0..rows {
            for col in 0..cols {
                if owner[row * cols + col] == usize::MAX {
                    owner[row * cols + col] = regions.len();
                    regions.push(Region {
                        row,
                        col,
                        row_span: 1,
                        col_span: 1,
                    });
                }
            }
        }
        Some(Grid {
            xs,
            ys,
            regions,
            owner,
            reach: Reach::default(),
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
pub(crate) fn detect(rulings: &[Ruling], chars: &mut Vec<TextChar>, siblings: &Siblings) -> Found {
    let horizontals = joined(rulings, Orientation::Horizontal);
    let verticals = joined(rulings, Orientation::Vertical);
    let mut grids: Vec<Grid> = components(&horizontals, &verticals)
        .iter()
        .filter_map(|(hs, vs)| grid_of(hs, vs))
        .collect();
    if grids.is_empty() {
        return Found::default();
    }
    grids.sort_by(|a, b| a.area().total_cmp(&b.area()));
    let mut index = GlyphIndex::new(chars);
    let mut slots: Vec<Option<TextChar>> = chars.drain(..).map(Some).collect();
    let mut found = Found::default();
    let mut tests = 0;
    for grid in &grids {
        if tests >= MAX_CLAIM_TESTS {
            break;
        }
        let wider = grid.extended(&index, &mut tests);
        let grid = wider.as_ref().unwrap_or(grid);
        match claim(grid, siblings, &mut index, &mut slots, &mut tests) {
            Some(Claimed::Table(table)) => found.tables.push(table),
            Some(Claimed::Panels(panels)) => found.panels.push(panels),
            None => {}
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
    siblings: &Siblings,
    index: &mut GlyphIndex,
    slots: &mut [Option<TextChar>],
    tests: &mut usize,
) -> Option<Claimed> {
    let (left, right) = (grid.xs[0], grid.xs[grid.cols()]);
    let whole = Window {
        left,
        right,
        bottom: grid.ys[grid.rows()],
        top: grid.ys[0],
    };
    let total = index.count_text(&whole, tests);
    if total == 0 {
        return None;
    }
    let mut first = None;
    index.walk(&whole, Wanted::Text, tests, &mut |glyph| {
        first = Some(glyph);
        false
    });
    let (x, y) = index.center_of(first?);
    let region = grid.region_at(x, y)?;
    if index.count_text(&grid.regions[region].window(grid), tests) == total {
        return None;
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
        return None;
    }
    let built: Vec<Vec<Line>> = members
        .iter()
        .map(|indices| {
            let chars: Vec<TextChar> = indices
                .iter()
                .filter_map(|index| slots[*index].clone())
                .filter(|char| !char.is_bullet())
                .collect();
            lines::build_with(&chars, siblings)
        })
        .collect();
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
        return Some(Claimed::Panels(Panels {
            rect: Rect {
                x0: left,
                y0: grid.ys[grid.rows()],
                x1: right,
                y1: grid.ys[0],
            },
            lines,
            depths: None,
        }));
    }
    let head = if has_header(grid, &built) {
        None
    } else {
        header_above(grid, siblings, index, slots, tests)
    };
    let shift = usize::from(head.is_some());
    let mut cells: Vec<Cell> = head.iter().flat_map(|head| head.cells.clone()).collect();
    cells.extend(grid.regions.iter().zip(built).map(|(region, lines)| Cell {
        row: region.row + shift,
        col: region.col,
        row_span: region.row_span,
        col_span: region.col_span,
        lines,
    }));
    cells.sort_by_key(|cell| (cell.row, cell.col));
    let (rows, cells) = unstack(grid.rows() + shift, cells, &grid.xs);
    let (rows, cells) = merge_empty_rows(rows, cells);
    let (cols, cells) = drop_empty_columns(grid.cols(), cells);
    Some(Claimed::Table(Table {
        rect: Rect {
            x0: left,
            y0: grid.ys[grid.rows()],
            x1: right,
            y1: head.map_or(grid.ys[0], |head| head.top),
        },
        rows,
        cols,
        cells,
    }))
}

fn has_header(grid: &Grid, built: &[Vec<Line>]) -> bool {
    let figures = |lines: &Vec<Line>| lines.iter().any(|line| number_count(&line.text) > 0);
    let mut first = built
        .iter()
        .zip(&grid.regions)
        .filter(|(_, region)| region.row == 0)
        .map(|(lines, _)| lines)
        .peekable();
    if first.peek().is_none() || first.any(figures) {
        return false;
    }
    (0..grid.cols()).any(|col| {
        let mut cells = built
            .iter()
            .zip(&grid.regions)
            .filter(|(lines, region)| region.row > 0 && region.col == col && !lines.is_empty())
            .map(|(lines, _)| lines)
            .peekable();
        cells.peek().is_some() && cells.all(figures)
    })
}

struct Head {
    cells: Vec<Cell>,
    top: f64,
}

fn column_of(grid: &Grid, line: &Line) -> Option<usize> {
    let col = grid
        .xs
        .partition_point(|edge| *edge <= line.rect.x0 + TOLERANCE);
    let col = col.checked_sub(1).filter(|col| *col < grid.cols())?;
    (line.rect.x1 <= grid.xs[col + 1] + TOLERANCE).then_some(col)
}

fn lines_above(
    top: f64,
    reach: f64,
    siblings: &Siblings,
    index: &GlyphIndex,
    slots: &[Option<TextChar>],
    tests: &mut usize,
) -> (Vec<usize>, Vec<Line>) {
    let window = Window {
        left: f64::NEG_INFINITY,
        right: f64::INFINITY,
        bottom: top,
        top: top + reach,
    };
    let mut above: Vec<usize> = Vec::new();
    index.walk(&window, Wanted::Any, tests, &mut |glyph| {
        above.push(glyph);
        true
    });
    above.sort_unstable();
    let chars: Vec<TextChar> = above
        .iter()
        .filter_map(|glyph| slots[*glyph].clone())
        .filter(|char| !char.is_bullet())
        .collect();
    (above, lines::build_with(&chars, siblings))
}

fn header_above(
    grid: &Grid,
    siblings: &Siblings,
    index: &mut GlyphIndex,
    slots: &mut [Option<TextChar>],
    tests: &mut usize,
) -> Option<Head> {
    let top = grid.ys[0];
    let reach = top - grid.ys[1];
    let (above, lines) = lines_above(top, reach, siblings, index, slots, tests);
    let nearest = lines
        .iter()
        .map(|line| line.baseline)
        .fold(f64::INFINITY, f64::min);
    let mut row: Vec<&Line> = lines
        .iter()
        .filter(|line| (line.baseline - nearest).abs() <= SAME_LINE * line.size)
        .collect();
    row.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    let cols: Vec<usize> = row
        .iter()
        .map(|line| column_of(grid, line))
        .collect::<Option<_>>()?;
    if row.len() < 2 || cols.windows(2).any(|pair| pair[0] >= pair[1]) {
        return None;
    }
    let size = row.iter().map(|line| line.size).fold(0.0, f64::max);
    let wider = reach + MAX_LINE_PITCH * size;
    let (_, taller) = lines_above(top, wider, siblings, index, slots, tests);
    let wraps = taller.iter().any(|line| {
        let pitch = line.baseline - nearest;
        pitch > 0.0
            && pitch <= MAX_LINE_PITCH * line.size
            && row
                .iter()
                .any(|cell| cell.rect.horizontal_overlap(&line.rect) > 0.0)
    });
    if wraps {
        return None;
    }
    for glyph in above {
        let (x, y) = index.center_of(glyph);
        let inside = row.iter().any(|line| {
            (line.rect.x0..=line.rect.x1).contains(&x) && (line.rect.y0..=line.rect.y1).contains(&y)
        });
        if inside {
            slots[glyph] = None;
            index.remove(glyph);
        }
    }
    let height = row.iter().map(|line| line.rect.y1).fold(top, f64::max);
    let cells = row
        .into_iter()
        .zip(cols)
        .map(|(line, col)| Cell {
            row: 0,
            col,
            row_span: 1,
            col_span: 1,
            lines: vec![line.clone()],
        })
        .collect();
    Some(Head { cells, top: height })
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
    let leaders = rows
        .iter()
        .all(|row| row.iter().any(|(_, line)| has_leader(&line.text)));
    let needed = match leaders {
        true => MIN_LEADER_ROWS,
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
