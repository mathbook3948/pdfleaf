use std::ops::Range;
use std::sync::Arc;

use crate::escape::escape_with_ends;
use crate::heading::Mass;
use crate::heading::Shape;
use crate::layout::Block;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Mono;
use crate::layout::Onset;
use crate::layout::Seat;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::Trail;
use crate::layout::join_inline;
use crate::layout::join_onto;
use crate::list::Flow;
use crate::list::Kind;
use crate::list::Marker;
use crate::list::Nesting;
use crate::list::Spread;
use crate::quote;
use crate::work;

mod emphasis;
mod inline;
mod seams;
mod spanned;

use emphasis::settle_emphasis;
use emphasis::without_uniform_emphasis;
pub(crate) use inline::Links;
use inline::render_inline;
use seams::Continuation;
pub(crate) use seams::Edges;
pub(crate) use seams::Open;
pub(crate) use seams::Seams;
use seams::breaks_column;
use seams::closes_page;
use seams::column_margin;
use seams::continues;
use seams::is_prose;
use seams::left_of;
pub(crate) use seams::seams;
use spanned::Spanned;

const MAX_BLANK_LINES: usize = 3;
const MAX_INDENT: usize = 200;
const MAX_LEADING: f64 = 1.4;

#[derive(Clone, Debug, PartialEq)]
enum Markup {
    Heading(Level, Inline),
    Paragraph(Inline, Option<Flow>),
    Item(Item),
    Entry(usize, Inline),
    Table(Vec<Vec<Inline>>),
    Spanned(Spanned),
    Code(String),
    Image(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    seat: Seat,
    y: f64,
    bottom: f64,
    start: Option<f64>,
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
                visit(Piece::Text(&self.text[from..*at], from));
                from = *at;
                visit(Piece::Slot(slot));
            }
            visit(Piece::Text(&self.text[from..range.start], from));
            while slots.next_if(|(at, _)| *at < range.end).is_some() {}
            from = range.end;
        }
    }

    /// The text without the stretches in `cuts`, which are in order and do not overlap, and the
    /// slots in them.
    pub(crate) fn cut(&self, cuts: &[Range<usize>]) -> Rendered {
        let mut cut = Rendered::default();
        self.walk(cuts, |piece| match piece {
            Piece::Text(text, _) => cut.push_str(text),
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
        self.write_after(cuts, out, first_note, links, levels, Joins::default());
    }

    /// Writes as `write` does, but when `open` is the listing the page before ends with, the
    /// first block of the page is the next lines of it, closed by the fence of `open`.
    ///
    /// The `ends` of `joins` are the bytes of the text, in its own places, where the first
    /// paragraph of the page and where the last one end. The result says where they lie in what
    /// was written.
    pub(crate) fn write_after(
        &self,
        cuts: &[Range<usize>],
        out: &mut String,
        first_note: usize,
        links: &mut Links,
        levels: &[usize],
        joins: Joins,
    ) -> Marks {
        let Joins { open, ends } = joins;
        let mut levels = levels.iter();
        let mut skip = 0;
        let mut marks = Marks::default();
        let start = out.len();
        self.walk(cuts, |piece| match piece {
            Piece::Text(text, _) if skip > 0 => {
                let taken = skip.min(text.len());
                skip -= taken;
                out.push_str(&text[taken..]);
            }
            Piece::Slot(_) if skip > 0 => {}
            Piece::Text(text, from) => {
                let at = out.len();
                out.push_str(text);
                let within = |end: Option<usize>| {
                    end.filter(|end| (from..=from + text.len()).contains(end))
                        .map(|end| at + end - from)
                };
                if marks.lead.is_none() {
                    marks.lead = within(ends.0).map(|end| start..end);
                }
                if marks.trail.is_none() {
                    marks.trail = within(ends.1);
                }
            }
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
        marks
    }
}

/// What `write_after` knows of the pages around the one it writes: the listing the page before
/// ends with, and the bytes where the first and the last paragraph of the page end.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Joins<'a> {
    pub(crate) open: Option<&'a Open>,
    pub(crate) ends: (Option<usize>, Option<usize>),
}

/// Where the paragraphs that join across pages lie in what `write_after` wrote: the byte range of
/// the first paragraph of the page, when it can go on a paragraph of the page before, and the
/// byte where the last paragraph ends, when the page after can go on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marks {
    pub(crate) lead: Option<Range<usize>>,
    pub(crate) trail: Option<usize>,
}

enum Piece<'a> {
    Text(&'a str, usize),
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
) -> (Rendered, Vec<Range<usize>>, Edges) {
    let mut markers = list_markers(blocks, levels).into_iter();
    let mut parts = Vec::with_capacity(blocks.len());
    let mut chains = Vec::new();
    let mut chain = 0;
    let mut above: Option<&TextBlock> = None;
    let mut head_items = 0;
    let mut carrier: Option<(usize, &TextBlock)> = None;
    let mut opens_with_paragraph = false;
    let mut ends_with_item = None;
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
            && let Some(Markup::Paragraph(next, _)) = markup.first_mut()
            && let Some(Markup::Paragraph(mut joined, _)) = parts.last_mut().and_then(Vec::pop)
        {
            chains.pop();
            join_onto(&mut joined, &next.text, &next.runs);
            *next = joined;
        }
        carrier = prose
            .filter(|_| matches!(markup.last(), Some(Markup::Paragraph(..))))
            .map(|prose| (at, prose));
        if at + 1 == blocks.len() {
            ends_with_item = prose
                .zip(markup.last())
                .and_then(|(prose, markup)| match markup {
                    Markup::Item(item) => item
                        .start
                        .zip(prose.foot())
                        .map(|(start, foot)| (item.seat, start, foot)),
                    _ => None,
                })
                .map(|(seat, start, foot)| Trail::Item(foot, seat, start));
        }
        if at == 0 {
            opens_with_paragraph =
                prose.is_some() && matches!(markup.first(), Some(Markup::Paragraph(..)));
        }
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
                .all(|item| matches!(item, Markup::Paragraph(..)))
        })
        .collect();
    let listed: Vec<bool> = parts
        .iter()
        .map(|markup| markup.iter().any(|item| matches!(item, Markup::Item(..))))
        .collect();
    let item_text: Vec<Option<f64>> = parts
        .iter()
        .map(|markup| {
            markup.iter().rev().find_map(|item| match item {
                Markup::Item(item) => Some(item.start),
                _ => None,
            })?
        })
        .collect();
    let mut quotes = Vec::with_capacity(chains.len());
    for (quoted, markup) in quote::quoted(blocks, &no_level, &plain, &listed, &item_text)
        .into_iter()
        .zip(&parts)
    {
        quotes.resize(quotes.len() + markup.len(), quoted);
    }
    let items: Vec<Markup> = parts.into_iter().flatten().collect();
    let items = settle_emphasis(items, &chains);
    let resumes = resumes_list(&items, &quotes);
    let then = items_after_paragraphs(&items);
    let mut out = Rendered::default();
    let mut spans = Vec::with_capacity(items.len());
    let mut nesting = Nesting::default();
    let mut body: Option<f64> = None;
    let mut entry: Option<usize> = None;
    for (index, item) in items.iter().enumerate() {
        let inside = match item {
            Markup::Paragraph(_, Some(flow)) if !quotes[index] => {
                nesting.inside(*flow, body, then[index])
            }
            Markup::Paragraph(_, Some(flow)) if resumes[index] => nesting.holds(*flow),
            _ => None,
        };
        if let (Markup::Paragraph(_, Some(flow)), None) = (item, inside) {
            body = Some(flow.x);
        }
        let placed = match item {
            _ if inside.is_some() => None,
            Markup::Item(item) => Some(nesting.place(
                item.seat.kind,
                Spread {
                    x: item.seat.x,
                    text: item.start,
                    top: item.y,
                    bottom: item.bottom,
                    size: item.seat.size,
                },
            )),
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
            match (tight, quote && quotes[index - 1]) {
                (_, true) => {
                    out.push('\n');
                    out.push_str(&" ".repeat(inside.unwrap_or(0)));
                    out.push_str(">\n");
                }
                (true, _) => out.push('\n'),
                _ => out.push_str("\n\n"),
            }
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
            Markup::Paragraph(text, _) => {
                out.push_str(&" ".repeat(inside.unwrap_or(0)));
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
                let dashes = if item.seat.kind.is_numbered() { 3 } else { 2 };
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
    let ends_with_paragraph = carrier.is_some_and(|(at, _)| at + 1 == blocks.len());
    let last = blocks.len().saturating_sub(1);
    let foot = if ends_with_paragraph {
        blocks
            .last()
            .and_then(Block::as_text)
            .and_then(TextBlock::foot)
            .map(Trail::Paragraph)
    } else if let (Some(Block::Table(table)), Some(Markup::Table(_))) =
        (blocks.last(), items.last())
    {
        table.spine().map(Trail::Table)
    } else {
        ends_with_item
    }
    .filter(|_| quotes.last() == Some(&false) && closes_page(blocks, last, false))
    .zip(spans.last().map(|span| span.end));
    let lead = if opens_with_paragraph {
        blocks
            .first()
            .and_then(Block::as_text)
            .and_then(TextBlock::lead)
            .map(|lead| {
                let lead = lead.within(column_margin(blocks, 0));
                Onset::Paragraph(match items.get(1) {
                    Some(Markup::Item(next)) => lead.followed_by(next.seat),
                    _ => lead,
                })
            })
    } else if let (Some(Block::Table(table)), Some(Markup::Table(_))) =
        (blocks.first(), items.first())
    {
        table.spine().map(Onset::Table)
    } else {
        None
    }
    .filter(|_| quotes.first() == Some(&false) && closes_page(blocks, 0, true))
    .zip(spans.first().map(|span| span.end));
    (out, spans, Edges { foot, lead })
}

#[cfg(test)]
pub(crate) fn render_page(
    blocks: &[Block],
    levels: &[Option<usize>],
    definitions: &[(usize, Inline)],
    first_link: usize,
) -> (String, usize) {
    let levels: Vec<Option<Level>> = levels.iter().map(|level| level.map(Level::Known)).collect();
    let (rendered, _, _) = render_marked(blocks, &levels, definitions);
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
    let (rendered, _, _) = render_marked(&analysis.blocks, &levels, &resolved.definitions);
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

fn resumes_list(items: &[Markup], quotes: &[bool]) -> Vec<bool> {
    let mut resumes = vec![false; items.len()];
    let mut next_is_item = false;
    for (at, item) in items.iter().enumerate().rev() {
        work::add(1);
        if quotes[at] {
            resumes[at] = next_is_item;
        } else {
            next_is_item = matches!(item, Markup::Item(..));
        }
    }
    resumes
}

fn items_after_paragraphs(items: &[Markup]) -> Vec<Option<(Kind, f64)>> {
    let mut then = vec![None; items.len()];
    let mut next = None;
    for (at, item) in items.iter().enumerate().rev() {
        work::add(1);
        then[at] = next;
        next = match item {
            Markup::Item(item) => Some((item.seat.kind, item.seat.x)),
            Markup::Paragraph(..) => next,
            _ => None,
        };
    }
    then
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
        let mut opened: Option<usize> = None;
        for (line_at, line) in text.lines.iter().enumerate() {
            if let Some(marker) = Marker::parse(&line.text) {
                let sibling = open.is_some_and(|(open, x)| {
                    crate::list::follows(&open, x, &marker, line.rect.x0, line.size)
                });
                let nested = open.is_some_and(|(_, x)| {
                    opened == Some(line_at - 1)
                        && marker.opens()
                        && line.rect.x0 - x > crate::list::INDENT_STEP * line.size
                });
                let runs_on = marker.kind() != Kind::Bullet
                    && !sibling
                    && line_at > 0
                    && crate::list::continues_sentence(&text.lines[line_at - 1], line, edge(line));
                if runs_on && !nested {
                    continue;
                }
                open = Some((marker, line.rect.x0));
                opened = Some(line_at);
                places.push((at, line_at));
                candidates.push((at, marker));
                spots.push(crate::list::Spot {
                    x: line.rect.x0,
                    size: line.size,
                    margin: text.rect.x0,
                    lines: text.lines.len(),
                    structure,
                    hangs: text.lines.get(line_at + 1).is_none_or(|next| {
                        next.rect.x0 >= line.rect.x0 - crate::list::INDENT_STEP * line.size
                    }),
                    pressed: runs_on,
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
            .map(|row| Markup::Paragraph(join_inline(row).without_blank(), None))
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
    let left = pending.first().map(|first| Flow {
        x: pending
            .iter()
            .map(|line| line.rect.x0)
            .fold(first.rect.x0, f64::min),
        top: first.baseline,
        lines: pending.len(),
        size: first.size,
    });
    let bottom = pending.last().map_or(f64::NAN, |line| line.baseline);
    pending.clear();
    match open {
        Some((marker, first, _)) => items.push(Markup::Item(Item {
            seat: Seat::of(first, marker.kind()),
            y: first.baseline,
            bottom,
            start: first.item_text_start(),
            text: without_uniform_emphasis(&text.slice_from(marker.dropped()).without_blank()),
        })),
        None => items.push(Markup::Paragraph(text.without_blank(), left)),
    }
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
