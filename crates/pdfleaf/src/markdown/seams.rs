use std::sync::Arc;

use super::Level;
use super::MAX_INDENT;
use super::fenced_body;
use super::longest_run;
use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Onset;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::Trail;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::work;

const MIN_TICKS: usize = 3;
const ON_GRID: f64 = 0.12;

/// What a block at the top of a page reads as when it goes on a listing from the page before:
/// the lines of the listing, and how many bytes the block took in the text of the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Continuation {
    pub(super) body: String,
    pub(super) len: usize,
    pub(super) left: f64,
    pub(super) pitch: f64,
}

impl Continuation {
    pub(super) fn lines_after(&self, open: &Open) -> String {
        let columns = (self.left - open.left) / self.pitch;
        let shift = match (columns - columns.round()).abs() <= ON_GRID && columns.is_finite() {
            true => (columns.round().max(0.0) as usize).min(MAX_INDENT),
            false => 0,
        };
        if shift == 0 {
            return self.body.clone();
        }
        let pad = " ".repeat(shift);
        let mut body = String::with_capacity(self.body.len());
        for (at, line) in self.body.split('\n').enumerate() {
            if at > 0 {
                body.push('\n');
            }
            if !line.is_empty() {
                body.push_str(&pad);
            }
            body.push_str(line);
        }
        body
    }
}

/// The font and size a line of a listing is set in, which is all that tells whether the next
/// page goes on with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    font: Arc<FontStyle>,
    size: i64,
}

impl Face {
    fn of(line: &Line) -> Face {
        Face {
            font: Arc::clone(&line.font),
            size: (line.size * 2.0).round() as i64,
        }
    }
}

/// The block at the top of a page that a listing can go on in, as far as the text of the page is
/// concerned.
///
/// `first` and `last` are the faces of its first and last line, `run` is the longest run of
/// backticks in its lines, and `sole` is whether it is the only block of the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Head {
    first: Face,
    last: Face,
    run: usize,
    sole: bool,
}

/// The last line of a code block at the end of a page, and where its block starts on the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tail {
    face: Face,
    left: f64,
}

/// The ends of a page that an item can run across: the foot, when the last item of the page is a
/// paragraph that wraps against a right edge or a pipe table, and the lead, when the first item is
/// a paragraph or a pipe table, each with the byte of the text of the page where its item ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Edges {
    pub(super) foot: Option<(Trail, usize)>,
    pub(super) lead: Option<(Onset, usize)>,
}

/// How a page can join the listing of the page before it, and be joined by the page after.
///
/// `head` is set when the first block is all typed lines, and `tail` is the face of the last
/// line of the page when its last block is a code block.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seams {
    head: Option<Head>,
    tail: Option<Tail>,
    edges: Edges,
    page: Option<(f64, f64)>,
    frame: Rect,
}

/// A listing that is open at the end of a page: the face of its last line, the left edge its
/// indentation counts from, and the length of the fence that closes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Open {
    face: Face,
    left: f64,
    pub(super) ticks: usize,
}

impl Open {
    /// The listing that the text in `out` ends with, when the last block of the page it holds is
    /// a code block with the face `face` and nothing follows its closing fence.
    pub(crate) fn at_end(out: &str, end: (Face, f64)) -> Option<Open> {
        let body = out.strip_suffix('\n')?;
        let ticks = body.len() - body.trim_end_matches('`').len();
        let before = body[..body.len() - ticks].chars().next_back();
        (ticks >= MIN_TICKS && before == Some('\n')).then_some(Open {
            face: end.0,
            left: end.1,
            ticks,
        })
    }

    /// Takes the closing fence off the end of `out`, so the listing goes on.
    pub(crate) fn reopen(&self, out: &mut String) {
        out.truncate(out.len() - self.ticks - 1);
    }
}

impl Seams {
    /// These seams, with the ends of the page that a paragraph can run across.
    pub(crate) fn with_edges(self, edges: Edges) -> Seams {
        Seams { edges, ..self }
    }

    /// These seams on the page `frame` holding `blocks`, with the margins its text leaves: from
    /// the foot of the lowest block to the bottom edge, and from the top edge to the top of the
    /// highest.
    pub(crate) fn over(self, blocks: &[Block], frame: Rect) -> Seams {
        let page = blocks
            .iter()
            .map(Block::rect)
            .map(|rect| (rect.y0, rect.y1))
            .reduce(|(low, top), (y0, y1)| (low.min(y0), top.max(y1)))
            .map(|(low, top)| (low - frame.y0, frame.y1 - top));
        Seams {
            page,
            frame,
            ..self
        }
    }

    /// The margins the text of the page leaves below and above it.
    pub(crate) fn margins(&self) -> Option<(f64, f64)> {
        self.page
    }

    /// The page the seams are on.
    pub(crate) fn frame(&self) -> Rect {
        self.frame
    }

    /// The foot of the last item of the page.
    pub(crate) fn foot(&self) -> Option<&Trail> {
        self.edges.foot.as_ref().map(|(foot, _)| foot)
    }

    /// The lead of the first item of the page.
    pub(crate) fn lead(&self) -> Option<&Onset> {
        self.edges.lead.as_ref().map(|(lead, _)| lead)
    }

    /// The bytes where the first and the last item of the page end, in the text of the page.
    pub(crate) fn ends(&self) -> (Option<usize>, Option<usize>) {
        (
            self.edges.lead.as_ref().map(|(_, end)| *end),
            self.edges.foot.as_ref().map(|(_, end)| *end),
        )
    }

