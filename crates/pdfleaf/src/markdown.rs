use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use crate::escape::Edge;
use crate::escape::escape_with_ends;
use crate::escape::left_flanking;
use crate::escape::right_flanking;
use crate::heading::Mass;
use crate::heading::Shape;
use crate::layout::Block;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Mono;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::join_inline;
use crate::layout::join_onto;
use crate::list::Kind;
use crate::list::Marker;
use crate::list::Nesting;
use crate::punctuation::is_punctuation;
use crate::quote;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::work;

mod spanned;

use spanned::Spanned;

const MAX_BLANK_LINES: usize = 3;
const MAX_INDENT: usize = 200;
const MAX_LEADING: f64 = 1.4;
const MIN_TICKS: usize = 3;
const ON_GRID: f64 = 0.12;

#[derive(Clone, Debug, PartialEq)]
enum Markup {
    Heading(Level, Inline),
    Paragraph(Inline),
    Item(Item),
    Entry(usize, Inline),
    Table(Vec<Vec<Inline>>),
    Spanned(Spanned),
    Code(String),
    Image(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    kind: Kind,
    x: f64,
    y: f64,
    size: f64,
    text: Inline,
}

/// The level of a heading, or what it will be: a block of this shape takes the level the
/// ranking of the document gives its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Level {
    Known(usize),
    Shape(Shape),
}

/// What a rendered page leaves to be filled in when it is written, at a place in its text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Slot {
    Level(Shape),
    Note(usize),
    Cited(usize),
    Link(Arc<str>),
    Head(Arc<Continuation>),
}

/// What a block at the top of a page reads as when it goes on a listing from the page before:
/// the lines of the listing, and how many bytes the block took in the text of the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Continuation {
    body: String,
    len: usize,
    left: f64,
    pitch: f64,
}

