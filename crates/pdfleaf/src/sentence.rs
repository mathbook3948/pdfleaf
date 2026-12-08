const CLOSERS: &str = "\"')]}\u{201d}\u{2019}\u{300d}\u{300f}\u{ff09}\u{3011}";
const SENTENCE_STOPS: &str = ".!?:;\u{2026}\u{3002}\u{ff01}\u{ff1f}\u{ff1a}\u{ff1b}";
const STATEMENT_STOPS: &str = ".,;\u{3002}\u{ff0c}\u{3001}\u{ff1b}\u{ff0e}";

/// Whether the text ends with an ideographic or fullwidth full stop, with closing quotes and
/// brackets after it ignored.
pub(crate) fn ends_ideographic(text: &str) -> bool {
    ends_with_stop(text, "\u{3002}\u{ff0e}")
}

fn ends_with_stop(text: &str, stops: &str) -> bool {
    text.trim_end_matches(|char: char| CLOSERS.contains(char))
        .ends_with(|char: char| stops.contains(char))
}

/// Whether the text ends with a stop of a sentence or a clause in Latin, Chinese, or Japanese
/// writing: a full stop, an exclamation or question mark, a colon, a semicolon, or an ellipsis,
/// with closing quotes and brackets after it ignored.
pub(crate) fn ends_sentence(text: &str) -> bool {
    ends_with_stop(text, SENTENCE_STOPS)
}

/// Whether the text ends as a statement or a clause of running text does: with a full stop, a
/// comma, or a semicolon, ASCII or fullwidth, or an ideographic stop or enumeration comma. A
/// title may end in a question mark or a colon, so those do not count.
pub(crate) fn ends_statement(text: &str) -> bool {
    ends_with_stop(text, STATEMENT_STOPS)
}

/// Whether a stop of a sentence lies before the last character of the text, in a script that
/// leaves no space after it.
pub(crate) fn stops_inside_unspaced(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next_back();
    chars.any(|char| "\u{3002}\u{ff01}\u{ff1f}".contains(char))
}

#[cfg(test)]
#[path = "sentence.test.rs"]
mod tests;
