use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::HashSet;

use crate::layout::Block;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Script;
use crate::layout::TextBlock;
use crate::layout::join_inline;
use crate::markdown::body_size;
use crate::work;

const MAX_MARK_DIGITS: usize = 3;
const SYMBOLS: [char; 4] = ['*', '\u{2020}', '\u{2021}', '\u{00A7}'];
const LOWER_PART: f64 = 0.5;
const SMALLER_THAN_BODY: f64 = 0.93;
const MAX_GAP: f64 = 1.0;
const MAX_CANDIDATES_TRIED: usize = 256;
const PLAIN_WORD_LETTERS: usize = 2;
const CJK_START: char = '\u{2E80}';
const CLOSERS: &str = ".,;:!?\"'\u{201D}\u{2019}\u{3002}\u{3001}\u{FF0C}\u{FF0E}\u{FF1B}\u{FF1A}\u{FF01}\u{FF1F}\u{FF09}\u{300D}\u{300F}\u{3011}";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Mark {
    Number(String),
    Symbol(char),
}

impl Mark {
    fn parse(text: &str) -> Option<Mark> {
        let mut chars = text.chars();
        let first = chars.next()?;
        if chars.next().is_none() && SYMBOLS.contains(&first) {
            return Some(Mark::Symbol(first));
        }
        let digits = text.trim_start_matches('0');
        let counted = text.len() <= MAX_MARK_DIGITS && !digits.is_empty();
        (counted && text.chars().all(|char| char.is_ascii_digit()))
            .then(|| Mark::Number(digits.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Position {
    block: usize,
    line: usize,
    run: usize,
}

#[derive(Debug)]
struct Cite {
    at: Position,
    mark: Mark,
    score: u8,
}

#[derive(Debug)]
struct Note {
    cite: Position,
    blocks: Vec<usize>,
    text: Inline,
}

/// The blocks of a page with its footnotes taken out, and what they became.
///
/// A matched reference carries `Script::Note` with its label, and each definition holds the
/// label and the text of one footnote body.
#[derive(Debug)]
pub(crate) struct Resolved<'a> {
    pub(crate) blocks: Cow<'a, [Block]>,
    pub(crate) definitions: Vec<(usize, Inline)>,
}

/// The footnotes of a page, labeled from `first_label` in the order their references read.
pub(crate) fn resolve<'a>(blocks: &'a [Block], page: Rect, first_label: usize) -> Resolved<'a> {
    let notes = find(blocks, page);
    if notes.is_empty() {
        return Resolved {
            blocks: Cow::Borrowed(blocks),
            definitions: Vec::new(),
        };
    }
    let removed: HashSet<usize> = notes
        .iter()
        .flat_map(|note| note.blocks.iter().copied())
        .collect();
    let mut kept: Vec<Block> = Vec::with_capacity(blocks.len());
    let mut moved = vec![None; blocks.len()];
    for (index, block) in blocks.iter().enumerate() {
        if !removed.contains(&index) {
            moved[index] = Some(kept.len());
            kept.push(block.clone());
        }
    }
    work::add(blocks.len() + notes.len());
    let mut definitions = Vec::with_capacity(notes.len());
    for (offset, note) in notes.into_iter().enumerate() {
        let label = first_label + offset;
        let Some(at) = moved[note.cite.block] else {
            continue;
        };
        if let Block::Text(block) = &mut kept[at]
            && let Some(run) = block
                .lines
                .get_mut(note.cite.line)
                .and_then(|line| line.runs.get_mut(note.cite.run))
        {
            run.style.script = Script::Note(label);
        }
        definitions.push((label, note.text));
    }
    Resolved {
        blocks: Cow::Owned(kept),
        definitions,
    }
}

/// The indices of the blocks of a page that hold footnote bodies.
pub(crate) fn body_blocks(blocks: &[Block], page: Rect) -> HashSet<usize> {
    find(blocks, page)
        .into_iter()
        .flat_map(|note| note.blocks)
        .collect()
}

fn find(blocks: &[Block], page: Rect) -> Vec<Note> {
    work::add(blocks.len());
    let body = body_size(blocks);
    if body <= 0.0 {
        return Vec::new();
    }
    let limit = page.y0 + LOWER_PART * (page.y1 - page.y0);
    let small = |block: &TextBlock| {
        let size = crate::layout::median(block.lines.iter().map(|line| line.size));
        block.is_structural() && block.rect.y1 <= limit && size <= SMALLER_THAN_BODY * body
    };
    let starts: HashSet<usize> = blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| Some((index, block.as_text()?)))
        .filter(|(_, block)| small(block) && block.lines.first().and_then(mark_of).is_some())
        .map(|(index, _)| index)
        .collect();
    if starts.is_empty() {
        return Vec::new();
    }
    let cites = cites(blocks, &starts);
    let mut remaining = remaining(&cites);
    let mut below: Vec<(f64, usize)> = blocks
        .iter()
        .enumerate()
        .filter(|(index, _)| !starts.contains(index))
        .filter_map(|(index, block)| Some((index, block.as_text()?)))
        .filter(|(_, block)| small(block))
        .map(|(index, block)| (block.rect.y1, index))
        .collect();
    below.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    work::add(below.len());
    let mut used: HashSet<usize> = HashSet::new();
    let mut all: Vec<Segment> = Vec::new();
    let mut ordered: Vec<usize> = starts.iter().copied().collect();
    ordered.sort_unstable();
    for index in ordered {
        let Some(block) = blocks[index].as_text() else {
            continue;
        };
        let mut segments = segments(block, &mut remaining);
        let Some(last) = segments.last_mut() else {
            continue;
        };
        used.insert(index);
        last.blocks.push(index);
        let mut tail = index;
        while let Some(next) = continuation(blocks, tail, &below, &used) {
            used.insert(next);
            if let Some(text) = blocks[next].as_text() {
                last.lines.extend(text.lines.iter().cloned());
            }
            last.blocks.push(next);
            tail = next;
        }
        all.extend(segments);
    }
    let chosen = choose(&cites, &all);
    let mut notes: Vec<(usize, Note)> = all
        .into_iter()
        .zip(chosen)
        .map(|(segment, cite)| {
            (
                cite,
                Note {
                    cite: cites[cite].at,
                    blocks: segment.blocks,
                    text: join_inline(&segment.lines),
                },
            )
        })
        .collect();
    notes.sort_by_key(|(cite, _)| *cite);
    notes.into_iter().map(|(_, note)| note).collect()
}

