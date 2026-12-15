//! Finds the words of an image that lie over text the page draws itself.
//!
//! The boxes of the page's own glyphs go into a grid whose cells are about one line tall, and a
//! word is looked up in the cells its box touches, so a page with many glyphs and many words
//! costs about their sum and not their product.

use std::collections::HashMap;

use crate::scan::place::PixelBox;
use crate::text::TextChar;
use crate::work;

const MIN_CELL: f64 = 4.0;
const MAX_CELL: f64 = 200.0;
const MAX_CELLS_PER_BOX: u64 = 9;
const MAX_CELLS_PER_WORD: u64 = 256;
const MAX_LARGE_BOXES: usize = 64;
const MAX_BOXES_PER_CELL: usize = 32;

/// Where the glyphs a page draws itself lie.
#[derive(Debug, Default)]
pub(crate) struct Cover {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<PixelBox>>,
    large: Vec<PixelBox>,
}

fn holds_middle_of(outer: PixelBox, inner: PixelBox) -> bool {
    let (x, y) = ((inner[0] + inner[2]) / 2.0, (inner[1] + inner[3]) / 2.0);
    (outer[0]..=outer[2]).contains(&x) && (outer[1]..=outer[3]).contains(&y)
}

fn shares(first: PixelBox, second: PixelBox) -> bool {
    holds_middle_of(first, second) || holds_middle_of(second, first)
}

impl Cover {
    /// The cover of the glyphs in `chars` that show something and are neither annotation glyphs
    /// nor clipped away.
    pub(crate) fn of(chars: &[TextChar]) -> Cover {
        let boxes = chars
            .iter()
            .filter(|glyph| {
                !glyph.annotation
                    && !glyph.clipped
                    && glyph.text.chars().any(|letter| !letter.is_whitespace())
            })
            .map(|glyph| [glyph.x0, glyph.y0, glyph.x1, glyph.y1])
            .filter(|bounds| bounds.iter().all(|value| value.is_finite()))
            .collect();
        Cover::new(boxes)
    }

    pub(crate) fn new(boxes: Vec<PixelBox>) -> Cover {
        work::add(boxes.len());
        let mut heights: Vec<f64> = boxes.iter().map(|bounds| bounds[3] - bounds[1]).collect();
        heights.sort_by(f64::total_cmp);
        let cell = heights
            .get(heights.len() / 2)
            .map_or(MIN_CELL, |height| height.clamp(MIN_CELL, MAX_CELL));
        let mut cover = Cover {
            cell,
            ..Cover::default()
        };
        for bounds in boxes {
            match cover.span(bounds) {
                Some((from, to)) if cells_in(from, to) <= MAX_CELLS_PER_BOX => {
                    for x in from.0..=to.0 {
                        for y in from.1..=to.1 {
                            cover.cells.entry((x, y)).or_default().push(bounds);
                        }
                    }
                }
                _ if cover.large.len() < MAX_LARGE_BOXES => cover.large.push(bounds),
                _ => {}
            }
        }
        cover
    }

    fn span(&self, [x0, y0, x1, y1]: PixelBox) -> Option<((i64, i64), (i64, i64))> {
        let at = |value: f64| (value / self.cell).floor();
        let corners = [at(x0), at(y0), at(x1), at(y1)];
        corners.iter().all(|value| value.abs() < 1e15).then(|| {
            (
                (corners[0] as i64, corners[1] as i64),
                (corners[2] as i64, corners[3] as i64),
            )
        })
    }

    /// Whether `word` lies over a glyph of the page, meaning one of the two boxes holds the middle
    /// of the other.
    ///
    /// A word whose box is far larger than a line is left alone.
    pub(crate) fn covers(&self, word: PixelBox) -> bool {
        work::add(1 + self.large.len());
        if self.large.iter().any(|large| shares(*large, word)) {
            return true;
        }
        let Some((from, to)) = self.span(word) else {
            return false;
        };
        if cells_in(from, to) > MAX_CELLS_PER_WORD {
            return false;
        }
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                let Some(boxes) = self.cells.get(&(x, y)) else {
                    continue;
                };
                work::add(boxes.len().min(MAX_BOXES_PER_CELL));
                if boxes
                    .iter()
                    .take(MAX_BOXES_PER_CELL)
                    .any(|bounds| shares(*bounds, word))
                {
                    return true;
                }
            }
        }
        false
    }
}

fn cells_in(from: (i64, i64), to: (i64, i64)) -> u64 {
    let across = (to.0 - from.0 + 1).max(0) as u64;
    let down = (to.1 - from.1 + 1).max(0) as u64;
    across.saturating_mul(down)
}

#[cfg(test)]
#[path = "overlap.test.rs"]
mod tests;
