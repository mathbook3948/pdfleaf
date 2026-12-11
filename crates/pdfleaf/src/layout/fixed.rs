use std::collections::HashMap;
use std::sync::Arc;

use crate::hash::Seeded;
use crate::layout::Inline;
use crate::layout::Line;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::text::TextChar;
use crate::work;

const EVEN_PITCH: f64 = 0.05;
const SAME_COLUMN: f64 = 0.1;
const MIN_STEP: f64 = 0.3;
const MAX_STEP: f64 = 2.6;

/// Whether a glyph of `width` keeps the advance `expected`, for glyphs set at `size`.
pub(crate) fn evenly(width: f64, expected: f64, size: f64) -> bool {
    (width - expected).abs() <= EVEN_PITCH * size
}

struct Pitch {
    per_size: f64,
    first: Arc<str>,
    even: bool,
    varied: bool,
}

fn inked(char: &TextChar) -> bool {
    char.text.chars().any(|piece| !piece.is_whitespace())
}

fn upright(char: &TextChar) -> bool {
    char.direction == Direction::Rightward && !char.vertical
}

/// Sets `fixed` on every upright glyph whose font is monospace and keeps one advance on all the
/// upright glyphs of the page that show ink in it, at least two different ones.
///
/// A font is judged on all its glyphs of the page, so a proportional font that claims a fixed
/// pitch, or whose name says mono, and one whose digits happen to share a width, is not fixed.
pub(crate) fn mark(chars: &mut [TextChar]) {
    work::add(chars.len());
    let mut slots: HashMap<*const FontStyle, usize, Seeded> = HashMap::with_hasher(Seeded::new());
    let mut pitches: Vec<Pitch> = Vec::new();
    let mut latest: Option<(*const FontStyle, usize)> = None;
    for char in chars
        .iter()
        .filter(|char| char.font.monospace && upright(char))
    {
        if !inked(char) || !char.size.is_finite() || char.size <= 0.0 {
            continue;
        }
        let key = Arc::as_ptr(&char.font);
        let slot = match latest {
            Some((last, slot)) if last == key => slot,
            _ => {
                let slot = *slots.entry(key).or_insert_with(|| {
                    pitches.push(Pitch {
                        per_size: (char.x1 - char.x0) / char.size,
                        first: Arc::clone(&char.text),
                        even: true,
                        varied: false,
                    });
                    pitches.len() - 1
                });
                latest = Some((key, slot));
                slot
            }
        };
        let pitch = &mut pitches[slot];
        pitch.even &= evenly(char.x1 - char.x0, pitch.per_size * char.size, char.size);
        pitch.varied |= *pitch.first != *char.text;
    }
    if pitches.iter().all(|pitch| !(pitch.even && pitch.varied)) {
        return;
    }
    for char in chars
        .iter_mut()
        .filter(|char| char.font.monospace && upright(char))
    {
        char.fixed = slots
            .get(&Arc::as_ptr(&char.font))
            .is_some_and(|&slot| pitches[slot].even && pitches[slot].varied);
    }
}

fn anchors(line: &Line) -> Vec<(f64, usize)> {
    let mut found = Vec::new();
    let mut prose = false;
    let mut words: Option<Vec<(usize, f64, f64)>> = None;
    let tail = line.runs.iter().rposition(|run| {
        !run.style.code
            && line.text[run.range.clone()]
                .chars()
                .any(char::is_alphanumeric)
    });
    for (at, run) in line.runs.iter().enumerate() {
        let text = &line.text[run.range.clone()];
        let lead = text.len() - text.trim_start().len();
        if !text.chars().any(char::is_alphanumeric) {
            continue;
        }
        if run.style.code && !text.chars().any(char::is_alphabetic) {
            continue;
        }
        if !run.style.code {
            prose = true;
            continue;
        }
        if !prose || tail.is_some_and(|tail| at < tail) {
            continue;
        }
        let spans = words.get_or_insert_with(|| line.word_spans().unwrap_or_default());
        let start = run.range.start + lead;
        if let Ok(word) = spans.binary_search_by_key(&start, |span| span.0) {
            found.push((spans[word].1, at));
        }
    }
    found
}

fn aligned(above: &[(f64, usize)], below: &[(f64, usize)], size: f64) -> (Vec<usize>, Vec<usize>) {
    let (mut up, mut down) = (Vec::new(), Vec::new());
    let (mut first, mut second) = (0, 0);
    while first < above.len() && second < below.len() {
        let gap = above[first].0 - below[second].0;
        if gap.abs() <= SAME_COLUMN * size {
            up.push(above[first].1);
            down.push(below[second].1);
            first += 1;
            second += 1;
        } else if gap < 0.0 {
            first += 1;
        } else {
            second += 1;
        }
    }
    (up, down)
}

fn cleared(line: &mut Line, at: &[usize]) {
    let mut off = vec![false; line.runs.len()];
    for &index in at {
        off[index] = true;
    }
    let mut inline = Inline::default();
    for (index, run) in line.runs.iter().enumerate() {
        let mut style = run.style.clone();
        style.code &= !off[index];
        inline.push(&line.text[run.range.clone()], &style);
    }
    line.runs = inline.runs;
}

/// Takes the code off a stretch that follows prose and ends its line when the line under or over
/// it has such a stretch starting in the same column, as the values of a form do, since a column
/// of values is data laid out and not a word of the sentence.
pub(crate) fn settle(lines: &mut [Line]) {
    if !lines
        .iter()
        .any(|line| line.runs.iter().any(|run| run.style.code))
    {
        return;
    }
    work::add(lines.len());
    let found: Vec<Vec<(f64, usize)>> = lines
        .iter()
        .map(|line| match line.runs.iter().any(|run| run.style.code) {
            true => {
                work::add(line.runs.len() + line.words.len());
                anchors(line)
            }
            false => Vec::new(),
        })
        .collect();
    let mut clears: Vec<Vec<usize>> = vec![Vec::new(); lines.len()];
    for at in 1..lines.len() {
        let (above, below) = (&lines[at - 1], &lines[at]);
        let step = above.baseline - below.baseline;
        let size = above.size.max(below.size);
        if found[at - 1].is_empty()
            || found[at].is_empty()
            || step < MIN_STEP * size
            || step > MAX_STEP * size
        {
            continue;
        }
        let (up, down) = aligned(&found[at - 1], &found[at], size);
        clears[at - 1].extend(up);
        clears[at].extend(down);
    }
    for (line, at) in lines.iter_mut().zip(&clears) {
        if !at.is_empty() {
            cleared(line, at);
        }
    }
}

#[cfg(test)]
#[path = "fixed.test.rs"]
mod tests;
