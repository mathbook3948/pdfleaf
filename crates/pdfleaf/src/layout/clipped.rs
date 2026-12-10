use crate::layout::lines::glued;
use crate::layout::tilted;
use crate::text::TextChar;
use crate::work;

/// Leaves out every word whose glyphs are all clipped.
///
/// A word is a stretch of consecutive glyphs of one direction that the lines would join with no
/// space between them, which holds across the strings and the kerning of one text-showing
/// operator and across operators alike. A word the clip cuts through is kept whole, so no word
/// is cut in two, and this runs before anything measures a line, so a hidden word shapes no
/// column or block.
pub(super) fn drop_hidden(chars: &mut Vec<TextChar>) {
    if !chars.iter().any(|char| char.clipped) {
        return;
    }
    work::add(chars.len());
    let framed: Vec<TextChar> = chars
        .iter()
        .cloned()
        .map(|mut char| {
            tilted::upright(&mut char);
            char
        })
        .collect();
    let mut keep = vec![true; chars.len()];
    let mut start = 0;
    for at in 1..=framed.len() {
        let joined = at < framed.len()
            && framed[at - 1].direction == framed[at].direction
            && glued(&framed[at - 1], &framed[at]);
        if !joined {
            if framed[start..at].iter().all(|char| char.clipped) {
                keep[start..at].fill(false);
            }
            start = at;
        }
    }
    let mut keep = keep.into_iter();
    chars.retain(|_| keep.next().unwrap_or(true));
}

#[cfg(test)]
#[path = "clipped.test.rs"]
mod tests;