    /// These seams for a page whose text is the text `base` with stretches cut out, where the
    /// first and the last paragraph of the page end at the bytes `first` and `last` of `base`.
    pub(crate) fn within(mut self, first: usize, last: usize) -> Seams {
        if let Some((_, end)) = self.edges.lead.as_mut() {
            *end = first;
        }
        if let Some((_, end)) = self.edges.foot.as_mut() {
            *end = last;
        }
        self
    }

    /// The face and left edge a listing at the end of the page goes on from, when the page went
    /// on with the listing `joined`, or after nothing.
    pub(crate) fn end(&self, joined: Option<&Open>) -> Option<(Face, f64)> {
        match (&self.head, joined) {
            (Some(head), Some(open)) if head.sole => Some((head.last.clone(), open.left)),
            _ => self
                .tail
                .as_ref()
                .map(|tail| (tail.face.clone(), tail.left)),
        }
    }

    /// Whether the page goes on with the listing `open`, in the same font and size and with no
    /// run of backticks that its fence would not outlast.
    pub(crate) fn goes_on(&self, open: &Open) -> bool {
        self.head
            .as_ref()
            .is_some_and(|head| head.first == open.face && head.run < open.ticks)
    }
}

/// The ways `blocks` can join a listing, as the page that holds them is the next or the one
/// before.
pub(crate) fn seams(blocks: &[Block], levels: &[Option<Level>]) -> Seams {
    let head = blocks
        .first()
        .zip(levels.first())
        .and_then(|(block, level)| continues(block, *level))
        .and_then(|block| {
            let (first, last) = ends_of(block)?;
            Some(Head {
                first,
                last,
                run: longest_run(&fenced_body(block), '`'),
                sole: blocks.len() == 1,
            })
        });
    let tail = blocks
        .last()
        .zip(levels.last())
        .and_then(|(block, level)| block.as_text().filter(|text| text.code && level.is_none()))
        .and_then(|block| {
            Some(Tail {
                face: ends_of(block)?.1,
                left: left_of(block),
            })
        });
    Seams {
        head,
        tail,
        edges: Edges::default(),
        page: None,
        frame: Rect::default(),
    }
}

pub(super) fn continues(block: &Block, level: Option<Level>) -> Option<&TextBlock> {
    block.as_text().filter(|text| {
        level.is_none()
            && !text.figure
            && !text.tilted
            && !text.vertical
            && text.direction == Direction::Rightward
            && !text.lines.is_empty()
            && text.lines.iter().all(Line::typed)
    })
}

/// Whether the block at `at` is where the text of the page ends, or with `opening` where it
/// starts: no other block sits under it in its column, or beside it in a column further on, or
/// with `opening` over it or beside it in a column before it.
pub(super) fn closes_page(blocks: &[Block], at: usize, opening: bool) -> bool {
    work::add(blocks.len());
    let edge = blocks[at].rect();
    blocks.iter().enumerate().all(|(other, block)| {
        let rect = block.rect();
        let beside = rect.y1.min(edge.y1) - rect.y0.max(edge.y0) > 0.0;
        let (past, farther) = match opening {
            false => (rect.y1 < edge.y0, rect.x0 >= edge.x1),
            true => (rect.y0 > edge.y1, rect.x1 <= edge.x0),
        };
        let in_column = rect.horizontal_overlap(&edge) > 0.0;
        other == at || !(past && in_column || beside && farther)
    })
}

/// The right margin of the column of the block at `at`: the farthest right edge that a block
/// beside or under it, in that column, wraps against, when one does.
pub(super) fn column_margin(blocks: &[Block], at: usize) -> Option<f64> {
    work::add(blocks.len());
    let column = blocks[at].rect();
    blocks
        .iter()
        .filter(|block| block.rect().horizontal_overlap(&column) > 0.0)
        .filter_map(|block| block.as_text()?.wrap_edge())
        .max_by(f64::total_cmp)
}

pub(super) fn breaks_column(blocks: &[Block], from: usize, to: usize) -> bool {
    work::add(blocks.len());
    let (foot, head) = (blocks[from].rect(), blocks[to].rect());
    blocks.iter().enumerate().all(|(at, block)| {
        let rect = block.rect();
        let under_foot = rect.y1 < foot.y0
            && rect.horizontal_overlap(&foot) > 0.0
            && rect.horizontal_overlap(&head) <= 0.0;
        let over_head = rect.y0 > head.y1
            && rect.horizontal_overlap(&head) > 0.0
            && rect.horizontal_overlap(&foot) <= 0.0;
        at == from || at == to || !(under_foot || over_head)
    })
}

pub(super) fn is_prose(block: &TextBlock) -> bool {
    !block.figure
        && !block.tilted
        && !block.vertical
        && block.entry.is_none()
        && block.direction == Direction::Rightward
}

pub(super) fn left_of(block: &TextBlock) -> f64 {
    block
        .lines
        .iter()
        .filter_map(|line| line.mono.as_deref())
        .map(|mono| mono.x0)
        .fold(f64::INFINITY, f64::min)
}

fn ends_of(block: &TextBlock) -> Option<(Face, Face)> {
    Some((
        Face::of(block.lines.first()?),
        Face::of(block.lines.last()?),
    ))
}

#[cfg(test)]
#[path = "seams.test.rs"]
mod tests;