struct Segment {
    mark: Mark,
    blocks: Vec<usize>,
    lines: Vec<Line>,
}

fn remaining(cites: &[Cite]) -> HashMap<Mark, usize> {
    let mut remaining: HashMap<Mark, usize> = HashMap::new();
    for cite in cites {
        *remaining.entry(cite.mark.clone()).or_default() += 1;
    }
    work::add(cites.len());
    remaining
}

fn segments(block: &TextBlock, remaining: &mut HashMap<Mark, usize>) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for line in &block.lines {
        work::add(1);
        let starting = mark_of(line).and_then(|(mark, end)| {
            let left = remaining.get_mut(&mark).filter(|left| **left > 0)?;
            *left -= 1;
            Some((mark, end))
        });
        match (starting, segments.last_mut()) {
            (Some((mark, end)), _) => {
                segments.push(Segment {
                    mark,
                    blocks: Vec::new(),
                    lines: vec![rest_of(line, end)],
                });
            }
            (None, Some(open)) => open.lines.push(line.clone()),
            (None, None) => return Vec::new(),
        }
    }
    segments
}

fn order_key(mark: &Mark) -> (u8, usize, &str) {
    match mark {
        Mark::Number(digits) => (0, digits.len(), digits),
        Mark::Symbol(_) => (1, 0, ""),
    }
}

fn choose(cites: &[Cite], segments: &[Segment]) -> Vec<usize> {
    let mut candidates: HashMap<&Mark, (Vec<usize>, usize)> = HashMap::new();
    for (at, cite) in cites.iter().enumerate() {
        candidates.entry(&cite.mark).or_default().0.push(at);
    }
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by(|a, b| order_key(&segments[*a].mark).cmp(&order_key(&segments[*b].mark)));
    work::add(order.len());
    let mut taken = vec![false; cites.len()];
    let mut chosen = vec![0; segments.len()];
    let mut bound: Option<usize> = None;
    let mut group: Option<usize> = None;
    let mut group_last: Option<usize> = None;
    for at in order {
        let mark = &segments[at].mark;
        let key = order_key(mark);
        if group.is_none_or(|previous| order_key(&segments[previous].mark) != key) {
            bound = group_last.or(bound);
            group_last = None;
            group = Some(at);
        }
        let (list, head) = candidates.get_mut(mark).expect("every mark has a cite");
        while taken[list[*head]] {
            *head += 1;
        }
        let after = bound
            .map_or(0, |bound| list.partition_point(|cite| *cite <= bound))
            .max(*head);
        let found =
            best(cites, &list[after..], &taken).or_else(|| best(cites, &list[*head..], &taken));
        let cite = found.unwrap_or(list[*head]);
        taken[cite] = true;
        chosen[at] = cite;
        group_last = group_last.max(Some(cite));
    }
    chosen
}

