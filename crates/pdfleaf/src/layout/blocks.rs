use crate::layout::Joint;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Spine;
use crate::layout::Table;
use crate::layout::joint_of;
use crate::text::Direction;
use crate::work;

/// How far below a line, in its size, the next line of the same block can sit.
pub(crate) const MAX_LINE_PITCH: f64 = 1.55;
const MIN_MARGIN_WRAPS: usize = 2;
const RIGHT_TO_LEFT: [std::ops::RangeInclusive<char>; 3] = [
    '\u{0590}'..='\u{08FF}',
    '\u{FB1D}'..='\u{FDFF}',
    '\u{FE70}'..='\u{FEFF}',
];
const MAX_LOOSE_PITCH: f64 = 1.8;
const MAX_SPACED_PITCH: f64 = 3.6;
const LEADING_STEP: f64 = 0.05;
const LEADING_SLACK: f64 = 0.1;
const MIN_LEADING_SAMPLES: u32 = 3;
const MIN_WRAP_WIDTH: f64 = 5.0;
const MAX_TYPES: usize = 16;
const MAX_WORD_WIDTH: f64 = 4.0;
const MAX_WRAP_SHIFT: f64 = 3.0;
const MAX_SIZE_RATIO: f64 = 1.08;
const SHORT_LINE: f64 = 0.15;
const INDENT: f64 = 0.8;
const SAME_EDGE: f64 = 0.1;
const SAME_CENTER: f64 = 0.5;
const MIN_SHAPE_REPEATS: usize = 2;
const OPEN_BLOCKS_SCANNED: usize = 32;

/// Lines that read as one unit, such as a paragraph, a heading, or a list.
///
/// A `tilted` block is text set at an angle, and a `figure` block holds the labels of a chart or
/// a diagram. Neither is a heading, page furniture, or a footnote. A `vertical` block is set in
/// vertical writing mode, its glyphs upright in columns that advance down the page. A block with
/// an `entry` is one entry of a back-of-book index, at that depth under the main entries, which
/// are at depth 0, and no heading, page furniture, or footnote either. The `right_margin` is where
/// the text of the column of the last line wraps, when the page showed one. A block with
/// `captions` set reads as the caption of a picture: the nearest block above or below it, with
/// no block between, and no farther from the picture than from the text beyond it, give or take
/// the slack of its lines.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct TextBlock {
    pub(crate) lines: Vec<Line>,
    pub(crate) rect: Rect,
    pub(crate) tilted: bool,
    pub(crate) direction: Direction,
    pub(crate) mirrored: bool,
    pub(crate) figure: bool,
    pub(crate) code: bool,
    pub(crate) vertical: bool,
    pub(crate) entry: Option<usize>,
    pub(crate) right_margin: Option<RightMargin>,
    pub(crate) captions: bool,
}

/// Where the text of a column wraps: the `edge` its lines are judged full against, and the
/// `band`, the leftmost end of the lines judged full, when the page showed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RightMargin {
    pub(crate) edge: f64,
    pub(crate) band: Option<f64>,
}

/// A picture that a tagged document describes, read as its alternative text on one line.
///
/// `rect` is the top edge of the box the picture covers, with no height, so the picture reads
/// before whatever sits under that edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Picture {
    pub(crate) rect: Rect,
    pub(crate) alt: String,
}

/// One unit of reading order: a block of text, a table, or a described picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Text(TextBlock),
    Table(Table),
    Image(Picture),
}

impl Block {
    /// The box the block takes on the page.
    pub(crate) fn rect(&self) -> Rect {
        match self {
            Block::Text(block) => block.rect,
            Block::Table(table) => table.rect,
            Block::Image(picture) => picture.rect,
        }
    }

    /// The text of the block, if it is not a table.
    pub(crate) fn as_text(&self) -> Option<&TextBlock> {
        match self {
            Block::Text(block) => Some(block),
            Block::Table(_) | Block::Image(_) => None,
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
            Block::Image(picture) => std::mem::size_of::<Picture>() + picture.alt.capacity(),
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
            Block::Image(picture) => picture.alt.shrink_to_fit(),
        }
    }

    /// Every line of the block, a table's cells in row-major order.
    pub(crate) fn lines(&self) -> Vec<&Line> {
        match self {
            Block::Text(block) => block.lines.iter().collect(),
            Block::Table(table) => table.cells.iter().flat_map(|cell| &cell.lines).collect(),
            Block::Image(_) => Vec::new(),
        }
    }
}

impl TextBlock {
    /// Whether the block may be a heading, page furniture, or a footnote, which text set at an
    /// angle, the labels of a figure, the lines of a listing, and the entries of an index are not.
    pub(crate) fn is_structural(&self) -> bool {
        !self.tilted && !self.figure && !self.code && self.entry.is_none()
    }

    /// Whether the glyphs of the block are turned a quarter, as the stamp down the side of a
    /// preprint is, which text in vertical writing mode is not.
    pub(crate) fn is_turned(&self) -> bool {
        self.direction.is_turned() && !self.vertical
    }

