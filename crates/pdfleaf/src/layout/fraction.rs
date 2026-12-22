use std::collections::HashMap;

use crate::hash::Seeded;
use crate::layout::lines::WORD_GAP;
use crate::text::Direction;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

const TESTS_PER_ITEM: usize = 64;

/// Sets each stacked fraction of a formula on the line it stands in, as its numerator, a slash,
/// and its denominator, such as `1/2`, where a part that is more than a word takes parentheses.
///
/// A stacked fraction is a horizontal rule with glyphs over it and under it, each within its
/// length and its own size from it, and nothing drawn across it, where a glyph beside the rule,
/// within its own size of an end, stands across the rule above its baseline, as the glyphs of a
/// formula stand across the bar of a fraction in the middle of the line. The parts then take the
/// place of the rule on the baseline of that glyph and at its size. The search tests at most a
/// fixed number of glyphs for each glyph and rule on the page.
pub(super) fn fold(chars: &mut Vec<TextChar>, rulings: &[Ruling]) -> Option<Vec<Ruling>> {
    work::add(chars.len() + rulings.len());
    let cell = chars
        .iter()
        .filter(|char| is_flat(char))
        .map(|char| char.size)
        .fold(0.0, f64::max);
    if cell <= 0.0 {
        return None;
    }
    let mut bars: Vec<usize> = (0..rulings.len())
        .filter(|&at| {
            let ruling = &rulings[at];
            ruling.orientation == Orientation::Horizontal && ruling.to > ruling.from
        })
        .collect();
    if bars.is_empty() {
        return None;
    }
    bars.sort_by(|&a, &b| length(&rulings[a]).total_cmp(&length(&rulings[b])));
    let mut grid: HashMap<(i64, i64), Vec<usize>, Seeded> = HashMap::with_hasher(Seeded::new());
    let mut reach = (f64::INFINITY, f64::NEG_INFINITY);
    for (at, char) in chars.iter().enumerate().filter(|(_, char)| is_flat(char)) {
        reach = (reach.0.min(char.x0), reach.1.max(char.x1));
        let key = (bucket(middle_x(char), cell), bucket(middle_y(char), cell));
        grid.entry(key).or_default().push(at);
    }
    let mut budget = TESTS_PER_ITEM.saturating_mul(chars.len() + rulings.len());
    let others = Others::of(rulings);
    let mut folded = vec![false; chars.len()];
    let mut added: Vec<Vec<TextChar>> = vec![Vec::new(); chars.len() + 1];
    let mut used = vec![false; rulings.len()];
    for at in bars {
        let bar = &rulings[at];
        let found = Grid {
            cells: &grid,
            cell,
            reach,
        };
        let Some(parts) = parts_of(bar, chars, &found, &mut budget) else {
            if budget == 0 {
                break;
            }
            continue;
        };
        let room = chars[parts.line].size;
        if parts.glyphs().any(|at| folded[at]) || others.meet(at, rulings, room, &mut budget)? {
            continue;
        }
        parts.glyphs().for_each(|at| folded[at] = true);
        added[parts.before].extend(parts.inline(bar, chars));
        used[at] = true;
    }
    if !used.contains(&true) {
        return None;
    }
    let mut placed = Vec::with_capacity(chars.len());
    let mut added = added.into_iter();
    for (char, folded) in chars.drain(..).zip(folded) {
        placed.extend(added.next().into_iter().flatten());
        if !folded {
            placed.push(char);
        }
    }
    placed.extend(added.flatten());
    *chars = placed;
    Some(
        rulings
            .iter()
            .zip(used)
            .filter(|(_, used)| !used)
            .map(|(ruling, _)| *ruling)
            .collect(),
    )
}

struct Grid<'a> {
    cells: &'a HashMap<(i64, i64), Vec<usize>, Seeded>,
    cell: f64,
    reach: (f64, f64),
}

struct Others {
    horizontal: Vec<(f64, usize)>,
    vertical: Vec<(f64, usize)>,
}

