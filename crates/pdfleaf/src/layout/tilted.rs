use std::collections::HashMap;

use crate::text::Direction;
use crate::text::TextChar;
use crate::text::Tilt;

const ANGLE_GRAIN: f64 = 1.0e9;

/// Settles which glyphs on a tilted baseline are text.
///
/// Glyphs whose baselines agree to within the rounding of the numbers that placed them share one
/// direction, which is the first of them, and a glyph whose direction no other glyph shares is
/// left out. Two glyphs that run the same way are evidence of a line, and a scatter of glyphs
/// that each turn their own way, as text along a curve does, has none.
pub(crate) fn settle(chars: &mut Vec<TextChar>) {
    if !chars.iter().any(|char| char.direction.is_tilted()) {
        return;
    }
    let mut seen: HashMap<i64, (Tilt, usize)> = HashMap::new();
    for char in chars.iter() {
        if let Direction::Tilted(tilt) = char.direction {
            seen.entry(grain(tilt))
                .and_modify(|(_, count)| *count += 1)
                .or_insert((tilt, 1));
        }
    }
    chars.retain_mut(|char| {
        let Direction::Tilted(tilt) = char.direction else {
            return true;
        };
        match seen.get(&grain(tilt)) {
            Some((first, count)) if *count >= 2 => {
                char.direction = Direction::Tilted(*first);
                true
            }
            _ => false,
        }
    });
}

fn grain(tilt: Tilt) -> i64 {
    (tilt.radians() * ANGLE_GRAIN).round() as i64
}

/// Puts the glyph in the frame where its direction reads left to right.
pub(crate) fn upright(char: &mut TextChar) {
    let direction = char.direction;
    let flip = |(x, y): (f64, f64)| if char.mirrored { (x, -y) } else { (x, y) };
    (char.origin_x, char.origin_y) = flip(direction.upright(char.origin_x, char.origin_y));
    if let (Direction::Tilted(_), Some([left, low, right, high])) = (direction, char.cell) {
        char.x0 = char.origin_x + left;
        char.y0 = char.origin_y + low;
        char.x1 = char.origin_x + right;
        char.y1 = char.origin_y + high;
    } else {
        (char.x0, char.y0) = flip(direction.upright(char.x0, char.y0));
        (char.x1, char.y1) = flip(direction.upright(char.x1, char.y1));
    }
    if char.x1 < char.x0 {
        std::mem::swap(&mut char.x0, &mut char.x1);
    }
    if char.y1 < char.y0 {
        std::mem::swap(&mut char.y0, &mut char.y1);
    }
}

#[cfg(test)]
#[path = "tilted.test.rs"]
mod tests;
