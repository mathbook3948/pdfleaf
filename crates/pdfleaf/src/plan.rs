use std::collections::HashSet;
use std::ops::Range;

use crate::error::Error;
use crate::error::Result;
use crate::footnote;
use crate::furniture;
use crate::furniture::Candidate;
use crate::furniture::Fate;
use crate::furniture::Tracker;
use crate::heading::HeadingModel;
use crate::heading::Stats;
use crate::heading::Survey;
use crate::heading::analyze;
use crate::layout::Joint;
use crate::layout::Onset;
use crate::layout::Rect;
use crate::layout::Trail;
use crate::markdown::Joins;
use crate::markdown::Level;
use crate::markdown::Links;
use crate::markdown::Marks;
use crate::markdown::Open;
use crate::markdown::Rendered;
use crate::markdown::Seams;
use crate::markdown::render_marked;
use crate::markdown::seams;
use crate::page::Page;
use crate::work;

const MAX_OPEN: usize = 3;
const MARKER_BYTES: usize = 24;
const OUTSIDE_BUDGET: usize = 8 << 20;
enum Text {
    Missing,
    Whole(Rendered),
    Cut(Vec<Range<usize>>),
}

struct Variant {
    stats: Option<Stats>,
    body: Option<f64>,
    notes: usize,
    text: Text,
    seams: Seams,
}

impl Variant {
    fn weight(&self) -> usize {
        std::mem::size_of::<Variant>()
            + self.stats.as_ref().map_or(0, Stats::weight)
            + match &self.text {
                Text::Whole(rendered) => rendered.weight(),
                Text::Cut(cuts) => cuts.capacity() * std::mem::size_of::<Range<usize>>(),
                Text::Missing => 0,
            }
    }
}

struct Carry {
    foot: Trail,
    frame: Rect,
    held: String,
}

fn margins(digests: &[Digest]) -> (f64, f64) {
    digests
        .iter()
        .filter_map(|digest| {
            let pages = digest
                .variants
                .iter()
                .filter_map(|variant| variant.seams.margins());
            pages.reduce(|(foot, top), (other_foot, other_top)| {
                (foot.max(other_foot), top.max(other_top))
            })
        })
        .fold((f64::INFINITY, f64::INFINITY), |(foot, top), page| {
            (foot.min(page.0), top.min(page.1))
        })
}

fn close_carry(out: &mut String, held: &str, marker: &str, rest: &str) {
    out.push_str(held);
    out.push('\n');
    out.push_str(marker);
    push_rest(out, rest);
}

fn push_lead(out: &mut String, foot: &Trail, lead: &Onset, text: &str) {
    match (foot, lead) {
        (Trail::Paragraph(foot) | Trail::Item(foot, ..), Onset::Paragraph(lead)) => {
            match foot.joint(lead) {
                Joint::Hyphen if out.ends_with('-') => {
                    out.pop();
                }
                Joint::Hyphen | Joint::Space => out.push(' '),
                Joint::Tight => {}
            }
            out.push_str(text);
        }
        (Trail::Table(above), Onset::Table(next)) => {
            let mut lines = text.splitn(3, '\n');
            let (first, rule, rows) = (lines.next(), lines.next(), lines.next());
            debug_assert!(rule.is_none_or(|rule| rule.starts_with("| ---")));
            if let Some(first) = first.filter(|_| !above.repeated_by(next)) {
                out.push('\n');
                out.push_str(first);
            }
            if let Some(rows) = rows {
                out.push('\n');
                out.push_str(rows);
            }
        }
        _ => {}
    }
}

fn push_rest(out: &mut String, rest: &str) {
    let rest = rest.trim_start_matches('\n');
    if !rest.is_empty() {
        out.push('\n');
        out.push_str(rest);
    }
}

struct Digest {
    index: usize,
    fixed: Vec<(usize, bool)>,
    open: Vec<usize>,
    variants: Vec<Variant>,
    late: Option<Page>,
}

impl Digest {
    fn weight(&self) -> usize {
        std::mem::size_of::<Digest>()
            + self.fixed.capacity() * std::mem::size_of::<(usize, bool)>()
            + self.open.capacity() * std::mem::size_of::<usize>()
            + self.variants.iter().map(Variant::weight).sum::<usize>()
    }