    /// The box the block takes on the page. A block of a quarter-turned or mirrored group is laid
    /// out in the frame where it reads left to right, so its box is turned back onto the page.
    pub(crate) fn page_rect(&self) -> Rect {
        if !self.direction.is_turned() && !self.mirrored {
            return self.rect;
        }
        let Rect { x0, y0, x1, y1 } = self.rect;
        let flip = |y: f64| if self.mirrored { -y } else { y };
        let (ax, ay) = self.direction.onto_page(x0, flip(y0));
        let (bx, by) = self.direction.onto_page(x1, flip(y1));
        Rect {
            x0: ax.min(bx),
            y0: ay.min(by),
            x1: ax.max(bx),
            y1: ay.max(by),
        }
    }

    /// Whether the last line closes with a part set apart from the words before it that ends at
    /// the band where the full lines of its column end, as the code at the far end of a running
    /// header does.
    pub(crate) fn closes_with_part_at_margin(&self) -> bool {
        let Some(last) = self.lines.last() else {
            return false;
        };
        last.ends_in_set_apart_part()
            && self
                .right_margin
                .and_then(|margin| margin.band)
                .is_some_and(|band| last.rect.x1 >= band)
    }

    /// The lines of a figure block cut into the rows they were set in.
    pub(crate) fn rows(&self) -> Vec<&[Line]> {
        super::figures::rows(&self.lines)
    }

    fn new(line: Line) -> TextBlock {
        TextBlock {
            rect: line.rect,
            lines: vec![line],
            tilted: false,
            direction: Direction::Rightward,
            mirrored: false,
            figure: false,
            code: false,
            vertical: false,
            entry: None,
            right_margin: None,
            captions: false,
        }
    }

    fn continues_with(&self, line: &Line, leading: &Leading, role: Option<Role>) -> bool {
        let Some(last) = self.lines.last() else {
            return false;
        };
        if role == Some(Role::Restart) {
            return false;
        }
        let shaped = role == Some(Role::Continue) && !starts_item(line);
        let size = last.size.max(line.size).max(1.0);
        let pitch = last.baseline - line.baseline;
        let ratio = last.size.max(line.size) / last.size.min(line.size).max(0.01);
        let limit = leading.limit(last);
        let spaced = leading.runs_on_spaced(last, line, pitch / size);
        pitch > 0.0
            && (pitch <= limit * size
                || spaced
                || self.hangs_under_marker(last, line, leading, limit))
            && (pitch <= MAX_LINE_PITCH * size
                || shaped
                || self.hangs_under_marker(last, line, leading, limit)
                || spaced
                || (!self.is_set_in_under(line, size)
                    && !starts_item(line)
                    && (leading.is_regular(last)
                        || (!last.ends_in_set_apart_cell()
                            && leading
                                .margin(last)
                                .is_some_and(|margin| wraps_onto(last, line, margin))))))
            && !last.ends_in_page_number()
            && ratio <= MAX_SIZE_RATIO
            && last.rect.horizontal_overlap(&line.rect) > 0.0
            && !self.starts_paragraph(last, line, size)
    }

    /// Whether the block sits right below `above` in the same style and size, so that a reader
    /// takes the two for parts of one passage, such as the lines of a quotation that broke into
    /// blocks.
    pub(crate) fn stacks_under(&self, above: &TextBlock) -> bool {
        let (Some(last), Some(first)) = (above.lines.last(), self.lines.first()) else {
            return false;
        };
        let size = last.size.max(first.size).max(1.0);
        let pitch = last.baseline - first.baseline;
        pitch > 0.0
            && pitch <= MAX_LOOSE_PITCH * size
            && style_of(last) == style_of(first)
            && same_size(last.size, first.size)
            && last.rect.horizontal_overlap(&first.rect) > 0.0
    }

    /// Whether `next` carries on the last paragraph of this block past a column break: it starts
    /// higher on the page and right of this block, and the foot of this block goes on in the lead
    /// of `next`.
    pub(crate) fn carries_into(&self, next: &TextBlock) -> bool {
        let (Some((last, edge)), Some(lead)) = (self.foot_line(), next.lead()) else {
            return false;
        };
        next.lines[0].rect.y1 > last.rect.y0
            && next.rect.x0 >= edge
            && goes_on(&Face::of(last), edge, edge - self.rect.x0, &lead)
    }

    /// The foot of this block.
    pub(crate) fn foot(&self) -> Option<Foot> {
        self.foot_line().map(|(last, edge)| Foot {
            face: Face::of(last),
            edge,
            measure: edge - self.rect.x0,
            code: last.runs.last().is_some_and(|run| run.style.code),
            tail: Tip::end_of(&last.text),
        })
    }

    /// The lead of this block, measured against the right edge it wraps against itself. A block of
    /// one line has a lead without a second line, which only a sibling item after it can carry on.
    pub(crate) fn lead(&self) -> Option<Lead> {
        let first = self.lines.first()?;
        Some(Lead {
            first: Face::of(first),
            second: self
                .lines
                .get(1)
                .filter(|line| !starts_item(line))
                .map(Face::of),
            left: self.rect.x0,
            margin: self.wrap_edge(),
            head: Tip::start_of(&first.text),
            next: None,
        })
    }

