use std::collections::HashMap;
use std::collections::HashSet;

use crate::heading::HEADING_RATIO;
use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::markdown;
use crate::roman;
use crate::text::Direction;
use crate::text::geometry::PageGeometry;

const EDGE_FRACTION: f64 = 0.1;
const HEIGHT_TOLERANCE: f64 = 3.0;
const MIN_PAGES: usize = 2;
const MAX_DIGITS: usize = 5;
const MAX_ROMAN: usize = 3999;
const EDGES: usize = 3;
const MIN_SEQUENCE: usize = 2;
const MIN_LONG_SEQUENCE: usize = 3;

type Member = (f64, usize, usize, bool);

type NumberGroup = (Edge, NumberStyle, i64);

fn number_group(candidate: &Candidate, index: i64) -> Option<NumberGroup> {
    let number = candidate.page_number?;
    Some((candidate.edge, number.style, number.value - index))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NumberStyle {
    Arabic,
    LowerRoman,
    UpperRoman,
}

/// The value and style of a block whose whole text is a page number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageNumber {
    pub(crate) value: i64,
    pub(crate) style: NumberStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Edge {
    Top,
    Bottom,
    Side,
}

/// A text block that could be furniture: it lies wholly within the top or bottom tenth of the
/// page with no other text block between it and that edge, or it is turned a quarter and lies
/// wholly within the left or right tenth, outside every upright block.
///
/// For a block at the `Side`, `y` is the gap between the block and the side of the page it is
/// nearest to, so a title down the outer margin has the same `y` on a left and a right page.
///
/// A page number also counts as one when it lies further in from the edge than that tenth but
/// still has no other text block between it and the edge, as a wide margin sets it, the page
/// holds other text to set it apart from, and it is set no larger than a heading would be. Such a
/// block is `inside` and takes part only in page number sequences, whose run of values proves it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub(crate) block: usize,
    pub(crate) edge: Edge,
    pub(crate) key: String,
    pub(crate) y: f64,
    pub(crate) page_number: Option<PageNumber>,
    pub(crate) heading: bool,
    pub(crate) inside: bool,
}

/// The displayed box of a page: its crop box turned by the page rotation, lowered to the origin.
pub(crate) fn displayed_box(crop_box: [f64; 4], rotate: i64) -> Rect {
    let (width, height) = PageGeometry { crop_box, rotate }.displayed_size();
    Rect {
        x0: 0.0,
        y0: 0.0,
        x1: width,
        y1: height,
    }
}

/// The blocks of a page that could be furniture, in block order.
pub(crate) fn candidates(blocks: &[Block], displayed: Rect) -> Vec<Candidate> {
    let reach = Reach::of(blocks, displayed);
    let columns = upright_span(blocks);
    let band_width = (displayed.x1 - displayed.x0) * EDGE_FRACTION;
    let body = markdown::body_size(blocks);
    let mut found = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let Some(text) = block.as_text().filter(|text| text.is_structural()) else {
            continue;
        };
        let rect = text.page_rect();
        if text.direction.is_turned() {
            if let Some(side) =
                columns.and_then(|columns| side_gap(rect, displayed, band_width, columns))
            {
                found.push(candidate(index, text, Edge::Side, side.0, body));
            }
            continue;
        }
        if let Some(edge) = reach.edge(rect) {
            found.push(candidate(index, text, edge, rect.y0, body));
        } else if let Some(edge) = reach.outermost(rect) {
            let inside = Candidate {
                inside: true,
                ..candidate(index, text, edge, rect.y0, body)
            };
            if inside.page_number.is_some() && !inside.heading {
                found.push(inside);
            }
        }
    }
    found
}

