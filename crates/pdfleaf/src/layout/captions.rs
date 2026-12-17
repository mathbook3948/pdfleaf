use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::order::Item;
use crate::work;

#[derive(Clone, Copy)]
enum Side {
    Above,
    Below,
}

fn gap(block: &Rect, picture: &Rect, side: Side) -> Option<f64> {
    match side {
        Side::Above => (picture.y0 >= block.y1).then_some(picture.y0 - block.y1),
        Side::Below => (picture.y1 <= block.y0).then_some(block.y0 - picture.y1),
    }
}

struct Texts {
    by_top: Vec<usize>,
    by_bottom: Vec<usize>,
}

impl Texts {
    fn new(items: &[Item]) -> Texts {
        let rect = |at: usize| items[at].rect();
        let mut by_top: Vec<usize> = (0..items.len())
            .filter(|&at| {
                items[at]
                    .as_text()
                    .is_some_and(|block| !block.lines.is_empty())
            })
            .collect();
        let mut by_bottom = by_top.clone();
        by_top.sort_by(|a, b| rect(*a).y0.total_cmp(&rect(*b).y0));
        by_bottom.sort_by(|a, b| rect(*a).y1.total_cmp(&rect(*b).y1));
        Texts { by_top, by_bottom }
    }

    fn beyond(&self, items: &[Item], at: usize, side: Side) -> Option<(usize, f64)> {
        let block = items[at].rect();
        let overlaps =
            |other: &usize| *other != at && items[*other].rect().horizontal_overlap(&block) > 0.0;
        match side {
            Side::Above => {
                let end = self
                    .by_bottom
                    .partition_point(|other| items[*other].rect().y1 <= block.y0);
                let found = self.by_bottom[..end].iter().rev().position(overlaps);
                work::add(found.map_or(end, |found| found + 1));
                let other = self.by_bottom[end - found? - 1];
                Some((other, block.y0 - items[other].rect().y1))
            }
            Side::Below => {
                let start = self
                    .by_top
                    .partition_point(|other| items[*other].rect().y0 < block.y1);
                let found = self.by_top[start..].iter().position(overlaps);
                work::add(found.map_or(self.by_top.len() - start, |found| found + 1));
                let other = self.by_top[start + found?];
                Some((other, items[other].rect().y0 - block.y1))
            }
        }
    }
}

fn slack(block: &TextBlock) -> Option<f64> {
    block
        .lines
        .windows(2)
        .map(|pair| {
            let (above, below) = (pair[0].rect, pair[1].rect);
            (above.y0.max(below.y0) - above.y1.min(below.y1)).max(0.0)
        })
        .reduce(f64::max)
}

/// Marks the blocks that read as the caption of a free picture. On each side of a picture, the
/// nearest block that overlaps it horizontally, with no such block between them, is a caption
/// when its gap to the picture is no more than its gap to the nearest text beyond it, or when
/// nothing lies beyond it.
///
/// Two gaps count as equal when they differ by less than the slack of the block, the largest
/// space between two of its consecutive lines, which is the room the layout leaves between lines
/// that touch by design, so a smaller difference is rounding and not evidence. A block of one
/// line has no such space, so it takes the slack of the block beyond it, set by the same
/// document, and none when that is a single line too.
pub(super) fn mark(items: &mut [Item]) {
    let pictures: Vec<Rect> = items
        .iter()
        .filter_map(|item| match item {
            Item::Obstacle(rect) => Some(*rect),
            _ => None,
        })
        .collect();
    work::add_product(pictures.len(), items.len());
    let texts = Texts::new(items);
    let mut against = vec![false; items.len()];
    for picture in &pictures {
        for side in [Side::Above, Side::Below] {
            let near: Vec<(usize, f64, f64)> = texts
                .by_top
                .iter()
                .filter_map(|&at| {
                    let block = items[at].as_text()?;
                    (block.rect.horizontal_overlap(picture) > 0.0)
                        .then(|| gap(&block.rect, picture, side))
                        .flatten()
                        .map(|gap| (at, gap, gap + block.rect.y1 - block.rect.y0))
                })
                .collect();
            let nearest_far = near.iter().map(|near| near.2).fold(f64::INFINITY, f64::min);
            for &(at, gap, _) in near.iter().filter(|near| near.1 <= nearest_far) {
                let Some(block) = items[at].as_text() else {
                    continue;
                };
                let beyond = texts.beyond(items, at, side);
                let room = slack(block)
                    .or_else(|| beyond.and_then(|(other, _)| slack(items[other].as_text()?)))
                    .unwrap_or(0.0);
                let apart = beyond.map_or(f64::INFINITY, |(_, apart)| apart);
                against[at] |= gap <= apart + room;
            }
        }
    }
    for (item, against) in items.iter_mut().zip(against) {
        if let Item::Block(crate::layout::Block::Text(block)) = item {
            block.captions = against;
        }
    }
}
