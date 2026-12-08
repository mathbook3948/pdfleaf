use crate::layout::Block;
use crate::work;

const MIN_COLUMN_GAP: f64 = 0.8;
const MAX_DEPTH: usize = 64;
const SAME_BASELINE: f64 = 0.4;
const MIN_SHARED_ROWS: usize = 3;
const MIN_UNEVEN_ROWS: usize = 2;
const SHARED_ROWS_SHARE: (usize, usize) = (3, 4);

/// Puts blocks in reading order with a recursive XY cut: a region splits at its leftmost
/// vertical gap that no block crosses and that is wide enough to be a column gap, giving
/// columns read left to right, and where it has no such gap, at its topmost horizontal gap,
/// giving bands read top to bottom. When `rows` is set, a region whose blocks on the two sides of
/// that gap start on shared baselines, as the terms and descriptions of a list do, is cut into
/// bands first, so it reads row by row.
pub(crate) fn reading_order(blocks: Vec<Block>, rows: bool) -> Vec<Block> {
    let mut ordered = Vec::with_capacity(blocks.len());
    cut(blocks, rows, 0, &mut ordered);
    ordered
}

fn cut(blocks: Vec<Block>, rows: bool, depth: usize, ordered: &mut Vec<Block>) {
    work::add(blocks.len());
    if blocks.len() <= 1 || depth >= MAX_DEPTH {
        ordered.extend(sorted(blocks));
        return;
    }
    let size = typical_size(&blocks);
    let min_gap = MIN_COLUMN_GAP * size;
    let columns = first_gap(
        blocks
            .iter()
            .map(|block| (block.rect().x0, block.rect().x1)),
        min_gap,
    );
    let bands = first_gap(
        blocks
            .iter()
            .map(|block| (-block.rect().y1, -block.rect().y0)),
        0.0,
    )
    .map(|edge| -edge);
    let by_rows = rows && bands.is_some() && columns.is_some_and(|x| shares_rows(&blocks, x, size));
    if let (Some(x), false) = (columns, by_rows) {
        let (left, right) = blocks.into_iter().partition(|block| block.rect().x1 <= x);
        cut(left, rows, depth + 1, ordered);
        cut(right, rows, depth + 1, ordered);
        return;
    }
    if let Some(y) = bands {
        let (below, above) = blocks.into_iter().partition(|block| block.rect().y1 <= y);
        cut(above, rows, depth + 1, ordered);
        cut(below, rows, depth + 1, ordered);
        return;
    }
    ordered.extend(sorted(blocks));
}

fn shares_rows(blocks: &[Block], x: f64, size: f64) -> bool {
    work::add(blocks.len());
    let mut sides: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for block in blocks.iter().filter_map(Block::as_text) {
        if let Some(first) = block.lines.first() {
            sides[usize::from(block.rect.x1 > x)].push((first.baseline, block.rect.height()));
        }
    }
    for side in &mut sides {
        side.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let tolerance = SAME_BASELINE * size;
    let [left, right] = &sides;
    let (mut a, mut b, mut shared, mut uneven) = (0, 0, 0, 0);
    while a < left.len() && b < right.len() {
        let apart = left[a].0 - right[b].0;
        if apart.abs() <= tolerance {
            shared += 1;
            uneven += usize::from((left[a].1 - right[b].1).abs() > size);
            a += 1;
            b += 1;
        } else if apart > 0.0 {
            a += 1;
        } else {
            b += 1;
        }
    }
    let most = left.len().max(right.len());
    (shared >= MIN_SHARED_ROWS || uneven >= MIN_UNEVEN_ROWS)
        && shared * SHARED_ROWS_SHARE.1 >= most * SHARED_ROWS_SHARE.0
}

fn sorted(mut blocks: Vec<Block>) -> Vec<Block> {
    blocks.sort_by(|a, b| {
        b.rect()
            .y1
            .total_cmp(&a.rect().y1)
            .then(a.rect().x0.total_cmp(&b.rect().x0))
    });
    blocks
}

fn typical_size(blocks: &[Block]) -> f64 {
    crate::layout::median(
        blocks
            .iter()
            .filter_map(Block::as_text)
            .flat_map(|block| block.lines.iter().map(|line| line.size)),
    )
    .max(1.0)
}

fn first_gap(spans: impl Iterator<Item = (f64, f64)>, min_gap: f64) -> Option<f64> {
    let mut spans: Vec<(f64, f64)> = spans.collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = f64::NEG_INFINITY;
    for (start, end) in spans {
        if reach.is_finite() && start - reach > min_gap {
            return Some(reach + (start - reach) / 2.0);
        }
        reach = reach.max(end);
    }
    None
}

#[cfg(test)]
#[path = "order.test.rs"]
mod tests;