impl Continuation {
    fn lines_after(&self, open: &Open) -> String {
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
    ticks: usize,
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

fn continues(block: &Block, level: Option<Level>) -> Option<&TextBlock> {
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

fn breaks_column(blocks: &[Block], from: usize, to: usize) -> bool {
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

fn is_prose(block: &TextBlock) -> bool {
    !block.figure
        && !block.tilted
        && !block.vertical
        && block.entry.is_none()
        && block.direction == Direction::Rightward
}

fn left_of(block: &TextBlock) -> f64 {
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

/// The Markdown of a page with its heading levels, footnote labels, and link labels left open, so
/// that it reads the same whatever pages came before it.
///
/// The text of the link definitions is left out, and `write` adds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rendered {
    pub(crate) text: String,
    pub(crate) slots: Vec<(usize, Slot)>,
}

impl Rendered {
    fn push(&mut self, char: char) {
        self.text.push(char);
    }

    fn push_str(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn slot(&mut self, slot: Slot) {
        self.slots.push((self.text.len(), slot));
    }

    fn append(&mut self, other: Rendered) {
        let shift = self.text.len();
        self.text.push_str(&other.text);
        self.slots
            .extend(other.slots.into_iter().map(|(at, slot)| (at + shift, slot)));
    }

    /// About how many bytes the text holds.
    pub(crate) fn weight(&self) -> usize {
        std::mem::size_of::<Rendered>()
            + self.text.capacity()
            + self.slots.capacity() * std::mem::size_of::<(usize, Slot)>()
            + self
                .slots
                .iter()
                .map(|(_, slot)| match slot {
                    Slot::Head(next) => std::mem::size_of::<Continuation>() + next.body.capacity(),
                    _ => 0,
                })
                .sum::<usize>()
    }

    fn walk<'a>(&'a self, cuts: &[Range<usize>], mut visit: impl FnMut(Piece<'a>)) {
        let end = self.text.len()..self.text.len();
        let mut slots = self.slots.iter().peekable();
        let mut from = 0;
        for range in cuts.iter().chain(std::iter::once(&end)) {
            while let Some((at, slot)) = slots.next_if(|(at, _)| *at < range.start) {
                visit(Piece::Text(&self.text[from..*at]));
                from = *at;
                visit(Piece::Slot(slot));
            }
            visit(Piece::Text(&self.text[from..range.start]));
            while slots.next_if(|(at, _)| *at < range.end).is_some() {}
            from = range.end;
        }
    }

    /// The text without the stretches in `cuts`, which are in order and do not overlap, and the
    /// slots in them.
    pub(crate) fn cut(&self, cuts: &[Range<usize>]) -> Rendered {
        let mut cut = Rendered::default();
        self.walk(cuts, |piece| match piece {
            Piece::Text(text) => cut.push_str(text),
            Piece::Slot(slot) => cut.slot(slot.clone()),
        });
        cut
    }

    /// The levels, in order, that the level slots of the text outside `cuts` take, or none when
    /// `level_of` has none for one of them.
    pub(crate) fn levels(
        &self,
        cuts: &[Range<usize>],
        level_of: impl Fn(Shape) -> Option<usize>,
    ) -> Option<Vec<usize>> {
        let mut levels = Some(Vec::new());
        self.walk(cuts, |piece| {
            if let Piece::Slot(Slot::Level(shape)) = piece {
                levels = levels.take().and_then(|mut levels| {
                    levels.push(level_of(*shape)?);
                    Some(levels)
                });
            }
        });
        levels
    }

    /// Writes the text without the stretches in `cuts` to `out`, the footnotes labeled from
    /// `first_note`, the links from the numbers `links` gives, and the heading levels `levels`
    /// gives, followed by the definitions of the links.
    #[cfg(test)]
    pub(crate) fn write(
        &self,
        cuts: &[Range<usize>],
        out: &mut String,
        first_note: usize,
        links: &mut Links,
        levels: &[usize],
    ) {
        self.write_after(cuts, out, first_note, links, levels, None);
    }

    /// Writes as `write` does, but when `open` is the listing the page before ends with, the
    /// first block of the page is the next lines of it, closed by the fence of `open`.
    pub(crate) fn write_after(
        &self,
        cuts: &[Range<usize>],
        out: &mut String,
        first_note: usize,
        links: &mut Links,
        levels: &[usize],
        open: Option<&Open>,
    ) {
        let mut levels = levels.iter();
        let mut skip = 0;
        self.walk(cuts, |piece| match piece {
            Piece::Text(text) if skip > 0 => {
                let taken = skip.min(text.len());
                skip -= taken;
                out.push_str(&text[taken..]);
            }
            Piece::Slot(_) if skip > 0 => {}
            Piece::Text(text) => out.push_str(text),
            Piece::Slot(Slot::Head(next)) => {
                if let Some(open) = open {
                    out.push_str(&next.lines_after(open));
                    out.push('\n');
                    out.push_str(&"`".repeat(open.ticks));
                    skip = next.len;
                }
            }
            Piece::Slot(Slot::Level(_)) => {
                out.push_str(&"#".repeat(levels.next().copied().unwrap_or(1)));
            }
            Piece::Slot(Slot::Note(label) | Slot::Cited(label)) => {
                out.push_str(&(first_note + label).to_string());
            }
            Piece::Slot(Slot::Link(url)) => out.push_str(&links.label(url).to_string()),
        });
        links.write_definitions(out);
    }
}

enum Piece<'a> {
    Text(&'a str),
    Slot(&'a Slot),
}

/// The Markdown of blocks, already in reading order, with the byte range of each item of it, a
/// heading at the level `levels` gives the block of its place.
///
/// The footnote bodies of the page are already out of `blocks`, and come back as `[^n]: text`
/// definitions after the content, where the references that cite them read `[^n]`. A note cited
/// only inside HTML tables is an anchored paragraph instead, since Markdown sees no reference
/// there. Links render in reference style, and their definitions come after the footnotes.
pub(crate) fn render_marked(
    blocks: &[Block],
    levels: &[Option<Level>],
    definitions: &[(usize, Inline)],
) -> (Rendered, Vec<Range<usize>>) {
    let mut markers = list_markers(blocks, levels).into_iter();
    let mut parts = Vec::with_capacity(blocks.len());
    let mut chains = Vec::new();
    let mut chain = 0;
    let mut above: Option<&TextBlock> = None;
    let mut head_items = 0;
    let mut carrier: Option<(usize, &TextBlock)> = None;
    for (at, (block, level)) in blocks.iter().zip(levels).enumerate() {
        let text = block.as_text().filter(|text| level.is_none() && !text.code);
        let prose = text.filter(|text| is_prose(text));
        let carried = carrier.zip(prose).is_some_and(|((from, carrier), prose)| {
            carrier.carries_into(prose) && breaks_column(blocks, from, at)
        });
        if !carried
            && !text
                .zip(above)
                .is_some_and(|(text, above)| text.stacks_under(above))
        {
            chain += 1;
        }
        above = text;
        let mut markup = block_markup(block, *level, &markers.next().unwrap_or_default());
        if carried
            && let Some(Markup::Paragraph(next)) = markup.first_mut()
            && let Some(Markup::Paragraph(mut joined)) = parts.last_mut().and_then(Vec::pop)
        {
            chains.pop();
            join_onto(&mut joined, &next.text, &next.runs);
            *next = joined;
        }
        carrier = prose
            .filter(|_| matches!(markup.last(), Some(Markup::Paragraph(_))))
            .map(|prose| (at, prose));
        if at == 0 && continues(block, *level).is_some() {
            head_items = markup.len();
        }
        chains.resize(chains.len() + markup.len(), chain);
        parts.push(markup);
    }
    let no_level: Vec<bool> = levels.iter().map(Option::is_none).collect();
    let plain: Vec<bool> = parts
        .iter()
        .map(|markup| {
            markup
                .iter()
                .all(|item| matches!(item, Markup::Paragraph(_)))
        })
        .collect();
    let mut quotes = Vec::with_capacity(chains.len());
    for (quoted, markup) in quote::quoted(blocks, &no_level, &plain)
        .into_iter()
        .zip(&parts)
    {
        quotes.resize(quotes.len() + markup.len(), quoted);
    }
    let items: Vec<Markup> = parts.into_iter().flatten().collect();
    let items = settle_emphasis(items, &chains);
    let mut out = Rendered::default();
    let mut spans = Vec::with_capacity(items.len());
    let mut nesting = Nesting::default();
    let mut entry: Option<usize> = None;
    for (index, item) in items.iter().enumerate() {
        let placed = match item {
            Markup::Item(item) => Some(nesting.place(item.kind, item.x, item.y, item.size)),
            _ => {
                nesting.end();
                None
            }
        };
        let level = match item {
            Markup::Entry(depth, _) => Some(entry.map_or(0, |above| above + 1).min(*depth)),
            _ => None,
        };
        let tight = placed.as_ref().is_some_and(|placed| placed.tight)
            || level.is_some() && entry.is_some();
        entry = level;
        let quote = quotes[index];
        if index > 0 {
            out.push_str(match (tight, quote && quotes[index - 1]) {
                (_, true) => "\n>\n",
                (true, _) => "\n",
                _ => "\n\n",
            });
        }
        let start = out.text.len();
        match item {
            Markup::Heading(level, text) => {
                match level {
                    Level::Known(level) => out.push_str(&"#".repeat(*level)),
                    Level::Shape(shape) => out.slot(Slot::Level(*shape)),
                }
                out.push(' ');
                out.append(escape_closing_hashes(render_inline(text, false)));
            }
            Markup::Paragraph(text) => {
                if quote {
                    out.push_str("> ");
                }
                out.append(escape_line_start(render_inline(text, true), 3));
            }
            Markup::Item(item) => {
                if let Some(placed) = placed {
                    out.push_str(&" ".repeat(placed.indent));
                    out.push_str(&placed.label);
                }
                let dashes = if item.kind.is_numbered() { 3 } else { 2 };
                out.append(escape_line_start(render_inline(&item.text, true), dashes));
            }
            Markup::Entry(_, text) => {
                out.push_str(&"  ".repeat(level.unwrap_or(0)));
                out.push_str("- ");
                out.append(escape_line_start(render_inline(text, true), 2));
            }
            Markup::Table(rows) => out.append(render_table(rows)),
            Markup::Spanned(table) => out.append(table.render()),
            Markup::Code(text) => out.push_str(text),
            Markup::Image(alt) => out.push_str(&image_markup(alt)),
        }
        spans.push(start..out.text.len());
    }
    if let (Some(block), Some(last)) = (
        blocks.first().and_then(|block| block.as_text()),
        spans.get(head_items.wrapping_sub(1)),
    ) {
        let next = Continuation {
            body: fenced_body(block),
            len: last.end,
            left: left_of(block),
            pitch: block
                .lines
                .iter()
                .find_map(|line| line.mono.as_deref())
                .map_or(1.0, |mono| mono.pitch),
        };
        out.slots.insert(0, (0, Slot::Head(Arc::new(next))));
    }
    if !out.text.is_empty() {
        out.push('\n');
        let cites: Vec<(bool, bool)> = definitions
            .iter()
            .map(|(label, _)| {
                let by = |slot: Slot| out.slots.iter().any(|(_, held)| *held == slot);
                (by(Slot::Note(*label)), by(Slot::Cited(*label)))
            })
            .collect();
        for ((label, text), (referenced, anchored)) in definitions.iter().zip(cites) {
            let text = without_uniform_emphasis(text);
            out.push('\n');
            if referenced || !anchored {
                out.push_str("[^");
                out.slot(Slot::Note(*label));
                out.push_str("]: ");
            }
            if anchored {
                out.push_str("<a id=\"note-");
                out.slot(Slot::Cited(*label));
                out.push_str("\"></a>");
            }
            if anchored && !referenced {
                out.push_str("<sup>");
                out.slot(Slot::Cited(*label));
                out.push_str("</sup> ");
            }
            out.append(render_inline(&text, true));
            out.push('\n');
        }
    }
    (out, spans)
}

#[cfg(test)]
pub(crate) fn render_page(
    blocks: &[Block],
    levels: &[Option<usize>],
    definitions: &[(usize, Inline)],
    first_link: usize,
) -> (String, usize) {
    let levels: Vec<Option<Level>> = levels.iter().map(|level| level.map(Level::Known)).collect();
    let (rendered, _) = render_marked(blocks, &levels, definitions);
    let mut links = Links::new(first_link);
    let mut out = String::new();
    rendered.write(&[], &mut out, 0, &mut links, &[]);
    (out, links.next_label())
}

#[cfg(test)]
/// The numbers a page's links and footnotes are labeled from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Labels {
    pub(crate) link: usize,
    pub(crate) note: usize,
}

#[cfg(test)]
impl Default for Labels {
    fn default() -> Labels {
        Labels { link: 1, note: 1 }
    }
}

#[cfg(test)]
pub(crate) fn render_from(
    blocks: &[Block],
    page: crate::layout::Rect,
    labels: Labels,
) -> (String, Labels) {
    let resolved = crate::footnote::resolve(blocks, page, 0);
    let mut blocks = resolved.blocks.into_owned();
    let mut survey = crate::heading::Survey::new(1);
    survey.add(0, &mut blocks);
    let model = survey.finish(|_| Some(blocks.clone()));
    let analysis = crate::heading::analyze(&blocks, model.body_of(0));
    let levels: Vec<Option<Level>> = model
        .levels(&analysis)
        .into_iter()
        .map(|level| level.map(Level::Known))
        .collect();
    let (rendered, _) = render_marked(&analysis.blocks, &levels, &resolved.definitions);
    let mut links = Links::new(labels.link);
    let mut out = String::new();
    rendered.write(&[], &mut out, labels.note, &mut links, &[]);
    let note = resolved
        .definitions
        .last()
        .map_or(labels.note, |(label, _)| labels.note + label + 1);
    (
        out,
        Labels {
            link: links.next_label(),
            note,
        },
    )
}

#[cfg(test)]
pub(crate) fn render(blocks: &[Block]) -> String {
    render_from(blocks, crate::layout::Rect::default(), Labels::default()).0
}

/// The size that covers the most characters of a page, table text included.
pub(crate) fn body_size(blocks: &[Block]) -> f64 {
    Mass::of(blocks).body()
}

fn render_table(rows: &[Vec<Inline>]) -> Rendered {
    let columns = rows.first().map_or(0, Vec::len);
    let mut out = Rendered::default();
    let row = |out: &mut Rendered, cells: Vec<Rendered>| {
        out.push('|');
        for (index, cell) in cells.into_iter().enumerate() {
            if index > 0 {
                out.push('|');
            }
            if cell.text.is_empty() {
                out.push(' ');
            } else {
                out.push(' ');
                out.append(cell);
                out.push(' ');
            }
        }
        out.push('|');
    };
    for (index, cells) in rows.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        row(&mut out, cells.iter().map(escape_cell).collect());
        if index == 0 {
            out.push('\n');
            row(
                &mut out,
                (0..columns)
                    .map(|_| Rendered {
                        text: "---".to_string(),
                        slots: Vec::new(),
                    })
                    .collect(),
            );
        }
    }
    out
}

fn escape_cell(cell: &Inline) -> Rendered {
    let rendered = render_inline(cell, false);
    let mut escaped = Rendered::default();
    let mut slots = rendered.slots.iter().peekable();
    for (at, char) in rendered.text.char_indices() {
        while let Some((_, slot)) = slots.next_if(|(slot_at, _)| *slot_at <= at) {
            escaped.slot(slot.clone());
        }
        if char == '|' {
            escaped.push('\\');
        }
        escaped.push(char);
    }
    for (_, slot) in slots {
        escaped.slot(slot.clone());
    }
    escaped
}

fn block_markup(block: &Block, level: Option<Level>, markers: &[Option<Marker>]) -> Vec<Markup> {
    match block {
        Block::Text(block) => text_markup(block, level, markers),
        Block::Table(table) => table_markup(table),
        Block::Image(picture) => vec![Markup::Image(picture.alt.clone())],
    }
}

fn image_markup(alt: &str) -> String {
    escape_with_ends([("![", true), (alt, false), ("]()", true)], false).0
}

fn table_markup(table: &Table) -> Vec<Markup> {
    if table.has_spans() {
        return vec![Markup::Spanned(Spanned::of(table))];
    }
    vec![Markup::Table(table.rows())]
}

fn list_markers(blocks: &[Block], levels: &[Option<Level>]) -> Vec<Vec<Option<Marker>>> {
    let mut markers: Vec<Vec<Option<Marker>>> = blocks
        .iter()
        .map(|block| vec![None; block.as_text().map_or(0, |text| text.lines.len())])
        .collect();
    let mut places = Vec::new();
    let mut candidates = Vec::new();
    let mut spots = Vec::new();
    let mut structure = 0;
    for (at, block) in blocks.iter().enumerate() {
        let Some(text) = block.as_text().filter(|text| {
            !text.figure
                && !text.code
                && text.entry.is_none()
                && levels.get(at).copied().flatten().is_none()
        }) else {
            structure += 1;
            continue;
        };
        work::add(text.lines.len());
        let edge = |line: &Line| text.rect.x1.max(line.rect.x1);
        let mut open: Option<(Marker, f64)> = None;
        for (line_at, line) in text.lines.iter().enumerate() {
            if let Some(marker) = Marker::parse(&line.text) {
                let sibling = open.is_some_and(|(open, x)| {
                    crate::list::follows(&open, x, &marker, line.rect.x0, line.size)
                });
                let mid_sentence = marker.kind() != Kind::Bullet
                    && !sibling
                    && line_at > 0
                    && crate::list::continues_sentence(&text.lines[line_at - 1], line, edge(line));
                if mid_sentence {
                    continue;
                }
                open = Some((marker, line.rect.x0));
                places.push((at, line_at));
                candidates.push((at, marker));
                spots.push(crate::list::Spot {
                    x: line.rect.x0,
                    size: line.size,
                    margin: text.rect.x0,
                    lines: text.lines.len(),
                    structure,
                });
            }
        }
    }
    let keep = crate::list::confirmed(&candidates, &spots);
    for (((at, line_at), (_, marker)), keep) in places.into_iter().zip(candidates).zip(keep) {
        if keep {
            markers[at][line_at] = Some(marker);
        }
    }
    markers
}

fn text_markup(block: &TextBlock, level: Option<Level>, markers: &[Option<Marker>]) -> Vec<Markup> {
    if let Some(level) = level {
        return vec![Markup::Heading(level, join_inline(&block.lines))];
    }
    if block.code {
        work::add(block.lines.len());
        return vec![Markup::Code(fenced(block))];
    }
    if let Some(depth) = block.entry {
        work::add(block.lines.len());
        let text = join_inline(&block.lines);
        return vec![Markup::Entry(
            depth,
            without_uniform_emphasis(&text.without_blank()),
        )];
    }
    if block.figure {
        work::add(block.lines.len());
        return block
            .rows()
            .into_iter()
            .map(|row| Markup::Paragraph(join_inline(row).without_blank()))
            .collect();
    }
    let mut items = Vec::new();
    let mut pending: Vec<&Line> = Vec::new();
    work::add(block.lines.len());
    let mut open: Option<(Marker, &Line, bool)> = None;
    let mut above: Option<&Line> = None;
    for (line, marker) in block.lines.iter().zip(markers) {
        if let Some(marker) = marker {
            let alone = open.is_some()
                && pending.len() == 1
                && above.is_some_and(|above| {
                    above.is_full_before(line, block.rect.x1.max(line.rect.x1))
                });
            flush(&mut items, &mut pending, open.take());
            open = Some((*marker, line, alone));
        } else if let Some((_, first, alone)) = open
            && !above.is_some_and(|above| {
                let edge = block.rect.x1.max(line.rect.x1);
                crate::list::joins_item(first, above, line, edge, alone)
            })
        {
            flush(&mut items, &mut pending, open.take());
        }
        pending.push(line);
        above = Some(line);
    }
    flush(&mut items, &mut pending, open);
    items
}

fn fenced(block: &TextBlock) -> String {
    let body = fenced_body(block);
    let ticks = longest_run(&body, '`').max(2) + 1;
    let fence = "`".repeat(ticks);
    format!("{fence}\n{body}\n{fence}")
}

fn fenced_body(block: &TextBlock) -> String {
    let monos: Vec<Option<&Mono>> = block
        .lines
        .iter()
        .map(|line| line.mono.as_deref())
        .collect();
    let left = left_of(block);
    let steps: Vec<f64> = block
        .lines
        .windows(2)
        .map(|pair| pair[0].baseline - pair[1].baseline)
        .filter(|step| *step > 0.0)
        .collect();
    let cap = match steps.len() {
        0 | 1 => MAX_LEADING * block.lines.first().map_or(0.0, |line| line.size),
        _ => f64::INFINITY,
    };
    let leading = steps.into_iter().fold(cap, f64::min);
    let mut body = String::new();
    let mut above: Option<&Line> = None;
    for (line, mono) in block.lines.iter().zip(&monos) {
        if let Some(above) = above {
            let steps = ((above.baseline - line.baseline) / leading).round();
            let blanks = match steps.is_finite() {
                true => (steps.max(1.0) as usize - 1).min(MAX_BLANK_LINES),
                false => 0,
            };
            body.push_str(&"\n".repeat(blanks + 1));
        }
        match mono {
            Some(mono) => {
                let indent = ((mono.x0 - left) / mono.pitch).round().max(0.0) as usize;
                body.push_str(&" ".repeat(indent.min(MAX_INDENT)));
                body.push_str(&mono.text);
            }
            None => body.push_str(&line.text),
        }
        above = Some(line);
    }
    body
}

fn longest_run(text: &str, wanted: char) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for char in text.chars() {
        run = if char == wanted { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

fn flush(items: &mut Vec<Markup>, pending: &mut Vec<&Line>, open: Option<(Marker, &Line, bool)>) {
    if pending.is_empty() {
        return;
    }
    let text = join_inline(pending.iter().copied());
    pending.clear();
    match open {
        Some((marker, first, _)) => items.push(Markup::Item(Item {
            kind: marker.kind(),
            x: first.rect.x0,
            y: first.baseline,
            size: first.size,
            text: without_uniform_emphasis(&text.slice_from(marker.dropped()).without_blank()),
        })),
        None => items.push(Markup::Paragraph(text.without_blank())),
    }
}

fn uniform_emphasis(inline: &Inline) -> (bool, bool) {
    let words: Vec<&Run> = inline
        .runs
        .iter()
        .filter(|run| !inline.text[run.range.clone()].trim().is_empty())
        .collect();
    (
        !words.is_empty() && words.iter().all(|run| run.style.bold),
        !words.is_empty() && words.iter().all(|run| run.style.italic),
    )
}

fn without_uniform_emphasis(inline: &Inline) -> Inline {
    let (bold, italic) = uniform_emphasis(inline);
    without_emphasis(inline, bold, italic)
}

fn without_emphasis(inline: &Inline, bold: bool, italic: bool) -> Inline {
    let runs: Vec<Run> = inline
        .runs
        .iter()
        .map(|run| {
            let mut run = run.clone();
            run.style.bold &= !bold;
            run.style.italic &= !italic;
            run
        })
        .collect();
    let mut plain = Inline::default();
    plain.append(&inline.text, &runs);
    plain
}

fn settle_emphasis(items: Vec<Markup>, chains: &[usize]) -> Vec<Markup> {
    let mut shared: HashMap<usize, (bool, bool)> = HashMap::new();
    for (item, chain) in items.iter().zip(chains) {
        if let Markup::Paragraph(text) = item {
            let (bold, italic) = uniform_emphasis(text);
            let entry = shared.entry(*chain).or_insert((true, true));
            entry.0 &= bold;
            entry.1 &= italic;
        }
    }
    items
        .into_iter()
        .zip(chains)
        .map(|(item, chain)| match item {
            Markup::Paragraph(text) => {
                let (bold, italic) = shared[chain];
                Markup::Paragraph(without_emphasis(&text, bold, italic))
            }
            other => other,
        })
        .collect()
}

fn is_minority(inline: &Inline) -> bool {
    let (mut mono, mut prose) = (0, 0);
    let mut word = (false, false);
    let mut close = |word: &mut (bool, bool)| {
        match *word {
            (_, true) => prose += 1,
            (true, false) => mono += 1,
            (false, false) => {}
        }
        *word = (false, false);
    };
    for run in &inline.runs {
        let counts_as_prose = run.style.script == Script::Normal;
        for char in inline.text[run.range.clone()].chars() {
            if char.is_whitespace() {
                close(&mut word);
            } else if char.is_alphanumeric() {
                match run.style.code {
                    true => word.0 = true,
                    false => word.1 |= counts_as_prose,
                }
            }
        }
    }
    close(&mut word);
    mono <= prose
}

fn is_lead_in(text: &str) -> bool {
    text.split_whitespace().nth(1).is_some()
        && text.chars().next().is_some_and(char::is_uppercase)
        && text.chars().all(|char| {
            char.is_alphanumeric() || char.is_whitespace() || ",.;:'\u{2019}-".contains(char)
        })
}

fn settled(inline: &Inline, emphasis: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = inline.runs.clone();
    let code = is_minority(inline);
    let lead = runs
        .iter()
        .position(|run| !inline.text[run.range.clone()].trim().is_empty())
        .filter(|&at| {
            runs[at].style.code && is_lead_in(inline.text[runs[at].range.clone()].trim())
        });
    for (at, run) in runs.iter_mut().enumerate() {
        if !emphasis {
            run.style.bold = false;
            run.style.italic = false;
        }
        run.style.code &= code && lead != Some(at);
    }
    for index in 1..runs.len().saturating_sub(1) {
        if !inline.text[runs[index].range.clone()].trim().is_empty() {
            continue;
        }
        let (before, after) = (runs[index - 1].style.clone(), runs[index + 1].style.clone());
        let style = &mut runs[index].style;
        if before.bold == after.bold {
            style.bold = before.bold;
        }
        if before.italic == after.italic {
            style.italic = before.italic;
        }
        style.code = before.code && after.code;
        if before.script == after.script
            && matches!(before.script, Script::Superscript | Script::Subscript)
        {
            style.script = before.script;
        }
        if before.link == after.link {
            style.link = before.link;
        }
    }
    runs
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Emphasis {
        text: String,
        bold: bool,
        italic: bool,
    },
    Code {
        text: String,
        bold: bool,
        italic: bool,
    },
    Open,
    Close(Arc<str>),
    Script {
        text: String,
        raised: bool,
    },
    Note(usize),
}

/// The numbers the links of pages are labeled with, in the order each address is first used on a
/// page.
pub(crate) struct Links {
    first: usize,
    urls: Vec<Arc<str>>,
    labels: HashMap<Arc<str>, usize>,
}

impl Links {
    /// The numbers of a page, from `first`.
    pub(crate) fn new(first: usize) -> Links {
        Links {
            first,
            urls: Vec::new(),
            labels: HashMap::new(),
        }
    }

    fn label(&mut self, url: &Arc<str>) -> usize {
        if let Some(label) = self.labels.get(url) {
            return *label;
        }
        let label = self.next_label();
        self.urls.push(Arc::clone(url));
        self.labels.insert(Arc::clone(url), label);
        label
    }

    /// The number the next page starts from.
    pub(crate) fn next_label(&self) -> usize {
        self.first + self.urls.len()
    }

    fn write_definitions(&self, out: &mut String) {
        if self.urls.is_empty() {
            return;
        }
        out.push('\n');
        for (offset, url) in self.urls.iter().enumerate() {
            out.push_str(&format!(
                "[{}]: {}\n",
                self.first + offset,
                destination(url)
            ));
        }
    }
}

fn render_inline(inline: &Inline, emphasis: bool) -> Rendered {
    work::add(inline.runs.len() + inline.text.len());
    let mut merged = Inline::default();
    merged.append(&inline.text, &settled(inline, emphasis));
    let mut tokens = Vec::new();
    let mut start = 0;
    while start < merged.runs.len() {
        let link = &merged.runs[start].style.link;
        let end = merged.runs[start..]
            .iter()
            .position(|run| run.style.link != *link)
            .map_or(merged.runs.len(), |length| start + length);
        push_group(&mut tokens, &merged.text, &merged.runs[start..end]);
        start = end;
    }
    write_tokens(tokens, emphasis)
}

fn push_group(tokens: &mut Vec<Token>, text: &str, runs: &[Run]) {
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
        return;
    };
    let Some(link) = &first.style.link else {
        for run in runs {
            push_piece(tokens, text, run, &run.range);
        }
        return;
    };
    let whole = &text[first.range.start..last.range.end];
    let lead = whole.len() - whole.trim_start().len();
    let core = whole.trim();
    if core.is_empty() {
        push_text(tokens, whole);
        return;
    }
    let core_start = first.range.start + lead;
    let core_end = core_start + core.len();
    push_text(tokens, &whole[..lead]);
    tokens.push(Token::Open);
    for run in runs {
        let range = run.range.start.max(core_start)..run.range.end.min(core_end);
        if range.start < range.end {
            push_piece(tokens, text, run, &range);
        }
    }
    tokens.push(Token::Close(Arc::clone(link)));
    push_text(tokens, &whole[lead + core.len()..]);
}

fn push_text(tokens: &mut Vec<Token>, text: &str) {
    if !text.is_empty() {
        tokens.push(Token::Text(text.to_string()));
    }
}

fn push_piece(tokens: &mut Vec<Token>, text: &str, run: &Run, range: &Range<usize>) {
    let piece = &text[range.clone()];
    let core = piece.trim();
    if run.style.script != Script::Normal && !core.is_empty() {
        let lead = piece.len() - piece.trim_start().len();
        push_text(tokens, &piece[..lead]);
        tokens.push(match run.style.script {
            Script::Note(label) => Token::Note(label),
            script => Token::Script {
                text: core.to_string(),
                raised: script == Script::Superscript,
            },
        });
        push_text(tokens, &piece[lead + core.len()..]);
        return;
    }
    if run.style.code && core.chars().any(char::is_alphabetic) {
        let lead = piece.len() - piece.trim_start().len();
        push_text(tokens, &piece[..lead]);
        match tokens.last_mut() {
            Some(Token::Code { text, bold, italic }) if lead == 0 => {
                text.push_str(core);
                *bold &= run.style.bold;
                *italic &= run.style.italic;
            }
            _ => tokens.push(Token::Code {
                text: core.to_string(),
                bold: run.style.bold,
                italic: run.style.italic,
            }),
        }
        push_text(tokens, &piece[lead + core.len()..]);
        return;
    }
    let (bold, italic) = (run.style.bold, run.style.italic);
    if !(bold || italic) || !core.chars().any(char::is_alphanumeric) {
        push_text(tokens, piece);
        return;
    }
    let lead = piece.len() - piece.trim_start().len();
    push_text(tokens, &piece[..lead]);
    tokens.push(Token::Emphasis {
        text: core.to_string(),
        bold,
        italic,
    });
    push_text(tokens, &piece[lead + core.len()..]);
}

fn write_tokens(tokens: Vec<Token>, flowing: bool) -> Rendered {
    let tokens = move_edges(tokens);
    let html = html_marks(&tokens);
    let mut pieces: Vec<(String, bool)> = Vec::with_capacity(tokens.len() * 2);
    let mut slots: Vec<(usize, Slot)> = Vec::new();
    let mut spans: Vec<(usize, String)> = Vec::new();
    for (token, html) in tokens.into_iter().zip(html) {
        match token {
            Token::Text(text) => pieces.push((text, false)),
            Token::Code { text, bold, italic } => {
                let (stand_in, span) = code_span(&text);
                let (open, close) = delimiters(html, bold, italic);
                pieces.push((open.to_string(), true));
                spans.push((pieces.len(), span));
                pieces.push((stand_in, true));
                pieces.push((close.to_string(), true));
            }
            Token::Open => pieces.push(("[".to_string(), true)),
            Token::Close(url) => {
                pieces.push(("][".to_string(), true));
                slots.push((pieces.len(), Slot::Link(url)));
                pieces.push(("]".to_string(), true));
            }
            Token::Script { text, raised } => {
                let tag = if raised { "sup" } else { "sub" };
                pieces.push((format!("<{tag}>"), true));
                pieces.push((text, false));
                pieces.push((format!("</{tag}>"), true));
            }
            Token::Note(label) => {
                pieces.push(("[^".to_string(), true));
                slots.push((pieces.len(), Slot::Note(label)));
                pieces.push(("]".to_string(), true));
            }
            Token::Emphasis { text, bold, italic } => {
                let (open, close) = delimiters(html, bold, italic);
                pieces.push((open.to_string(), true));
                pieces.push((text, false));
                pieces.push((close.to_string(), true));
            }
        }
    }
    let (text, ends) = escape_with_ends(
        pieces.iter().map(|(text, syntax)| (text.as_str(), *syntax)),
        flowing,
    );
    let (text, ends) = fill_spans(text, ends, &spans);
    let slots = slots
        .into_iter()
        .map(|(after, slot)| (after.checked_sub(1).map_or(0, |last| ends[last]), slot))
        .collect();
    Rendered { text, slots }
}

fn delimiters(html: bool, bold: bool, italic: bool) -> (&'static str, &'static str) {
    match (html, bold, italic) {
        (_, false, false) => ("", ""),
        (false, true, true) => ("***", "***"),
        (false, true, false) => ("**", "**"),
        (false, false, _) => ("*", "*"),
        (true, true, true) => ("<strong><em>", "</em></strong>"),
        (true, true, false) => ("<strong>", "</strong>"),
        (true, false, _) => ("<em>", "</em>"),
    }
}

fn code_span(text: &str) -> (String, String) {
    let mut lengths: Vec<usize> = Vec::new();
    let mut run = 0;
    for char in text.chars().chain(std::iter::once(' ')) {
        match char == '`' {
            true => run += 1,
            false => {
                if run > 0 && !lengths.contains(&run) {
                    lengths.push(run);
                }
                run = 0;
            }
        }
    }
    let fence = "`".repeat(lengths.iter().max().map_or(1, |longest| longest + 1));
    let content = match text.starts_with('`') || text.ends_with('`') {
        true => format!(" {text} "),
        false => text.to_string(),
    };
    let mut stand_in = fence.clone();
    for length in lengths {
        stand_in.push(' ');
        stand_in.push_str(&"`".repeat(length));
    }
    stand_in.push(' ');
    stand_in.push_str(&fence);
    (stand_in, format!("{fence}{content}{fence}"))
}

fn fill_spans(text: String, ends: Vec<usize>, spans: &[(usize, String)]) -> (String, Vec<usize>) {
    if spans.is_empty() {
        return (text, ends);
    }
    let mut out =
        String::with_capacity(text.len() + spans.iter().map(|span| span.1.len()).sum::<usize>());
    let mut shifted = Vec::with_capacity(ends.len());
    let mut copied = 0;
    let mut added: isize = 0;
    let mut next = spans.iter().peekable();
    for (index, end) in ends.iter().enumerate() {
        if let Some((_, span)) = next.next_if(|span| span.0 == index) {
            let start = index.checked_sub(1).map_or(0, |before| ends[before]);
            out.push_str(&text[copied..start]);
            out.push_str(span);
            copied = *end;
            added += span.len() as isize - (*end - start) as isize;
        }
        shifted.push(end.saturating_add_signed(added));
    }
    out.push_str(&text[copied..]);
    (out, shifted)
}

fn opens(before: Option<char>, inside: Option<char>) -> bool {
    left_flanking(Edge::of(before), Edge::of(inside))
}

fn closes(inside: Option<char>, after: Option<char>) -> bool {
    right_flanking(Edge::of(inside), Edge::of(after))
}

fn move_edges(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut carry = String::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        if !carry.is_empty() {
            match token {
                Token::Text(text) => {
                    out.push(Token::Text(std::mem::take(&mut carry) + &text));
                    continue;
                }
                _ => out.push(Token::Text(std::mem::take(&mut carry))),
            }
        }
        let Token::Emphasis { text, bold, italic } = token else {
            out.push(token);
            continue;
        };
        let touches = |neighbor: Option<&Token>| neighbor.is_some_and(is_emphasized);
        if touches(out.last()) || touches(tokens.peek()) {
            out.push(Token::Emphasis { text, bold, italic });
            continue;
        }
        let before = out.last().and_then(last_char);
        let after = tokens.peek().and_then(first_char);
        let parts: Vec<char> = text.chars().collect();
        let mut head = 0;
        let mut tail = parts.len();
        let mut open_ok = opens(before, text.chars().next());
        if !open_ok {
            let moved = parts
                .iter()
                .take_while(|char| is_punctuation(**char))
                .count();
            let inside = parts.get(moved).copied();
            let outside = moved.checked_sub(1).map(|last| parts[last]);
            if moved > 0 && opens(outside, inside) {
                head = moved;
                open_ok = true;
            }
        }
        let mut close_ok = closes(text.chars().next_back(), after);
        if !close_ok {
            let moved = parts[head..]
                .iter()
                .rev()
                .take_while(|char| is_punctuation(**char))
                .count();
            let inside = (parts.len() - moved).checked_sub(1).map(|last| parts[last]);
            let outside = parts.get(parts.len() - moved).copied();
            if moved > 0 && closes(inside, outside) {
                tail = parts.len() - moved;
                close_ok = true;
            }
        }
        if !(open_ok && close_ok) {
            head = 0;
            tail = parts.len();
        }
        if head > 0 {
            match out.last_mut() {
                Some(Token::Text(previous)) => previous.extend(&parts[..head]),
                _ => out.push(Token::Text(parts[..head].iter().collect())),
            }
        }
        out.push(Token::Emphasis {
            text: parts[head..tail].iter().collect(),
            bold,
            italic,
        });
        carry = parts[tail..].iter().collect();
    }
    if !carry.is_empty() {
        out.push(Token::Text(carry));
    }
    out
}

fn is_emphasized(token: &Token) -> bool {
    match token {
        Token::Emphasis { .. } => true,
        Token::Code { bold, italic, .. } => *bold || *italic,
        _ => false,
    }
}

fn html_marks(tokens: &[Token]) -> Vec<bool> {
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| {
            let (inside_first, inside_last) = match token {
                Token::Emphasis { text, .. } => (text.chars().next(), text.chars().next_back()),
                Token::Code { .. } if is_emphasized(token) => (Some('`'), Some('`')),
                _ => return false,
            };
            let before = index.checked_sub(1).map(|before| &tokens[before]);
            let after = tokens.get(index + 1);
            let touches = |neighbor: Option<&Token>| neighbor.is_some_and(is_emphasized);
            if touches(before) || touches(after) {
                return true;
            }
            let outside_before = Edge::of(before.and_then(last_char));
            let outside_after = Edge::of(after.and_then(first_char));
            !(left_flanking(outside_before, Edge::of(inside_first))
                && right_flanking(Edge::of(inside_last), outside_after))
        })
        .collect()
}

fn first_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next(),
        Token::Code { .. } => Some('`'),
        Token::Open | Token::Note(_) => Some('['),
        Token::Close(_) => Some(']'),
        Token::Script { .. } => Some('<'),
        Token::Emphasis { .. } => None,
    }
}

fn last_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next_back(),
        Token::Code { .. } => Some('`'),
        Token::Open => Some('['),
        Token::Close(_) | Token::Note(_) => Some(']'),
        Token::Script { .. } => Some('>'),
        Token::Emphasis { .. } => None,
    }
}

