use std::borrow::Cow;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::furniture;
use crate::layout::Block;
use crate::layout::Line;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::Script;
use crate::layout::TextBlock;
use crate::list::Kind;
use crate::list::Marker;
use crate::sentence;
use crate::work;

/// How much larger than the body size a block must be to read as a heading.
pub(crate) const HEADING_RATIO: f64 = 1.1;
const STRONG_RATIO: f64 = 1.25;
const SAME_LEVEL_RATIO: f64 = 1.05;
const BODY_JOIN_RATIO: f64 = 1.15;
const BODY_JOIN_SHARE: f64 = 0.4;
const MIN_PAGE_GLYPHS: usize = 200;
const MAX_HEADING_LEVEL: usize = 6;
const MAX_HEADING_LINES: usize = 3;
const MAX_BOLD_LINES: usize = 2;
const MAX_HEADING_CHARS: usize = 200;
const MAX_BOLD_HEADING_CHARS: usize = 80;
const MAX_SENTENCE_WORDS: usize = 16;
const MIN_LETTERS: usize = 3;
const MAX_NUMBER_CHARS: usize = 8;
const SAME_BASELINE: f64 = 0.3;
const ROW_NEIGHBORS: usize = 8;
const ROW_MATES: usize = 2;
const NUMBER_GAP: f64 = 4.0;
const SET_APART: f64 = 4.0;
const SAME_EDGE: f64 = 0.1;
const STACK_GAP: f64 = 0.6;
const CAPTION_LABELS: [&str; 10] = [
    "figure", "fig", "table", "chart", "diagram", "exhibit", "plate", "listing", "graph", "map",
];

/// How many characters each font size of some text covers, in steps of half a point.
#[derive(Clone, Debug, Default)]
pub(crate) struct Mass {
    by_size: BTreeMap<i64, usize>,
}

impl Mass {
    pub(crate) fn of(blocks: &[Block]) -> Mass {
        let mut mass = Mass::default();
        for line in blocks
            .iter()
            .filter(|block| !matches!(block, Block::Text(text) if !text.is_structural()))
            .flat_map(Block::lines)
            .filter(|line| !line.annotation)
        {
            mass.add(line.size, line.text.chars().count());
        }
        mass
    }

    fn add(&mut self, size: f64, glyphs: usize) {
        if size.is_finite() {
            *self.by_size.entry((size * 2.0).round() as i64).or_default() += glyphs;
        }
    }

    pub(crate) fn merge(&mut self, other: &Mass) {
        for (size, glyphs) in &other.by_size {
            *self.by_size.entry(*size).or_default() += glyphs;
        }
    }

    pub(crate) fn glyphs(&self) -> usize {
        self.by_size.values().sum()
    }

    /// The size that covers the most characters, or a slightly larger one that covers nearly as
    /// many, since a page of small print and text a little larger has no heading in the larger.
    pub(crate) fn body(&self) -> f64 {
        let Some((&dominant, &most)) = self
            .by_size
            .iter()
            .max_by_key(|(size, glyphs)| (**glyphs, std::cmp::Reverse(**size)))
        else {
            return 0.0;
        };
        let joined = self
            .by_size
            .iter()
            .rev()
            .find(|(size, glyphs)| {
                **size > dominant
                    && **size as f64 <= dominant as f64 * BODY_JOIN_RATIO
                    && **glyphs as f64 >= most as f64 * BODY_JOIN_SHARE
            })
            .map_or(dominant, |(size, _)| *size);
        joined as f64 / 2.0
    }
}

/// How a block set apart as a heading differs from the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Style {
    Larger(f64),
    Bold,
    Tagged(u8),
}

/// The style and numbering depth of a block that reads as a heading, from which the level it
/// takes follows once the headings of the whole document are ranked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    style: Style,
    depth: usize,
    tag: Option<u8>,
}

#[derive(Debug, Default)]
struct Evidence {
    seen: BTreeSet<(i64, usize)>,
    larger: Vec<(f64, usize)>,
    bold_depths: BTreeSet<usize>,
    tagged: BTreeSet<(u8, usize)>,
    tag_sizes: BTreeMap<(u8, i64), usize>,
    tag_bold: BTreeMap<u8, usize>,
}

