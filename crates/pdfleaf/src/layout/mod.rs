use crate::text::Direction;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

mod aligned;
mod blocks;
mod bullets;
mod columns;
mod inline;
mod lines;
mod order;
mod overprint;
mod tables;

pub(crate) use blocks::Block;
pub(crate) use blocks::TextBlock;
pub(crate) use bullets::insert as insert_bullets;
pub(crate) use inline::Inline;
pub(crate) use inline::Run;
pub(crate) use inline::Script;
#[cfg(test)]
pub(crate) use inline::Style;
#[cfg(test)]
pub(crate) use inline::plain_runs;
#[cfg(test)]
pub(crate) use inline::uniform_runs;
pub(crate) use lines::Line;
pub(crate) use lines::join_inline;
#[cfg(test)]
pub(crate) use tables::Cell;
pub(crate) use tables::Table;

/// Leaves out glyphs drawn again over an earlier one, groups the glyphs of a page into lines
/// and blocks, finds its tables, and puts the blocks and tables in reading order.
///
/// Glyphs that run one way are laid out together, in the frame where that way reads left to
/// right, and the largest such group comes first, so a sideways caption or a rotated page
/// reads as its own text rather than breaking up the page. Glyphs shown in vertical writing
/// mode, and upright glyphs stacked down a column, form groups of their own, so each column
/// reads as a line top to bottom and the columns read right to left. Only upright glyphs that
/// read left to right are put in tables.
pub(crate) fn lay_out(chars: Vec<TextChar>, rulings: &[Ruling]) -> Vec<Block> {
    work::add(chars.len() + rulings.len());
    let mut chars = overprint::dedupe(chars);
    columns::mark(&mut chars);
    let mut sizes: Vec<((Direction, bool), usize)> = Vec::new();
    for char in &mut chars {
        let direction = char.direction;
        let key = (direction, char.vertical);
        (char.x0, char.y0) = direction.upright(char.x0, char.y0);
        (char.x1, char.y1) = direction.upright(char.x1, char.y1);
        if char.x1 < char.x0 {
            std::mem::swap(&mut char.x0, &mut char.x1);
        }
        if char.y1 < char.y0 {
            std::mem::swap(&mut char.y0, &mut char.y1);
        }
        (char.origin_x, char.origin_y) = direction.upright(char.origin_x, char.origin_y);
        match sizes.iter_mut().find(|(seen, _)| *seen == key) {
            Some((_, size)) => *size += 1,
            None => sizes.push((key, 1)),
        }
    }
    let mut groups: Vec<((Direction, bool), Vec<TextChar>)> = match sizes[..] {
        [(key, _)] => vec![(key, chars)],
        _ => {
            let mut groups: Vec<((Direction, bool), Vec<TextChar>)> = sizes
                .into_iter()
                .map(|(key, size)| (key, Vec::with_capacity(size)))
                .collect();
            for char in chars {
                let key = (char.direction, char.vertical);
                if let Some((_, group)) = groups.iter_mut().find(|(seen, _)| *seen == key) {
                    group.push(char);
                }
            }
            groups
        }
    };
    groups.sort_by_key(|(_, group)| std::cmp::Reverse(group.len()));
    groups
        .into_iter()
        .flat_map(|((direction, vertical), group)| {
            let horizontal = direction == Direction::Rightward && !vertical;
            let group = match vertical {
                true => columns::in_columns(group),
                false => group,
            };
            let siblings = lines::Siblings::of(&group);
            let (tables, group) = match horizontal {
                true => tables::detect(rulings, group, &siblings),
                false => (Vec::new(), group),
            };
            let (aligned, lines) = match horizontal {
                true => aligned::detect(lines::build_with(group, &siblings)),
                false => (Vec::new(), lines::build_with(group, &siblings)),
            };
            let tables = tables.into_iter().chain(aligned);
            let text = blocks::build(lines);
            let items = text
                .into_iter()
                .map(Block::Text)
                .chain(tables.map(Block::Table));
            order::reading_order(items.collect(), horizontal)
        })
        .collect()
}

/// The middle of the finite values, or 0 when there are none.
pub(crate) fn median(values: impl Iterator<Item = f64>) -> f64 {
    const INLINE: usize = 32;
    let mut inline = [0.0_f64; INLINE];
    let mut count = 0;
    let mut same = true;
    let mut spilled: Vec<f64> = Vec::new();
    for value in values.filter(|value| value.is_finite()) {
        same &= count == 0 || value.to_bits() == inline[0].to_bits();
        if count < INLINE {
            inline[count] = value;
        } else {
            if spilled.is_empty() {
                spilled.extend_from_slice(&inline);
            }
            spilled.push(value);
        }
        count += 1;
    }
    if same {
        return inline[0];
    }
    let values = if count <= INLINE {
        &mut inline[..count]
    } else {
        &mut spilled[..]
    };
    let middle = values.len() / 2;
    if middle >= values.len() {
        return 0.0;
    }
    *values.select_nth_unstable_by(middle, f64::total_cmp).1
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

    pub(crate) fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    pub(crate) fn horizontal_overlap(&self, other: &Rect) -> f64 {
        self.x1.min(other.x1) - self.x0.max(other.x0)
    }
}

#[cfg(test)]
#[path = "mod.test.rs"]
mod tests;
