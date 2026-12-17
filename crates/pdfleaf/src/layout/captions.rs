use crate::layout::Rect;
use crate::layout::order::Item;
use crate::work;

const REACH: f64 = 2.0;
const SLACK: f64 = 0.5;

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

/// Marks the blocks that sit against a picture: those that overlap a free picture horizontally
/// and lie above or below it, close enough that no line of text can stand between them. Of the
/// blocks on one side of a picture, only those about as near to it as the nearest are marked.
pub(super) fn mark(items: &mut [Item]) {
    let pictures: Vec<Rect> = items
        .iter()
        .filter_map(|item| match item {
            Item::Obstacle(rect) => Some(*rect),
            _ => None,
        })
        .collect();
    work::add_product(pictures.len(), items.len());
    let mut against = vec![false; items.len()];
    for picture in &pictures {
        for side in [Side::Above, Side::Below] {
            let near: Vec<(usize, f64, f64)> = items
                .iter()
                .enumerate()
                .filter_map(|(at, item)| {
                    let block = item.as_text()?;
                    let first = block.lines.first()?;
                    (block.rect.horizontal_overlap(picture) > 0.0)
                        .then(|| gap(&block.rect, picture, side))
                        .flatten()
                        .map(|gap| (at, gap, first.size))
                })
                .collect();
            let nearest = near.iter().map(|near| near.1).fold(f64::INFINITY, f64::min);
            for (at, gap, size) in near {
                against[at] |= gap <= REACH * size && gap <= nearest + SLACK * size;
            }
        }
    }
    for (item, against) in items.iter_mut().zip(against) {
        if let Item::Block(crate::layout::Block::Text(block)) = item {
            block.captions = against;
        }
    }
}
