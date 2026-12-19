use std::collections::HashSet;

use crate::hash::Seeded;
use crate::layout::Line;
use crate::text::FontStyle;
use crate::work;

const WORD_SPACE: f64 = 1.0 / 6.0;

/// Marks the lines that were broken inside a word of Korean, which sets spaces between its words
/// and so never joins two lines without one by its script alone.
///
/// A producer that draws its word spaces as glyphs leaves the space it broke a line at drawn at
/// the end of that line, past the line's last word. Among the lines of one font and size, where
/// some line ends that way, a line that ends in a Hangul syllable with no such space after it was
/// broken inside a word, as a word processor that wraps Korean by syllable breaks it, so the line
/// after it carries on the word. Lines of a font and size that end in no drawn space keep every
/// break a word break, so text another producer set on the same page keeps its spaces.
pub(super) fn mark(lines: &mut [Line]) {
    work::add(lines.len());
    let mut spaced: HashSet<(&FontStyle, i64), Seeded> = HashSet::with_hasher(Seeded::new());
    for line in lines.iter().filter(|line| ends_in_space(line)) {
        spaced.insert(style_of(line));
    }
    if spaced.is_empty() {
        return;
    }
    let broken: Vec<bool> = lines
        .iter()
        .map(|line| {
            spaced.contains(&style_of(line))
                && line.text.chars().next_back().is_some_and(is_hangul)
                && !ends_in_space(line)
        })
        .collect();
    for (line, broken) in lines.iter_mut().zip(broken) {
        line.splits_word = broken;
    }
}

fn style_of(line: &Line) -> (&FontStyle, i64) {
    (&line.font, (line.size * 2.0).round() as i64)
}

fn ends_in_space(line: &Line) -> bool {
    line.words
        .last()
        .is_some_and(|word| line.rect.x1 - word.1 > WORD_SPACE * line.size)
}

/// Whether `char` is a Hangul syllable or jamo.
pub(crate) fn is_hangul(char: char) -> bool {
    matches!(char, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

#[cfg(test)]
#[path = "wrapped.test.rs"]
mod tests;