    fn mask(&self, dropped: &HashSet<usize>) -> Option<usize> {
        if self.variants.is_empty()
            || self
                .fixed
                .iter()
                .any(|(block, drop)| dropped.contains(block) != *drop)
        {
            return None;
        }
        Some(
            self.open
                .iter()
                .enumerate()
                .filter(|(_, block)| dropped.contains(block))
                .fold(0, |mask, (bit, _)| mask | 1 << bit),
        )
    }

    fn text(&self, mask: usize) -> Option<(&Rendered, &[Range<usize>])> {
        match (&self.variants[mask].text, &self.variants[0].text) {
            (Text::Whole(rendered), _) => Some((rendered, &[])),
            (Text::Cut(cuts), Text::Whole(rendered)) => Some((rendered, cuts)),
            _ => None,
        }
    }

    fn usable(&self, mask: usize, model: &HeadingModel, index: usize) -> bool {
        self.variants[mask].body == Some(model.body_of(index))
            && self.text(mask).is_some_and(|(rendered, cuts)| {
                rendered
                    .levels(cuts, |shape| model.level_of(shape))
                    .is_some()
            })
    }

    fn write(
        &self,
        mask: usize,
        model: &HeadingModel,
        out: &mut String,
        first_note: usize,
        next_link: &mut usize,
        open: Option<&Open>,
    ) -> (usize, Marks) {
        let mut marks = Marks::default();
        if let Some((rendered, cuts)) = self.text(mask) {
            let levels = rendered
                .levels(cuts, |shape| model.level_of(shape))
                .unwrap_or_default();
            let mut links = Links::new(*next_link);
            let ends = self.variants[mask].seams.ends();
            marks = rendered.write_after(
                cuts,
                out,
                first_note,
                &mut links,
                &levels,
                Joins { open, ends },
            );
            *next_link = links.next_label();
        }
        (self.variants[mask].notes, marks)
    }
}

fn candidate_weight(candidates: &[Candidate]) -> usize {
    std::mem::size_of::<Vec<Candidate>>()
        + candidates
            .iter()
            .map(|candidate| std::mem::size_of::<Candidate>() + candidate.key.capacity())
            .sum::<usize>()
}

fn sorted(dropped: &HashSet<usize>) -> Vec<usize> {
    let mut sorted: Vec<usize> = dropped.iter().copied().collect();
    sorted.sort_unstable();
    sorted
}

fn read_variant(
    page: &mut Page,
    removed: &[usize],
    index: usize,
    model: Option<&HeadingModel>,
    text: bool,
) -> (Variant, Vec<Range<usize>>) {
    let displayed: Rect = page.displayed();
    page.without(removed, |kept| {
        let resolved = footnote::resolve(kept, displayed, 0);
        let notes = resolved
            .definitions
            .last()
            .map_or(0, |(label, _)| label + 1);
        if let Some(model) = model {
            let body = model.body_of(index);
            let analysis = analyze(&resolved.blocks, body);
            let levels: Vec<Option<Level>> = model
                .levels(&analysis)
                .into_iter()
                .map(|level| level.map(Level::Known))
                .collect();
            let (rendered, spans, edges) =
                render_marked(&analysis.blocks, &levels, &resolved.definitions);
            let variant = Variant {
                stats: None,
                body: Some(body),
                notes,
                text: Text::Whole(rendered),
                seams: seams(&analysis.blocks, &levels)
                    .with_edges(edges)
                    .over(&resolved.blocks, displayed),
            };
            return (variant, spans);
        }
        let (stats, analysis) = Stats::of(&resolved.blocks);
        let body = stats.own().filter(|_| text);
        let mut spans = Vec::new();
        let mut shown = Text::Missing;
        let mut joints = Seams::default();
        if let (true, Some(analysis)) = (text, analysis) {
            let levels: Vec<Option<Level>> = analysis
                .shapes
                .iter()
                .map(|shape| shape.map(Level::Shape))
                .collect();
            let (rendered, found, edges) =
                render_marked(&analysis.blocks, &levels, &resolved.definitions);
            shown = Text::Whole(rendered);
            joints = seams(&analysis.blocks, &levels).with_edges(edges);
            spans = found;
        }
        let variant = Variant {
            seams: joints.over(&resolved.blocks, displayed),
            stats: Some(stats),
            body,
            notes,
            text: shown,
        };
        (variant, spans)
    })
}

