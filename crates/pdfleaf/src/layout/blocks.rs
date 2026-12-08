use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Table;
use crate::work;

const MAX_LINE_PITCH: f64 = 1.55;
const MAX_SIZE_RATIO: f64 = 1.08;
const SHORT_LINE: f64 = 0.15;
const INDENT: f64 = 0.8;
const SAME_EDGE: f64 = 0.1;
const SAME_CENTER: f64 = 0.5;
const OPEN_BLOCKS_SCANNED: usize = 32;

/// Lines that read as one unit, such as a paragraph, a heading, or a list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextBlock {
    pub(crate) lines: Vec<Line>,
    pub(crate) rect: Rect,
}

/// One unit of reading order: a block of text or a table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Text(TextBlock),
    Table(Table),
}

impl Block {
    /// The box the block takes on the page.
    pub(crate) fn rect(&self) -> Rect {
        match self {
            Block::Text(block) => block.rect,
            Block::Table(table) => table.rect,
        }
    }

    /// The text of the block, if it is not a table.
    pub(crate) fn as_text(&self) -> Option<&TextBlock> {
        match self {
            Block::Text(block) => Some(block),
            Block::Table(_) => None,
        }
    }

    /// About how many bytes the block holds.
    pub(crate) fn weight(&self) -> usize {
        match self {
            Block::Text(block) => {
                std::mem::size_of::<TextBlock>()
                    + (block.lines.capacity() - block.lines.len()) * std::mem::size_of::<Line>()
                    + block.lines.iter().map(Line::weight).sum::<usize>()
            }
            Block::Table(table) => {
                std::mem::size_of::<Table>()
                    + table.cells.capacity() * std::mem::size_of::<crate::layout::tables::Cell>()
                    + table
                        .cells
                        .iter()
                        .flat_map(|cell| &cell.lines)
                        .map(Line::weight)
                        .sum::<usize>()
            }
        }
    }

    /// Lets go of what laying the lines of the block out left behind, and of the room it was
    /// built in.
    pub(crate) fn slim(&mut self) {
        match self {
            Block::Text(block) => {
                block.lines.shrink_to_fit();
                block.lines.iter_mut().for_each(Line::slim);
            }
            Block::Table(table) => {
                table.cells.shrink_to_fit();
                table
                    .cells
                    .iter_mut()
                    .flat_map(|cell| cell.lines.iter_mut())
                    .for_each(Line::slim);
            }
        }
    }

    /// Every line of the block, a table's cells in row-major order.
    pub(crate) fn lines(&self) -> Vec<&Line> {
        match self {
            Block::Text(block) => block.lines.iter().collect(),
            Block::Table(table) => table.cells.iter().flat_map(|cell| &cell.lines).collect(),
        }
    }
}

impl TextBlock {
    fn new(line: Line) -> TextBlock {
        TextBlock {
            rect: line.rect,
            lines: vec![line],
        }
    }

    fn continues_with(&self, line: &Line) -> bool {
        let Some(last) = self.lines.last() else {
            return false;
        };
        let size = last.size.max(line.size).max(1.0);
        let pitch = last.baseline - line.baseline;
        let ratio = last.size.max(line.size) / last.size.min(line.size).max(0.01);
        pitch > 0.0
            && pitch <= MAX_LINE_PITCH * size
            && ratio <= MAX_SIZE_RATIO
            && last.rect.horizontal_overlap(&line.rect) > 0.0
            && !self.starts_paragraph(last, line, size)
    }

    fn starts_paragraph(&self, last: &Line, line: &Line, size: f64) -> bool {
        let flush = (line.rect.x0 - self.rect.x0).abs() <= SAME_EDGE * size;
        if !flush && Self::is_centered_with(last, line, size) {
            return false;
        }
        let ends_short = last.rect.x1 < self.rect.x1 - SHORT_LINE * self.rect.width();
        let indented = line.rect.x0 - self.rect.x0 > INDENT * size;
        if self.lines.len() > 1 && ends_short && indented {
            return true;
        }
        let edge = self.rect.x1.max(line.rect.x1);
        !last.text.ends_with('-') && !last.is_full_before(line, edge)
    }

    fn is_centered_with(last: &Line, line: &Line, size: f64) -> bool {
        let left = line.rect.x0 - last.rect.x0;
        let right = last.rect.x1 - line.rect.x1;
        let apart = |margin: f64| margin.abs() > SAME_EDGE * size;
        apart(left) && apart(right) && (left - right).abs() <= SAME_CENTER * size
    }

    fn push(&mut self, line: Line) {
        self.rect = self.rect.union(line.rect);
        self.lines.push(line);
    }
}

/// Stacks lines into blocks, each line joining the nearest block it continues directly below.
pub(crate) fn build(mut lines: Vec<Line>) -> Vec<TextBlock> {
    work::add(lines.len());
    lines.sort_by(|a, b| {
        b.baseline
            .total_cmp(&a.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    let mut blocks: Vec<TextBlock> = Vec::new();
    for line in lines {
        work::add(blocks.len().min(OPEN_BLOCKS_SCANNED) + 1);
        let target = blocks
            .iter_mut()
            .rev()
            .take(OPEN_BLOCKS_SCANNED)
            .filter(|block| block.continues_with(&line))
            .min_by(|a, b| distance(a, &line).total_cmp(&distance(b, &line)));
        match target {
            Some(block) => block.push(line),
            None => blocks.push(TextBlock::new(line)),
        }
    }
    blocks
}

fn distance(block: &TextBlock, line: &Line) -> f64 {
    block
        .lines
        .last()
        .map(|last| (last.baseline - line.baseline).abs() + (last.rect.x0 - line.rect.x0).abs())
        .unwrap_or(f64::INFINITY)
}

#[cfg(test)]
#[path = "blocks.test.rs"]
mod tests;