fn candidate(index: usize, text: &TextBlock, edge: Edge, y: f64, body: f64) -> Candidate {
    let words: Vec<&str> = text
        .lines
        .iter()
        .flat_map(|line| line.text.split_whitespace())
        .collect();
    let joined = words.join(" ");
    Candidate {
        block: index,
        edge,
        key: digits_as_placeholder(&joined),
        y,
        page_number: parse_page_number(&joined),
        heading: edge != Edge::Side
            && text
                .lines
                .iter()
                .any(|line| line.size >= HEADING_RATIO * body),
        inside: false,
    }
}

/// A block of typed lines whose first or last line was set apart as a block of its own, by the
/// position of each part among the blocks of the page: the `head` and `tail` lines, the `body`
/// that is left, and the `rect` and `code` flag the whole block had.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Split {
    rect: Rect,
    code: bool,
    head: Option<usize>,
    body: Option<usize>,
    tail: Option<usize>,
}

impl Split {
    fn parts(&self) -> impl Iterator<Item = usize> {
        [self.head, self.body, self.tail].into_iter().flatten()
    }
}

/// What a page keeps of the lines of a listing that were rejoined to it, to set them apart again.
pub(crate) struct Rejoined {
    host: usize,
    front: usize,
    len: usize,
    rect: Rect,
    code: bool,
}

struct Reach {
    top_line: f64,
    bottom_line: f64,
    displayed: Rect,
    highest_bottom: f64,
    lowest_top: f64,
    texts: usize,
}

impl Reach {
    fn of(blocks: &[Block], displayed: Rect) -> Reach {
        let band = (displayed.y1 - displayed.y0) * EDGE_FRACTION;
        let texts = || {
            blocks
                .iter()
                .filter_map(Block::as_text)
                .map(TextBlock::page_rect)
        };
        Reach {
            top_line: displayed.y1 - band,
            bottom_line: displayed.y0 + band,
            displayed,
            highest_bottom: texts().map(|rect| rect.y0).fold(f64::MIN, f64::max),
            lowest_top: texts().map(|rect| rect.y1).fold(f64::MAX, f64::min),
            texts: texts().count(),
        }
    }

    fn outermost(&self, rect: Rect) -> Option<Edge> {
        if self.texts < 2 || rect.y1.partial_cmp(&rect.y0) != Some(std::cmp::Ordering::Greater) {
            None
        } else if rect.y1 <= self.displayed.y1 && self.highest_bottom < rect.y1 {
            Some(Edge::Top)
        } else if rect.y0 >= self.displayed.y0 && self.lowest_top > rect.y0 {
            Some(Edge::Bottom)
        } else {
            None
        }
    }

    fn edge(&self, rect: Rect) -> Option<Edge> {
        if rect.y1.partial_cmp(&rect.y0) != Some(std::cmp::Ordering::Greater) {
            None
        } else if rect.y0 >= self.top_line
            && rect.y1 <= self.displayed.y1
            && self.highest_bottom < rect.y1
        {
            Some(Edge::Top)
        } else if rect.y1 <= self.bottom_line
            && rect.y0 >= self.displayed.y0
            && self.lowest_top > rect.y0
        {
            Some(Edge::Bottom)
        } else {
            None
        }
    }
}