impl Others {
    fn of(rulings: &[Ruling]) -> Others {
        let mut others = Others {
            horizontal: Vec::new(),
            vertical: Vec::new(),
        };
        for (at, ruling) in rulings.iter().enumerate() {
            match ruling.orientation {
                Orientation::Horizontal => others.horizontal.push((ruling.at, at)),
                Orientation::Vertical => others.vertical.push((ruling.at, at)),
            }
        }
        others.horizontal.sort_by(|a, b| a.0.total_cmp(&b.0));
        others.vertical.sort_by(|a, b| a.0.total_cmp(&b.0));
        others
    }

    fn meet(&self, bar: usize, rulings: &[Ruling], room: f64, budget: &mut usize) -> Option<bool> {
        let (x0, x1) = (rulings[bar].from - room, rulings[bar].to + room);
        let (y0, y1) = (rulings[bar].at - room, rulings[bar].at + room);
        let lying = near(&self.horizontal, y0, y1)
            .iter()
            .map(|&(_, at)| (at, x0, x1));
        let standing = near(&self.vertical, x0, x1)
            .iter()
            .map(|&(_, at)| (at, y0, y1));
        for (at, low, high) in lying.chain(standing) {
            *budget = budget.checked_sub(1)?;
            work::add(1);
            if at != bar && rulings[at].to >= low && rulings[at].from <= high {
                return Some(true);
            }
        }
        Some(false)
    }
}

fn near(sorted: &[(f64, usize)], low: f64, high: f64) -> &[(f64, usize)] {
    let from = sorted.partition_point(|(at, _)| *at < low);
    let to = sorted.partition_point(|(at, _)| *at <= high);
    &sorted[from..to.max(from)]
}

fn length(ruling: &Ruling) -> f64 {
    ruling.to - ruling.from
}

struct Parts {
    over: Vec<usize>,
    under: Vec<usize>,
    line: usize,
    before: usize,
}

impl Parts {
    fn glyphs(&self) -> impl Iterator<Item = usize> + '_ {
        self.over.iter().chain(&self.under).copied()
    }

    fn inline(&self, bar: &Ruling, chars: &[TextChar]) -> Vec<TextChar> {
        let line = &chars[self.line];
        let mut texts: Vec<(usize, String)> = Vec::new();
        push_part(&self.over, chars, &mut texts);
        texts.push((self.over[0], "/".into()));
        push_part(&self.under, chars, &mut texts);
        let step = (bar.to - bar.from) / texts.len() as f64;
        texts
            .into_iter()
            .enumerate()
            .map(|(at, (glyph, text))| {
                let x0 = bar.from + at as f64 * step;
                TextChar {
                    text: text.into(),
                    x0,
                    x1: x0 + step,
                    y0: line.y0,
                    y1: line.y1,
                    origin_x: x0,
                    origin_y: line.origin_y,
                    size: line.size,
                    ..chars[glyph].clone()
                }
            })
            .collect()
    }
}

fn push_part(glyphs: &[usize], chars: &[TextChar], texts: &mut Vec<(usize, String)>) {
    let mut part: Vec<(usize, String)> = Vec::new();
    for (place, &at) in glyphs.iter().enumerate() {
        if let Some(&before) = place.checked_sub(1).map(|before| &glyphs[before]) {
            let (left, right) = (&chars[before], &chars[at]);
            if right.x0 - left.x1 > WORD_GAP * left.size.max(right.size) {
                part.push((at, " ".into()));
            }
        }
        part.push((at, chars[at].text.to_string()));
    }
    let word = part
        .iter()
        .all(|(_, text)| text.chars().all(char::is_alphanumeric));
    if !word {
        texts.push((glyphs[0], "(".into()));
    }
    texts.extend(part);
    if !word {
        texts.push((glyphs[0], ")".into()));
    }
}

