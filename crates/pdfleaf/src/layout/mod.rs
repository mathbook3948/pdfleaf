use std::collections::HashMap;

use crate::text::Direction;
use crate::text::Ruling;
use crate::text::Shading;
use crate::text::TableCell;
use crate::text::TextChar;
use crate::text::Toggle;
use crate::work;
use order::Item;

mod aligned;
mod banded;
mod blocks;
mod bullets;
mod captions;
mod clipped;
mod code;
mod columns;
mod dropcap;
mod figures;
mod fixed;
mod fraction;
pub(crate) use figures::Drawn;
mod inline;
mod justified;
mod kinsoku;
mod legends;
mod lines;
mod listing;
mod margin;
mod order;
pub(crate) mod overlap;
mod overprint;
mod panels;
mod pictures;
mod plain;
mod ruled;
mod struck;
mod tables;
mod tagged;
mod tilted;
mod toggles;
mod weave;
mod wrapped;

pub(crate) use blocks::Block;
pub(crate) use blocks::MAX_LINE_PITCH;
pub(crate) use blocks::Onset;
pub(crate) use blocks::Picture;
pub(crate) use blocks::Seat;
pub(crate) use blocks::TextBlock;
pub(crate) use blocks::Trail;
pub(crate) use bullets::insert as insert_bullets;
pub(crate) use clipped::drop_hidden;
pub(crate) use inline::Inline;
pub(crate) use inline::Run;
pub(crate) use inline::Script;
#[cfg(test)]
pub(crate) use inline::Style;
#[cfg(test)]
pub(crate) use inline::plain_runs;
#[cfg(test)]
pub(crate) use inline::uniform_runs;
pub(crate) use lines::Joint;
pub(crate) use lines::Line;
pub(crate) use lines::LineTag;
pub(crate) use lines::Mono;
pub(crate) use lines::join_inline;
pub(crate) use lines::join_onto;
pub(crate) use lines::joint_of;
#[cfg(test)]
pub(crate) use tables::Cell;
pub(crate) use tables::Spine;
pub(crate) use tables::Table;

/// What laying out a page builds in, kept from one page to the next so each page does not
/// allocate its working tables again.
#[derive(Default)]
pub(crate) struct Scratch {
    pub(crate) glyphs: Vec<TextChar>,
    pub(crate) memo: overprint::Memo,
}

#[cfg(test)]
/// Lays a page out that has no described pictures, as `lay_out_with` does.
pub(crate) fn lay_out(
    chars: &mut Vec<TextChar>,
    rulings: &[Ruling],
    shading: &Shading,
    drawn: &Drawn,
    cells: &[TableCell],
    memo: &mut overprint::Memo,
) -> Vec<Block> {
    lay_out_with(
        chars,
        rulings,
        shading,
        drawn,
        (Vec::new(), Vec::new()),
        cells,
        memo,
    )
}