impl Evidence {
    fn record(&mut self, shapes: &[Shape]) {
        for shape in shapes {
            if let Some(level) = shape.tag {
                match shape.style {
                    Style::Larger(size) => {
                        *self
                            .tag_sizes
                            .entry((level, (size * 2.0) as i64))
                            .or_default() += 1;
                    }
                    Style::Bold => *self.tag_bold.entry(level).or_default() += 1,
                    Style::Tagged(_) => {}
                }
            }
            match shape.style {
                Style::Larger(size) => {
                    if self.seen.insert(((size * 2.0) as i64, shape.depth)) {
                        self.larger.push((size, shape.depth));
                    }
                }
                Style::Bold => {
                    self.bold_depths.insert(shape.depth);
                }
                Style::Tagged(level) => {
                    self.tagged.insert((level, shape.depth));
                }
            }
        }
    }
}

/// A page with its section numbers joined to their titles, and the heading shape of each block.
#[derive(Debug)]
pub(crate) struct Analysis<'a> {
    pub(crate) blocks: Cow<'a, [Block]>,
    pub(crate) shapes: Vec<Option<Shape>>,
}

impl Analysis<'_> {
    /// The distinct shapes of the page.
    pub(crate) fn styles(&self) -> Vec<Shape> {
        let mut styles: Vec<Shape> = Vec::new();
        for shape in self.shapes.iter().flatten() {
            if !styles.contains(shape) {
                styles.push(*shape);
            }
        }
        styles
    }
}

/// Joins the section numbers of `blocks` to their titles and finds the heading shapes, for a
/// page with body size `body`.
pub(crate) fn analyze(blocks: &[Block], body: f64) -> Analysis<'_> {
    let blocks = joined(blocks, body);
    let in_row = in_row(&blocks);
    let beside_upright = furniture::upright_span(&blocks).is_some();
    let shapes = (0..blocks.len())
        .map(|index| {
            let turned = matches!(&blocks[index], Block::Text(text) if text.is_turned());
            if beside_upright && turned {
                return None;
            }
            shape_at(&blocks, &in_row, index, body)
        })
        .collect();
    Analysis { blocks, shapes }
}

/// What the heading survey keeps of a page: its character mass by size, and, when it has the
/// text to tell its body size, that size and its heading shapes.
#[derive(Clone, Debug)]
pub(crate) struct Stats {
    mass: Mass,
    own: Option<f64>,
    figure: Option<f64>,
    shapes: Vec<Shape>,
}

impl Stats {
    /// The statistics of a page with the blocks `blocks`, and the page read with its own body
    /// size when it has one.
    pub(crate) fn of(blocks: &[Block]) -> (Stats, Option<Analysis<'_>>) {
        let mass = Mass::of(blocks);
        let own = (mass.glyphs() >= MIN_PAGE_GLYPHS).then(|| mass.body());
        let analysis = own.map(|body| analyze(blocks, body));
        let shapes = analysis.as_ref().map(Analysis::styles).unwrap_or_default();
        let figure = figure_size(blocks);
        let stats = Stats {
            mass,
            own,
            figure,
            shapes,
        };
        (stats, analysis)
    }

    /// The body size of the page when it has text enough to tell it.
    pub(crate) fn own(&self) -> Option<f64> {
        self.own
    }

    /// About how many bytes the statistics hold.
    pub(crate) fn weight(&self) -> usize {
        std::mem::size_of::<Stats>()
            + self.mass.by_size.len() * 4 * std::mem::size_of::<(i64, usize)>()
            + self.shapes.capacity() * std::mem::size_of::<Shape>()
    }
}

/// What the pages of a document say about their headings, collected one page at a time so that
/// no page has to stay in memory once it has been added.
#[derive(Debug)]
pub(crate) struct Survey {
    own: Vec<Option<f64>>,
    figure: Vec<Option<f64>>,
    all: Mass,
    sparse: Vec<usize>,
    evidence: Evidence,
}

impl Survey {
    /// A survey of a document of `pages` pages.
    pub(crate) fn new(pages: usize) -> Survey {
        Survey {
            own: vec![None; pages],
            figure: vec![None; pages],
            all: Mass::default(),
            sparse: Vec::new(),
            evidence: Evidence::default(),
        }
    }