/// Sets the first line of a block of typed lines, such as a listing, that could be furniture at
/// the top of the page, and its last line that could be at the foot, apart as blocks of their
/// own, so that a running header or footer set in the font of the code is a block that could be
/// furniture instead of a line of the block. `Page::without` joins the lines back that are not
/// left out.
pub(crate) fn detach_edge_lines(blocks: &mut Vec<Block>, displayed: Rect) -> Vec<Split> {
    let reach = Reach::of(blocks, displayed);
    let mut splits = Vec::new();
    let mut kept = Vec::with_capacity(blocks.len());
    for block in std::mem::take(blocks) {
        let Block::Text(mut listing) = block else {
            kept.push(block);
            continue;
        };
        let (Some(first), Some(last)) = (listing.lines.first(), listing.lines.last()) else {
            kept.push(Block::Text(listing));
            continue;
        };
        let typed = (listing.code || listing.lines.len() > 1)
            && !listing.figure
            && !listing.direction.is_tilted()
            && listing.lines.iter().all(Line::typed);
        let top = typed && reach.edge(first.rect) == Some(Edge::Top);
        let bottom = typed
            && !(top && listing.lines.len() == 1)
            && reach.edge(last.rect) == Some(Edge::Bottom);
        if !top && !bottom {
            kept.push(Block::Text(listing));
            continue;
        }
        let (rect, code) = (listing.rect, listing.code);
        let tail = bottom.then(|| listing.lines.pop()).flatten();
        let head = top.then(|| listing.lines.remove(0));
        let alone = |line: Line| {
            Block::Text(TextBlock {
                rect: line.rect,
                lines: vec![line],
                tilted: false,
                direction: listing.direction,
                mirrored: listing.mirrored,
                figure: false,
                code: false,
                vertical: listing.vertical,
                entry: None,
                right_margin: None,
                captions: false,
            })
        };
        let head = head.map(alone);
        let tail = tail.map(alone);
        let mut split = Split {
            rect,
            code,
            head: None,
            body: None,
            tail: None,
        };
        if let Some(head) = head {
            split.head = Some(kept.len());
            kept.push(head);
        }
        if let Some(rect) = union_of_lines(&listing) {
            listing.rect = rect;
            split.body = Some(kept.len());
            kept.push(Block::Text(listing));
        }
        if let Some(tail) = tail {
            split.tail = Some(kept.len());
            kept.push(tail);
        }
        splits.push(split);
    }
    *blocks = kept;
    splits
}

fn union_of_lines(listing: &TextBlock) -> Option<Rect> {
    listing
        .lines
        .iter()
        .map(|line| line.rect)
        .reduce(|left, right| left.union(right))
}

/// Joins the lines of each split block that are not in `removed` back into one block of the
/// listing, and returns the blocks that no longer stand alone together with what undoes the
/// joining by `unjoin`.
pub(crate) fn rejoin(
    blocks: &mut [Block],
    splits: &[Split],
    removed: &[usize],
) -> (Vec<usize>, Vec<Rejoined>) {
    let mut gone = removed.to_vec();
    let mut undo = Vec::new();
    for split in splits {
        let kept: Vec<usize> = split.parts().filter(|at| !removed.contains(at)).collect();
        let host = match split.body {
            Some(body) => body,
            None => match kept.first() {
                Some(first) => *first,
                None => continue,
            },
        };
        let (before, after): (Vec<usize>, Vec<usize>) = kept
            .iter()
            .copied()
            .filter(|at| *at != host)
            .partition(|at| *at < host);
        let lines_of = |parts: &[usize]| -> Vec<Line> {
            parts
                .iter()
                .filter_map(|at| blocks[*at].as_text())
                .flat_map(|text| text.lines.iter().cloned())
                .collect()
        };
        let front = lines_of(&before);
        let back = lines_of(&after);
        let whole = kept.len() == split.parts().count();
        let Some(Block::Text(listing)) = blocks.get_mut(host) else {
            continue;
        };
        undo.push(Rejoined {
            host,
            front: front.len(),
            len: listing.lines.len(),
            rect: listing.rect,
            code: listing.code,
        });
        listing.lines.splice(0..0, front);
        listing.lines.extend(back);
        listing.code = split.code;
        if let Some(rect) = union_of_lines(listing) {
            listing.rect = if whole { split.rect } else { rect };
        }
        gone.extend(before);
        gone.extend(after);
    }
    gone.sort_unstable();
    gone.dedup();
    (gone, undo)
}

/// Sets the lines that `rejoin` joined apart again.
pub(crate) fn unjoin(blocks: &mut [Block], undo: Vec<Rejoined>) {
    for done in undo {
        if let Some(Block::Text(listing)) = blocks.get_mut(done.host) {
            listing.lines.truncate(done.front + done.len);
            listing.lines.drain(..done.front);
            listing.rect = done.rect;
            listing.code = done.code;
        }
    }
}

