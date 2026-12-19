use crate::text::Direction;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

const EDGE_SLACK: f64 = 0.05;

/// Sets `struck` on the upright glyphs a horizontal ruling of the page strikes out.
///
/// A ruling strikes out the glyphs it crosses at their centre, painted whole within the middle
/// third of their height, when it starts at the left edge of the first of them and ends at the
/// right edge of the last. An underline runs below the baseline and an overline above the
/// letters, outside that third, a highlighter bar covers more than that third, a grid line or a
/// table border runs past the text it crosses, and a stroke of a letter drawn as a shape stays
/// inside it, so none of them strikes it out.
pub(super) fn mark(chars: &mut [TextChar], rulings: &[Ruling]) {
    work::add(chars.len() + rulings.len());
    let mut lines: Vec<&Ruling> = rulings
        .iter()
        .filter(|ruling| {
            ruling.orientation == Orientation::Horizontal
                && ruling.at.is_finite()
                && ruling.from.is_finite()
                && ruling.to.is_finite()
                && band(ruling).1.is_finite()
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    lines.sort_by(|a, b| band(a).0.total_cmp(&band(b).0));
    let mut opening: Vec<usize> = (0..lines.len()).collect();
    opening.sort_by(|&a, &b| lines[a].from.total_cmp(&lines[b].from));
    let mut closing = opening.clone();
    closing.sort_by(|&a, &b| lines[a].to.total_cmp(&lines[b].to));
    let mut glyphs: Vec<usize> = (0..chars.len())
        .filter(|&index| upright(&chars[index]))
        .collect();
    glyphs.sort_by(|&a, &b| centre(&chars[a]).total_cmp(&centre(&chars[b])));
    let mut active = Tops::new(lines.len());
    let (mut opened, mut closed) = (0, 0);
    let mut crossed: Vec<(usize, usize)> = Vec::new();
    let mut reach: Vec<Option<(f64, f64, f64)>> = vec![None; lines.len()];
    for index in glyphs {
        work::add(1);
        let char = &chars[index];
        let x = centre(char);
        while opened < opening.len() && lines[opening[opened]].from <= x {
            active.set(opening[opened], band(lines[opening[opened]]).1);
            opened += 1;
        }
        while closed < closing.len() && lines[closing[closed]].to < x {
            active.set(closing[closed], f64::INFINITY);
            closed += 1;
        }
        let third = (char.y1 - char.y0) / 3.0;
        let (bottom, top) = (char.y0 + third, char.y1 - third);
        let low = lines.partition_point(|line| band(line).0 <= bottom);
        let Some(line) = active
            .lowest_from(low)
            .filter(|&line| band(lines[line]).1 < top)
        else {
            continue;
        };
        crossed.push((index, line));
        let (x0, x1, size) = reach[line].unwrap_or((char.x0, char.x1, char.size));
        reach[line] = Some((x0.min(char.x0), x1.max(char.x1), size.max(char.size)));
    }
    for (index, line) in crossed {
        let ruling = lines[line];
        let strikes = reach[line].is_some_and(|(x0, x1, size)| {
            (ruling.from - x0).abs() <= EDGE_SLACK * size
                && (ruling.to - x1).abs() <= EDGE_SLACK * size
        });
        chars[index].struck |= strikes;
    }
}

fn band(ruling: &Ruling) -> (f64, f64) {
    let half = ruling.width / 2.0;
    (ruling.at - half, ruling.at + half)
}

struct Tops {
    leaves: usize,
    nodes: Vec<(f64, usize)>,
}

impl Tops {
    fn new(count: usize) -> Tops {
        let leaves = count.next_power_of_two();
        let nodes = (0..2 * leaves)
            .map(|node| (f64::INFINITY, node.saturating_sub(leaves)))
            .collect();
        Tops { leaves, nodes }
    }

    fn set(&mut self, line: usize, top: f64) {
        let mut node = self.leaves + line;
        self.nodes[node].0 = top;
        while node > 1 {
            work::add(1);
            node /= 2;
            self.nodes[node] = lower(self.nodes[2 * node], self.nodes[2 * node + 1]);
        }
    }

    fn lowest_from(&self, first: usize) -> Option<usize> {
        let (mut left, mut right) = (self.leaves + first, 2 * self.leaves);
        let mut best = (f64::INFINITY, usize::MAX);
        while left < right {
            work::add(1);
            if left % 2 == 1 {
                best = lower(best, self.nodes[left]);
                left += 1;
            }
            if right % 2 == 1 {
                right -= 1;
                best = lower(best, self.nodes[right]);
            }
            left /= 2;
            right /= 2;
        }
        best.0.is_finite().then_some(best.1)
    }
}

fn lower(a: (f64, usize), b: (f64, usize)) -> (f64, usize) {
    if b.0 < a.0 || (b.0 == a.0 && b.1 < a.1) {
        b
    } else {
        a
    }
}

fn upright(char: &TextChar) -> bool {
    char.direction == Direction::Rightward
        && !char.vertical
        && [char.x0, char.y0, char.x1, char.y1]
            .iter()
            .all(|value| value.is_finite())
}

fn centre(char: &TextChar) -> f64 {
    (char.x0 + char.x1) / 2.0
}

#[cfg(test)]
#[path = "struck.test.rs"]
mod tests;
