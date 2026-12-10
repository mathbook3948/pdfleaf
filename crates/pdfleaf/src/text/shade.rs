use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::Shading;
use crate::text::ink::Ink;
use crate::work;

const SHARED_EDGE: f64 = 2.0;
const MIN_GRID_CELLS: usize = 4;
const MIN_GRID_EDGES: usize = 3;
const MIN_BANDS: usize = 3;
const MIN_SHAPES: usize = if MIN_BANDS < MIN_GRID_CELLS {
    MIN_BANDS
} else {
    MIN_GRID_CELLS
};

/// A filled upright rectangle too thick to be a ruling, with the color it is painted in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shade {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) x1: f64,
    pub(super) y1: f64,
    pub(super) ink: Ink,
}

#[derive(Clone, Copy)]
struct Cell {
    span: [(f64, f64); 2],
    edge: [(usize, usize); 2],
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

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.parent[a.max(b)] = a.min(b);
    }
}

/// What the shaded rectangles of a page show of tables.
///
/// Rectangles that tile a region without a hole, at least two rows of cells in at least two
/// columns that share their edges, give the edges of their cells as `grids`. Three or more
/// rectangles of one width that stack one above another and repeat a color, as the shaded rows
/// of a zebra table do, give their top and bottom edges as `bands`. A lone box, a pair of boxes,
/// a backdrop that holds the others, and the segments of a bar that are all of different colors
/// give none.
pub(super) fn shading(shades: &[Shade]) -> Shading {
    let cells = cells_of(shades);
    let mut out = Shading::default();
    if cells.len() < MIN_SHAPES {
        return out;
    }
    let mut gridded = vec![false; cells.len()];
    for group in grids(&cells) {
        for at in group {
            gridded[at] = true;
            out.grids.extend(edges_of(&cells[at]));
            out.tiles.push(box_of(&cells[at]));
        }
    }
    for chain in stacks(&cells, shades, &gridded) {
        for at in chain {
            let [(left, right), (bottom, top)] = cells[at].span;
            out.tiles.push(box_of(&cells[at]));
            for y in [bottom, top] {
                out.bands.push(Ruling {
                    orientation: Orientation::Horizontal,
                    at: y,
                    from: left,
                    to: right,
                });
            }
        }
    }
    out
}

fn cluster(values: impl Iterator<Item = f64>, count: usize) -> Vec<usize> {
    let mut sorted: Vec<(usize, f64)> = values.enumerate().collect();
    work::add(sorted.len());
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut ids = vec![0; count];
    let (mut id, mut base) = (0, f64::NAN);
    for (slot, value) in sorted {
        if base.is_nan() {
            base = value;
        } else if value - base > SHARED_EDGE {
            id += 1;
            base = value;
        }
        ids[slot] = id;
    }
    ids
}

fn cells_of(shades: &[Shade]) -> Vec<Cell> {
    let count = shades.len();
    let xs = cluster(
        shades.iter().flat_map(|shade| [shade.x0, shade.x1]),
        2 * count,
    );
    let ys = cluster(
        shades.iter().flat_map(|shade| [shade.y0, shade.y1]),
        2 * count,
    );
    shades
        .iter()
        .enumerate()
        .map(|(at, shade)| Cell {
            span: [(shade.x0, shade.x1), (shade.y0, shade.y1)],
            edge: [(xs[2 * at], xs[2 * at + 1]), (ys[2 * at], ys[2 * at + 1])],
        })
        .collect()
}

fn box_of(cell: &Cell) -> [f64; 4] {
    let [(left, right), (bottom, top)] = cell.span;
    [left, bottom, right, top]
}

fn edges_of(cell: &Cell) -> [Ruling; 4] {
    let [(left, right), (bottom, top)] = cell.span;
    let horizontal = |at: f64| Ruling {
        orientation: Orientation::Horizontal,
        at,
        from: left,
        to: right,
    };
    let vertical = |at: f64| Ruling {
        orientation: Orientation::Vertical,
        at,
        from: bottom,
        to: top,
    };
    [
        horizontal(bottom),
        horizontal(top),
        vertical(left),
        vertical(right),
    ]
}

struct Reach {
    start: f64,
    end: f64,
    side: usize,
    at: usize,
}