/// Holds the lines set apart from blocks of typed lines to what only a running header or footer
/// is: no page number, no digits read as one placeholder, since the numbers of code are not the
/// numbers of a page, and some letter, since a closing brace or a number at the edge of a
/// listing is code that repeats.
///
/// The first line of a code listing, or a typed line at the top that a listing follows, is a
/// candidate only when `after_code` says the page before ended in a listing, since only then does
/// the line run over a page break with the listing, and the first line of each fresh listing is
/// code that may repeat.
pub(crate) fn restrict_listing_lines(
    candidates: &mut Vec<Candidate>,
    blocks: &[Block],
    splits: &[Split],
    after_code: bool,
) {
    let apart = |block: usize| {
        splits
            .iter()
            .any(|split| split.head == Some(block) || split.tail == Some(block))
    };
    let leads = |candidate: &Candidate| {
        candidate.edge == Edge::Top
            && (splits
                .iter()
                .any(|split| split.code && split.head == Some(candidate.block))
                || leads_listing(blocks, candidate.block))
    };
    candidates.retain(|candidate| {
        (after_code || !leads(candidate))
            && (!apart(candidate.block) || candidate.key.chars().any(char::is_alphabetic))
    });
    for candidate in candidates
        .iter_mut()
        .filter(|candidate| apart(candidate.block))
    {
        candidate.page_number = None;
        if let Some(text) = blocks[candidate.block].as_text() {
            candidate.key = text
                .lines
                .iter()
                .flat_map(|line| line.text.split_whitespace())
                .collect::<Vec<_>>()
                .join(" ");
        }
    }
}

fn leads_listing(blocks: &[Block], at: usize) -> bool {
    let typed = blocks[at]
        .as_text()
        .is_some_and(|text| text.lines.iter().all(Line::typed));
    typed
        && blocks
            .get(at + 1)
            .and_then(Block::as_text)
            .is_some_and(|next| next.code)
}

/// Whether the blocks of a page end in a listing, not counting a page number below it, so the
/// next page can go on with it. `candidates` are those of the page before `restrict_listing_lines`.
pub(crate) fn ends_in_code(blocks: &[Block], candidates: &[Candidate], splits: &[Split]) -> bool {
    let footing = |at: usize| {
        candidates
            .iter()
            .any(|c| c.block == at && c.edge == Edge::Bottom && c.page_number.is_some())
    };
    let Some(last) = (0..blocks.len()).rev().find(|at| !footing(*at)) else {
        return false;
    };
    match splits.iter().find(|split| split.tail == Some(last)) {
        Some(split) => split.code,
        None => blocks[last].as_text().is_some_and(|text| text.code),
    }
}

/// The columns of the upright text of a page, as the span from its leftmost to its rightmost
/// edge, or `None` when the page has no upright text or turned lines outnumber upright ones, as
/// on a page set down its side. Lines of vertical writing count as turned here, so a page set
/// mostly in vertical writing has no upright span either.
pub(crate) fn upright_span(blocks: &[Block]) -> Option<(f64, f64)> {
    let mut upright = 0usize;
    let mut turned = 0usize;
    let mut span: Option<(f64, f64)> = None;
    for block in blocks {
        let direction = match block {
            Block::Text(text) => text.direction,
            Block::Table(_) => Direction::Rightward,
            Block::Image(_) => continue,
        };
        if direction.is_turned() {
            turned += block.lines().len();
        } else if !direction.is_tilted() {
            upright += block.lines().len();
            let rect = block.rect();
            span = Some(span.map_or((rect.x0, rect.x1), |(left, right)| {
                (left.min(rect.x0), right.max(rect.x1))
            }));
        }
    }
    span.filter(|_| upright > turned)
}

