use std::collections::BTreeMap;
use std::collections::HashMap;
use std::ops::Bound;
use std::ops::Range;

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
const FAILED_WORK_PER_GLYPH: usize = 32;

type Place = (u64, i64);

fn ordered(x: f64) -> u64 {
    let bits = (x + 0.0).to_bits();
    match bits >> 63 {
        1 => !bits,
        _ => bits | 1 << 63,
    }
}

fn fits(left: &TextChar, right: &TextChar) -> bool {
    let size = left.size.max(right.size).max(1.0);
    let gap = right.x0 - left.x1;
    gap >= -MAX_OVERLAP * size && gap <= MAX_GAP * size
}

type Keyed = (u64, usize);

#[derive(Default)]
struct Scratch {
    small: Vec<Keyed>,
    order: Vec<Keyed>,
}

enum Items {
    Run(Range<usize>),
    Joined(BTreeMap<Place, usize>),
}

struct Group {
    items: Items,
    count: usize,
    x0: f64,
    x1: f64,
    baseline: f64,
    size: f64,
    first: usize,
    inked: bool,
    alive: bool,
}

impl Group {
    fn of(chars: &[TextChar], run: Range<usize>) -> Group {
        let start = &chars[run.start];
        let mut group = Group {
            count: run.len(),
            x0: start.x0,
            x1: start.x1,
            baseline: start.origin_y,
            size: start.size.max(1.0),
            first: run.start,
            inked: false,
            alive: true,
            items: Items::Run(run.clone()),
        };
        for char in &chars[run] {
            group.x0 = group.x0.min(char.x0);
            group.x1 = group.x1.max(char.x1);
            group.size = group.size.max(char.size);
            group.inked |= char.text.chars().any(|char| !char.is_whitespace());
        }
        group
    }

    fn near(&self, other: &Group) -> bool {
        let size = self.size.max(other.size);
        let shift = (self.baseline - other.baseline).abs();
        let reach = MAX_GAP * size;
        self.inks_with(other)
            && shift <= (SAME_BASELINE * size).min(MAX_BASELINE_SHIFT)
            && self.size.min(other.size) >= SAME_SIZE * size
            && other.x0 <= self.x1 + reach
            && self.x0 <= other.x1 + reach
    }

    fn inks_with(&self, other: &Group) -> bool {
        match (self.inked, other.inked) {
            (true, true) => true,
            (true, false) => self.x0 <= other.x0 && other.x1 <= self.x1,
            (false, true) => other.x0 <= self.x0 && self.x1 <= other.x1,
            (false, false) => false,
        }
    }

    fn band(&self) -> i64 {
        (self.baseline / BAND).floor() as i64
    }

    fn keyed_into(&self, chars: &[TextChar], out: &mut Vec<Keyed>) {
        out.clear();
        match &self.items {
            Items::Joined(map) => out.extend(map.iter().map(|(place, &at)| (place.0, at))),
            Items::Run(run) => {
                let mut reach = 0;
                out.extend(run.clone().map(|at| {
                    reach = reach.max(ordered(chars[at].x0));
                    (reach, at)
                }));
            }
        }
    }

    fn joined(
        &mut self,
        chars: &[TextChar],
        scratch: &mut Vec<Keyed>,
    ) -> &mut BTreeMap<Place, usize> {
        if let Items::Run(_) = self.items {
            work::add(self.count);
            self.keyed_into(chars, scratch);
            let map = scratch
                .iter()
                .enumerate()
                .map(|(rank, &(key, at))| ((key, rank as i64), at))
                .collect();
            self.items = Items::Joined(map);
        }
        match &mut self.items {
            Items::Joined(map) => map,
            Items::Run(_) => unreachable!(),
        }
    }

    fn release(&mut self) -> Items {
        self.alive = false;
        std::mem::replace(&mut self.items, Items::Run(0..0))
    }
}

fn before_in(big_is_left: bool, big: u64, small: u64) -> bool {
    match big_is_left {
        true => big <= small,
        false => big < small,
    }
}

fn small_fits(
    chars: &[TextChar],
    big: &BTreeMap<Place, usize>,
    small: &[Keyed],
    big_is_left: bool,
    steps: &mut usize,
) -> bool {
    for (at, &(key, item)) in small.iter().enumerate() {
        *steps += 1;
        let below = match big_is_left {
            true => big.range(..=(key, i64::MAX)).next_back(),
            false => big.range(..(key, i64::MIN)).next_back(),
        };
        let above = match big_is_left {
            true => big
                .range((Bound::Excluded((key, i64::MAX)), Bound::Unbounded))
                .next(),
            false => big.range((key, i64::MIN)..).next(),
        };
        if let Some((place, &other)) = below {
            let after_previous = at == 0 || !before_in(big_is_left, place.0, small[at - 1].0);
            if after_previous && !fits(&chars[other], &chars[item]) {
                return false;
            }
        }
        if let Some((place, &other)) = above {
            let before_next = small
                .get(at + 1)
                .is_none_or(|&(next, _)| before_in(big_is_left, place.0, next));
            if before_next && !fits(&chars[item], &chars[other]) {
                return false;
            }
        }
    }
    true
}

fn put(big: &mut BTreeMap<Place, usize>, small: &[Keyed], big_is_left: bool) {
    let mut at = 0;
    while at < small.len() {
        let key = small[at].0;
        let run = small[at..]
            .iter()
            .take_while(|&&(next, _)| next == key)
            .count();
        let same = (key, i64::MIN)..=(key, i64::MAX);
        let base = match big_is_left {
            true => big
                .range(same)
                .next_back()
                .map_or(0, |(place, _)| place.1 + 1),
            false => big
                .range(same)
                .next()
                .map_or(0, |(place, _)| place.1 - run as i64),
        };
        for (offset, &(_, item)) in small[at..at + run].iter().enumerate() {
            big.insert((key, base + offset as i64), item);
        }
        at += run;
    }
}