fn neighbours(cells: &[Cell], axis: usize, sets: &mut Sets, joined: &mut [[bool; 2]]) {
    let across = 1 - axis;
    let mut edges: Vec<(usize, Reach)> = Vec::with_capacity(2 * cells.len());
    for (at, cell) in cells.iter().enumerate() {
        let (start, end) = cell.span[across];
        edges.push((
            cell.edge[axis].1,
            Reach {
                start,
                end,
                side: 0,
                at,
            },
        ));
        edges.push((
            cell.edge[axis].0,
            Reach {
                start,
                end,
                side: 1,
                at,
            },
        ));
    }
    work::add(edges.len());
    edges.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.start.total_cmp(&b.1.start)));
    for same_edge in edges.chunk_by(|a, b| a.0 == b.0) {
        let mut active: [Vec<&Reach>; 2] = [Vec::new(), Vec::new()];
        for (_, item) in same_edge {
            let other = &mut active[1 - item.side];
            other.retain(|held| held.end - item.start > SHARED_EDGE);
            work::add(other.len() + 1);
            for held in other.iter() {
                sets.union(item.at, held.at);
                joined[held.at][axis] = true;
                joined[item.at][axis] = true;
            }
            if let Some(longest) = other.iter().copied().max_by(|a, b| a.end.total_cmp(&b.end)) {
                other.clear();
                other.push(longest);
            }
            active[item.side].push(item);
        }
    }
}

fn grids(cells: &[Cell]) -> Vec<Vec<usize>> {
    let mut sets = Sets::new(cells.len());
    let mut joined = vec![[false; 2]; cells.len()];
    neighbours(cells, 0, &mut sets, &mut joined);
    neighbours(cells, 1, &mut sets, &mut joined);
    let mut members: Vec<(usize, usize)> = (0..cells.len()).map(|at| (sets.find(at), at)).collect();
    work::add(members.len());
    members.sort_unstable();
    let mut out = Vec::new();
    for group in members.chunk_by(|a, b| a.0 == b.0) {
        let at: Vec<usize> = group.iter().map(|(_, at)| *at).collect();
        let sharing = |axis: usize| at.iter().any(|cell| joined[*cell][axis]);
        let count = |axis: usize| {
            let mut ids: Vec<usize> = at
                .iter()
                .flat_map(|cell| [cells[*cell].edge[axis].0, cells[*cell].edge[axis].1])
                .collect();
            ids.sort_unstable();
            ids.dedup();
            ids.len()
        };
        if at.len() >= MIN_GRID_CELLS
            && sharing(0)
            && sharing(1)
            && count(0) >= MIN_GRID_EDGES
            && count(1) >= MIN_GRID_EDGES
            && tiles(cells, &at)
        {
            out.push(at);
        }
    }
    out
}

fn tiles(cells: &[Cell], group: &[usize]) -> bool {
    let ranks = |axis: usize| {
        let mut ids: Vec<usize> = group
            .iter()
            .flat_map(|at| [cells[*at].edge[axis].0, cells[*at].edge[axis].1])
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    let (xs, ys) = (ranks(0), ranks(1));
    let rank = |ids: &[usize], id: usize| ids.partition_point(|seen| *seen < id);
    work::add(group.len());
    let covered: usize = group
        .iter()
        .map(|at| {
            let [(x0, x1), (y0, y1)] = cells[*at].edge;
            (rank(&xs, x1) - rank(&xs, x0)) * (rank(&ys, y1) - rank(&ys, y0))
        })
        .sum();
    covered == (xs.len() - 1) * (ys.len() - 1)
}

fn repeats(shades: &[Shade], chain: &[usize]) -> bool {
    work::add(chain.len());
    (1..chain.len()).any(|at| {
        let here = shades[chain[at]].ink;
        (1..=2).any(|back| at >= back && shades[chain[at - back]].ink.matches(here))
    })
}

fn stacks(cells: &[Cell], shades: &[Shade], gridded: &[bool]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..cells.len()).filter(|at| !gridded[*at]).collect();
    work::add(order.len());
    order.sort_by(|a, b| {
        cells[*a].edge[0]
            .cmp(&cells[*b].edge[0])
            .then(cells[*a].span[1].0.total_cmp(&cells[*b].span[1].0))
    });
    let mut out = Vec::new();
    for same_width in order.chunk_by(|a, b| cells[*a].edge[0] == cells[*b].edge[0]) {
        let mut chain: Vec<usize> = Vec::new();
        for at in same_width {
            let clear = chain
                .last()
                .is_none_or(|last| cells[*last].span[1].1 - cells[*at].span[1].0 <= SHARED_EDGE);
            if !clear {
                if chain.len() >= MIN_BANDS && repeats(shades, &chain) {
                    out.push(std::mem::take(&mut chain));
                }
                chain.clear();
            }
            chain.push(*at);
        }
        if chain.len() >= MIN_BANDS && repeats(shades, &chain) {
            out.push(chain);
        }
    }
    out
}

#[cfg(test)]
#[path = "shade.test.rs"]
mod tests;