fn destination(url: &str) -> String {
    let mut cleaned = String::with_capacity(url.len());
    for (index, char) in url.char_indices() {
        let unsafe_char = matches!(char, '<' | '>' | '\\')
            || (char.is_control() || char.is_whitespace()) && char != ' ';
        if unsafe_char {
            let mut buffer = [0; 4];
            for byte in char.encode_utf8(&mut buffer).bytes() {
                cleaned.push_str(&format!("%{byte:02X}"));
            }
        } else {
            if char == '&' && starts_entity(&url[index + 1..]) {
                cleaned.push('\\');
            }
            cleaned.push(char);
        }
    }
    if cleaned.contains([' ', '(', ')']) {
        format!("<{cleaned}>")
    } else {
        cleaned
    }
}

fn starts_entity(after_ampersand: &str) -> bool {
    let name = after_ampersand.strip_prefix('#').unwrap_or(after_ampersand);
    name.find(|char: char| !char.is_ascii_alphanumeric())
        .is_some_and(|end| end > 0 && name[end..].starts_with(';'))
}

fn escape_line_start(rendered: Rendered, thematic_dashes: usize) -> Rendered {
    let kept = rendered.text.trim_start_matches([' ', '\t']);
    let trimmed = rendered.text.len() - kept.len();
    let at = structure_at_start(kept, thematic_dashes);
    let mut out = Rendered::default();
    out.push_str(&kept[..at.unwrap_or(0)]);
    if at.is_some() {
        out.push('\\');
    }
    out.push_str(&kept[at.unwrap_or(0)..]);
    out.slots = rendered
        .slots
        .into_iter()
        .map(|(slot_at, slot)| {
            let moved = slot_at - trimmed;
            (moved + usize::from(at.is_some_and(|at| moved >= at)), slot)
        })
        .collect();
    out
}