fn absorb(
    chars: &[TextChar],
    current: &mut Group,
    other: &mut Group,
    scratch: &mut Scratch,
    failed: &mut usize,
) -> bool {
    let current_is_small = match (current.inked, other.inked) {
        (true, false) => false,
        (false, true) => true,
        _ => current.count <= other.count,
    };
    let (big, small) = match current_is_small {
        true => (&mut *other, &*current),
        false => (&mut *current, &*other),
    };
    small.keyed_into(chars, &mut scratch.small);
    let map = big.joined(chars, &mut scratch.order);
    let mut steps = 0;
    let fit = small_fits(chars, map, &scratch.small, current_is_small, &mut steps);
    work::add(scratch.small.len() + steps);
    if !fit {
        *failed += scratch.small.len() + steps;
        return false;
    }
    if small.inked {
        put(map, &scratch.small, current_is_small);
    }
    if current_is_small {
        current.items = other.release();
    } else {
        other.release();
    }
    true
}

fn tail(ids: &mut Vec<usize>, groups: &[Group]) -> usize {
    let mut found = 0;
    let mut cut = ids.len();
    while cut > 0 && found < MAX_CANDIDATES {
        cut -= 1;
        found += groups[ids[cut]].alive as usize;
    }
    work::add(ids.len() - cut);
    if ids.len() - cut != found {
        let mut write = cut;
        for read in cut..ids.len() {
            if groups[ids[read]].alive {
                ids[write] = ids[read];
                write += 1;
            }
        }
        ids.truncate(write);
    }
    ids.len() - found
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
/// `apart`, so taking a piece out from between two others never joins those two. A piece of only
/// spaces that lies within a piece with ink and fits its word gaps, as word spaces set in another
/// font do, is dropped, since the gaps already part the words, and the glyphs on either side of
/// it are not marked apart, so a marker shown before the spaces of its line still reads with it.
///
/// Each new piece is tried only against the groups near the piece itself, and once the checks
/// that fail have cost a multiple of the glyph count the page stops joining, so the cost stays
/// near linear however the glyphs are drawn.
pub(crate) fn weave(chars: &mut Vec<TextChar>) {
    work::add(chars.len());
    let mut groups: Vec<Group> = Vec::new();
    let mut bands: HashMap<i64, Vec<usize>, Seeded> = HashMap::with_hasher(Seeded::new());
    let mut scratch = Scratch::default();
    let mut joined = false;
    let mut failed = 0;
    let budget = FAILED_WORK_PER_GLYPH.saturating_mul(chars.len());
    let mut start = 0;
    for at in 1..=chars.len() {
        if at < chars.len() && continues(&chars[at - 1], &chars[at]) {
            continue;
        }
        let mut current = Group::of(chars, start..at);
        let piece = Group::of(chars, start..at);
        start = at;
        let band = current.band();
        for key in band - 1..=band + 1 {
            let Some(ids) = bands.get_mut(&key) else {
                continue;
            };
            let from = tail(ids, &groups);
            for &id in &ids[from..] {
                if failed > budget {
                    break;
                }
                let other = &mut groups[id];
                work::add(1);
                if !piece.near(other)
                    || !absorb(chars, &mut current, other, &mut scratch, &mut failed)
                {
                    continue;
                }
                let count = (other.count + current.count) as f64;
                current.baseline = (other.baseline * other.count as f64
                    + current.baseline * current.count as f64)
                    / count;
                current.count += other.count;
                current.x0 = current.x0.min(other.x0);
                current.x1 = current.x1.max(other.x1);
                current.size = current.size.max(other.size);
                current.first = match (current.inked, other.inked) {
                    (true, false) => current.first,
                    (false, true) => other.first,
                    _ => current.first.min(other.first),
                };
                current.inked |= other.inked;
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
    let mut kept = vec![false; chars.len()];
    for group in &live {
        match &group.items {
            Items::Run(run) => run.clone().for_each(|at| kept[at] = true),
            Items::Joined(map) => map.values().for_each(|&at| kept[at] = true),
        }
    }
    let mut held = Vec::with_capacity(chars.len() + 1);
    held.push(0);
    for keeps in kept {
        held.push(held.last().copied().unwrap_or(0) + keeps as usize);
    }
    let mut slots: Vec<Option<TextChar>> = std::mem::take(chars).into_iter().map(Some).collect();
    let mut out = Output {
        slots: &mut slots,
        held: &held,
        chars,
        before: None,
    };
    for group in live {
        match &group.items {
            Items::Run(run) => out.emit(run.clone()),
            Items::Joined(map) => out.emit(map.values().copied()),
        }
    }
}

struct Output<'a> {
    slots: &'a mut [Option<TextChar>],
    held: &'a [usize],
    chars: &'a mut Vec<TextChar>,
    before: Option<usize>,
}

impl Output<'_> {
    fn emit(&mut self, order: impl Iterator<Item = usize>) {
        for (place, at) in order.enumerate() {
            let Some(mut char) = self.slots[at].take() else {
                continue;
            };
            char.apart |= place == 0
                && self
                    .before
                    .is_some_and(|before| at <= before || self.held[at] > self.held[before + 1]);
            self.before = Some(at);
            self.chars.push(char);
        }
    }
}

#[cfg(test)]
#[path = "weave.test.rs"]
mod tests;
