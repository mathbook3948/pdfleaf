use crate::layout::Block;
use std::collections::HashSet;

use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Table;
use crate::markdown;

/// One line of text on a page, with where it sits and how it looks.
///
/// Coordinates are in points, with the origin at the lower left corner of the page as it is
/// displayed, x growing to the right and y growing up.
#[derive(Clone, Copy, Debug)]
pub struct TextLine<'a> {
    line: &'a Line,
}

impl TextLine<'_> {
    /// The text of the line, with one space between words.
    pub fn text(&self) -> &str {
        &self.line.text
    }

    /// The left edge.
    pub fn x0(&self) -> f64 {
        self.line.rect.x0
    }

    /// The bottom edge.
    pub fn y0(&self) -> f64 {
        self.line.rect.y0
    }

    /// The right edge.
    pub fn x1(&self) -> f64 {
        self.line.rect.x1
    }

    /// The top edge.
    pub fn y1(&self) -> f64 {
        self.line.rect.y1
    }

    /// The font size of most of the line, in points.
    pub fn size(&self) -> f64 {
        self.line.size
    }

    /// The name of the font of most of the line, without a subset prefix.
    pub fn font_name(&self) -> &str {
        &self.line.font.name
    }

    /// Whether that font is bold.
    pub fn is_bold(&self) -> bool {
        self.line.font.bold
    }

    /// Whether that font is italic.
    pub fn is_italic(&self) -> bool {
        self.line.font.italic
    }

    /// Whether that font is monospaced.
    pub fn is_monospace(&self) -> bool {
        self.line.font.monospace
    }
}

/// One page, read and laid out.
#[derive(Clone, Debug)]
pub struct Page {
    index: usize,
    blocks: Vec<Block>,
    displayed: Rect,
}

impl Page {
    pub(crate) fn new(index: usize, blocks: Vec<Block>, displayed: Rect) -> Page {
        Page {
            index,
            blocks,
            displayed,
        }
    }

    pub(crate) fn furniture_candidates(&self) -> Vec<Candidate> {
        furniture::candidates(&self.blocks, self.displayed)
    }

    pub(crate) fn markdown_without(&self, dropped: &HashSet<usize>) -> String {
        if dropped.is_empty() {
            return markdown::render(&self.blocks);
        }
        let kept: Vec<Block> = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, block)| block.clone())
            .collect();
        markdown::render(&kept)
    }

    /// The index of the page, counted from 0.
    pub fn index(&self) -> usize {
        self.index
    }

    /// The page as Markdown: headings, paragraphs, lists, and tables in reading order, without
    /// its page number.
    ///
    /// One page cannot show what repeats, so running headers and footers stay here; use
    /// [`Document::markdown`](crate::Document::markdown) to drop them.
    pub fn markdown(&self) -> String {
        let candidates = self.furniture_candidates();
        self.markdown_without(&furniture::page_numbers(&candidates))
    }

    /// The plain text of the page in reading order, one blank line between blocks, a table one
    /// row per line with its cells separated by tabs.
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .map(|block| match block {
                Block::Text(block) => block
                    .lines
                    .iter()
                    .map(|line| line.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                Block::Table(table) => table_text(table),
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// The lines of the page in reading order, a table's cells in row-major order.
    pub fn lines(&self) -> impl Iterator<Item = TextLine<'_>> {
        self.blocks
            .iter()
            .flat_map(Block::lines)
            .map(|line| TextLine { line })
    }
}

fn table_text(table: &Table) -> String {
    table
        .rows()
        .iter()
        .map(|row| row.join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}