    /// The right edge this block wraps against at least twice, when it does.
    pub(crate) fn wrap_edge(&self) -> Option<f64> {
        self.foot_line().map(|(_, edge)| edge)
    }

    fn foot_line(&self) -> Option<(&Line, f64)> {
        let [_, .., last] = self.lines.as_slice() else {
            return None;
        };
        let edge = self.rect.x1;
        let wraps = self
            .lines
            .windows(2)
            .filter(|pair| crate::list::runs_on(&pair[0], &pair[1], edge))
            .count();
        (wraps >= MIN_MARGIN_WRAPS).then_some((last, edge))
    }

    fn hangs_under_marker(&self, last: &Line, line: &Line, leading: &Leading, limit: f64) -> bool {
        let size = last.size.max(line.size).max(1.0);
        self.lines.first().is_some_and(|first| {
            !starts_item(line)
                && first
                    .item_text_start()
                    .is_some_and(|start| (line.rect.x0 - start).abs() <= SAME_EDGE * size)
                && last.baseline - line.baseline <= (limit + LEADING_SLACK) * size
        }) && leading
            .margin(last)
            .is_some_and(|margin| wraps_onto(last, line, margin))
    }

    fn is_indented(&self, line: &Line, size: f64) -> bool {
        line.rect.x0 - self.rect.x0 > INDENT * size
    }

    fn is_set_in_under(&self, line: &Line, size: f64) -> bool {
        self.is_indented(line, size)
            && !self.lines.first().is_some_and(|first| {
                first.bullet > 0 || starts_item(first) || opens_with_mark(first)
            })
    }

    fn starts_paragraph(&self, last: &Line, line: &Line, size: f64) -> bool {
        let flush = (line.rect.x0 - self.rect.x0).abs() <= SAME_EDGE * size;
        if !flush && Self::is_centered_with(last, line, size) {
            return false;
        }
        let ends_short = last.rect.x1 < self.rect.x1 - SHORT_LINE * self.rect.width();
        let indented = self.is_indented(line, size);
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

/// What the rule that a paragraph goes on across a break reads of one line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    style: (bool, bool),
    size: f64,
    x0: f64,
    reach: f64,
    first_word: f64,
    bare: bool,
    ends_sentence: bool,
    rightward: bool,
}

impl Face {
    fn of(line: &Line) -> Face {
        Face {
            style: style_of(line),
            size: line.size,
            x0: line.rect.x0,
            reach: line.reach_past_space(),
            first_word: line.first_word,
            bare: crate::list::is_bare_marker(line.text.trim()),
            ends_sentence: crate::list::ends_sentence(&line.text),
            rightward: reads_rightward(&line.text),
        }
    }

    fn runs_on(&self, next: &Face, edge: f64) -> bool {
        self.reach + next.first_word > edge
            && !self.bare
            && next.x0 >= self.x0 - crate::list::INDENT_STEP * next.size
    }
}

const TIP: usize = 24;

/// The start or the end of the text of a line, cut at a character, which is all that tells how
/// the text goes on from it or after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tip {
    len: u8,
    bytes: [u8; TIP],
}

impl Tip {
    fn start_of(text: &str) -> Tip {
        let mut end = text.len().min(TIP);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        Tip::of(&text[..end])
    }

    fn end_of(text: &str) -> Tip {
        let mut start = text.len().saturating_sub(TIP);
        while !text.is_char_boundary(start) {
            start += 1;
        }
        Tip::of(&text[start..])
    }

    fn of(text: &str) -> Tip {
        let mut bytes = [0; TIP];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Tip {
            len: text.len() as u8,
            bytes,
        }
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }
}

/// The last line of a paragraph, the right edge its block wraps against, which only a block
/// that wraps against it at least twice has, and the measure from its left edge to that one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Foot {
    face: Face,
    edge: f64,
    measure: f64,
    code: bool,
    tail: Tip,
}

/// The first two lines of a paragraph, the left edge of their block, the right margin of its
/// column where a block there wraps against one, and the list item that comes right after the
/// paragraph, when one does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lead {
    first: Face,
    second: Option<Face>,
    left: f64,
    margin: Option<f64>,
    head: Tip,
    next: Option<Seat>,
}

/// Where a list item stands: its kind, the x of its marker, its size, and its font style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seat {
    pub(crate) kind: crate::list::Kind,
    pub(crate) x: f64,
    pub(crate) size: f64,
    style: (bool, bool),
}

impl Seat {
    /// The seat of the item of kind `kind` that opens with `line`.
    pub(crate) fn of(line: &Line, kind: crate::list::Kind) -> Seat {
        Seat {
            kind,
            x: line.rect.x0,
            size: line.size,
            style: style_of(line),
        }
    }

    fn precedes(&self, next: &Seat) -> bool {
        self.style == next.style
            && same_size(self.size, next.size)
            && crate::list::is_sibling(
                self.kind,
                self.x,
                next.kind,
                next.x,
                self.size.max(next.size).max(1.0),
            )
    }
}

impl Lead {
    /// The lead with the right margin `margin` of its column, which blocks there wrap against,
    /// in place of its own.
    pub(crate) fn within(self, margin: Option<f64>) -> Lead {
        Lead { margin, ..self }
    }

