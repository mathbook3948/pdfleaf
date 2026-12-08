use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::layout::Block;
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
const SPARSE_KEPT_WEIGHT: usize = 4 << 20;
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
        for line in blocks.iter().flat_map(Block::lines) {
            mass.add(line.size, line.text.chars().count());
        }
        mass
    }

    fn add(&mut self, size: f64, glyphs: usize) {
        if size.is_finite() {
            *self.by_size.entry((size * 2.0).round() as i64).or_default() += glyphs;
        }
    }

    fn merge(&mut self, other: &Mass) {
        for (size, glyphs) in &other.by_size {
            *self.by_size.entry(*size).or_default() += glyphs;
        }
    }

    fn glyphs(&self) -> usize {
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

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Larger(f64),
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    style: Style,
    depth: usize,
}

#[derive(Debug, Default)]
struct Evidence {
    seen: BTreeSet<(i64, usize)>,
    larger: Vec<(f64, usize)>,
    bold_depths: BTreeSet<usize>,
}

impl Evidence {
    fn record(&mut self, blocks: &[Block], body: f64) {
        let in_row = in_row(blocks);
        for index in 0..blocks.len() {
            let Some(shape) = shape_at(blocks, &in_row, index, body) else {
                continue;
            };
            match shape.style {
                Style::Larger(size) => {
                    if self.seen.insert(((size * 2.0) as i64, shape.depth)) {
                        self.larger.push((size, shape.depth));
                    }
                }
                Style::Bold => {
                    self.bold_depths.insert(shape.depth);
                }
            }
        }
    }
}

/// What the pages of a document say about their headings, collected one page at a time so that
/// no page has to stay in memory once it has been added, except the few that have too little
/// text to tell their body size, and only while those take little room.
#[derive(Debug)]
pub(crate) struct Survey {
    own: Vec<Option<f64>>,
    all: Mass,
    sparse: Vec<(usize, Option<Vec<Block>>)>,
    sparse_weight: usize,
    evidence: Evidence,
}

impl Survey {
    /// A survey of a document of `pages` pages.
    pub(crate) fn new(pages: usize) -> Survey {
        Survey {
            own: vec![None; pages],
            all: Mass::default(),
            sparse: Vec::new(),
            sparse_weight: 0,
            evidence: Evidence::default(),
        }
    }

    /// Adds the page at index `page` of the document and joins section numbers to their titles
    /// in `blocks`. A page with too little text to tell its body size waits for `finish`.
    pub(crate) fn add(&mut self, page: usize, blocks: &mut Vec<Block>) {
        let mass = Mass::of(blocks);
        self.all.merge(&mass);
        let glyphs = mass.glyphs();
        if glyphs >= MIN_PAGE_GLYPHS {
            let body = mass.body();
            if let Some(own) = self.own.get_mut(page) {
                *own = Some(body);
            }
            join_section_numbers(blocks, body);
            self.evidence.record(blocks, body);
        } else if glyphs > 0 {
            let weight: usize = blocks.iter().map(Block::weight).sum();
            let kept = (self.sparse_weight + weight <= SPARSE_KEPT_WEIGHT).then(|| {
                self.sparse_weight += weight;
                blocks.clone()
            });
            self.sparse.push((page, kept));
        }
    }