/// Leaves out the glyphs drawn again over an earlier one, pulls the glyphs a clip mostly hides
/// onto the clip edge, groups the glyphs of a page into lines and blocks, finds its tables, and
/// puts the blocks and tables in reading order.
///
/// Glyphs that run one way are laid out together, in the frame where that way reads left to
/// right, and the largest such group comes first, so a sideways caption or a rotated page
/// reads as its own text rather than breaking up the page. Glyphs shown in vertical writing
/// mode, and upright glyphs stacked down a column, form groups of their own, so each column
/// reads as a line top to bottom and the columns read right to left. Glyphs on a baseline that
/// is no quarter turn form a group for each angle when at least two glyphs share it, and are
/// left out when one glyph stands alone at its angle. Only upright glyphs that read left to
/// right are put in tables.
///
/// The described `pictures` take their place in the reading order of the largest group of upright
/// glyphs that read left to right, or come after every block when the page has none. The blocks of
/// a mirrored group of horizontal glyphs join the blocks of that group in its cut, by their box on
/// the page, when the page has it.
pub(crate) fn lay_out_with(
    chars: &mut Vec<TextChar>,
    rulings: &[Ruling],
    shading: &Shading,
    drawn: &Drawn,
    (pictures, toggles): (Vec<Block>, Vec<Toggle>),
    cells: &[TableCell],
    memo: &mut overprint::Memo,
) -> Vec<Block> {
    work::add(chars.len() + rulings.len() + shading.grids.len() + shading.bands.len());
    overprint::dedupe(chars, memo);
    fixed::mark(chars);
    let kept = fraction::fold(chars, rulings);
    let rulings = kept.as_deref().unwrap_or(rulings);
    struck::mark(chars, rulings);
    clipped::clamp(chars);
    columns::mark(chars);
    tilted::settle(chars);
    let mut keys: Vec<((Direction, bool, bool), usize)> = Vec::new();
    let mut slots: HashMap<(Direction, bool, bool), usize> = HashMap::new();
    let mut slot_of: Vec<usize> = Vec::with_capacity(chars.len());
    chars.iter_mut().for_each(tilted::upright);
    let toggles = toggles
        .into_iter()
        .map(|mut toggle| {
            tilted::upright(&mut toggle.glyph);
            toggle
        })
        .collect();
    toggles::seat(chars, toggles);
    let mut last = None;
    for char in chars.iter() {
        let key = (char.direction, char.vertical, char.mirrored);
        let slot = match last {
            Some((seen, slot)) if seen == key => slot,
            _ => *slots.entry(key).or_insert_with(|| {
                keys.push((key, 0));
                keys.len() - 1
            }),
        };
        last = Some((key, slot));
        keys[slot].1 += 1;
        slot_of.push(slot);
    }
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&slot| std::cmp::Reverse(keys[slot].1));
    let in_flow = |(direction, vertical, mirrored): (Direction, bool, bool)| {
        !vertical && !mirrored && direction == Direction::Rightward
    };
    let reads_in_flow = |(direction, vertical, mirrored): (Direction, bool, bool)| {
        mirrored && !vertical && matches!(direction, Direction::Rightward | Direction::Leftward)
    };
    let has_flow = keys.iter().any(|&(key, _)| in_flow(key));
    if let [slot] = order[..] {
        let key = keys[slot].0;
        let (seated, left) = match in_flow(key) {
            true => (pictures, Vec::new()),
            false => (Vec::new(), pictures),
        };
        let mut blocks =
            lay_out_group(key, chars, (rulings, shading, drawn, cells), (&seated, &[]));
        blocks.extend(unseated(Some(left)));
        return blocks;
    }
    let mut rank = vec![0; keys.len()];
    for (at, &slot) in order.iter().enumerate() {
        rank[slot] = at;
    }
    let mut groups: Vec<Vec<TextChar>> = order
        .iter()
        .map(|&slot| Vec::with_capacity(keys[slot].1))
        .collect();
    for (char, slot) in chars.drain(..).zip(slot_of) {
        groups[rank[slot]].push(char);
    }
    let (flowing, rest): (Vec<_>, Vec<_>) = order
        .into_iter()
        .zip(groups)
        .partition(|&(slot, _)| has_flow && reads_in_flow(keys[slot].0));
    let mut placed = Vec::new();
    for (slot, mut group) in flowing {
        placed.extend(lay_out_group(
            keys[slot].0,
            &mut group,
            (rulings, shading, drawn, cells),
            (&[], &[]),
        ));
    }
    let mut seated = Some((pictures, placed));
    let mut blocks = Vec::new();
    for (slot, mut group) in rest {
        let key = keys[slot].0;
        let (held, mine) = match in_flow(key) {
            true => seated.take().unwrap_or_default(),
            false => Default::default(),
        };
        blocks.extend(lay_out_group(
            key,
            &mut group,
            (rulings, shading, drawn, cells),
            (&held, &mine),
        ));
    }
    blocks.extend(unseated(seated.map(|(pictures, _)| pictures)));
    blocks
}

fn unseated(pictures: Option<Vec<Block>>) -> Vec<Block> {
    let items = pictures.unwrap_or_default();
    work::add(items.len());
    let items = items.into_iter().map(Item::Block).collect();
    order::reading_order(items, true)
        .into_iter()
        .filter_map(|item| match item {
            Item::Block(block) => Some(block),
            Item::Placed(block) => Some(Block::Text(block)),
            Item::Panels { .. } | Item::Obstacle(_) => None,
        })
        .collect()
}

fn lay_out_group(
    (direction, vertical, mirrored): (Direction, bool, bool),
    group: &mut Vec<TextChar>,
    (rulings, shading, drawn, cells): (&[Ruling], &Shading, &Drawn, &[TableCell]),
    (pictures, placed): (&[Block], &[Block]),
) -> Vec<Block> {
    let horizontal = direction == Direction::Rightward && !vertical && !mirrored;
    if vertical {
        *group = columns::in_columns(std::mem::take(group));
    }
    if horizontal {
        margin::drop_numbers(group, rulings);
        listing::drop_numbers(group, rulings);
        weave::weave(group);
    }
    if !horizontal || shading.grids.is_empty() {
        return read_group(
            horizontal,
            (direction, vertical, mirrored),
            group,
            rulings,
            &shading.bands,
            drawn,
            (pictures, placed, cells),
        );
    }
    let mut shaded = group.clone();
    let plain = read_group(
        horizontal,
        (direction, vertical, mirrored),
        group,
        rulings,
        &shading.bands,
        drawn,
        (pictures, placed, cells),
    );
    let with_grids: Vec<Ruling> = rulings.iter().chain(&shading.grids).copied().collect();
    let richer = read_group(
        horizontal,
        (direction, vertical, mirrored),
        &mut shaded,
        &with_grids,
        &shading.bands,
        drawn,
        (pictures, placed, cells),
    );
    match adds_only_tables(&plain, &richer) {
        true => richer,
        false => plain,
    }
}

fn adds_only_tables(plain: &[Block], richer: &[Block]) -> bool {
    work::add_product(plain.len(), richer.len());
    plain
        .iter()
        .filter(|block| matches!(block, Block::Table(_)))
        .all(|block| richer.contains(block))
}