    /// Adds the statistics of the page at index `page` of the document. A page with too little
    /// text to tell its body size waits for `finish`.
    pub(crate) fn add_stats(&mut self, page: usize, stats: &Stats) {
        self.all.merge(&stats.mass);
        let glyphs = stats.mass.glyphs();
        if let Some(figure) = self.figure.get_mut(page) {
            *figure = stats.figure;
        }
        if let Some(body) = stats.own {
            if let Some(own) = self.own.get_mut(page) {
                *own = Some(body);
            }
            self.evidence.record(&stats.shapes);
        } else if glyphs > 0 {
            self.sparse.push(page);
        }
    }

    /// Adds the page at index `page` of the document and joins section numbers to their titles
    /// in `blocks`.
    #[cfg(test)]
    pub(crate) fn add(&mut self, page: usize, blocks: &mut Vec<Block>) {
        let (stats, analysis) = Stats::of(blocks);
        let joined = analysis.map(|analysis| analysis.blocks.into_owned());
        self.add_stats(page, &stats);
        if let Some(joined) = joined {
            *blocks = joined;
        }
    }

    /// Ranks the heading styles of all pages together. `reread` gives the blocks of a page that
    /// was too sparse to have a body size of its own, as `add` saw them.
    pub(crate) fn finish(
        mut self,
        mut reread: impl FnMut(usize) -> Option<Vec<Block>>,
    ) -> HeadingModel {
        let voted = voted_body(&self.own);
        let document_body = voted.unwrap_or_else(|| self.all.body());
        let bodies: Vec<f64> = self
            .own
            .iter()
            .zip(&self.figure)
            .map(|(own, figure)| own.or(voted).or(*figure).unwrap_or(document_body))
            .collect();
        for page in std::mem::take(&mut self.sparse) {
            if let (Some(blocks), Some(body)) = (reread(page), bodies.get(page)) {
                self.evidence.record(&analyze(&blocks, *body).styles());
            }
        }
        let Evidence {
            larger,
            bold_depths,
            tagged,
            tag_sizes,
            tag_bold,
            ..
        } = self.evidence;
        let sizes = cluster_sizes(larger.iter().map(|(size, _)| *size));
        let mut classes: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (size, depth) in &larger {
            classes
                .entry(class_of(&sizes, *size))
                .or_default()
                .insert(*depth);
        }
        if !bold_depths.is_empty() {
            classes.insert(sizes.len(), bold_depths);
        }
        let tag_classes = tag_classes(&sizes, &tag_sizes, &tag_bold);
        for (level, depth) in tagged {
            classes
                .entry(
                    tag_classes
                        .get(&level)
                        .copied()
                        .unwrap_or_else(|| tagged_class(sizes.len(), level)),
                )
                .or_default()
                .insert(depth);
        }
        let mut levels = BTreeMap::new();
        for (class, depths) in classes {
            for depth in depths {
                let level = levels.len() + 1;
                levels.insert((class, depth), level.min(MAX_HEADING_LEVEL));
            }
        }
        HeadingModel {
            bodies,
            sizes,
            levels,
            tag_classes,
        }
    }
}

/// What the whole document says about its headings: the body size of each page, and the level
/// of every style a heading is set in. It does not depend on which pages are read.
#[derive(Debug, Default)]
pub(crate) struct HeadingModel {
    bodies: Vec<f64>,
    sizes: Vec<f64>,
    levels: BTreeMap<(usize, usize), usize>,
    tag_classes: BTreeMap<u8, usize>,
}

impl HeadingModel {
    /// The body size of the page at index `page`.
    pub(crate) fn body_of(&self, page: usize) -> f64 {
        self.bodies.get(page).copied().unwrap_or(0.0)
    }

    /// The level a heading of this shape takes, or none when no heading of the document has it.
    pub(crate) fn level_of(&self, shape: Shape) -> Option<usize> {
        let class = match shape.style {
            Style::Larger(size) => class_of(&self.sizes, size),
            Style::Bold => self.sizes.len(),
            Style::Tagged(level) => self
                .tag_classes
                .get(&level)
                .copied()
                .unwrap_or_else(|| tagged_class(self.sizes.len(), level)),
        };
        self.levels.get(&(class, shape.depth)).copied()
    }