fn cuts_to(
    base: &Rendered,
    base_spans: &[Range<usize>],
    other: &Rendered,
    spans: &[Range<usize>],
) -> Option<(Vec<Range<usize>>, usize, usize)> {
    let mut kept = vec![false; base_spans.len()];
    let mut next = 0;
    let (mut first, mut last) = (0, 0);
    for (at, span) in spans.iter().enumerate() {
        let found = (next..base_spans.len())
            .find(|at| base.text[base_spans[*at].clone()] == other.text[span.clone()])?;
        kept[found] = true;
        next = found + 1;
        if at == 0 {
            first = base_spans[found].end;
        }
        last = base_spans[found].end;
    }
    let mut cuts: Vec<Range<usize>> = Vec::new();
    let mut leading = true;
    for (at, span) in base_spans.iter().enumerate() {
        let from = if at == 0 { 0 } else { base_spans[at - 1].end };
        let cut = match (kept[at], leading && at > 0) {
            (false, _) => Some(from..span.end),
            (true, true) => Some(from..span.start),
            (true, false) => None,
        };
        leading &= !kept[at];
        if let Some(cut) = cut {
            match cuts.last_mut() {
                Some(last) if last.end == cut.start => last.end = cut.end,
                _ => cuts.push(cut),
            }
        }
    }
    Some((cuts, first, last))
}

fn patched(
    base: &Rendered,
    base_spans: &[Range<usize>],
    other: Variant,
    spans: &[Range<usize>],
) -> Variant {
    let Text::Whole(rendered) = &other.text else {
        return other;
    };
    if rendered.text.is_empty() {
        return other;
    }
    let cuts = cuts_to(base, base_spans, rendered, spans)
        .filter(|(cuts, _, _)| base.cut(cuts) == *rendered);
    match cuts {
        Some((cuts, first, last)) => Variant {
            text: Text::Cut(cuts),
            seams: other.seams.within(first, last),
            ..other
        },
        None => other,
    }
}

/// What reading the pages of a range takes from one page to the next, kept small: for each page
/// that could be read, its text, with the places of heading levels, footnote labels, and link
/// labels left open, for every way of leaving out the blocks that could be furniture that the pages
/// seen so far did not rule out, and the statistics that ranking the headings takes from it.
///
/// Every page is laid out once, and what a page leaves to be decided by pages after it is kept
/// as patches to its text instead of the page. A page that this cannot settle, one with more
/// blocks open than the variants can cover or with too little text to tell its own body size,
/// keeps its blocks in their slim form until it is written or its statistics are taken, and is
/// read again from them and never laid out again. Pages outside the range keep their blocks only
/// up to a fixed number of bytes, and the rest are laid out once more when the survey needs them,
/// so that a partial read of a long document holds a summary of each page and no more.
pub(crate) struct Plan<'m> {
    model: Option<&'m HeadingModel>,
    range: Range<usize>,
    order: Vec<(usize, bool)>,
    digests: Vec<Digest>,
    candidates: Vec<Vec<Candidate>>,
    dropped: Vec<HashSet<usize>>,
    range_dropped: Vec<HashSet<usize>>,
    same_domain: bool,
    held: usize,
    outside: usize,
    summary: usize,
    first_error: Option<Error>,
    readable_in_range: usize,
}