/// Moves the turned blocks that stand in the left margin of a page to its front, where a reader
/// meets them first: the stamp set down the side of a preprint is read before the title.
pub(crate) fn lead_with_left_margin(blocks: &mut Vec<Block>, displayed: Rect) {
    let Some(columns) = upright_span(blocks) else {
        return;
    };
    let band = (displayed.x1 - displayed.x0) * EDGE_FRACTION;
    let in_left_margin = |block: &Block| {
        block.as_text().is_some_and(|text| {
            text.is_structural()
                && text.is_turned()
                && matches!(
                    side_gap(text.page_rect(), displayed, band, columns),
                    Some((_, true))
                )
        })
    };
    let (mut margin, rest): (Vec<Block>, Vec<Block>) = std::mem::take(blocks)
        .into_iter()
        .partition(|block| in_left_margin(block));
    margin.extend(rest);
    *blocks = margin;
}

fn side_gap(
    rect: Rect,
    displayed: Rect,
    band: f64,
    (left, right): (f64, f64),
) -> Option<(f64, bool)> {
    let finite = rect.x0 < rect.x1 && rect.y0 < rect.y1;
    let near_left = rect.x0 >= displayed.x0 && rect.x1 <= displayed.x0 + band && rect.x1 <= left;
    let near_right = rect.x1 <= displayed.x1 && rect.x0 >= displayed.x1 - band && rect.x0 >= right;
    match (finite, near_left, near_right) {
        (true, true, false) => Some((rect.x0 - displayed.x0, true)),
        (true, false, true) => Some((displayed.x1 - rect.x1, false)),
        _ => None,
    }
}

/// For each page, the blocks that are left out as page numbers or running headers and footers of
/// the pages read together.
pub(crate) fn dropped_blocks(
    candidates: &[Vec<Candidate>],
    indices: &[usize],
) -> Vec<HashSet<usize>> {
    let numbered = page_numbers(candidates, indices);
    let running = running(candidates, &numbered);
    numbered
        .into_iter()
        .zip(running)
        .map(|(numbered, mut running)| {
            running.extend(numbered);
            running
        })
        .collect()
}

/// For each page, the blocks that are page numbers of the pages read together.
///
/// `indices` holds each page's index in the whole document. A candidate is a page number when
/// at least three pages, or both pages of a two-page range, hold one at the same edge, in the
/// same style, whose value minus its page index is the same.
pub(crate) fn page_numbers(pages: &[Vec<Candidate>], indices: &[usize]) -> Vec<HashSet<usize>> {
    let mut groups: HashMap<NumberGroup, Vec<(usize, usize)>> = HashMap::new();
    for (page, (candidates, index)) in pages.iter().zip(indices).enumerate() {
        for candidate in candidates {
            if let Some(group) = number_group(candidate, *index as i64) {
                groups
                    .entry(group)
                    .or_default()
                    .push((page, candidate.block));
            }
        }
    }
    let needed = if pages.len() >= MIN_LONG_SEQUENCE {
        MIN_LONG_SEQUENCE
    } else {
        MIN_SEQUENCE
    };
    let mut dropped = vec![HashSet::new(); pages.len()];
    for members in groups.into_values() {
        let distinct: HashSet<usize> = members.iter().map(|member| member.0).collect();
        if distinct.len() >= needed {
            for (page, block) in members {
                dropped[page].insert(block);
            }
        }
    }
    dropped
}