    /// Ranks the heading styles of all pages together. `reread` gives the blocks of a page that
    /// was too sparse to have a body size of its own, as `add` saw them, for a page that `add`
    /// did not keep.
    pub(crate) fn finish(
        mut self,
        mut reread: impl FnMut(usize) -> Option<Vec<Block>>,
    ) -> HeadingModel {
        let document_body = document_body(&self.own, &self.all);
        let bodies: Vec<f64> = self
            .own
            .iter()
            .map(|own| own.unwrap_or(document_body))
            .collect();
        for (page, kept) in std::mem::take(&mut self.sparse) {
            if let Some(mut blocks) = kept.or_else(|| reread(page)) {
                join_section_numbers(&mut blocks, document_body);
                self.evidence.record(&blocks, document_body);
            }
        }
        let Evidence {
            larger,
            bold_depths,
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
}

impl HeadingModel {
    /// Joins the section numbers of the page at index `page` to their titles. Joining blocks
    /// that are already joined changes nothing.
    pub(crate) fn join(&self, page: usize, blocks: &mut Vec<Block>) {
        let body = self.bodies.get(page).copied().unwrap_or(0.0);
        join_section_numbers(blocks, body);
    }

    /// The heading level of each block of the page at index `page`, or none for a block that is
    /// not a heading.
    pub(crate) fn levels(&self, page: usize, blocks: &[Block]) -> Vec<Option<usize>> {
        let body = self.bodies.get(page).copied().unwrap_or(0.0);
        work::add(blocks.len());
        let in_row = in_row(blocks);
        (0..blocks.len())
            .map(|index| {
                let shape = shape_at(blocks, &in_row, index, body)?;
                let class = match shape.style {
                    Style::Larger(size) => class_of(&self.sizes, size),
                    Style::Bold => self.sizes.len(),
                };
                self.levels.get(&(class, shape.depth)).copied()
            })
            .collect()
    }
}

fn document_body(own: &[Option<f64>], all: &Mass) -> f64 {
    let mut votes: BTreeMap<i64, usize> = BTreeMap::new();
    for body in own.iter().flatten() {
        *votes.entry((body * 2.0).round() as i64).or_default() += 1;
    }
    match votes
        .iter()
        .max_by_key(|(size, votes)| (**votes, std::cmp::Reverse(**size)))
    {
        Some((size, _)) => *size as f64 / 2.0,
        None => all.body(),
    }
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

fn shape_at(blocks: &[Block], in_row: &[bool], index: usize, body: f64) -> Option<Shape> {
    let block = blocks.get(index)?.as_text()?;
    if body <= 0.0 || block.lines.is_empty() || block.lines.len() > MAX_HEADING_LINES {
        return None;
    }
    let text = text_of(block);
    let chars = text.chars().count();
    if chars > MAX_HEADING_CHARS
        || text.chars().filter(|char| char.is_alphabetic()).count() < MIN_LETTERS
        || is_caption(&text)
        || Marker::parse(&text).is_some_and(|marker| marker.kind() == Kind::Bullet)
    {
        return None;
    }
    let size = block_size(block);
    let ends_a_statement = sentence::ends_statement(&text);
    let depth = numbering_depth(&text);
    if size / body >= HEADING_RATIO {
        let short_sentence = size / body >= STRONG_RATIO && one_sentence(&text);
        if (ends_a_statement && !short_sentence) || is_stacked(blocks, index, size) {
            return None;
        }
        return Some(Shape {
            style: Style::Larger(size),
            depth,
        });
    }
    let bold = block.lines.iter().all(|line| line.font.bold) && bold_throughout(block);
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
    })
}

fn in_row(blocks: &[Block]) -> Vec<bool> {
    work::add(blocks.len());
    let mut places: Vec<(f64, f64, f64, usize)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let line = block.as_text()?.lines.first()?;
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
        other.and_then(Block::as_text).is_some_and(|other| {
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

fn join_section_numbers(blocks: &mut Vec<Block>, body: f64) {
    work::add(blocks.len());
    let old = std::mem::take(blocks);
    let mut rest = old.into_iter().peekable();
    while let Some(block) = rest.next() {
        let joined = rest
            .peek()
            .and_then(|next| joined_pair(&block, next))
            .map(Block::Text)
            .filter(|joined| shape_at(std::slice::from_ref(joined), &[false], 0, body).is_some());
        match joined {
            Some(joined) => {
                rest.next();
                blocks.push(joined);
            }
            None => blocks.push(block),
        }
    }
}

fn joined_pair(number: &Block, title: &Block) -> Option<TextBlock> {
    let (number, title) = (number.as_text()?, title.as_text()?);
    let [only] = number.lines.as_slice() else {
        return None;
    };
    let first = title.lines.first()?;
    let size = only.size.max(first.size);
    let gap = first.rect.x0 - only.rect.x1;
    let aligned = (only.baseline - first.baseline).abs() <= SAME_BASELINE * size
        && (-SAME_BASELINE * size..=NUMBER_GAP * size).contains(&gap);
    if !is_section_number(&only.text) || !aligned {
        return None;
    }
    let mut lines = number.lines.clone();
    lines.extend(title.lines.iter().cloned());
    Some(TextBlock {
        lines,
        rect: number.rect.union(title.rect),
    })
}

#[cfg(test)]
#[path = "heading.test.rs"]
mod tests;