    /// The heading level of each block of `analysis`, or none for a block that is not a
    /// heading.
    pub(crate) fn levels(&self, analysis: &Analysis<'_>) -> Vec<Option<usize>> {
        work::add(analysis.blocks.len());
        analysis
            .shapes
            .iter()
            .map(|shape| self.level_of((*shape)?))
            .collect()
    }
}

fn tagged_class(sized: usize, level: u8) -> usize {
    sized + 1 + usize::from(level)
}

fn tag_classes(
    sizes: &[f64],
    tag_sizes: &BTreeMap<(u8, i64), usize>,
    tag_bold: &BTreeMap<u8, usize>,
) -> BTreeMap<u8, usize> {
    let mut votes: BTreeMap<u8, BTreeMap<usize, usize>> = BTreeMap::new();
    for ((level, size), count) in tag_sizes {
        let class = class_of(sizes, *size as f64 / 2.0);
        *votes.entry(*level).or_default().entry(class).or_default() += count;
    }
    for (level, count) in tag_bold {
        *votes
            .entry(*level)
            .or_default()
            .entry(sizes.len())
            .or_default() += count;
    }
    votes
        .into_iter()
        .filter_map(|(level, classes)| {
            let (class, _) = classes
                .into_iter()
                .max_by_key(|(class, count)| (*count, std::cmp::Reverse(*class)))?;
            Some((level, class))
        })
        .collect()
}

fn voted_body(own: &[Option<f64>]) -> Option<f64> {
    let mut votes: BTreeMap<i64, usize> = BTreeMap::new();
    for body in own.iter().flatten() {
        *votes.entry((body * 2.0).round() as i64).or_default() += 1;
    }
    votes
        .iter()
        .max_by_key(|(size, votes)| (**votes, std::cmp::Reverse(**size)))
        .map(|(size, _)| *size as f64 / 2.0)
}

fn figure_size(blocks: &[Block]) -> Option<f64> {
    let mut sizes: Vec<f64> = blocks
        .iter()
        .filter_map(Block::as_text)
        .filter(|text| text.figure)
        .flat_map(|text| &text.lines)
        .filter(|line| !line.annotation && line.size.is_finite())
        .map(|line| line.size)
        .collect();
    sizes.sort_by(f64::total_cmp);
    sizes.get(sizes.len() / 2).copied()
}

fn cluster_sizes(sizes: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut sorted: Vec<f64> = sizes.collect();
    sorted.sort_by(|a, b| b.total_cmp(a));
    sorted.dedup();
    let mut starts: Vec<f64> = Vec::new();
    for size in sorted {
        match starts.last() {
            Some(start) if *start / size < SAME_LEVEL_RATIO => {}
            _ => starts.push(size),
        }
    }
    starts
}

fn class_of(starts: &[f64], size: f64) -> usize {
    starts
        .iter()
        .position(|start| *start / size < SAME_LEVEL_RATIO)
        .unwrap_or(starts.len().saturating_sub(1))
}

fn rounded(size: f64) -> f64 {
    (size * 2.0).round() / 2.0
}

fn block_size(block: &TextBlock) -> f64 {
    rounded(
        block
            .lines
            .iter()
            .filter(|line| !line.annotation)
            .map(|line| line.size)
            .filter(|size| size.is_finite())
            .fold(0.0, f64::max),
    )
}

fn text_of(block: &TextBlock) -> String {
    let mut text = String::new();
    for line in &block.lines {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&line.text);
    }
    text
}

fn tagged_level(block: &TextBlock) -> Option<u8> {
    let mut lines = block.lines.iter().filter(|line| !line.annotation);
    let first = lines.next()?.tag;
    let level = match first {
        LineTag::Heading(level) | LineTag::Bookmarked(level) => level,
        _ => return None,
    };
    lines
        .all(|line| std::mem::discriminant(&line.tag) == std::mem::discriminant(&first))
        .then_some(level)
}

