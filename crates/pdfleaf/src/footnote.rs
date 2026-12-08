use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;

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
        block.rect.y1 <= limit && size <= SMALLER_THAN_BODY * body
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
    let mut waiting = waiting(&cites);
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
    let mut notes: Vec<(usize, Note)> = Vec::new();
    let mut ordered: Vec<usize> = starts.iter().copied().collect();
    ordered.sort_unstable();
    for index in ordered {
        let Some(block) = blocks[index].as_text() else {
            continue;
        };
        let mut segments = segments(block, &mut waiting);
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
        for segment in segments {
            notes.push((
                segment.cite,
                Note {
                    cite: cites[segment.cite].at,
                    blocks: segment.blocks,
                    text: join_inline(&segment.lines),
                },
            ));
        }
    }
    notes.sort_by_key(|(cite, _)| *cite);
    notes.into_iter().map(|(_, note)| note).collect()
}

struct Segment {
    cite: usize,
    blocks: Vec<usize>,
    lines: Vec<Line>,
}

fn waiting(cites: &[Cite]) -> HashMap<Mark, VecDeque<usize>> {
    let mut waiting: HashMap<Mark, VecDeque<usize>> = HashMap::new();
    for (at, cite) in cites.iter().enumerate() {
        waiting.entry(cite.mark.clone()).or_default().push_back(at);
    }
    work::add(cites.len());
    waiting
}

fn segments(block: &TextBlock, waiting: &mut HashMap<Mark, VecDeque<usize>>) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for line in &block.lines {
        work::add(1);
        let starting = mark_of(line).and_then(|(mark, end)| {
            let found = waiting.get_mut(&mark)?.pop_front()?;
            Some((found, end))
        });
        match (starting, segments.last_mut()) {
            (Some((found, end)), _) => {
                segments.push(Segment {
                    cite: found,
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
