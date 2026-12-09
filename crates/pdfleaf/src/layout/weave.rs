use std::collections::HashMap;

use crate::hash::Seeded;
use crate::layout::lines::continues;
use crate::text::TextChar;
use crate::work;

const SAME_BASELINE: f64 = 0.25;
const MAX_BASELINE_SHIFT: f64 = 4.0;
const SAME_SIZE: f64 = 0.75;
const MAX_GAP: f64 = 0.3;
const MAX_OVERLAP: f64 = 0.1;
const BAND: f64 = 4.0;
const MAX_CANDIDATES: usize = 48;

struct Group {
    items: Vec<usize>,
    x0: f64,
    x1: f64,
    baseline: f64,
    size: f64,
    first: usize,
    inked: bool,
    alive: bool,
}

impl Group {
    fn of(chars: &[TextChar], items: Vec<usize>) -> Group {
        let first = items[0];
        let start = &chars[first];
        let mut group = Group {
            x0: start.x0,
            x1: start.x1,
            baseline: start.origin_y,
            size: start.size.max(1.0),
            first,
            inked: false,
            alive: true,
            items,
        };
        for &at in &group.items {
            group.x0 = group.x0.min(chars[at].x0);
            group.x1 = group.x1.max(chars[at].x1);
            group.size = group.size.max(chars[at].size);
            group.inked |= chars[at].text.chars().any(|char| !char.is_whitespace());
        }
        group
    }

    fn near(&self, other: &Group) -> bool {
        let size = self.size.max(other.size);
        let shift = (self.baseline - other.baseline).abs();
        let reach = MAX_GAP * size;
        self.inked
            && other.inked
            && shift <= (SAME_BASELINE * size).min(MAX_BASELINE_SHIFT)
            && self.size.min(other.size) >= SAME_SIZE * size
            && other.x0 <= self.x1 + reach
            && self.x0 <= other.x1 + reach
    }

    fn band(&self) -> i64 {
        (self.baseline / BAND).floor() as i64
    }
}

fn merged(chars: &[TextChar], left: &[usize], right: &[usize]) -> Option<Vec<usize>> {
    work::add(left.len() + right.len());
    let mut items: Vec<usize> = Vec::with_capacity(left.len() + right.len());
    let (mut a, mut b) = (0, 0);
    let mut side: Option<bool> = None;
    while a < left.len() || b < right.len() {
        let from_left = match (left.get(a), right.get(b)) {
            (Some(&l), Some(&r)) => chars[l].x0 <= chars[r].x0,
            (Some(_), None) => true,
            _ => false,
        };
        let next = if from_left {
            a += 1;
            left[a - 1]
        } else {
            b += 1;
            right[b - 1]
        };
        if let Some(&last) = items.last()
            && side.is_some_and(|side| side != from_left)
        {
            let (p, q) = (&chars[last], &chars[next]);
            let size = p.size.max(q.size).max(1.0);
            let gap = q.x0 - p.x1;
            if gap < -MAX_OVERLAP * size || gap > MAX_GAP * size {
                return None;
            }
        }
        side = Some(from_left);
        items.push(next);
    }
    Some(items)
}

/// Puts the glyphs of a line that the content stream shows in pieces back in the order they
/// sit on the line.
///
/// A producer that sets a line in several fonts, such as a body font with a fallback font for
/// the characters the first lacks, may show every glyph of one font and then every glyph of the
/// other. The pieces step back and forth along one baseline, so read in stream order they come
/// out as separate lines. Two pieces on one baseline whose glyphs fit between each other, with
/// no gap wider than a word space where one piece stops and the other starts, are one line, and
/// their glyphs go in order from left to right. Glyphs of other pieces keep their order, and the
/// first glyph of every piece that no longer follows the glyph it followed in the stream is marked
/// `apart`, so taking a piece out from between two others never joins those two.
pub(crate) fn weave(chars: &mut Vec<TextChar>) {
    work::add(chars.len());
    let mut groups: Vec<Group> = Vec::new();
    let mut bands: HashMap<i64, Vec<usize>, Seeded> = HashMap::with_hasher(Seeded::new());
    let mut joined = false;
    let mut start = 0;
    for at in 1..=chars.len() {
        if at < chars.len() && continues(&chars[at - 1], &chars[at]) {
            continue;
        }
        let mut current = Group::of(chars, (start..at).collect());
        start = at;
        let band = current.band();
        for key in band - 1..=band + 1 {
            let Some(ids) = bands.get_mut(&key) else {
                continue;
            };
            ids.retain(|&id| groups[id].alive);
            let from = ids.len().saturating_sub(MAX_CANDIDATES);
            for &id in &ids[from..] {
                let other = &groups[id];
                if !current.near(other) {
                    continue;
                }
                let Some(items) = merged(chars, &other.items, &current.items) else {
                    continue;
                };
                let count = (other.items.len() + current.items.len()) as f64;
                current.baseline = (other.baseline * other.items.len() as f64
                    + current.baseline * current.items.len() as f64)
                    / count;
                current.x0 = current.x0.min(other.x0);
                current.x1 = current.x1.max(other.x1);
                current.size = current.size.max(other.size);
                current.first = current.first.min(other.first);
                current.items = items;
                groups[id].alive = false;
                joined = true;
            }
        }
        bands.entry(current.band()).or_default().push(groups.len());
        groups.push(current);
    }
    if !joined {
        return;
    }
    let mut live: Vec<&Group> = groups.iter().filter(|group| group.alive).collect();
    live.sort_by_key(|group| group.first);
    let mut slots: Vec<Option<TextChar>> = std::mem::take(chars).into_iter().map(Some).collect();
    let mut before: Option<usize> = None;
    for group in live {
        for (place, &at) in group.items.iter().enumerate() {
            let Some(mut char) = slots[at].take() else {
                continue;
            };
            char.apart |= place == 0 && before.is_some_and(|before| before + 1 != at);
            before = Some(at);
            chars.push(char);
        }
    }
}

#[cfg(test)]
#[path = "weave.test.rs"]
mod tests;