    /// The lead with the item `next` that comes right after its paragraph.
    pub(crate) fn followed_by(self, next: Seat) -> Lead {
        Lead {
            next: Some(next),
            ..self
        }
    }
}

impl Foot {
    /// Whether the paragraph ends in a full line that ends no sentence, and the paragraph of
    /// `lead` goes on from it: in the same style and size, from a line that starts in the middle
    /// of a sentence and is full too, and not indented past the line under it.
    pub(crate) fn goes_into(&self, lead: &Lead) -> bool {
        goes_on(&self.face, self.edge, self.measure, lead)
    }

    /// Whether the list item `seat` this is the foot of, whose text starts at the x `start`, goes
    /// on in the paragraph of `lead`: in the same style and size, from a line that starts in the
    /// middle of a sentence at the left edge of the text of the item, as far as a line of the item
    /// itself may stray from it. The list has to say so: either the item after the paragraph is
    /// the sibling of this one, or the paragraph runs on as one does, from a full first line.
    pub(crate) fn goes_on_item(&self, seat: &Seat, start: f64, lead: &Lead) -> bool {
        let (last, first) = (&self.face, &lead.first);
        let size = last.size.max(first.size).max(1.0);
        let sibling = lead.next.as_ref().is_some_and(|next| seat.precedes(next));
        last.style == first.style
            && same_size(last.size, first.size)
            && (first.x0 - start).abs() <= SAME_EDGE * size
            && last.runs_on(first, self.edge)
            && !last.ends_sentence
            && last.rightward
            && first.rightward
            && (sibling || lead.runs_full(self.measure))
    }

    /// How the text of the lead joins the text of the paragraph.
    pub(crate) fn joint(&self, lead: &Lead) -> Joint {
        joint_of(self.tail.as_str(), lead.head.as_str(), self.code)
    }
}

/// What the last item of a page shows of itself to the page after: the foot of a paragraph, the
/// foot of a list item with its seat and the x where its text starts, or the spine of a pipe table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Trail {
    Paragraph(Foot),
    Item(Foot, Seat, f64),
    Table(Spine),
}

/// What the first item of a page shows of itself to the page before: the lead of a paragraph, or
/// the spine of a pipe table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Onset {
    Paragraph(Lead),
    Table(Spine),
}

impl Trail {
    /// Whether the item of `onset` goes on from this one: a paragraph from a paragraph as
    /// `Foot::goes_into` says, a list item from a paragraph as `Foot::goes_on_item` says, and a
    /// table from a table as `Spine::continues` says.
    pub(crate) fn goes_into(&self, onset: &Onset) -> bool {
        match (self, onset) {
            (Trail::Paragraph(foot), Onset::Paragraph(lead)) => foot.goes_into(lead),
            (Trail::Item(foot, seat, start), Onset::Paragraph(lead)) => {
                foot.goes_on_item(seat, *start, lead)
            }
            (Trail::Table(spine), Onset::Table(next)) => spine.continues(next),
            _ => false,
        }
    }

    /// Whether this item ran out of room at the foot of its page `earlier` and the item of
    /// `onset` starts at the top of the next page `later`, in a document whose text leaves the
    /// margins `margins` below and above it, as `Spine::fills_page` says for tables, which
    /// also go on only between pages of one size. A paragraph shows it already by a full last
    /// line.
    pub(crate) fn fills(
        &self,
        onset: &Onset,
        margins: (f64, f64),
        earlier: Rect,
        later: Rect,
    ) -> bool {
        match (self, onset) {
            (Trail::Table(spine), Onset::Table(next)) => {
                let step = spine.step();
                (earlier.width() - later.width()).abs() <= step
                    && (earlier.height() - later.height()).abs() <= step
                    && spine.fills_page(next, (earlier.y0 + margins.0, later.y1 - margins.1))
            }
            _ => true,
        }
    }

    /// This trail for an item that went on from the item of `earlier`: a table keeps the first row
    /// of the table it goes on from, and the tail of a list item keeps where its text starts.
    pub(crate) fn after(self, earlier: &Trail) -> Trail {
        match (self, earlier) {
            (Trail::Paragraph(foot), Trail::Item(_, seat, start)) => {
                Trail::Item(foot, *seat, *start)
            }
            (Trail::Table(spine), Trail::Table(first)) => Trail::Table(spine.headed_by(first)),
            (trail, _) => trail,
        }
    }
}

fn goes_on(last: &Face, edge: f64, measure: f64, lead: &Lead) -> bool {
    let first = &lead.first;
    let in_column = Face {
        x0: first.x0 - lead.left + edge - measure,
        ..*first
    };
    last.style == first.style
        && same_size(last.size, first.size)
        && last.runs_on(&in_column, edge)
        && !last.ends_sentence
        && lead.runs_full(measure)
        && last.rightward
        && first.rightward
}

impl Lead {
    fn runs_full(&self, measure: f64) -> bool {
        let Some(second) = &self.second else {
            return false;
        };
        let first = &self.first;
        let size = first.size.max(second.size).max(1.0);
        first.x0 <= second.x0 + SAME_EDGE * size
            && first.runs_on(second, self.margin.unwrap_or(self.left + measure))
    }
}