fn is_bookmarked(block: &TextBlock) -> bool {
    block
        .lines
        .iter()
        .find(|line| !line.annotation)
        .is_some_and(|line| matches!(line.tag, LineTag::Bookmarked(_)))
}

fn shape_at(blocks: &[Block], in_row: &[bool], index: usize, body: f64) -> Option<Shape> {
    let block = blocks.get(index)?.as_text()?;
    if body <= 0.0
        || !block.is_structural()
        || block.lines.is_empty()
        || block.lines.len() > MAX_HEADING_LINES
        || block.lines.iter().all(|line| line.annotation)
    {
        return None;
    }
    let text = text_of(block);
    let chars = text.chars().count();
    if chars > MAX_HEADING_CHARS
        || has_hardly_any_letters(&text)
        || is_caption(&text)
        || block.lines.last().is_some_and(Line::ends_in_page_number)
        || block.closes_with_part_at_margin()
        || Marker::parse(&text).is_some_and(|marker| marker.kind() == Kind::Bullet)
    {
        return None;
    }
    let size = block_size(block);
    let ends_a_statement = sentence::ends_statement(&text);
    let depth = numbering_depth(&text);
    let tag = tagged_level(block);
    let tagged = tag.filter(|_| {
        (size >= body || is_bookmarked(block)) && !(ends_a_statement && !one_sentence(&text))
    });
    if size / body >= HEADING_RATIO {
        let short_sentence = size / body >= STRONG_RATIO && one_sentence(&text);
        if tagged.is_none()
            && ((ends_a_statement && !short_sentence) || is_stacked(blocks, index, size))
        {
            return None;
        }
        return Some(Shape {
            style: Style::Larger(size),
            depth,
            tag,
        });
    }
    let bold = block.lines.iter().all(|line| line.font.bold) && bold_throughout(block);
    if let Some(level) = tagged {
        let style = match bold {
            true => Style::Bold,
            false => Style::Tagged(level),
        };
        return Some(Shape { style, depth, tag });
    }
    (bold
        && !ends_a_statement
        && block.lines.len() <= MAX_BOLD_LINES
        && chars <= MAX_BOLD_HEADING_CHARS
        && size >= body
        && !in_row.get(index).copied().unwrap_or(false)
        && !is_stacked(blocks, index, size))
    .then_some(Shape {
        style: Style::Bold,
        depth,
        tag,
    })
}

fn upright_text(block: &Block) -> Option<&TextBlock> {
    block.as_text().filter(|text| text.is_structural())
}

fn in_row(blocks: &[Block]) -> Vec<bool> {
    work::add(blocks.len());
    let mut places: Vec<(f64, f64, f64, usize)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let line = upright_text(block)?.lines.first()?;
            Some((line.baseline, line.rect.x0, line.rect.x1, index))
        })
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut result = vec![false; blocks.len()];
    for (at, (baseline, x0, x1, index)) in places.iter().enumerate() {
        let size = blocks[*index].as_text().map_or(0.0, block_size);
        let before = places[at.saturating_sub(ROW_NEIGHBORS)..at].iter();
        let after =
            places[(at + 1).min(places.len())..(at + 1 + ROW_NEIGHBORS).min(places.len())].iter();
        let mut mates: Vec<(f64, f64)> = before
            .chain(after)
            .filter(|other| {
                (other.0 - baseline).abs() <= SAME_BASELINE * size
                    && (other.2 <= *x0 || other.1 >= *x1)
            })
            .map(|other| (other.1, other.2))
            .collect();
        mates.sort_by(|a, b| a.0.total_cmp(&b.0));
        result[*index] = mates.len() >= ROW_MATES && !set_apart(&mates, *x0, *x1);
    }
    for (index, label) in labels(blocks, &places).into_iter().enumerate() {
        result[index] |= label;
    }
    result
}

