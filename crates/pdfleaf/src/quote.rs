use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::list::INDENT_STEP;
use crate::list::fills;
use crate::list::runs_on;
use crate::text::Direction;

const MIN_QUOTE_LINES: usize = 3;

fn carries(lines: &[Line], at: usize, edge: f64) -> bool {
    match at {
        0 => fills(&lines[0], &lines[1], edge),
        _ => runs_on(&lines[at], &lines[at + 1], edge),
    }
}

fn wrapped(block: &TextBlock, edge: f64) -> impl Iterator<Item = &[Line]> {
    (0..block.lines.len().saturating_sub(1))
        .filter(move |&at| carries(&block.lines, at, edge))
        .map(|at| &block.lines[at..at + 2])
}

fn measure(block: &TextBlock) -> (f64, f64) {
    let high = wrapped(block, block.rect.x1)
        .map(|pair| pair[0].reach_with_first_word_of(&pair[1]))
        .fold(f64::INFINITY, f64::min);
    (block.rect.x1, high)
}

/// For each block, whether it is a block quote: a paragraph of running text set in from the body
/// text on both sides, which lines that wrap by their own measure show.
///
/// A caption against a picture is never a quote. A first line set in further than the rest is the
/// shape of a paragraph, so the left edge of a quote is the edge of its other lines.
///
/// A block of fewer than `MIN_QUOTE_LINES` lines is never a quote, since its one wrapped line
/// would be judged against a measure it sets itself.
///
/// `plain` says which blocks have nothing but paragraphs to write, and `listed` which hold a list
/// item. A block qualifies against the block right before or right after it that is running text
/// too, when its lines start right of that block's left edge by an indent, and its measure is
/// narrower in fit: the first word of a line it wrapped would have fit on the line above within
/// the neighbour's right edge. A block that reaches the right edge of its neighbour, such as the
/// continuation of a list item, does not qualify, and neither does one that sits beside its
/// neighbour instead of under it.
///
/// The blocks of a list between a block and its neighbour are passed over, since a list is no
/// measure of the body: a quote right after a list is judged against the running text before the
/// list, and so is not taken for a paragraph of the list's last item.
///
/// A block between two blocks of a list sits in the text of the item before it, so its left side
/// is also measured from `item_text`, where the text of the last item of each block starts, and
/// its right side from the body, which the item's text shares.
pub(crate) fn quoted(
    blocks: &[Block],
    no_level: &[bool],
    plain: &[bool],
    listed: &[bool],
    item_text: &[Option<f64>],
) -> Vec<bool> {
    let prose: Vec<Option<&TextBlock>> = blocks
        .iter()
        .zip(no_level.iter().zip(plain))
        .map(|(block, (no_level, plain))| {
            block
                .as_text()
                .filter(|text| *no_level && *plain && is_prose(text) && wraps(text))
        })
        .collect();
    let past_lists = |mut at: usize, step: isize| -> Option<&TextBlock> {
        loop {
            at = at.checked_add_signed(step)?;
            match (prose.get(at)?, listed[at]) {
                (Some(block), _) => return Some(block),
                (None, true) => continue,
                (None, false) => return None,
            }
        }
    };
    (0..blocks.len())
        .map(|at| {
            prose[at]
                .filter(|block| block.lines.len() >= MIN_QUOTE_LINES)
                .is_some_and(|block| {
                    let before = past_lists(at, -1);
                    let after = past_lists(at, 1);
                    let item = at
                        .checked_sub(1)
                        .filter(|&above| listed[above] && listed.get(at + 1) == Some(&true))
                        .and_then(|above| item_text[above]);
                    [before, after].into_iter().flatten().any(|neighbour| {
                        set_in_from(block, neighbour, neighbour.rect.x0)
                            || item.is_some_and(|left| set_in_from(block, neighbour, left))
                    })
                })
        })
        .collect()
}

fn is_prose(block: &TextBlock) -> bool {
    block.direction == Direction::Rightward
        && !block.tilted
        && !block.figure
        && !block.code
        && !block.vertical
        && !block.mirrored
        && !block.captions
        && block.entry.is_none()
}

fn wraps(block: &TextBlock) -> bool {
    block.lines.len() > 1 && wrapped(block, block.rect.x1).count() == block.lines.len() - 1
}

fn set_in_from(block: &TextBlock, neighbour: &TextBlock, left: f64) -> bool {
    let Some(first) = block.lines.first() else {
        return false;
    };
    let indented = |x: f64, size: f64| x >= left + INDENT_STEP * size;
    indented(block.rect.x0, first.size)
        && block
            .lines
            .iter()
            .skip(1)
            .all(|line| indented(line.rect.x0, line.size))
        && (0..block.lines.len() - 1).any(|at| {
            carries(&block.lines, at, block.rect.x1)
                && !carries(&block.lines, at, neighbour.rect.x1)
        })
        && block
            .lines
            .iter()
            .skip(1)
            .all(|line| line.rect.x0 - block.rect.x0 <= INDENT_STEP * line.size)
        && equally_set_in(block, neighbour, left, INDENT_STEP * first.size)
        && left < block.rect.x0
        && neighbour.rect.x1 > block.rect.x1
        && !overlaps_vertically(&neighbour.rect, &block.rect)
}

fn overlaps_vertically(a: &Rect, b: &Rect) -> bool {
    a.y0.min(a.y1) < b.y0.max(b.y1) && b.y0.min(b.y1) < a.y0.max(a.y1)
}

fn equally_set_in(block: &TextBlock, neighbour: &TextBlock, edge: f64, tolerance: f64) -> bool {
    let left = block.rect.x0 - edge;
    let (low, high) = measure(block);
    let (neighbour_low, neighbour_high) = measure(neighbour);
    (left - tolerance).max(neighbour_low - high) <= (left + tolerance).min(neighbour_high - low)
}
