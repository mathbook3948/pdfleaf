use crate::layout::lines::glued;
use crate::layout::tilted;
use crate::text::TextChar;
use crate::text::ink::Ink;
use crate::work;

/// Leaves out every word whose glyphs are all clipped.
///
/// A word is a stretch of consecutive glyphs of one direction that the lines would join with no
/// space between them, which holds across the strings and the kerning of one text-showing
/// operator and across operators alike. A word the clip cuts through is kept whole, so no word
/// is cut in two, and `clamp` then pulls its clipped glyphs back onto the clip edge.
///
/// `inks` holds the color of each glyph and loses the entries of the glyphs left out. This runs on
/// the glyphs of a page right after they are read, before bullets or links are placed and before
/// anything measures a line, so a hidden word anchors nothing and shapes no column or block.
pub(crate) fn drop_hidden(chars: &mut Vec<TextChar>, inks: &mut Vec<Ink>) {
    if !chars.iter().any(|char| char.clipped || char.clip.is_some()) {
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
    let mut flags = keep.iter().copied();
    chars.retain(|_| flags.next().unwrap_or(true));
    let mut flags = keep.iter().copied();
    inks.retain(|_| flags.next().unwrap_or(true));
}

/// Pulls each glyph that a clip leaves less than half of onto the clip edge.
///
/// The glyph is clamped along the way its word runs, so a word the clip cuts takes only the room
/// its visible ink takes and never runs on into the next column. A glyph that is mostly visible
/// keeps its box, as a clip that hugs the ink of each glyph would otherwise eat the spaces between
/// them, a clip tighter than the glyph boxes across the word leaves their height alone, and a
/// glyph on a tilted baseline keeps its box, which the layout rebuilds from its origin. This runs
/// after the glyphs drawn again are left out, so a clipped copy still lies over the copy it
/// repeats.
pub(super) fn clamp(chars: &mut [TextChar]) {
    for char in chars.iter_mut() {
        if let (Some([a0, b0, a1, b1]), None) = (char.clip, char.cell) {
            if char.vertical {
                (char.y0, char.y1) = pulled(char.y0, char.y1, b0, b1);
            } else {
                (char.x0, char.x1) = pulled(char.x0, char.x1, a0, a1);
            }
        }
    }
}

fn pulled(low: f64, high: f64, edge_low: f64, edge_high: f64) -> (f64, f64) {
    let visible = high.min(edge_high) - low.max(edge_low);
    if visible * 2.0 < high - low {
        (
            low.clamp(edge_low, edge_high),
            high.clamp(edge_low, edge_high),
        )
    } else {
        (low, high)
    }
}

#[cfg(test)]
#[path = "clipped.test.rs"]
mod tests;