/// Whether `line` sits one ordinary line below `above`, flush with its left edge and in the same
/// style and size, so that a reader takes it for the wrapped tail of `above`.
pub(super) fn wraps_below(above: &Line, line: &Line) -> bool {
    let size = above.size.max(line.size).max(1.0);
    let pitch = above.baseline - line.baseline;
    pitch > 0.0
        && pitch <= MAX_LINE_PITCH * size
        && style_of(above) == style_of(line)
        && same_size(above.size, line.size)
        && (line.rect.x0 - above.rect.x0).abs() <= SAME_EDGE * size
        && above.rect.horizontal_overlap(&line.rect) > 0.0
}

fn wraps_onto(last: &Line, line: &Line, margin: Margin) -> bool {
    let size = last.size.max(line.size).max(1.0);
    let left_of_marker = line.rect.x0 < last.rect.x0 - SAME_EDGE * size && starts_item(last);
    !left_of_marker
        && last.rect.width() >= MIN_WRAP_WIDTH * size
        && if margin.spaced {
            last.is_full_before(line, margin.edge)
        } else {
            last.is_full_before_any_character(line, margin.edge)
        }
}

#[derive(Clone, Copy, Debug)]
struct Margin {
    edge: f64,
    band: Option<f64>,
    spaced: bool,
}

fn has_letters(line: &Line) -> bool {
    line.text.chars().any(char::is_alphabetic)
}

fn opens_with_mark(line: &Line) -> bool {
    line.text
        .split_whitespace()
        .next()
        .is_some_and(|word| !word.chars().any(char::is_alphanumeric))
}

fn starts_item(line: &Line) -> bool {
    crate::list::Marker::parse(&line.text).is_some()
}

/// The leading of each kind of line on a page, learned from how its lines wrap.
#[derive(Debug, Default)]
pub(crate) struct Leading {
    kinds: Vec<Type>,
}

#[derive(Debug)]
struct Type {
    size: f64,
    style: (bool, bool),
    steps: Vec<(i64, u32)>,
    loose: Vec<(i64, u32)>,
    pairs: Vec<(i64, bool)>,
    run_on: Option<f64>,
    limit: f64,
    regular: bool,
    spans: Vec<(f64, f64)>,
    fulls: Vec<(f64, f64)>,
    columns: Vec<Column>,
    tolerance: f64,
    spaced: bool,
    word_width: f64,
    words: u32,
}

impl Type {
    fn is(&self, line: &Line) -> bool {
        self.style == style_of(line) && same_size(self.size, line.size)
    }

    fn new(line: &Line) -> Type {
        Type {
            size: line.size,
            style: style_of(line),
            steps: Vec::new(),
            loose: Vec::new(),
            pairs: Vec::new(),
            run_on: None,
            limit: MAX_LINE_PITCH,
            regular: false,
            spans: Vec::new(),
            fulls: Vec::new(),
            columns: Vec::new(),
            tolerance: 0.0,
            spaced: false,
            word_width: 0.0,
            words: 0,
        }
    }

    fn note(&mut self, line: &Line) {
        if line.rect.width() >= MIN_WRAP_WIDTH * line.size.max(1.0) {
            self.spans.push((line.rect.x0, line.rect.x1));
        }
        if line.words.len() > 1 {
            self.word_width += line.words.iter().map(|(x0, x1)| x1 - x0).sum::<f64>();
            self.words += line.words.len() as u32;
        }
    }

    fn settle(&mut self) {
        let size = self.size.max(1.0);
        let word = self.word_width / f64::from(self.words.max(1));
        (self.tolerance, self.spaced) = if self.words > 0 && word <= MAX_WORD_WIDTH * size {
            (word.max(size), true)
        } else {
            (size, false)
        };
        self.spans
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        work::add(self.spans.len());
        let mut spans = std::mem::take(&mut self.spans).into_iter();
        let Some((x0, x1)) = spans.next() else {
            return;
        };
        let mut column = Column::new(x0, x1);
        for (x0, x1) in spans {
            if x0 < column.x1 {
                column.x1 = column.x1.max(x1);
                column.ends.push(x1);
            } else {
                let done = std::mem::replace(&mut column, Column::new(x0, x1));
                self.columns.push(done.settled(self.tolerance));
            }
        }
        self.columns.push(column.settled(self.tolerance));
    }

    fn agreed_step(steps: &[(i64, u32)]) -> Option<i64> {
        let total: u32 = steps.iter().map(|(_, count)| count).sum();
        let agrees = |count: u32| count >= MIN_LEADING_SAMPLES && count * 2 >= total;
        let at = |step: i64| {
            steps
                .iter()
                .find(|(seen, _)| *seen == step)
                .map_or(0, |(_, count)| *count)
        };
        let majority = steps
            .iter()
            .filter(|(_, count)| agrees(*count))
            .max_by_key(|(step, count)| (*count, std::cmp::Reverse(*step)));
        if let Some((step, _)) = majority {
            return Some(*step);
        }
        let (step, count) = steps
            .iter()
            .map(|(step, count)| (*step, count + at(step - 1)))
            .max_by_key(|(step, count)| (*count, std::cmp::Reverse(*step)))?;
        agrees(count).then_some(step)
    }

