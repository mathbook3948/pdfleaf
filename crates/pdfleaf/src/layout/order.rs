use crate::layout::Block;
use crate::work;

const MIN_COLUMN_GAP: f64 = 0.8;
const MAX_DEPTH: usize = 64;

/// Puts blocks in reading order with a recursive XY cut: a region splits at its leftmost
/// vertical gap that no block crosses and that is wide enough to be a column gap, giving
/// columns read left to right, and where it has no such gap, at its topmost horizontal gap,
/// giving bands read top to bottom.
pub(crate) fn reading_order(blocks: Vec<Block>) -> Vec<Block> {
    let mut ordered = Vec::with_capacity(blocks.len());
    cut(blocks, 0, &mut ordered);
    ordered
}

fn cut(blocks: Vec<Block>, depth: usize, ordered: &mut Vec<Block>) {
    work::add(blocks.len());
    if blocks.len() <= 1 || depth >= MAX_DEPTH {
        ordered.extend(sorted(blocks));
        return;
    }
    let min_gap = MIN_COLUMN_GAP * typical_size(&blocks);
    let columns = first_gap(
        blocks
            .iter()
            .map(|block| (block.rect().x0, block.rect().x1)),
        min_gap,
    );
    if let Some(x) = columns {
        let (left, right) = blocks.into_iter().partition(|block| block.rect().x1 <= x);
        cut(left, depth + 1, ordered);
        cut(right, depth + 1, ordered);
        return;
    }
    let bands = first_gap(
        blocks
            .iter()
            .map(|block| (-block.rect().y1, -block.rect().y0)),
        0.0,
    );
    if let Some(y) = bands.map(|edge| -edge) {
        let (below, above) = blocks.into_iter().partition(|block| block.rect().y1 <= y);
        cut(above, depth + 1, ordered);
        cut(below, depth + 1, ordered);
        return;
    }
    ordered.extend(sorted(blocks));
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