/// For each page, the blocks that are running headers or footers of the pages read together,
/// apart from the first copy.
///
/// A block is one when its key, edge, and height, within a few points, repeat on at least half
/// of the pages and on at least two of them, and at least one copy is no larger than the body of
/// its page, so a heading that is set larger on every page it repeats on stays. Blocks in
/// `numbered` are page numbers and take no part. The copies on the first page of a group are
/// kept.
pub(crate) fn running(
    pages: &[Vec<Candidate>],
    numbered: &[HashSet<usize>],
) -> Vec<HashSet<usize>> {
    let needed = MIN_PAGES.max(pages.len().div_ceil(2));
    let mut groups: HashMap<(Edge, &str), Vec<Member>> = HashMap::new();
    for (page, candidates) in pages.iter().enumerate() {
        for candidate in candidates.iter().filter(|candidate| {
            !candidate.inside
                && !numbered
                    .get(page)
                    .is_some_and(|blocks| blocks.contains(&candidate.block))
        }) {
            groups
                .entry((candidate.edge, candidate.key.as_str()))
                .or_default()
                .push((candidate.y, page, candidate.block, !candidate.heading));
        }
    }
    let mut dropped = vec![HashSet::new(); pages.len()];
    for mut members in groups.into_values() {
        if members.len() < needed {
            continue;
        }
        members.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut start = 0;
        while start < members.len() {
            let floor = members[start].0;
            let end = members[start..]
                .iter()
                .position(|member| member.0 - floor > HEIGHT_TOLERANCE)
                .map_or(members.len(), |offset| start + offset);
            let cluster = &members[start..end];
            let distinct: HashSet<usize> = cluster.iter().map(|member| member.1).collect();
            if distinct.len() >= needed && cluster.iter().any(|member| member.3) {
                let first = distinct.iter().copied().min().unwrap_or(0);
                for (_, page, block, _) in cluster.iter().filter(|member| member.1 != first) {
                    dropped[*page].insert(*block);
                }
            }
            start = end;
        }
    }
    dropped
}

/// What can already be said of whether a block that could be furniture will be left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Dropped,
    Kept,
    Open,
}

#[derive(Default)]
struct Seen {
    pages: usize,
    same_height: Vec<SameHeight>,
}

#[derive(Clone, Copy)]
struct SameHeight {
    height: u64,
    pages: usize,
    plain: usize,
}

/// Follows the pages of a range one at a time and says, for each block that could be furniture,
/// whether the pages so far and the pages left already decide it.
///
/// A block is `Dropped` or `Kept` only when no later page can change it, so a page read later never
/// contradicts what was said. Everything else is `Open`.
pub(crate) struct Tracker {
    length: usize,
    passed: usize,
    readable: usize,
    numbers: HashMap<NumberGroup, usize>,
    running: [HashMap<String, Seen>; EDGES],
}

impl Tracker {
    /// A tracker for a range of `length` pages.
    pub(crate) fn new(length: usize) -> Tracker {
        Tracker {
            length,
            passed: 0,
            readable: 0,
            numbers: HashMap::new(),
            running: [HashMap::new(), HashMap::new(), HashMap::new()],
        }
    }

    /// Passes a page that could not be read.
    pub(crate) fn skip(&mut self) {
        self.passed += 1;
    }

    /// Passes the readable page at index `index` of the document with its `candidates`, and says
    /// what is decided of each.
    pub(crate) fn pass(&mut self, index: usize, candidates: &[Candidate]) -> Vec<Fate> {
        self.readable += 1;
        let after = self.length.saturating_sub(self.passed + 1);
        let most = MIN_PAGES.max(self.length.div_ceil(2));
        let least = MIN_PAGES.max(self.readable.div_ceil(2));
        let fates = candidates
            .iter()
            .map(|candidate| self.fate(index, candidate, after, most, least))
            .collect();
        let mut numbers = HashSet::new();
        let mut keys = HashSet::new();
        let mut heights = HashSet::new();
        for candidate in candidates {
            if let Some(group) = number_group(candidate, index as i64)
                && numbers.insert(group)
            {
                *self.numbers.entry(group).or_default() += 1;
            }
            if candidate.inside {
                continue;
            }
            let key = (candidate.edge, candidate.key.as_str());
            if keys.insert(key) {
                self.running[candidate.edge as usize]
                    .entry(candidate.key.clone())
                    .or_default()
                    .pages += 1;
            }
            let height = candidate.y.to_bits();
            if candidate.page_number.is_none() && heights.insert((key, height)) {
                let same_height = &mut self.running[candidate.edge as usize]
                    .entry(candidate.key.clone())
                    .or_default()
                    .same_height;
                let plain = usize::from(!candidate.heading);
                match same_height.iter_mut().find(|seen| seen.height == height) {
                    Some(seen) => {
                        seen.pages += 1;
                        seen.plain += plain;
                    }
                    None => same_height.push(SameHeight {
                        height,
                        pages: 1,
                        plain,
                    }),
                }
            }
        }
        self.passed += 1;
        fates
    }

