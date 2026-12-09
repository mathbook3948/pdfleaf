//! Line breaking rules for East Asian text, as the hand listed sets of characters below.
//!
//! The sets follow the line breaking classes of Unicode Standard Annex 14 for Unicode 16.0. A
//! character of class CL, CP, NS, EX, IS, or IN cannot start a line, and one of class OP cannot
//! end it. The curly quotation marks, which the Annex puts in class QU, are listed with them
//! because East Asian typesetting treats them as brackets.

const MAX_PULLED: usize = 4;

fn starts_no_line(char: char) -> bool {
    matches!(char,
        ')' | ']' | '}' | ',' | '.' | ':' | ';' | '!' | '?' | '\u{2019}' | '\u{201d}' | '\u{2025}' | '\u{2026}'
        | '\u{203c}' | '\u{2047}'..='\u{2049}'
        | '\u{3001}' | '\u{3002}' | '\u{3005}' | '\u{3009}' | '\u{300b}' | '\u{300d}' | '\u{300f}'
        | '\u{3011}' | '\u{3015}' | '\u{3017}' | '\u{3019}' | '\u{301b}' | '\u{301c}' | '\u{301e}' | '\u{301f}'
        | '\u{303b}' | '\u{3041}' | '\u{3043}' | '\u{3045}' | '\u{3047}' | '\u{3049}' | '\u{3063}' | '\u{3083}'
        | '\u{3085}' | '\u{3087}' | '\u{308e}' | '\u{3095}' | '\u{3096}' | '\u{309b}'..='\u{309e}' | '\u{30a1}' | '\u{30a3}'
        | '\u{30a5}' | '\u{30a7}' | '\u{30a9}' | '\u{30c3}' | '\u{30e3}' | '\u{30e5}' | '\u{30e7}'
        | '\u{30ee}' | '\u{30f5}' | '\u{30f6}' | '\u{30fb}'..='\u{30fe}' | '\u{31f0}'..='\u{31ff}'
        | '\u{fe10}'..='\u{fe16}' | '\u{fe18}' | '\u{fe19}' | '\u{fe36}' | '\u{fe38}' | '\u{fe3a}'
        | '\u{fe3c}' | '\u{fe3e}' | '\u{fe40}' | '\u{fe42}' | '\u{fe44}' | '\u{fe48}'
        | '\u{ff01}' | '\u{ff09}' | '\u{ff0c}' | '\u{ff0e}' | '\u{ff1a}' | '\u{ff1b}' | '\u{ff1f}'
        | '\u{ff3d}' | '\u{ff5d}' | '\u{ff60}' | '\u{ff61}' | '\u{ff63}' | '\u{ff64}'
        | '\u{ff67}'..='\u{ff70}')
}

fn ends_no_line(char: char) -> bool {
    matches!(
        char,
        '(' | '['
            | '{'
            | '\u{2018}'
            | '\u{201c}'
            | '\u{3008}'
            | '\u{300a}'
            | '\u{300c}'
            | '\u{300e}'
            | '\u{3010}'
            | '\u{3014}'
            | '\u{3016}'
            | '\u{3018}'
            | '\u{301a}'
            | '\u{301d}'
            | '\u{fe17}'
            | '\u{fe35}'
            | '\u{fe37}'
            | '\u{fe39}'
            | '\u{fe3b}'
            | '\u{fe3d}'
            | '\u{fe3f}'
            | '\u{fe41}'
            | '\u{fe43}'
            | '\u{fe47}'
            | '\u{ff08}'
            | '\u{ff3b}'
            | '\u{ff5b}'
            | '\u{ff5f}'
            | '\u{ff62}'
    )
}

/// How many characters at the start of `text` a line could not have taken from it even with the
/// room, because line breaking rules for East Asian text forbid the break after them.
///
/// A line may not end with an opening bracket or quotation mark and the next may not start with
/// a closing one or with a mark such as `、`, `。`, or a small kana, so a break that would do
/// either moves the character before it to the next line. The count is the characters before the
/// first break the rules allow, at most four, so a run of marks does not cost more than that.
pub(super) fn pulled(text: &str) -> usize {
    let mut chars = text.chars();
    let mut taken = 0;
    let mut current = chars.next();
    while let Some(char) = current {
        let next = chars.next();
        taken += 1;
        if taken >= MAX_PULLED || !ends_no_line(char) && !next.is_some_and(starts_no_line) {
            break;
        }
        current = next;
    }
    taken.saturating_sub(1)
}

#[cfg(test)]
#[path = "kinsoku.test.rs"]
mod tests;