    fn spaced_apart(pairs: &[(i64, bool)]) -> Option<i64> {
        let narrowest = pairs.iter().map(|(step, _)| *step).min()?;
        let (within, beyond): (Vec<_>, Vec<_>) =
            pairs.iter().partition(|(step, _)| *step <= narrowest + 1);
        let apart = within.iter().all(|(_, runs)| *runs)
            && !beyond.is_empty()
            && beyond.iter().all(|(_, runs)| !*runs);
        apart.then_some(narrowest + 1)
    }

    fn column_at(&self, center: f64) -> Option<usize> {
        let at = self.columns.partition_point(|column| column.x1 <= center);
        self.columns.get(at).filter(|column| column.x0 <= center)?;
        Some(at)
    }

    fn settle_band(&mut self) {
        work::add(self.fulls.len());
        for (center, x1) in std::mem::take(&mut self.fulls) {
            let Some(at) = self.column_at(center) else {
                continue;
            };
            let column = &mut self.columns[at];
            if x1 + self.tolerance >= column.x1 {
                column.band = Some(column.band.map_or(x1, |seen| seen.min(x1)));
            }
        }
    }

    fn margin(&self, line: &Line) -> Option<Margin> {
        work::add(1);
        let center = (line.rect.x0 + line.rect.x1) / 2.0;
        let column = &self.columns[self.column_at(center)?];
        let from = column
            .ends
            .partition_point(|end| *end < line.rect.x1 - self.tolerance);
        let anchor = *column.anchors.get(from)?;
        Some(Margin {
            edge: *column.reach.get(anchor)?,
            band: column.band,
            spaced: self.spaced,
        })
    }
}

#[derive(Debug)]
struct Column {
    x0: f64,
    x1: f64,
    ends: Vec<f64>,
    anchors: Vec<usize>,
    reach: Vec<f64>,
    band: Option<f64>,
}

impl Column {
    fn new(x0: f64, x1: f64) -> Column {
        Column {
            x0,
            x1,
            ends: vec![x1],
            anchors: Vec::new(),
            reach: Vec::new(),
            band: None,
        }
    }

    fn settled(mut self, tolerance: f64) -> Column {
        self.ends.sort_unstable_by(f64::total_cmp);
        let count = self.ends.len();
        self.anchors = vec![count; count + 1];
        self.reach = self.ends.clone();
        let mut low = 0;
        let mut high = 0;
        for at in 0..count {
            let end = self.ends[at];
            while self.ends[low] < end - tolerance {
                low += 1;
            }
            while high < count && self.ends[high] <= end + tolerance {
                high += 1;
            }
            if high - low >= MIN_LEADING_SAMPLES as usize {
                self.anchors[at] = at;
            }
        }
        for at in (0..count).rev() {
            if self.anchors[at] == count {
                self.anchors[at] = self.anchors[at + 1];
            }
            if at + 1 < count && self.ends[at + 1] - self.ends[at] <= tolerance {
                self.reach[at] = self.reach[at + 1];
            }
        }
        self
    }
}

fn reads_rightward(text: &str) -> bool {
    text.chars()
        .find(|char| char.is_alphabetic())
        .is_some_and(|char| !RIGHT_TO_LEFT.iter().any(|range| range.contains(&char)))
}

fn style_of(line: &Line) -> (bool, bool) {
    (line.font.bold, line.font.italic)
}

fn runs_on(line: &Line) -> bool {
    line.text
        .trim_end()
        .chars()
        .next_back()
        .is_some_and(|char| {
            char.is_alphabetic() || matches!(char, ',' | '-' | '\u{3001}' | '\u{FF0C}')
        })
}

fn runs_on_into(above: &Line, line: &Line) -> bool {
    runs_on(above) && continues_sentence(line) && !starts_item(above) && !starts_item(line)
}

fn wraps_into(above: &Line, line: &Line) -> bool {
    let ends_in_word = above
        .text
        .split_whitespace()
        .next_back()
        .is_some_and(|word| !word.chars().any(|char| char.is_numeric()));
    runs_on_into(above, line) && ends_in_word && above.rect.x1 + above.size.max(1.0) >= line.rect.x1
}

fn continues_sentence(line: &Line) -> bool {
    line.text
        .chars()
        .find(|char| char.is_alphanumeric())
        .is_some_and(|char| char.is_alphabetic() && !char.is_uppercase())
}

fn same_size(a: f64, b: f64) -> bool {
    a.max(b) / a.min(b).max(0.01) <= MAX_SIZE_RATIO
}

impl Leading {
    /// Learns the leading of the page whose `lines` are given in any order.
    pub(crate) fn of_page(lines: &[Line]) -> Leading {
        let mut sorted: Vec<&Line> = lines.iter().collect();
        sorted.sort_by(|a, b| {
            b.baseline
                .total_cmp(&a.baseline)
                .then(a.rect.x0.total_cmp(&b.rect.x0))
        });
        Leading::of(&sorted)
    }