fn best(cites: &[Cite], list: &[usize], taken: &[bool]) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut tried = 0;
    for cite in list {
        tried += 1;
        if tried > MAX_CANDIDATES_TRIED {
            break;
        }
        if !taken[*cite] && best.is_none_or(|held| cites[*cite].score > cites[held].score) {
            best = Some(*cite);
        }
    }
    work::add(tried);
    best
}

fn score(before: &str) -> u8 {
    let Some(last) = before.chars().next_back() else {
        return 0;
    };
    if CLOSERS.contains(last) {
        return 2;
    }
    if last.is_alphabetic() {
        let letters = before
            .chars()
            .rev()
            .take(PLAIN_WORD_LETTERS)
            .take_while(|char| char.is_alphabetic())
            .count();
        let word = letters >= PLAIN_WORD_LETTERS || last >= CJK_START;
        return if word { 2 } else { 0 };
    }
    if last.is_numeric() { 0 } else { 1 }
}

fn rest_of(line: &Line, end: usize) -> Line {
    let inline = Inline {
        text: line.text.clone(),
        runs: line.runs.clone(),
    };
    let tail = inline.slice_from(end);
    let skip = tail.text.len() - tail.text.trim_start().len();
    let tail = tail.slice_from(skip);
    Line {
        text: tail.text,
        runs: tail.runs,
        mono: None,
        ..line.clone()
    }
}

fn continuation(
    blocks: &[Block],
    tail: usize,
    below: &[(f64, usize)],
    used: &HashSet<usize>,
) -> Option<usize> {
    let above = blocks[tail].as_text()?;
    let size = above.lines.last()?.size.max(1.0);
    let end = below.partition_point(|(y1, _)| *y1 <= above.rect.y0);
    let mut tried = 0;
    for (y1, index) in below[..end].iter().rev() {
        tried += 1;
        if tried > MAX_CANDIDATES_TRIED {
            break;
        }
        let gap = above.rect.y0 - y1;
        if gap > MAX_GAP * size {
            break;
        }
        let Some(block) = blocks[*index].as_text() else {
            continue;
        };
        if gap >= 0.0 && !used.contains(index) && above.rect.horizontal_overlap(&block.rect) > 0.0 {
            work::add(tried);
            return Some(*index);
        }
    }
    work::add(tried);
    None
}

fn mark_of(line: &Line) -> Option<(Mark, usize)> {
    let first = line.runs.first()?;
    let text = &line.text[first.range.clone()];
    let rest = &line.text[first.range.end..];
    if first.style.script == Script::Superscript {
        let mark = Mark::parse(text.trim())?;
        return (!rest.trim().is_empty()).then_some((mark, first.range.end));
    }
    let token_end = line
        .text
        .find(char::is_whitespace)
        .unwrap_or(line.text.len());
    let token = &line.text[..token_end];
    if let Some(mark) = Mark::parse(token)
        && matches!(mark, Mark::Number(_))
        && !line.text[token_end..].trim().is_empty()
    {
        return Some((mark, token_end));
    }
    let symbol = line
        .text
        .chars()
        .next()
        .filter(|char| SYMBOLS.contains(char))?;
    let end = symbol.len_utf8();
    (!line.text[end..].trim().is_empty()).then_some((Mark::Symbol(symbol), end))
}

fn cites(blocks: &[Block], skipped: &HashSet<usize>) -> Vec<Cite> {
    let mut found = Vec::new();
    for (block_at, block) in blocks.iter().enumerate() {
        let Some(block) = block.as_text().filter(|_| !skipped.contains(&block_at)) else {
            continue;
        };
        for (line_at, line) in block.lines.iter().enumerate() {
            work::add(line.runs.len());
            for (run_at, run) in line.runs.iter().enumerate() {
                let after_text = line.text[..run.range.start]
                    .chars()
                    .next_back()
                    .is_some_and(|char| !char.is_whitespace());
                if run.style.script != Script::Superscript || !after_text {
                    continue;
                }
                if let Some(mark) = Mark::parse(line.text[run.range.clone()].trim()) {
                    found.push(Cite {
                        at: Position {
                            block: block_at,
                            line: line_at,
                            run: run_at,
                        },
                        mark,
                        score: score(&line.text[..run.range.start]),
                    });
                }
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "footnote.test.rs"]
mod tests;
