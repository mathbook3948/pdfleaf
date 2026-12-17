use crate::layout::Rect;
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

fn gap_beyond(block: &Rect, other: &Rect, side: Side) -> Option<f64> {
    match side {
        Side::Above => (other.y1 <= block.y0).then_some(block.y0 - other.y1),
        Side::Below => (other.y0 >= block.y1).then_some(other.y0 - block.y1),
    }
}

/// Marks the blocks that read as the caption of a free picture. On each side of a picture, the
/// nearest block that overlaps it horizontally, with no such block between them, is a caption
/// when it sits at least as close to the picture as to the nearest text beyond it, or when
/// nothing lies beyond it.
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
                    block.lines.first()?;
                    (block.rect.horizontal_overlap(picture) > 0.0)
                        .then(|| gap(&block.rect, picture, side))
                        .flatten()
                        .map(|gap| (at, gap, gap + block.rect.y1 - block.rect.y0))
                })
                .collect();
            let nearest_far = near.iter().map(|near| near.2).fold(f64::INFINITY, f64::min);
            let candidates: Vec<(usize, f64)> = near
                .iter()
                .filter(|near| near.1 <= nearest_far)
                .map(|near| (near.0, near.1))
                .collect();
            work::add_product(candidates.len(), items.len());
            for (at, gap) in candidates {
                let Some(block) = items[at].as_text() else {
                    continue;
                };
                let beyond = items
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != at)
                    .filter_map(|(_, item)| {
                        let other = item.as_text()?;
                        other.lines.first()?;
                        (other.rect.horizontal_overlap(&block.rect) > 0.0)
                            .then(|| gap_beyond(&block.rect, &other.rect, side))
                            .flatten()
                    })
                    .fold(f64::INFINITY, f64::min);
                against[at] |= gap <= beyond;
            }
        }
    }
    for (item, against) in items.iter_mut().zip(against) {
        if let Item::Block(crate::layout::Block::Text(block)) = item {
            block.captions = against;
        }
    }
}