    fn of(lines: &[&Line]) -> Leading {
        let mut leading = Leading::default();
        for line in lines.iter().copied() {
            let kind = match leading.kinds.iter().position(|kind| kind.is(line)) {
                Some(kind) => kind,
                None if leading.kinds.len() >= MAX_TYPES => continue,
                None => {
                    leading.kinds.push(Type::new(line));
                    leading.kinds.len() - 1
                }
            };
            leading.kinds[kind].note(line);
        }
        for kind in &mut leading.kinds {
            kind.settle();
        }
        let shapes = shapes_of(lines);
        for (at, line) in lines.iter().enumerate() {
            let from = at.saturating_sub(OPEN_BLOCKS_SCANNED);
            work::add(at - from + 1);
            let size = line.size.max(1.0);
            let window = &lines[from..at];
            let shaped = shapes.roles[at] == Some(Role::Continue) && !starts_item(line);
            let shaped_above = shapes.above[at].filter(|_| shaped).map(|over| lines[over]);
            let above = shaped_above.or_else(|| {
                window.iter().rev().copied().find(|above| {
                    let pitch = above.baseline - line.baseline;
                    pitch > 0.0
                        && style_of(above) == style_of(line)
                        && same_size(above.size, line.size)
                        && above.rect.horizontal_overlap(&line.rect) > 0.0
                        && line.rect.x0 >= above.rect.x0 - SAME_EDGE * size
                        && line.rect.x0 - above.rect.x0 <= MAX_WRAP_SHIFT * size
                })
            });
            let Some(above) = above else {
                continue;
            };
            if has_letters(above)
                && has_letters(line)
                && above.baseline - line.baseline > MAX_LOOSE_PITCH * size
                && let Some(kind) = leading.kinds.iter().position(|kind| kind.is(above))
            {
                let step = ((above.baseline - line.baseline) / size / LEADING_STEP).round() as i64;
                leading.kinds[kind]
                    .pairs
                    .push((step, wraps_into(above, line)));
            }
            let wraps = leading
                .margin(above)
                .is_some_and(|margin| wraps_onto(above, line, margin));
            if !wraps && !shaped {
                continue;
            }
            let center = (above.rect.x0 + above.rect.x1) / 2.0;
            let adjacent = window.iter().rev().copied().find(|over| {
                over.baseline > line.baseline && over.rect.horizontal_overlap(&line.rect) > 0.0
            });
            if wraps
                && adjacent.is_some_and(|over| std::ptr::eq(over, above))
                && let Some(kind) = leading.kinds.iter().position(|kind| kind.is(above))
            {
                leading.kinds[kind].fulls.push((center, above.rect.x1));
            }
            if !(has_letters(above) && has_letters(line)) {
                continue;
            }
            let loose = above.baseline - line.baseline > MAX_LOOSE_PITCH * size;
            if loose && !runs_on_into(above, line) {
                continue;
            }
            let step = ((above.baseline - line.baseline) / size / LEADING_STEP).round() as i64;
            let Some(kind) = leading.kinds.iter().position(|kind| kind.is(line)) else {
                continue;
            };
            let kind = &mut leading.kinds[kind];
            let steps = match loose {
                true => &mut kind.loose,
                false => &mut kind.steps,
            };
            match steps.iter_mut().find(|(seen, _)| *seen == step) {
                Some((_, count)) => *count += 1,
                None => steps.push((step, 1)),
            }
        }
        for kind in &mut leading.kinds {
            kind.settle_band();
            if let Some(step) = Type::agreed_step(&kind.steps) {
                let pitch = step as f64 * LEADING_STEP + LEADING_SLACK;
                kind.limit = pitch.clamp(MAX_LINE_PITCH, MAX_LOOSE_PITCH);
                kind.regular = true;
            } else if let Some(step) = Type::agreed_step(&kind.loose) {
                let pitch = step as f64 * LEADING_STEP + LEADING_SLACK;
                kind.limit = pitch.min(MAX_SPACED_PITCH);
            } else if let Some(step) = Type::spaced_apart(&kind.pairs) {
                let pitch = step as f64 * LEADING_STEP + LEADING_SLACK;
                kind.run_on = Some(pitch.min(MAX_SPACED_PITCH));
            }
            work::add(kind.steps.len() + kind.loose.len() + kind.pairs.len());
        }
        leading
    }

    fn margin(&self, line: &Line) -> Option<Margin> {
        self.kinds
            .iter()
            .find(|kind| kind.is(line))
            .and_then(|kind| kind.margin(line))
    }

    fn right_margin(&self, line: &Line) -> Option<RightMargin> {
        self.margin(line)
            .or_else(|| {
                self.kinds
                    .iter()
                    .filter_map(|kind| kind.margin(line))
                    .max_by(|a, b| a.edge.total_cmp(&b.edge))
            })
            .map(|margin| RightMargin {
                edge: margin.edge,
                band: margin.band,
            })
    }

    fn runs_on_spaced(&self, above: &Line, line: &Line, pitch: f64) -> bool {
        wraps_into(above, line)
            && self
                .kinds
                .iter()
                .find(|kind| kind.is(above))
                .and_then(|kind| kind.run_on)
                .is_some_and(|run_on| pitch <= run_on)
    }

    fn is_regular(&self, line: &Line) -> bool {
        self.kinds
            .iter()
            .find(|kind| kind.is(line))
            .is_some_and(|kind| kind.regular && kind.spaced)
    }

