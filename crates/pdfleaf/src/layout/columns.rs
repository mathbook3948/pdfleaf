use std::collections::BTreeSet;

use crate::text::Direction;
use crate::text::TextChar;
use crate::work;

const FILLS_CELL: f64 = 0.9;
const SAME_SIZE: f64 = 0.8;
const SAME_COLUMN: f64 = 0.3;
const STEP_MIN: f64 = 0.25;
const STEP_MAX: f64 = 1.25;
const SOLID_STACK: usize = 4;
const SHORT_STACK: usize = 2;
const NEIGHBOUR_REACH: f64 = 1.0;
const SEAM: f64 = 0.25;
const COLUMN_SPREAD: f64 = 0.4;
const SHARED_EXTENT: f64 = 0.6;
const ABREAST_SIZE_RATIO: f64 = 1.25;
const CELL_REACH: f64 = 2.0;

fn log_steps(len: usize) -> usize {
    (usize::BITS - len.leading_zeros()) as usize + 1
}

fn is_upright_cell(char: &TextChar) -> bool {
    char.direction == Direction::Rightward
        && !char.vertical
        && char.size > 0.0
        && char.x1 - char.x0 >= FILLS_CELL * char.size
        && finite(char)
}

fn is_column_glyph(char: &TextChar) -> bool {
    char.vertical && char.direction == Direction::Downward && char.size > 0.0 && finite(char)
}

fn finite(char: &TextChar) -> bool {
    [char.x0, char.y0, char.x1, char.y1, char.size]
        .iter()
        .all(|value| value.is_finite())
}

fn center_x(char: &TextChar) -> f64 {
    match char.vertical {
        true => char.origin_x,
        false => (char.x0 + char.x1) / 2.0,
    }
}

#[derive(Clone, Copy)]
enum Step {
    Down,
    No,
}

fn step_between(last: &TextChar, next: &TextChar) -> Step {
    let size = last.size.max(next.size);
    let same_size = last.size.min(next.size) >= SAME_SIZE * size;
    let same_column = (center_x(last) - center_x(next)).abs() <= SAME_COLUMN * size;
    let drop = last.y1 - next.y1;
    if !same_size || !same_column {
        return Step::No;
    }
    match drop >= STEP_MIN * size && drop <= STEP_MAX * size {
        true => Step::Down,
        false => Step::No,
    }
}

struct Stack {
    from: usize,
    to: usize,
    cells: usize,
}

fn stacks(chars: &[TextChar]) -> Vec<Stack> {
    work::add(chars.len());
    let mut found = Vec::new();
    let mut open: Option<Stack> = None;
    let mut last = 0;
    for (index, char) in chars.iter().enumerate() {
        let upright = is_upright_cell(char);
        if !upright && !is_column_glyph(char) {
            found.extend(open.take());
            continue;
        }
        let continues = match &open {
            Some(_) => step_between(&chars[last], char),
            None => Step::No,
        };
        match (continues, open.as_mut()) {
            (Step::Down, Some(stack)) => {
                stack.to = index + 1;
                stack.cells += usize::from(upright);
                last = index;
            }
            _ => {
                found.extend(open.take());
                open = Some(Stack {
                    from: index,
                    to: index + 1,
                    cells: usize::from(upright),
                });
                last = index;
            }
        }
    }
    found.extend(open);
    found
}

struct Reach {
    high: Vec<f64>,
    size: usize,
}

impl Reach {
    fn new(len: usize) -> Reach {
        let size = len.max(1).next_power_of_two();
        Reach {
            high: vec![f64::NEG_INFINITY; 2 * size],
            size,
        }
    }

    fn set(&mut self, at: usize, value: f64) {
        let mut node = at + self.size;
        self.high[node] = value;
        while node > 1 {
            node /= 2;
            self.high[node] = self.high[2 * node].max(self.high[2 * node + 1]);
        }
    }

    fn highest(&self, from: usize, to: usize) -> f64 {
        let (mut low, mut top) = (from + self.size, to + self.size);
        let mut best = f64::NEG_INFINITY;
        while low < top {
            if low % 2 == 1 {
                best = best.max(self.high[low]);
                low += 1;
            }
            if top % 2 == 1 {
                top -= 1;
                best = best.max(self.high[top]);
            }
            low /= 2;
            top /= 2;
        }
        best
    }
}