fn labels(blocks: &[Block], places: &[(f64, f64, f64, usize)]) -> Vec<bool> {
    let size_of = |index: usize| blocks[index].as_text().map_or(0.0, block_size);
    let mut mate: Vec<Option<f64>> = vec![None; blocks.len()];
    for (at, (baseline, x0, x1, index)) in places.iter().enumerate() {
        let one_line = blocks[*index]
            .as_text()
            .is_some_and(|block| block.lines.len() == 1);
        let size = size_of(*index);
        let near = places
            [at.saturating_sub(ROW_NEIGHBORS)..(at + 1 + ROW_NEIGHBORS).min(places.len())]
            .iter()
            .filter(|other| {
                other.3 != *index && (other.0 - baseline).abs() <= SAME_BASELINE * size
            });
        let (mut left, mut right) = (false, None::<(f64, usize)>);
        for other in near {
            left |= other.2 <= *x0;
            if other.1 >= *x1 && right.is_none_or(|(nearest, _)| other.1 < nearest) {
                right = Some((other.1, other.3));
            }
        }
        let plain = |mate: usize| {
            blocks[mate]
                .as_text()
                .and_then(|block| block.lines.first())
                .is_some_and(|line| !line.font.bold)
        };
        mate[*index] = right
            .filter(|(_, mate)| one_line && !left && plain(*mate))
            .map(|(x, _)| x);
    }
    let mut column: Vec<&(f64, f64, f64, usize)> = places.iter().collect();
    column.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut result = vec![false; blocks.len()];
    for (at, (_, x0, x1, index)) in column.iter().enumerate() {
        let Some(own) = mate[*index] else {
            continue;
        };
        let edge = SAME_EDGE * size_of(*index);
        let below = column[at + 1..(at + 1 + ROW_NEIGHBORS).min(column.len())]
            .iter()
            .find(|other| other.1 < *x1 && other.2 > *x0);
        if let Some(below) = below
            && (below.1 - x0).abs() <= edge
            && mate[below.3].is_some_and(|next| (next - own).abs() <= edge)
        {
            result[*index] = true;
            result[below.3] = true;
        }
    }
    result
}

fn set_apart(mates: &[(f64, f64)], x0: f64, x1: f64) -> bool {
    let nearest = mates
        .iter()
        .map(|(mate0, mate1)| (mate0 - x1).max(x0 - mate1))
        .fold(f64::MAX, f64::min);
    let widest = mates
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].1)
        .fold(0.0, f64::max);
    widest > 0.0 && nearest > SET_APART * widest
}

fn is_caption(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let Some(label) = words.next() else {
        return false;
    };
    let label = label.trim_end_matches(['.', ':']).to_lowercase();
    CAPTION_LABELS.contains(&label.as_str())
        && words
            .next()
            .is_some_and(|next| next.starts_with(|char: char| char.is_ascii_digit()))
}

fn one_sentence(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let inner_end = |word: &&str| {
        sentence::ends_sentence(word)
            && word.chars().filter(|char| char.is_alphabetic()).count() >= 2
    };
    words.len() <= MAX_SENTENCE_WORDS
        && !words[..words.len().saturating_sub(1)].iter().any(inner_end)
        && !sentence::stops_inside_unspaced(text)
        && !is_unspaced_script(text)
        && !sentence::ends_ideographic(text)
}

fn has_hardly_any_letters(text: &str) -> bool {
    let letters = text.chars().filter(|char| char.is_alphabetic()).count();
    let mut pairs = text.chars().zip(text.chars().skip(1));
    letters < MIN_LETTERS && !pairs.any(|(a, b)| is_syllable(a) && is_syllable(b))
}

fn is_syllable(char: char) -> bool {
    matches!(
        char,
        '\u{AC00}'..='\u{D7A3}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
    )
}

fn is_unspaced_script(text: &str) -> bool {
    !text.contains(char::is_whitespace) && text.chars().any(|char| char as u32 >= 0x2e80)
}

fn bold_throughout(block: &TextBlock) -> bool {
    block.lines.iter().all(|line| {
        line.runs.iter().all(|run| {
            run.style.bold
                || run.style.script != Script::Normal
                || line
                    .text
                    .get(run.range.clone())
                    .is_none_or(|text| text.chars().all(|char| !char.is_alphanumeric()))
        })
    })
}