    /// The most that the baselines of two lines of the kind of `line` stand apart, in sizes, for
    /// one to run on from the other.
    pub(crate) fn limit(&self, line: &Line) -> f64 {
        self.kinds
            .iter()
            .find(|kind| kind.is(line))
            .map_or(MAX_LINE_PITCH, |kind| kind.limit)
    }
}

/// The lines of one index entry as a block of its own, in the order given, at `depth`.
pub(crate) fn entry(lines: Vec<Line>, depth: usize) -> Option<TextBlock> {
    work::add(lines.len());
    let mut lines = lines.into_iter();
    let mut block = TextBlock::new(lines.next()?);
    for line in lines {
        block.push(line);
    }
    block.entry = Some(depth);
    Some(block)
}

/// Stacks lines into blocks, each line joining the nearest block it continues directly below.
pub(crate) fn build(lines: Vec<Line>) -> Vec<TextBlock> {
    let leading = Leading::of_page(&lines);
    build_with(lines, &leading)
}

/// Stacks lines into blocks as `build` does, by the `leading` learned for the page.
pub(crate) fn build_with(mut lines: Vec<Line>, leading: &Leading) -> Vec<TextBlock> {
    work::add(lines.len());
    lines.sort_by(|a, b| {
        b.baseline
            .total_cmp(&a.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    let roles = shapes_of(&lines.iter().collect::<Vec<_>>()).roles;
    let mut blocks: Vec<TextBlock> = Vec::new();
    for (line, role) in lines.into_iter().zip(roles) {
        work::add(blocks.len().min(OPEN_BLOCKS_SCANNED) + 1);
        let target = blocks
            .iter_mut()
            .rev()
            .take(OPEN_BLOCKS_SCANNED)
            .filter(|block| block.continues_with(&line, leading, role))
            .min_by(|a, b| distance(a, &line).total_cmp(&distance(b, &line)));
        match target {
            Some(block) => block.push(line),
            None => blocks.push(TextBlock::new(line)),
        }
    }
    for block in &mut blocks {
        block.right_margin = block
            .lines
            .last()
            .and_then(|last| leading.right_margin(last));
    }
    blocks
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Restart,
    Continue,
}

#[derive(Debug, Default)]
struct Shapes {
    roles: Vec<Option<Role>>,
    above: Vec<Option<usize>>,
}

fn shapes_of(lines: &[&Line]) -> Shapes {
    let mut above_of: Vec<Option<usize>> = Vec::with_capacity(lines.len());
    let mut run_of: Vec<usize> = Vec::with_capacity(lines.len());
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let from = at.saturating_sub(OPEN_BLOCKS_SCANNED);
        work::add(at - from + 1);
        let size = line.size.max(1.0);
        let above = (from..at).rev().find(|&over| {
            let over = lines[over];
            let pitch = over.baseline - line.baseline;
            pitch > 0.0
                && pitch <= MAX_LOOSE_PITCH * size.max(over.size)
                && same_size(over.size, line.size)
                && over.rect.horizontal_overlap(&line.rect) > 0.0
        });
        above_of.push(above);
        let run = above.map_or_else(
            || {
                runs.push(Vec::new());
                runs.len() - 1
            },
            |over| run_of[over],
        );
        run_of.push(run);
        runs[run].push(at);
    }
    let mut roles = vec![None; lines.len()];
    for run in &runs {
        let chained = run
            .windows(2)
            .all(|pair| above_of[pair[1]] == Some(pair[0]));
        if run.len() > 1 && chained {
            shape_of(lines, run, &mut roles);
        }
    }
    Shapes {
        roles,
        above: above_of,
    }
}

fn shape_of(lines: &[&Line], run: &[usize], roles: &mut [Option<Role>]) {
    work::add(run.len());
    let x0 = |at: usize| lines[at].rect.x0;
    let left = run.iter().map(|&at| x0(at)).fold(f64::INFINITY, f64::min);
    let size = |at: usize| lines[at].size.max(1.0);
    let Some(edge) = run
        .iter()
        .map(|&at| x0(at))
        .find(|x| x - left > INDENT * size(run[0]))
    else {
        return;
    };
    let at_edge = |at: usize, edge: f64| (x0(at) - edge).abs() <= SAME_EDGE * size(at);
    if !run.iter().all(|&at| at_edge(at, left) || at_edge(at, edge)) {
        return;
    }
    let set_in: Vec<bool> = run.iter().map(|&at| at_edge(at, edge)).collect();
    let opens_set_in = set_in[0];
    let shown = set_in
        .windows(2)
        .filter(|pair| pair[0] == opens_set_in && pair[1] != opens_set_in)
        .count();
    let mixed = set_in
        .windows(2)
        .any(|pair| pair[0] == opens_set_in && pair[1] == opens_set_in);
    let cut = opens_set_in && !set_in.windows(2).any(|pair| !pair[0] && !pair[1]);
    if shown < MIN_SHAPE_REPEATS || mixed || cut {
        return;
    }
    for (&at, &set_in) in run.iter().zip(&set_in) {
        roles[at] = Some(match set_in == opens_set_in {
            true => Role::Restart,
            false => Role::Continue,
        });
    }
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
