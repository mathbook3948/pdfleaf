use crate::layout::Line;
use crate::work;

const WORD_SPACE: f64 = 1.0 / 6.0;

/// Marks the lines that were broken inside a word of Korean, which sets spaces between its words
/// and so never joins two lines without one by its script alone.
///
/// A producer that draws its word spaces as glyphs leaves the space it broke a line at drawn at
/// the end of that line, past the line's last word. On a page where some line ends that way, a
/// line that ends in a Hangul syllable with no such space after it was broken inside a word, as
/// a word processor that wraps Korean by syllable breaks it, so the line after it carries on the
/// word. A page where no line ends in a drawn space keeps every break a word break.
pub(super) fn mark(lines: &mut [Line]) {
    work::add(lines.len());
    if !lines.iter().any(ends_in_space) {
        return;
    }
    for line in lines.iter_mut() {
        line.splits_word =
            line.text.chars().next_back().is_some_and(is_hangul) && !ends_in_space(line);
    }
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