struct Window {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

fn holds_a_point(points: &[(f64, f64)], windows: &[Window]) -> Vec<bool> {
    work::add_product(
        points.len() + windows.len(),
        log_steps(points.len() + windows.len()),
    );
    work::add_product(windows.len(), log_steps(points.len()));
    let mut by_y: Vec<usize> = (0..points.len()).collect();
    by_y.sort_by(|a, b| points[*a].1.total_cmp(&points[*b].1));
    let mut rank = vec![0; points.len()];
    for (position, point) in by_y.iter().enumerate() {
        rank[*point] = position;
    }
    let ys: Vec<f64> = by_y.iter().map(|point| points[*point].1).collect();
    let mut by_x: Vec<usize> = (0..points.len()).collect();
    by_x.sort_by(|a, b| points[*a].0.total_cmp(&points[*b].0));
    let mut order: Vec<usize> = (0..windows.len()).collect();
    order.sort_by(|a, b| windows[*a].x1.total_cmp(&windows[*b].x1));
    let mut reach = Reach::new(points.len());
    let mut found = vec![false; windows.len()];
    let mut inserted = 0;
    for window in order {
        let window_ref = &windows[window];
        while inserted < by_x.len() && points[by_x[inserted]].0 <= window_ref.x1 {
            let point = by_x[inserted];
            reach.set(rank[point], points[point].0);
            inserted += 1;
        }
        let from = ys.partition_point(|y| *y < window_ref.y0);
        let to = ys.partition_point(|y| *y <= window_ref.y1);
        found[window] = from < to && reach.highest(from, to) >= window_ref.x0;
    }
    found
}

/// Marks the upright glyphs that stack down a column as glyphs of a vertical column.
///
/// A column is a run of glyphs the content stream shows one after another, each set about
/// one size below the last in the same place across, that fills its em cell. A short run
/// counts when it lines up with a longer one. A run with horizontal text beside most of its
/// glyphs is not a column, since that is a table or a list.
pub(super) fn mark(chars: &mut [TextChar]) {
    work::add(chars.len());
    let runs = stacks(chars);
    let solid: Vec<&Stack> = runs
        .iter()
        .filter(|stack| stack.cells >= SOLID_STACK)
        .collect();
    if solid.is_empty() {
        return;
    }
    let taken: Vec<bool> = {
        let mut taken = vec![false; chars.len()];
        for stack in runs.iter().filter(|stack| stack.cells >= SHORT_STACK) {
            taken[stack.from..stack.to].fill(true);
        }
        taken
    };
    let mut points = Vec::new();
    for (index, char) in chars.iter().enumerate() {
        if !taken[index] && is_upright_cell(char) {
            points.push(((char.x0 + char.x1) / 2.0, (char.y0 + char.y1) / 2.0));
        }
    }
    let mut windows = Vec::new();
    for stack in &solid {
        for char in &chars[stack.from..stack.to] {
            let reach = NEIGHBOUR_REACH * char.size;
            windows.push(Window {
                x0: char.x0 - reach,
                x1: char.x1 + reach,
                y0: char.y0,
                y1: char.y1,
            });
        }
    }
    work::add(points.len() + windows.len());
    let beside = holds_a_point(&points, &windows);
    let mut accepted: Vec<(usize, usize)> = Vec::new();
    let mut centers = Vec::new();
    let mut at = 0;
    for stack in &solid {
        let len = stack.to - stack.from;
        let crowded = beside[at..at + len]
            .iter()
            .filter(|beside| **beside)
            .count();
        at += len;
        if crowded * 2 < len {
            accepted.push((stack.from, stack.to));
            centers.push(center_x(&chars[stack.from]));
        }
    }
    work::add_product(centers.len(), log_steps(centers.len()));
    centers.sort_by(f64::total_cmp);
    for stack in runs
        .iter()
        .filter(|stack| (SHORT_STACK..SOLID_STACK).contains(&stack.cells))
    {
        let first = &chars[stack.from];
        let x = center_x(first);
        let near = centers.partition_point(|center| *center < x - SAME_COLUMN * first.size);
        if centers
            .get(near)
            .is_some_and(|center| *center <= x + SAME_COLUMN * first.size)
        {
            accepted.push((stack.from, stack.to));
        }
    }
    for (from, to) in accepted {
        work::add(to - from);
        let mut above: Option<f64> = None;
        for char in &mut chars[from..to] {
            if is_upright_cell(char) {
                if let Some(bottom) = above {
                    let gap = char.y1 - bottom;
                    if gap < 0.0 && -gap <= SEAM * char.size {
                        char.y1 = bottom;
                    }
                }
                char.origin_x = (char.x0 + char.x1) / 2.0;
                char.origin_y = char.y1;
                char.y0 = char.y1 - char.size;
                char.direction = Direction::Downward;
                char.vertical = true;
            }
            above = Some(char.y0);
        }
    }
}

/// Whether two glyphs of vertical columns sit side by side across the column, so that one
/// follows the other down the same column.
///
/// Their centre lines are within a share of the size of each other, or the cross-axis extents
/// of their cells overlap by most of the narrower one while their sizes are within a quarter of
/// each other, so a glyph narrower than its neighbours stays in the column it sits inside of and
/// a column whose glyphs step sideways one after another still holds together, and a large cell
/// never takes in a small glyph that merely sits inside it, nor does a cell reaching far past
/// its glyph's size.
pub(super) fn abreast(last: &TextChar, next: &TextChar) -> bool {
    if !last.vertical || !next.vertical {
        return false;
    }
    let size = last.size.max(next.size).max(1.0);
    if (next.origin_y - last.origin_y).abs() <= COLUMN_SPREAD * size {
        return true;
    }
    let (small, large) = (last.size.min(next.size), last.size.max(next.size));
    if small <= 0.0 || large > ABREAST_SIZE_RATIO * small {
        return false;
    }
    let (last_extent, next_extent) = (last.y1 - last.y0, next.y1 - next.y0);
    if last_extent > CELL_REACH * last.size || next_extent > CELL_REACH * next.size {
        return false;
    }
    let narrower = last_extent.min(next_extent);
    let shared = last.y1.min(next.y1) - last.y0.max(next.y0);
    narrower > 0.0 && shared >= SHARED_EXTENT * narrower
}

#[derive(Clone, Copy, PartialEq)]
struct Across(f64);

impl Eq for Across {}

impl PartialOrd for Across {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Across {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

fn across(char: &TextChar) -> Across {
    Across((char.y0 + char.y1) / 2.0)
}

/// Puts the glyphs of vertical columns, already turned into the frame where a column reads
/// left to right, in the order a column reads, each column along its length, the columns in
/// the order their first glyph is shown.
///
/// The glyphs are taken in order along the columns, and each joins the column whose latest
/// glyph it sits beside, so a column is followed glyph by glyph and two columns that run
/// slanted into each other's place stay two.
pub(super) fn in_columns(chars: Vec<TextChar>) -> Vec<TextChar> {
    work::add_product(2 * chars.len(), log_steps(chars.len()));
    let mut along: Vec<usize> = (0..chars.len()).collect();
    along.sort_by(|a, b| chars[*a].x0.total_cmp(&chars[*b].x0));
    let mut column = vec![0; chars.len()];
    let mut first_shown: Vec<usize> = Vec::new();
    let mut latest: Vec<usize> = Vec::new();
    let mut open: BTreeSet<(Across, usize)> = BTreeSet::new();
    for index in along {
        let here = across(&chars[index]);
        let below = open.range(..(here, 0)).next_back();
        let above = open.range((here, 0)..).next();
        let beside = [below, above]
            .into_iter()
            .flatten()
            .filter(|(_, id)| abreast(&chars[latest[*id]], &chars[index]))
            .min_by(|a, b| (a.0.0 - here.0).abs().total_cmp(&(b.0.0 - here.0).abs()))
            .copied();
        let id = match beside {
            Some((key, id)) => {
                open.remove(&(key, id));
                first_shown[id] = first_shown[id].min(index);
                latest[id] = index;
                id
            }
            None => {
                first_shown.push(index);
                latest.push(index);
                first_shown.len() - 1
            }
        };
        open.insert((here, id));
        column[index] = id;
    }
    let mut order: Vec<usize> = (0..chars.len()).collect();
    order.sort_by(|a, b| {
        first_shown[column[*a]]
            .cmp(&first_shown[column[*b]])
            .then(chars[*a].x0.total_cmp(&chars[*b].x0))
    });
    let mut slots: Vec<Option<TextChar>> = chars.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

#[cfg(test)]
#[path = "columns.test.rs"]
mod tests;
