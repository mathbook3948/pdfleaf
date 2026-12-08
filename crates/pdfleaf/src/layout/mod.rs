use crate::text::Direction;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

mod aligned;
mod blocks;
mod inline;
mod lines;
mod order;
mod tables;

pub(crate) use blocks::Block;
pub(crate) use blocks::TextBlock;
pub(crate) use inline::Inline;
pub(crate) use inline::Run;
pub(crate) use inline::Script;
pub(crate) use inline::Style;
#[cfg(test)]
pub(crate) use inline::plain_runs;
pub(crate) use lines::Line;
pub(crate) use lines::join_inline;
#[cfg(test)]
pub(crate) use tables::Cell;
pub(crate) use tables::Table;

/// Groups the glyphs of a page into lines and blocks, finds its tables, and puts the blocks
/// and tables in reading order.
///
/// Glyphs that run one way are laid out together, in the frame where that way reads left to
/// right, and the largest such group comes first, so a sideways caption or a rotated page
/// reads as its own text rather than breaking up the page. Only glyphs that read left to
/// right are put in tables.
pub(crate) fn lay_out(chars: Vec<TextChar>, rulings: &[Ruling]) -> Vec<Block> {
    work::add(chars.len() + rulings.len());
    let mut groups: Vec<(Direction, Vec<TextChar>)> = Vec::new();
    for mut char in chars {
        let direction = char.direction;
        (char.x0, char.y0) = direction.upright(char.x0, char.y0);
        (char.x1, char.y1) = direction.upright(char.x1, char.y1);
        if char.x1 < char.x0 {
            std::mem::swap(&mut char.x0, &mut char.x1);
        }
        if char.y1 < char.y0 {
            std::mem::swap(&mut char.y0, &mut char.y1);
        }
        (char.origin_x, char.origin_y) = direction.upright(char.origin_x, char.origin_y);
        match groups.iter_mut().find(|(seen, _)| *seen == direction) {
            Some((_, group)) => group.push(char),
            None => groups.push((direction, vec![char])),
        }
    }
    groups.sort_by_key(|(_, group)| std::cmp::Reverse(group.len()));
    groups
        .into_iter()
        .flat_map(|(direction, group)| {
            let (tables, group) = match direction {
                Direction::Rightward => tables::detect(rulings, group),
                _ => (Vec::new(), group),
            };
            let (aligned, lines) = match direction {
                Direction::Rightward => aligned::detect(lines::build(group)),
                _ => (Vec::new(), lines::build(group)),
            };
            let tables = tables.into_iter().chain(aligned);
            let text = blocks::build(lines);
            let items = text
                .into_iter()
                .map(Block::Text)
                .chain(tables.map(Block::Table));
            order::reading_order(items.collect())
        })
        .collect()
}

/// The middle of the finite values, or 0 when there are none.
pub(crate) fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut values: Vec<f64> = values.filter(|value| value.is_finite()).collect();
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

/// An axis-aligned box on the upright page, y growing up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rect {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
}

impl Rect {
    pub(crate) fn union(self, other: Rect) -> Rect {
        Rect {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    pub(crate) fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub(crate) fn horizontal_overlap(&self, other: &Rect) -> f64 {
        self.x1.min(other.x1) - self.x0.max(other.x0)
    }
}

#[cfg(test)]
#[path = "mod.test.rs"]
mod tests;
