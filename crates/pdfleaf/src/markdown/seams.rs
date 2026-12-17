use std::sync::Arc;

use super::Level;
use super::MAX_INDENT;
use super::fenced_body;
use super::longest_run;
use crate::layout::Block;
use crate::layout::Line;
use crate::layout::TextBlock;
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

/// How a page can join the listing of the page before it, and be joined by the page after.
///
/// `head` is set when the first block is all typed lines, and `tail` is the face of the last
/// line of the page when its last block is a code block.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seams {
    head: Option<Head>,
    tail: Option<Tail>,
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
    Seams { head, tail }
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