impl<'m> Plan<'m> {
    /// Lays out each page of `scope` once with `read`, and keeps what the pages of `range` need
    /// to be written and what ranking the headings of all pages of `scope` needs, unless `model`
    /// ranks them already, when `scope` is `range`.
    pub(crate) fn scan(
        scope: Range<usize>,
        range: Range<usize>,
        model: Option<&'m HeadingModel>,
        mut read: impl FnMut(usize) -> Result<Page>,
    ) -> Plan<'m> {
        let same_domain = scope == range;
        let mut plan = Plan {
            model,
            range: range.clone(),
            order: Vec::with_capacity(range.len()),
            digests: Vec::new(),
            candidates: Vec::new(),
            dropped: Vec::new(),
            range_dropped: Vec::new(),
            same_domain,
            held: 0,
            outside: 0,
            summary: 0,
            first_error: None,
            readable_in_range: 0,
        };
        let mut scoped = Tracker::new(scope.len());
        let mut ranged = (!same_domain).then(|| Tracker::new(range.len()));
        let mut after_code = false;
        for index in scope {
            let in_range = range.contains(&index);
            match read(index) {
                Ok(page) => {
                    if in_range {
                        plan.order.push((index, true));
                        plan.readable_in_range += 1;
                    }
                    let candidates = page.furniture_candidates(after_code);
                    after_code = page.ends_in_code();
                    let mut fates = scoped.pass(index, &candidates);
                    if let (true, Some(ranged)) = (in_range, ranged.as_mut()) {
                        for (fate, other) in fates.iter_mut().zip(ranged.pass(index, &candidates)) {
                            if *fate != other {
                                *fate = Fate::Open;
                            }
                        }
                    }
                    let keep = in_range || plan.outside < OUTSIDE_BUDGET;
                    let digest = plan.read_page(index, in_range, keep, &candidates, &fates, page);
                    if !in_range {
                        plan.outside += digest.late.as_ref().map_or(0, Page::weight);
                    }
                    plan.summary += digest.weight() + candidate_weight(&candidates);
                    plan.held += digest.late.as_ref().map_or(0, Page::weight);
                    plan.digests.push(digest);
                    plan.candidates.push(candidates);
                }
                Err(error) => {
                    after_code = false;
                    scoped.skip();
                    if in_range {
                        if let Some(ranged) = ranged.as_mut() {
                            ranged.skip();
                        }
                        plan.first_error.get_or_insert(error);
                        plan.order.push((index, false));
                    }
                }
            }
            plan.report();
        }
        plan
    }

    fn read_page(
        &self,
        index: usize,
        in_range: bool,
        keep: bool,
        candidates: &[Candidate],
        fates: &[Fate],
        mut page: Page,
    ) -> Digest {
        let mut fixed = Vec::new();
        let mut open = Vec::new();
        for (candidate, fate) in candidates.iter().zip(fates) {
            match fate {
                Fate::Dropped => fixed.push((candidate.block, true)),
                Fate::Kept => fixed.push((candidate.block, false)),
                Fate::Open => open.push(candidate.block),
            }
        }
        let mut variants: Vec<Variant> = Vec::new();
        if open.len() <= MAX_OPEN {
            let mut base_spans = Vec::new();
            for mask in 0..1usize << open.len() {
                let mut removed: Vec<usize> = fixed
                    .iter()
                    .filter(|(_, drop)| *drop)
                    .map(|(block, _)| *block)
                    .chain(
                        open.iter()
                            .enumerate()
                            .filter(|(bit, _)| mask >> bit & 1 == 1)
                            .map(|(_, block)| *block),
                    )
                    .collect();
                removed.sort_unstable();
                let (variant, spans) =
                    read_variant(&mut page, &removed, index, self.model, in_range);
                match variants.first().map(|first| &first.text) {
                    Some(Text::Whole(base)) => {
                        let variant = patched(base, &base_spans, variant, &spans);
                        variants.push(variant);
                    }
                    Some(_) => variants.push(variant),
                    None => {
                        base_spans = spans;
                        variants.push(variant);
                    }
                }
            }
        }
        for variant in &mut variants {
            if let Text::Whole(rendered) = &mut variant.text {
                rendered.text.shrink_to_fit();
                rendered.slots.shrink_to_fit();
            }
        }
        let settled = !variants.is_empty()
            && (self.model.is_some()
                || variants.iter().all(|variant| {
                    variant
                        .stats
                        .as_ref()
                        .is_some_and(|stats| stats.own().is_some())
                }));
        let late = (!settled && keep).then(|| page.slimmed());
        Digest {
            index,
            fixed,
            open,
            variants,
            late,
        }
    }

    /// The error of the first page of the range that could not be read, when no page of the range
    /// could be.
    pub(crate) fn unreadable(&mut self) -> Option<Error> {
        if self.readable_in_range == 0 {
            self.first_error.take()
        } else {
            None
        }
    }

    /// Decides which blocks are furniture, over the pages of the range and, when it is not the
    /// same, over all pages scanned.
    pub(crate) fn decide(&mut self) {
        let indices: Vec<usize> = self.digests.iter().map(|digest| digest.index).collect();
        self.dropped = furniture::dropped_blocks(&self.candidates, &indices);
        if !self.same_domain {
            let first = indices.partition_point(|index| *index < self.range.start);
            let last = indices.partition_point(|index| *index < self.range.end);
            self.range_dropped =
                furniture::dropped_blocks(&self.candidates[first..last], &indices[first..last]);
        }
        self.summary += self
            .dropped
            .iter()
            .chain(&self.range_dropped)
            .map(|dropped| std::mem::size_of::<HashSet<usize>>() + dropped.capacity() * 8)
            .sum::<usize>();
        self.report();
    }

    /// The model that ranks the headings of all the pages scanned, in a document of `pages`
    /// pages. `again` lays a page out again.
    pub(crate) fn survey(
        &mut self,
        pages: usize,
        mut again: impl FnMut(usize) -> Option<Page>,
    ) -> HeadingModel {
        let mut survey = Survey::new(pages);
        for place in 0..self.digests.len() {
            let digest = &self.digests[place];
            let found = digest
                .mask(&self.dropped[place])
                .and_then(|mask| digest.variants[mask].stats.as_ref());
            if let Some(stats) = found {
                survey.add_stats(digest.index, stats);
                continue;
            }
            let index = digest.index;
            let removed = sorted(&self.dropped[place]);
            let stats = self.with_page(place, &mut again, |page| {
                let displayed = page.displayed();
                page.without(&removed, |kept| {
                    Stats::of(&footnote::resolve(kept, displayed, 0).blocks).0
                })
            });
            if let Some(stats) = stats {
                survey.add_stats(index, &stats);
                if stats.own().is_some() {
                    self.release_outside_range(place);
                }
            }
        }
        survey.finish(|index| {
            let place = self
                .digests
                .binary_search_by_key(&index, |digest| digest.index)
                .ok()?;
            let removed = sorted(&self.dropped[place]);
            let blocks = self.with_page(place, &mut again, |page| {
                let displayed = page.displayed();
                page.without(&removed, |kept| {
                    footnote::resolve(kept, displayed, 0).blocks.into_owned()
                })
            });
            self.release_outside_range(place);
            blocks
        })
    }

    fn with_page<R>(
        &mut self,
        place: usize,
        again: &mut impl FnMut(usize) -> Option<Page>,
        read: impl FnOnce(&mut Page) -> R,
    ) -> Option<R> {
        let digest = &mut self.digests[place];
        let held = digest.late.is_some();
        let mut page = digest.late.take().or_else(|| again(digest.index))?;
        let result = read(&mut page);
        if held {
            digest.late = Some(page);
        }
        Some(result)
    }

    fn release_outside_range(&mut self, place: usize) {
        let digest = &mut self.digests[place];
        if !self.range.contains(&digest.index) {
            self.held = self
                .held
                .saturating_sub(digest.late.take().map_or(0, |page| page.weight()));
        }
    }

    /// Writes the pages of the range to `out`, each after its marker, with the heading levels of
    /// `model`. `again` lays a page out again.
    pub(crate) fn write(
        &mut self,
        model: &HeadingModel,
        out: &mut String,
        mut again: impl FnMut(usize) -> Option<Page>,
    ) {
        let first = self
            .digests
            .partition_point(|digest| digest.index < self.range.start);
        let last = self
            .digests
            .partition_point(|digest| digest.index < self.range.end);
        out.reserve(
            self.digests[first..last]
                .iter()
                .filter_map(|digest| digest.variants.first())
                .map(|variant| match &variant.text {
                    Text::Whole(rendered) => rendered.text.len() + MARKER_BYTES,
                    _ => MARKER_BYTES,
                })
                .sum(),
        );
        let mut next_note = 1;
        let mut next_link = 1;
        let mut readable = 0;
        let mut open: Option<Open> = None;
        let mut carry: Option<Carry> = None;
        let margins = margins(&self.digests[first..last]);
        let mut text = String::new();
        for position in 0..self.order.len() {
            let (index, is_read) = self.order[position];
            let marker = format!("<!-- page {} -->\n", index + 1);
            if !is_read {
                if let Some(carry) = carry.take() {
                    out.push_str(&carry.held);
                }
                if position > 0 {
                    out.push('\n');
                }
                out.push_str(&marker);
                open = None;
                continue;
            }
            let place = first + readable;
            readable += 1;
            let dropped = if self.same_domain {
                &self.dropped[place]
            } else {
                &self.range_dropped[readable - 1]
            };
            let digest = &mut self.digests[place];
            let late = digest.late.take();
            self.held = self
                .held
                .saturating_sub(late.as_ref().map_or(0, Page::weight));
            let usable = digest
                .mask(dropped)
                .filter(|mask| digest.usable(*mask, model, index));
            let mask = match usable {
                Some(mask) => Some(mask),
                None => {
                    let removed = sorted(dropped);
                    late.or_else(|| again(index)).map(|mut page| {
                        let (variant, _) =
                            read_variant(&mut page, &removed, index, Some(model), true);
                        digest.variants = vec![variant];
                        0
                    })
                }
            };
            let seams = mask.map(|mask| digest.variants[mask].seams.clone());
            let joined = open
                .take()
                .filter(|open| seams.as_ref().is_some_and(|seams| seams.goes_on(open)));
            text.clear();
            let (notes, marks) = match mask {
                Some(mask) => digest.write(
                    mask,
                    model,
                    &mut text,
                    next_note,
                    &mut next_link,
                    joined.as_ref(),
                ),
                None => (0, Marks::default()),
            };
            next_note += notes;
            let foot = seams
                .as_ref()
                .and_then(Seams::foot)
                .filter(|_| marks.trail.is_some());
            let lead = seams.as_ref().and_then(Seams::lead).zip(marks.lead.clone());
            let frame = seams.as_ref().map_or(Rect::default(), Seams::frame);
            let onto = carry.take();
            match (onto, lead) {
                (Some(mut onto), Some((lead, range)))
                    if joined.is_none()
                        && onto.foot.goes_into(lead)
                        && onto.foot.fills(lead, margins, onto.frame, frame) =>
                {
                    push_lead(out, &onto.foot, lead, &text[range.clone()]);
                    let after = &text[range.end..];
                    match (foot, marks.trail) {
                        (Some(foot), Some(end)) if end == range.end => {
                            onto.held.push('\n');
                            onto.held.push_str(&marker);
                            push_rest(&mut onto.held, after);
                            onto.foot = foot.clone().after(&onto.foot);
                            onto.frame = frame;
                            carry = Some(onto);
                        }
                        (Some(foot), Some(end)) => {
                            close_carry(out, &onto.held, &marker, &text[range.end..end]);
                            carry = Some(Carry {
                                foot: foot.clone(),
                                frame,
                                held: text[end..].to_string(),
                            });
                        }
                        _ => close_carry(out, &onto.held, &marker, after),
                    }
                }
                (onto, _) => {
                    if let Some(onto) = onto {
                        out.push_str(&onto.held);
                    }
                    match &joined {
                        Some(open) => open.reopen(out),
                        None if position > 0 => out.push('\n'),
                        None => {}
                    }
                    out.push_str(&marker);
                    if !text.is_empty() {
                        if joined.is_none() {
                            out.push('\n');
                        }
                        let start = out.len();
                        out.push_str(&text);
                        if let (Some(foot), Some(end)) = (foot, marks.trail) {
                            carry = Some(Carry {
                                foot: foot.clone(),
                                frame,
                                held: out.split_off(start + end),
                            });
                        }
                    }
                }
            }
            open = seams
                .as_ref()
                .filter(|_| carry.is_none())
                .and_then(|seams| seams.end(joined.as_ref()))
                .and_then(|face| Open::at_end(out, face));
            self.summary = self.summary.saturating_sub(digest.weight());
            digest.variants = Vec::new();
            self.report();
        }
        if let Some(carry) = carry {
            out.push_str(&carry.held);
        }
    }

    /// How many pages of the plan keep their blocks.
    #[cfg(test)]
    pub(crate) fn pages_held(&self) -> usize {
        self.digests
            .iter()
            .filter(|digest| digest.late.is_some())
            .count()
    }

    /// How many bytes the plan holds in all, the pages held and what it keeps of every page.
    pub(crate) fn weight(&self) -> usize {
        self.held + self.summary
    }

    fn report(&self) {
        work::held(|| self.weight());
    }
}

#[cfg(test)]
#[path = "plan.test.rs"]
mod tests;
