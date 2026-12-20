use std::collections::BTreeMap;
use std::collections::HashMap;

use crate::layout::tables::Glyphs;
use crate::layout::tables::Segment;
use crate::layout::tables::TOLERANCE;
use crate::layout::tables::Window;
use crate::layout::tables::cluster;
use crate::sets::Sets;
use crate::work;

type Group = (Vec<Segment>, Vec<Segment>);

#[derive(Clone, Copy)]
struct Frame {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Frame {
    fn of((horizontals, verticals): &Group) -> Option<Frame> {
        let ([a, b], [c, d]) = (horizontals.as_slice(), verticals.as_slice()) else {
            return None;
        };
        let frame = Frame {
            x0: c.at.min(d.at),
            x1: c.at.max(d.at),
            y0: a.at.min(b.at),
            y1: a.at.max(b.at),
        };
        let spans = |segment: &Segment, low: f64, high: f64| {
            segment.from <= low + TOLERANCE && segment.to >= high - TOLERANCE
        };
        let closed = [a, b].iter().all(|side| spans(side, frame.x0, frame.x1))
            && [c, d].iter().all(|side| spans(side, frame.y0, frame.y1));
        let open = frame.x1 - frame.x0 > TOLERANCE && frame.y1 - frame.y0 > TOLERANCE;
        (closed && open).then_some(frame)
    }

    fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    fn sides(&self) -> Group {
        let across = |at: f64, from: f64, to: f64| Segment { at, from, to };
        (
            vec![
                across(self.y0, self.x0, self.x1),
                across(self.y1, self.x0, self.x1),
            ],
            vec![
                across(self.x0, self.y0, self.y1),
                across(self.x1, self.y0, self.y1),
            ],
        )
    }
}

/// Joins boxes drawn apart in rows and columns, such as the cards of a CSS grid or the cells of
/// a table with spaced borders, into the rulings of one grid.
///
/// Two closed boxes are neighbours when they share their top and bottom, or their left and
/// right, the space between them is narrower than either box across it, and no glyph sits in
/// it. The spaces between the columns of one grid are one width, and so are the spaces between
/// its rows, so two boxes far apart in a row are no grid. The two sides that face across that
/// space become one ruling in its middle, so each box is a cell. Groups that are not such boxes,
/// and boxes with no neighbour, come back as they were. Groups are tested in a fixed order, so
/// a budget spent part way leaves the same groups each time.
pub(super) fn frames_as_cells(groups: Vec<Group>, glyphs: &mut Glyphs<'_>) -> Vec<Group> {
    work::add(groups.len());
    let found: Vec<(usize, Frame)> = groups
        .iter()
        .enumerate()
        .filter_map(|(at, group)| Frame::of(group).map(|frame| (at, frame)))
        .collect();
    if found.len() < 2 {
        return groups;
    }
    let frames: Vec<Frame> = found.iter().map(|(_, frame)| *frame).collect();
    let edges = Edges::of(&frames);
    let mut sets = Sets::new(frames.len());
    let mut seams: Vec<(usize, Side, usize, f64)> = Vec::new();
    let mut gaps: Vec<(usize, Across, f64)> = Vec::new();
    work::add(2 * frames.len());
    let rows = order(&frames, |frame| edges.row(frame), |frame| frame.x0);
    for pair in rows.windows(2) {
        let ((key_a, a), (key_b, b)) = (pair[0], pair[1]);
        let (left, right) = (frames[a], frames[b]);
        let gap = right.x0 - left.x1;
        if key_a != key_b || gap <= 0.0 || gap >= left.width().min(right.width()) {
            continue;
        }
        gaps.push((a, Across::Columns, gap));
        let middle = (left.x1 + right.x0) / 2.0;
        seams.push((a, Side::Right, slot(&edges.rights, left.x1), middle));
        seams.push((b, Side::Left, slot(&edges.lefts, right.x0), middle));
        sets.union(a, b);
    }
    let columns = order(&frames, |frame| edges.column(frame), |frame| -frame.y1);
    for pair in columns.windows(2) {
        let ((key_a, a), (key_b, b)) = (pair[0], pair[1]);
        let (above, below) = (frames[a], frames[b]);
        let gap = above.y0 - below.y1;
        if key_a != key_b || gap <= 0.0 || gap >= above.height().min(below.height()) {
            continue;
        }
        gaps.push((a, Across::Rows, gap));
        let middle = (below.y1 + above.y0) / 2.0;
        seams.push((a, Side::Bottom, slot(&edges.bottoms, above.y0), middle));
        seams.push((b, Side::Top, slot(&edges.tops, below.y1), middle));
        sets.union(a, b);
    }
    if seams.is_empty() {
        return groups;
    }
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(frame, ..) in &seams {
        members.entry(sets.find(frame)).or_default().push(frame);
    }
    let mut spreads: HashMap<(usize, Across), (f64, f64)> = HashMap::new();
    for &(frame, across, gap) in &gaps {
        let spread = spreads
            .entry((sets.find(frame), across))
            .or_insert((f64::INFINITY, f64::NEG_INFINITY));
        *spread = (spread.0.min(gap), spread.1.max(gap));
    }
    let even = |root: usize| {
        [Across::Rows, Across::Columns].iter().all(|across| {
            spreads
                .get(&(root, *across))
                .is_none_or(|(low, high)| high - low <= TOLERANCE)
        })
    };
    let mut paired = vec![false; frames.len()];
    for (&root, group) in members.iter_mut() {
        group.sort_unstable();
        group.dedup();
        if even(root)
            && is_lattice(group, &frames, &edges)
            && !holds_text_outside(group, &frames, glyphs)
        {
            for &frame in group.iter() {
                paired[frame] = true;
            }
        }
    }
    let mut at_seam: HashMap<(usize, Side, usize), f64> = HashMap::new();
    for &(frame, side, edge, middle) in &seams {
        at_seam
            .entry((sets.find(frame), side, edge))
            .or_insert(middle);
    }
    let mut merged: Vec<Option<Group>> = vec![None; frames.len()];
    let mut taken = vec![false; groups.len()];
    for (place, (at, frame)) in found.iter().enumerate() {
        if !paired[place] {
            continue;
        }
        taken[*at] = true;
        let root = sets.find(place);
        let seated = |side: Side, values: &[f64], value: f64| {
            at_seam
                .get(&(root, side, slot(values, value)))
                .copied()
                .unwrap_or(value)
        };
        let frame = Frame {
            x0: seated(Side::Left, &edges.lefts, frame.x0),
            x1: seated(Side::Right, &edges.rights, frame.x1),
            y0: seated(Side::Bottom, &edges.bottoms, frame.y0),
            y1: seated(Side::Top, &edges.tops, frame.y1),
        };
        let (horizontals, verticals) = frame.sides();
        let group = merged[root].get_or_insert_with(|| (Vec::new(), Vec::new()));
        group.0.extend(horizontals);
        group.1.extend(verticals);
    }
    groups
        .into_iter()
        .zip(taken)
        .filter_map(|(group, taken)| (!taken).then_some(group))
        .chain(merged.into_iter().flatten())
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Across {
    Rows,
    Columns,
}

fn is_lattice(group: &[usize], frames: &[Frame], edges: &Edges) -> bool {
    let bands = |key: &dyn Fn(&Frame) -> (usize, usize)| {
        let mut keys: Vec<(usize, usize)> = group.iter().map(|&at| key(&frames[at])).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    };
    let rows = bands(&|frame| edges.row(frame));
    let columns = bands(&|frame| edges.column(frame));
    let apart = |keys: &[(usize, usize)], low: &[f64], high: &[f64], descending: bool| {
        let mut spans: Vec<(f64, f64)> = keys
            .iter()
            .map(|&(a, b)| match descending {
                true => (low[b], high[a]),
                false => (low[a], high[b]),
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans.windows(2).all(|pair| pair[0].1 < pair[1].0)
    };
    apart(&rows, &edges.bottoms, &edges.tops, true)
        && apart(&columns, &edges.lefts, &edges.rights, false)
}

fn holds_text_outside(group: &[usize], frames: &[Frame], glyphs: &mut Glyphs<'_>) -> bool {
    let window = |frame: &Frame| Window {
        left: frame.x0,
        right: frame.x1,
        bottom: frame.y0,
        top: frame.y1,
    };
    let bounds = group
        .iter()
        .map(|&at| frames[at])
        .reduce(|a, b| Frame {
            x0: a.x0.min(b.x0),
            x1: a.x1.max(b.x1),
            y0: a.y0.min(b.y0),
            y1: a.y1.max(b.y1),
        })
        .map(|frame| window(&frame));
    let Some(bounds) = bounds else {
        return false;
    };
    let Some(all) = glyphs.count(&bounds) else {
        return true;
    };
    let mut inside = 0;
    for &at in group {
        let Some(count) = glyphs.count(&window(&frames[at])) else {
            return true;
        };
        inside += count;
    }
    all > inside
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Left,
    Right,
    Bottom,
    Top,
}

struct Edges {
    lefts: Vec<f64>,
    rights: Vec<f64>,
    bottoms: Vec<f64>,
    tops: Vec<f64>,
}

impl Edges {
    fn of(frames: &[Frame]) -> Edges {
        let all = |side: fn(&Frame) -> f64| cluster(frames.iter().map(side).collect());
        Edges {
            lefts: all(|frame| frame.x0),
            rights: all(|frame| frame.x1),
            bottoms: all(|frame| frame.y0),
            tops: all(|frame| frame.y1),
        }
    }

    fn row(&self, frame: &Frame) -> (usize, usize) {
        (slot(&self.tops, frame.y1), slot(&self.bottoms, frame.y0))
    }

    fn column(&self, frame: &Frame) -> (usize, usize) {
        (slot(&self.lefts, frame.x0), slot(&self.rights, frame.x1))
    }
}

fn order(
    frames: &[Frame],
    key: impl Fn(&Frame) -> (usize, usize),
    along: impl Fn(&Frame) -> f64,
) -> Vec<((usize, usize), usize)> {
    let mut keyed: Vec<((usize, usize), usize)> = frames
        .iter()
        .enumerate()
        .map(|(at, frame)| (key(frame), at))
        .collect();
    keyed.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| along(&frames[a.1]).total_cmp(&along(&frames[b.1])))
    });
    keyed
}

fn slot(values: &[f64], value: f64) -> usize {
    let after = values.partition_point(|at| *at < value);
    let before = after.saturating_sub(1);
    match values.get(after) {
        Some(next) if (next - value).abs() < (value - values[before]).abs() => after,
        _ => before,
    }
}

#[cfg(test)]
#[path = "spaced.test.rs"]
mod tests;