fn structure_at_start(text: &str, thematic_dashes: usize) -> Option<usize> {
    let first = text.chars().next()?;
    let blank_after = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    match first {
        '#' => {
            let hashes = text.bytes().take_while(|byte| *byte == b'#').count();
            (hashes <= 6 && blank_after(&text[hashes..])).then_some(0)
        }
        '>' => Some(0),
        '+' => blank_after(&text[1..]).then_some(0),
        '-' => {
            let thematic = text.chars().all(|char| matches!(char, '-' | ' ' | '\t'))
                && text.matches('-').count() >= thematic_dashes;
            (blank_after(&text[1..]) || thematic).then_some(0)
        }
        '*' => blank_after(&text[1..]).then_some(0),
        '~' => text.starts_with("~~~").then_some(0),
        '0'..='9' => {
            let digits = text.bytes().take_while(u8::is_ascii_digit).count();
            let rest = &text[digits..];
            (digits <= 9 && rest.starts_with(['.', ')']) && blank_after(&rest[1..]))
                .then_some(digits)
        }
        _ => None,
    }
}

fn escape_closing_hashes(rendered: Rendered) -> Rendered {
    let body = rendered.text.trim_end_matches([' ', '\t']);
    let hashes = body.len() - body.trim_end_matches('#').len();
    let start = body.len() - hashes;
    let closes = hashes > 0 && (start == 0 || body[..start].ends_with([' ', '\t']));
    if !closes {
        return rendered;
    }
    let mut out = Rendered::default();
    out.push_str(&rendered.text[..start]);
    out.push('\\');
    out.push_str(&rendered.text[start..]);
    out.slots = rendered
        .slots
        .into_iter()
        .map(|(at, slot)| (at + usize::from(at >= start), slot))
        .collect();
    out
}

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;

#[cfg(test)]
#[path = "markdown.literal.test.rs"]
mod literal;

#[cfg(test)]
#[path = "markdown.code.test.rs"]
mod inline_code;

#[cfg(test)]
#[path = "markdown.spanned.test.rs"]
mod spanned_tables;

#[cfg(test)]
#[path = "markdown.quote.test.rs"]
mod block_quotes;