fn parts_of(bar: &Ruling, chars: &[TextChar], grid: &Grid, budget: &mut usize) -> Option<Parts> {
    let (cell, reach) = (grid.cell, grid.reach);
    let mut near = Vec::new();
    let from = (bar.from - cell).max(reach.0 - cell);
    let to = (bar.to + cell).min(reach.1 + cell);
    if from > to {
        return None;
    }
    for column in bucket(from, cell)..=bucket(to, cell) {
        for row in bucket(bar.at - 2.0 * cell, cell)..=bucket(bar.at + 2.0 * cell, cell) {
            work::add(1);
            let found = grid
                .cells
                .get(&(column, row))
                .map_or(&[][..], Vec::as_slice);
            *budget = budget.checked_sub(1 + found.len())?;
            work::add(found.len());
            near.extend_from_slice(found);
        }
    }
    let within = |at: &usize| {
        let middle = middle_x(&chars[*at]);
        middle >= bar.from && middle <= bar.to
    };
    let across = |at: &usize| chars[*at].origin_y < bar.at && chars[*at].y1 > bar.at;
    if near.iter().any(|at| within(at) && across(at)) {
        return None;
    }
    let over = part(&near, chars, bar, true, (&within, &across))?;
    let under = part(&near, chars, bar, false, (&within, &across))?;
    let reach = |glyphs: &[usize]| {
        let first = &chars[glyphs[0]];
        let last = &chars[glyphs[glyphs.len() - 1]];
        (first.x0 - bar.from).max(bar.to - last.x1) - first.size.max(last.size)
    };
    if reach(&over).min(reach(&under)) > 0.0 {
        return None;
    }
    let line = near
        .iter()
        .filter(|at| !within(at) && across(at))
        .map(|&at| ((chars[at].x0 - bar.to).max(bar.from - chars[at].x1), at))
        .filter(|&(apart, at)| apart <= chars[at].size)
        .min_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let before = match chars[line].x1 <= bar.from {
        true => line + 1,
        false => line,
    };
    Some(Parts {
        over,
        under,
        line,
        before,
    })
}

fn part(
    near: &[usize],
    chars: &[TextChar],
    bar: &Ruling,
    over: bool,
    (within, across): (&impl Fn(&usize) -> bool, &impl Fn(&usize) -> bool),
) -> Option<Vec<usize>> {
    let apart = |at: usize| match over {
        true => chars[at].y0 - bar.at,
        false => bar.at - chars[at].y1,
    };
    let side = |at: usize| (middle_y(&chars[at]) > bar.at) == over && !across(&at);
    let nearest = near
        .iter()
        .copied()
        .filter(|&at| within(&at) && side(at) && apart(at) <= chars[at].size)
        .min_by(|&a, &b| apart(a).total_cmp(&apart(b)))?;
    let (low, high) = (chars[nearest].y0, chars[nearest].y1);
    let in_row = |at: usize| side(at) && chars[at].y1 > low && chars[at].y0 < high;
    let row: Vec<usize> = near.iter().copied().filter(|&at| in_row(at)).collect();
    let runs_past = row.iter().any(|&at| {
        let char = &chars[at];
        !within(&at) && (char.x0 - bar.to).max(bar.from - char.x1) <= char.size
    });
    let mut glyphs: Vec<usize> = row.into_iter().filter(|at| within(at)).collect();
    let inked = glyphs.iter().any(|&at| !chars[at].text.trim().is_empty());
    if runs_past || !inked {
        return None;
    }
    glyphs.sort_by(|a, b| chars[*a].x0.total_cmp(&chars[*b].x0));
    glyphs.dedup();
    let spread = glyphs.windows(2).any(|pair| {
        let (left, right) = (&chars[pair[0]], &chars[pair[1]]);
        right.x0 - left.x1 > left.size.max(right.size)
    });
    (!spread).then_some(glyphs)
}

fn is_flat(char: &TextChar) -> bool {
    char.size > 0.0 && !char.vertical && char.direction == Direction::Rightward
}

fn middle_x(char: &TextChar) -> f64 {
    (char.x0 + char.x1) / 2.0
}

fn middle_y(char: &TextChar) -> f64 {
    (char.y0 + char.y1) / 2.0
}

fn bucket(at: f64, cell: f64) -> i64 {
    (at / cell).floor() as i64
}

#[cfg(test)]
#[path = "fraction.test.rs"]
mod tests;