fn read_group(
    horizontal: bool,
    (direction, vertical, mirrored): (Direction, bool, bool),
    group: &mut Vec<TextChar>,
    rulings: &[Ruling],
    bands: &[Ruling],
    drawn: &Drawn,
    (pictures, placed, cells): (&[Block], &[Block], &[TableCell]),
) -> Vec<Block> {
    let siblings = lines::Siblings::of(group);
    let found = match horizontal {
        true => tables::detect(rulings, group, &siblings, cells),
        false => tables::Found::default(),
    };
    let tables = found.tables;
    let mut lines = lines::build_with(group, &siblings, cells);
    fixed::settle(&mut lines);
    let held_cells = match horizontal {
        true => tagged::count(&lines),
        false => HashMap::new(),
    };
    let (sectioned, lines) = match horizontal {
        true => ruled::detect(rulings, lines, ruled::Framing::Sectioned, &held(&tables)),
        false => (Vec::new(), lines),
    };
    let (figures, lines) = match horizontal {
        true => figures::detect(drawn, lines),
        false => (Vec::new(), lines),
    };
    let figure_boxes: Vec<Rect> = figures.iter().map(|figure| figure.rect).collect();
    let leading = blocks::Leading::of_page(&lines);
    let (aligned, indexes, lines) = match horizontal {
        true => plain::detect(lines, &leading),
        false => (Vec::new(), Vec::new(), lines),
    };
    let mut panels = found.panels;
    panels.extend(indexes);
    let aligned = banded::reband(aligned, bands);
    let (bare, lines) = match horizontal {
        true => ruled::detect(
            rulings,
            lines,
            ruled::Framing::Bare,
            &held(tables.iter().chain(&sectioned).chain(&aligned)),
        ),
        false => (Vec::new(), lines),
    };
    let tables = tables
        .into_iter()
        .chain(sectioned)
        .chain(aligned)
        .chain(bare);
    let (listings, lines) = match horizontal {
        true => code::detect(lines),
        false => (Vec::new(), lines),
    };
    let mut lines = match horizontal {
        true => justified::join(dropcap::seat(lines)),
        false => lines,
    };
    if horizontal {
        wrapped::mark(&mut lines);
    }
    let (text, read) = tagged::detect(blocks::build_with(lines, &leading), &held_cells, cells);
    let tables = tables.chain(read);
    let text = text.into_iter().chain(listings);
    let marks = panels.iter().enumerate().map(|(at, panels)| Item::Panels {
        at,
        rect: panels.rect,
    });
    let items = text
        .into_iter()
        .map(|block| {
            Block::Text(TextBlock {
                tilted: direction.is_tilted(),
                direction,
                mirrored,
                vertical,
                ..block
            })
        })
        .chain(figures.into_iter().map(figures::Figure::into_block))
        .chain(tables.map(Block::Table))
        .map(Item::Block)
        .chain(placed.iter().cloned().map(|block| match block {
            Block::Text(text) => Item::Placed(text),
            other => Item::Block(other),
        }))
        .chain(marks);
    let mut items: Vec<Item> = items.collect();
    if horizontal {
        let obstacles = obstacles(drawn, &items, &figure_boxes);
        items.extend(obstacles);
        captions::mark(&mut items);
    }
    let ordered = order::reading_order(items, horizontal);
    let ordered = pictures::insert(ordered, pictures.to_vec());
    let mut held: Vec<Option<tables::Panels>> = panels.into_iter().map(Some).collect();
    let mut spread = Vec::with_capacity(ordered.len());
    for item in ordered {
        match item {
            Item::Block(block) => spread.push(block),
            Item::Placed(block) => spread.push(Block::Text(block)),
            Item::Obstacle(_) => {}
            Item::Panels { at, .. } => {
                if let Some(panels) = held[at].take() {
                    let tilted = direction.is_tilted();
                    let place = |block: TextBlock| {
                        Block::Text(TextBlock {
                            tilted,
                            direction,
                            mirrored,
                            vertical,
                            ..block
                        })
                    };
                    match panels.depths {
                        Some(depths) => spread.extend(
                            panels
                                .lines
                                .into_iter()
                                .zip(depths)
                                .filter_map(|(lines, depth)| blocks::entry(lines, depth))
                                .map(place),
                        ),
                        None => spread
                            .extend(panels.lines.into_iter().flat_map(blocks::build).map(place)),
                    }
                }
            }
        }
    }
    spread
}

fn obstacles(drawn: &Drawn, items: &[Item], figures: &[Rect]) -> Vec<Item> {
    let mut held = Vec::new();
    let mut sizes = Vec::new();
    for item in items {
        match item.as_text() {
            Some(text) => {
                held.extend(text.lines.iter().map(|line| line.rect));
                sizes.extend(text.lines.iter().map(|line| line.size));
            }
            None => held.push(item.rect()),
        }
    }
    work::add(held.len());
    figures::free_images(drawn, &held, figures, sizes)
        .into_iter()
        .map(Item::Obstacle)
        .collect()
}

fn held<'a>(tables: impl IntoIterator<Item = &'a Table>) -> Vec<Rect> {
    tables.into_iter().map(|table| table.rect).collect()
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
