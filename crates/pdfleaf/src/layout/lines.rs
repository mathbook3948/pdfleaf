use std::collections::HashMap;
use std::sync::Arc;

use crate::layout::Rect;
use crate::layout::median;
use crate::text::FontStyle;
use crate::text::TextChar;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
const WORD_GAP: f64 = 0.15;
const LINE_BREAK_GAP: f64 = 1.5;
const BACKSTEP: f64 = 0.5;
const DUPLICATE_DISTANCE: f64 = 0.1;
const DUPLICATE_WINDOW: usize = 4;
const SPACE: f64 = 0.25;

/// A run of glyphs on one baseline, read left to right.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) text: String,
    pub(crate) rect: Rect,
    pub(crate) baseline: f64,
    pub(crate) size: f64,
    pub(crate) font: Arc<FontStyle>,
    pub(crate) first_word: f64,
}

impl Line {
    /// How far right this line would reach with a space and the first word of `next` set after it.
    pub(crate) fn reach_with_first_word_of(&self, next: &Line) -> f64 {
        self.rect.x1 + SPACE * self.size + next.first_word
    }
}

#[derive(Debug)]
struct Builder {
    chars: Vec<TextChar>,
}

fn continues(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    let same_baseline = (next.origin_y - last.origin_y).abs() <= SAME_BASELINE * size;
    let gap = next.x0 - last.x1;
    same_baseline && gap >= -BACKSTEP * size && gap <= LINE_BREAK_GAP * size
}

fn repeats<'a>(recent: impl Iterator<Item = &'a TextChar>, next: &TextChar) -> bool {
    recent.take(DUPLICATE_WINDOW).any(|seen| {
        seen.text == next.text
            && (seen.x0 - next.x0).abs() <= DUPLICATE_DISTANCE * next.size
            && (seen.origin_y - next.origin_y).abs() <= DUPLICATE_DISTANCE * next.size
    })
}

fn has_text(char: &TextChar) -> bool {
    char.text.chars().any(|char| !char.is_whitespace())
}

/// Counts the lines `build` would make of the glyphs pushed to it, without building them.
#[derive(Debug, Default)]
pub(crate) struct LineCount<'a> {
    recent: Vec<&'a TextChar>,
    finished: usize,
    has_text: bool,
}

impl<'a> LineCount<'a> {
    /// Follows `build` for the next glyph of the content stream.
    pub(crate) fn push(&mut self, next: &'a TextChar) {
        if repeats(self.recent.iter().rev().copied(), next) {
            return;
        }
        if self
            .recent
            .last()
            .is_some_and(|last| !continues(last, next))
        {
            self.finished += usize::from(self.has_text);
            self.has_text = false;
            self.recent.clear();
        }
        if self.recent.len() == DUPLICATE_WINDOW {
            self.recent.remove(0);
        }
        self.recent.push(next);
        self.has_text |= has_text(next);
    }

    /// The lines of the glyphs pushed so far, counting the one still open.
    pub(crate) fn lines(&self) -> usize {
        self.finished + usize::from(self.has_text)
    }
}

impl Builder {
    fn accepts(&self, next: &TextChar) -> bool {
        self.chars.last().is_none_or(|last| continues(last, next))
    }

    fn is_duplicate(&self, next: &TextChar) -> bool {
        repeats(self.chars.iter().rev(), next)
    }

    fn finish(self) -> Option<Line> {
        work::add(self.chars.len());
        let first = self.chars.first()?;
        let mut rect = rect_of(first);
        let mut text = String::new();
        let mut previous: Option<&TextChar> = None;
        let mut word_end: Option<f64> = None;
        for char in &self.chars {
            if let Some(previous) = previous {
                let gap = char.x0 - previous.x1;
                let threshold = WORD_GAP * previous.size.max(char.size);
                let spaced = text.ends_with(' ') || char.text.starts_with(' ');
                if gap > threshold && !spaced {
                    text.push(' ');
                }
            }
            if word_end.is_none() {
                let started = !text.trim().is_empty();
                let breaks = text.ends_with(' ') || char.text.starts_with(' ');
                if started && (breaks || char.text.chars().any(is_unspaced)) {
                    word_end = previous.map(|previous| previous.x1);
                } else if !started && char.text.chars().any(is_unspaced) {
                    word_end = Some(char.x1);
                }
            }
            text.push_str(&char.text);
            rect = rect.union(rect_of(char));
            previous = Some(char);
        }
        let trimmed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            return None;
        }
        let size = median(self.chars.iter().map(|char| char.size));
        let font = dominant_font(&self.chars);
        Some(Line {
            text: trimmed,
            rect,
            baseline: median(self.chars.iter().map(|char| char.origin_y)),
            size,
            font,
            first_word: word_end.unwrap_or(rect.x1) - rect.x0,
        })
    }
}

fn is_unspaced(char: char) -> bool {
    matches!(
        char,
        '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}'
    )
}

fn rect_of(char: &TextChar) -> Rect {
    Rect {
        x0: char.x0,
        y0: char.y0,
        x1: char.x1,
        y1: char.y1,
    }
}

fn dominant_font(chars: &[TextChar]) -> Arc<FontStyle> {
    let mut counts: Vec<(&Arc<FontStyle>, usize)> = Vec::new();
    let mut slots: HashMap<&FontStyle, usize> = HashMap::new();
    for char in chars {
        work::add(1);
        let weight = char.text.chars().count();
        match slots.get(&*char.font) {
            Some(slot) => counts[*slot].1 += weight,
            None => {
                slots.insert(&char.font, counts.len());
                counts.push((&char.font, weight));
            }
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(font, _)| font.clone())
        .unwrap_or_default()
}

/// Joins glyphs into lines in the order the content stream shows them, starting a new line
/// whenever a glyph leaves the baseline, steps back, or jumps far ahead.
pub(crate) fn build(chars: Vec<TextChar>) -> Vec<Line> {
    work::add(chars.len());
    let mut lines = Vec::new();
    let mut current = Builder { chars: Vec::new() };
    for char in chars {
        if current.is_duplicate(&char) {
            continue;
        }
        if !current.accepts(&char) {
            let finished = std::mem::replace(&mut current, Builder { chars: Vec::new() });
            lines.extend(finished.finish());
        }
        current.chars.push(char);
    }
    lines.extend(current.finish());
    lines
}

/// Joins lines into one text with a space between them, a word hyphenated across two lines
/// joined without the hyphen.
pub(crate) fn join_lines<'a>(lines: impl IntoIterator<Item = &'a Line>) -> String {
    let mut text = String::new();
    for line in lines {
        let next = line.text.as_str();
        let hyphenated = text.ends_with('-')
            && text
                .chars()
                .rev()
                .nth(1)
                .is_some_and(|char| char.is_alphabetic())
            && next.chars().next().is_some_and(|char| char.is_lowercase());
        if hyphenated {
            text.pop();
        } else if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(next);
    }
    text
}

#[cfg(test)]
#[path = "lines.test.rs"]
mod tests;