fn is_stacked(blocks: &[Block], index: usize, size: f64) -> bool {
    let Some(block) = blocks[index].as_text() else {
        return false;
    };
    let bold = block.lines.iter().all(|line| line.font.bold);
    let near = |other: Option<&Block>| {
        other.and_then(upright_text).is_some_and(|other| {
            let gap = (other.rect.y0.max(block.rect.y0)) - (other.rect.y1.min(block.rect.y1));
            block_size(other) == size
                && other.lines.iter().all(|line| line.font.bold) == bold
                && other.rect.horizontal_overlap(&block.rect) > 0.0
                && gap <= STACK_GAP * size
        })
    };
    near(index.checked_sub(1).and_then(|before| blocks.get(before))) || near(blocks.get(index + 1))
}

fn numbering_depth(text: &str) -> usize {
    let Some(token) = text.split_whitespace().next() else {
        return 1;
    };
    let token = token.trim_end_matches('.');
    let mut parts = token.split('.');
    let first = parts.next().unwrap_or("");
    let lead = first.chars().all(|char| char.is_ascii_digit())
        || (first.chars().count() == 1
            && first.starts_with(|char: char| char.is_ascii_uppercase()));
    let rest: Vec<&str> = parts.collect();
    let numbered = !first.is_empty()
        && lead
        && rest
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|char| char.is_ascii_digit()));
    match numbered {
        true => 1 + rest.len(),
        false => 1,
    }
}

fn is_section_number(text: &str) -> bool {
    let token = text.trim_end_matches('.');
    let arabic = !token.is_empty()
        && token
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|char| char.is_ascii_digit()));
    let roman = text.ends_with('.')
        && !token.is_empty()
        && token.chars().all(|char| "IVXLC".contains(char));
    text.chars().count() <= MAX_NUMBER_CHARS && (arabic || roman)
}

fn joined(blocks: &[Block], body: f64) -> Cow<'_, [Block]> {
    work::add(blocks.len());
    let mut result: Option<Vec<Block>> = None;
    let mut at = 0;
    while at < blocks.len() {
        let pair = blocks
            .get(at + 1)
            .and_then(|next| joined_pair(&blocks[at], next))
            .map(Block::Text)
            .filter(|joined| shape_at(std::slice::from_ref(joined), &[false], 0, body).is_some());
        match pair {
            Some(joined) => {
                result
                    .get_or_insert_with(|| blocks[..at].to_vec())
                    .push(joined);
                at += 2;
            }
            None => {
                if let Some(result) = result.as_mut() {
                    result.push(blocks[at].clone());
                }
                at += 1;
            }
        }
    }
    result.map_or(Cow::Borrowed(blocks), Cow::Owned)
}

fn joined_pair(number: &Block, title: &Block) -> Option<TextBlock> {
    let (number, title) = (number.as_text()?, title.as_text()?);
    if number.code || title.code {
        return None;
    }
    let [only] = number.lines.as_slice() else {
        return None;
    };
    let first = title.lines.first()?;
    let size = only.size.max(first.size);
    let gap = first.rect.x0 - only.rect.x1;
    let beside = (only.baseline - first.baseline).abs() <= SAME_BASELINE * size
        && (-SAME_BASELINE * size..=NUMBER_GAP * size).contains(&gap);
    let rise = first.rect.y0.max(only.rect.y0) - first.rect.y1.min(only.rect.y1);
    let centre = |rect: Rect| (rect.x0 + rect.x1) / 2.0;
    let above = first.baseline < only.baseline - SAME_BASELINE * size
        && rise <= STACK_GAP * size
        && ((first.rect.x0 - only.rect.x0).abs() <= SAME_EDGE * size
            || (centre(first.rect) - centre(only.rect)).abs() <= SAME_EDGE * size);
    if !is_section_number(&only.text) || !(beside || above) {
        return None;
    }
    let mut lines = number.lines.clone();
    lines.extend(title.lines.iter().cloned());
    Some(TextBlock {
        lines,
        rect: number.rect.union(title.rect),
        tilted: number.tilted,
        direction: number.direction,
        mirrored: number.mirrored,
        figure: number.figure,
        code: false,
        vertical: number.vertical,
        entry: None,
        right_margin: title.right_margin,
        captions: false,
    })
}

#[cfg(test)]
#[path = "heading.test.rs"]
mod tests;