    fn fate(
        &self,
        index: usize,
        candidate: &Candidate,
        after: usize,
        most: usize,
        least: usize,
    ) -> Fate {
        if let Some(group) = number_group(candidate, index as i64) {
            let pages = self.numbers.get(&group).copied().unwrap_or(0) + 1;
            return if pages >= MIN_LONG_SEQUENCE {
                Fate::Dropped
            } else {
                Fate::Open
            };
        }
        let seen = self.running[candidate.edge as usize].get(&candidate.key);
        let same = seen
            .and_then(|seen| {
                let height = candidate.y.to_bits();
                seen.same_height.iter().find(|seen| seen.height == height)
            })
            .copied()
            .unwrap_or(SameHeight {
                height: 0,
                pages: 0,
                plain: 0,
            });
        let plain = same.plain + usize::from(!candidate.heading);
        if same.pages >= 1 && same.pages + 1 >= most && plain >= 1 {
            return Fate::Dropped;
        }
        let possible = seen.map_or(0, |seen| seen.pages) + 1 + after;
        if possible < least {
            Fate::Kept
        } else {
            Fate::Open
        }
    }
}

fn digits_as_placeholder(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let mut in_digits = false;
    for char in text.chars() {
        if char.is_ascii_digit() {
            if !in_digits {
                key.push('#');
            }
            in_digits = true;
        } else {
            key.push(char);
            in_digits = false;
        }
    }
    key
}

/// The value and style of the text when the whole text is a page number: a number or a Roman
/// numeral, with the word Page or a slash or "of" and a total, optionally between dashes or
/// brackets.
pub(crate) fn parse_page_number(text: &str) -> Option<PageNumber> {
    let inner = unwrapped(text.trim());
    let spaced = inner.replace('/', " / ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let rest = match tokens.split_first() {
        Some((first, rest)) if first.eq_ignore_ascii_case("page") => rest,
        _ => tokens.as_slice(),
    };
    match rest {
        [number] => read_number(number),
        [number, separator, total] => {
            let number = read_number(number)?;
            read_number(total)?;
            (*separator == "/" || separator.eq_ignore_ascii_case("of")).then_some(number)
        }
        _ => None,
    }
}

fn unwrapped(text: &str) -> &str {
    for (open, close) in [('(', ')'), ('[', ']'), ('-', '-')] {
        if let Some(inner) = text
            .strip_prefix(open)
            .and_then(|rest| rest.strip_suffix(close))
        {
            return inner.trim();
        }
    }
    text
}

fn read_number(token: &str) -> Option<PageNumber> {
    if !token.is_empty() && token.len() <= MAX_DIGITS && token.chars().all(|c| c.is_ascii_digit()) {
        return Some(PageNumber {
            value: token.parse().ok()?,
            style: NumberStyle::Arabic,
        });
    }
    let value = roman::value(token).filter(|&value| value <= MAX_ROMAN)?;
    let style = if token.chars().all(|char| char.is_ascii_uppercase()) {
        NumberStyle::UpperRoman
    } else {
        NumberStyle::LowerRoman
    };
    Some(PageNumber {
        value: i64::try_from(value).ok()?,
        style,
    })
}

#[cfg(test)]
#[path = "furniture.test.rs"]
mod tests;
