use std::collections::HashMap;
use std::sync::Arc;

use crate::heading::HEADING_RATIO;
use crate::layout::lines::LINE_BREAK_GAP;
use crate::layout::lines::MARKER_GAP;
use crate::layout::lines::MAX_LINE_PITCH;
use crate::layout::lines::SPACE;
use crate::layout::median;
use crate::text::Direction;
use crate::text::Dot;
use crate::text::FontStyle;
use crate::text::Orientation;
use crate::text::Pic;
use crate::text::PicId;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::text::ink::Ink;
use crate::work;

const ROW_STEP: f64 = 0.25;
const MIN_SIDE: f64 = 0.12;
const MAX_SIDE: f64 = 0.75;
const MIN_RISE: f64 = 0.05;
const MAX_RISE: f64 = 0.8;
const MIN_GAP: f64 = 0.2;
const INLINE_GAP: f64 = 1.0;
const COLUMN_TOLERANCE: f64 = 0.5;
const NEST_CELL: f64 = 40.0;
const NEST_RATIO: f64 = 1.2;
const MAX_PER_CELL: usize = 8;
const PLACED_SIZE_STEP: f64 = 0.001;
const LONE_LINE_LEADING: f64 = 1.2;
const MAX_ROW_PROBE: usize = 16;
const MARKER_PROBE: usize = 6;
const MIN_PICS: usize = 2;
const MAX_WALL_PROBE: usize = 16;
const DISC: &str = "\u{2022}";
const RING: &str = "\u{25E6}";
const SQUARE: &str = "\u{25AA}";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    Disc,
    Ring,
    Square,
    Picture,
}

impl Shape {
    fn of(dot: &Dot) -> Option<Shape> {
        match (dot.round, dot.filled) {
            (true, true) => Some(Shape::Disc),
            (true, false) => Some(Shape::Ring),
            (false, true) => Some(Shape::Square),
            (false, false) => None,
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Shape::Disc | Shape::Picture => DISC,
            Shape::Ring => RING,
            Shape::Square => SQUARE,
        }
    }
}

fn body_size(chars: &[TextChar]) -> f64 {
    let mut weights: HashMap<i64, usize> = HashMap::new();
    for char in chars.iter().filter(|char| can_anchor(char)) {
        *weights.entry((char.size * 2.0).round() as i64).or_default() += 1;
    }
    weights
        .into_iter()
        .max_by_key(|(size, weight)| (*weight, *size))
        .map_or(0.0, |(size, _)| size as f64 / 2.0)
}

struct Seg {
    first: usize,
    start: f64,
    end: f64,
}

struct Row {
    baseline: f64,
    members: Vec<usize>,
    segs: Vec<Seg>,
    word_end: Vec<f64>,
}

impl Row {
    fn of(chars: &[TextChar], mut members: Vec<usize>) -> Row {
        work::add(members.len());
        members.sort_by(|&a, &b| chars[a].x0.total_cmp(&chars[b].x0));
        let mut segs: Vec<Seg> = Vec::new();
        let mut word_end = vec![0.0; members.len()];
        let mut word = f64::NEG_INFINITY;
        for (at, &member) in members.iter().enumerate().rev() {
            let char = &chars[member];
            let gap = members.get(at + 1).map(|&next| chars[next].x0 - char.x1);
            if gap.is_none_or(|gap| gap > SPACE * char.size) {
                word = char.x1;
            }
            word_end[at] = word;
        }
        for (at, &member) in members.iter().enumerate() {
            let char = &chars[member];
            let apart = at.checked_sub(1).is_none_or(|before| {
                let last = &chars[members[before]];
                char.x0 - last.x1 > LINE_BREAK_GAP * last.size
            });
            match segs.last_mut() {
                Some(seg) if !apart => seg.end = char.x1,
                _ => segs.push(Seg {
                    first: at,
                    start: char.x0,
                    end: char.x1,
                }),
            }
        }
        Row {
            baseline: median(members.iter().map(|&at| chars[at].origin_y)),
            members,
            segs,
            word_end,
        }
    }

    fn seg_over(&self, left: f64, right: f64) -> Option<&Seg> {
        let first = self.segs.partition_point(|seg| seg.end < left);
        self.segs.get(first).filter(|seg| seg.start <= right)
    }
}

fn can_anchor(char: &TextChar) -> bool {
    char.direction == Direction::Rightward
        && !char.vertical
        && char.size > 0.0
        && [char.x0, char.x1, char.origin_y, char.size]
            .iter()
            .all(|value| value.is_finite())
        && char.text.chars().any(|char| !char.is_whitespace())
}

fn rows_of(chars: &[TextChar]) -> Vec<Row> {
    let mut order: Vec<usize> = (0..chars.len())
        .filter(|&at| can_anchor(&chars[at]))
        .collect();
    order.sort_by(|&a, &b| chars[a].origin_y.total_cmp(&chars[b].origin_y));
    work::add(order.len());
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for &at in &order {
        let starts = rows.last().and_then(|row| row.last()).is_none_or(|&last| {
            chars[at].origin_y - chars[last].origin_y > ROW_STEP * chars[last].size
        });
        if starts {
            rows.push(Vec::new());
        }
        if let Some(row) = rows.last_mut() {
            row.push(at);
        }
    }
    rows.into_iter()
        .map(|members| Row::of(chars, members))
        .collect()
}

struct Mark {
    shape: Shape,
    bounds: [f64; 4],
    ink: Option<Ink>,
    id: Option<PicId>,
}

impl Mark {
    fn of_dot(dot: &Dot) -> Option<Mark> {
        Some(Mark {
            shape: Shape::of(dot)?,
            bounds: [dot.x0, dot.y0, dot.x1, dot.y1],
            ink: Some(dot.ink),
            id: None,
        })
    }

    fn of_pic(pic: &Pic) -> Mark {
        Mark {
            shape: Shape::Picture,
            bounds: [pic.x0, pic.y0, pic.x1, pic.y1],
            ink: pic.ink.is_known().then_some(pic.ink),
            id: Some(pic.id.clone()),
        }
    }

    fn width(&self) -> f64 {
        self.bounds[2] - self.bounds[0]
    }

    fn height(&self) -> f64 {
        self.bounds[3] - self.bounds[1]
    }

    fn side(&self) -> f64 {
        self.width().max(self.height())
    }
}

struct Candidate {
    shape: Shape,
    anchor: usize,
    bounds: [f64; 4],
    size: f64,
    id: Option<PicId>,
    look: usize,
}

struct Walls {
    xs: Vec<(f64, f64, f64)>,
}

impl Walls {
    fn of(rulings: &[Ruling]) -> Walls {
        let mut xs: Vec<(f64, f64, f64)> = rulings
            .iter()
            .filter(|ruling| ruling.orientation == Orientation::Vertical)
            .filter(|ruling| {
                [ruling.at, ruling.from, ruling.to]
                    .iter()
                    .all(|v| v.is_finite())
            })
            .map(|ruling| (ruling.at, ruling.from, ruling.to))
            .collect();
        work::add(xs.len());
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        Walls { xs }
    }

    fn between(&self, left: f64, right: f64, y: f64) -> bool {
        let first = self.xs.partition_point(|wall| wall.0 < left);
        self.xs[first..]
            .iter()
            .take(MAX_WALL_PROBE)
            .take_while(|wall| wall.0 <= right)
            .any(|wall| wall.1 <= y && y <= wall.2)
    }
}

fn leading(chars: &[TextChar], rows: &[Row], at: usize, anchor: &TextChar) -> Option<f64> {
    let slack = COLUMN_TOLERANCE * anchor.size;
    let in_column = |row: &Row| {
        let after = row
            .members
            .partition_point(|&member| chars[member].x0 <= anchor.x0 + slack);
        after
            .checked_sub(1)
            .is_some_and(|last| chars[row.members[last]].x1 >= anchor.x0 - slack)
    };
    let here = rows[at].baseline;
    let above = rows[at + 1..]
        .iter()
        .take(MAX_ROW_PROBE)
        .find(|row| in_column(row))
        .map(|row| row.baseline - here);
    let below = rows[..at]
        .iter()
        .rev()
        .take(MAX_ROW_PROBE)
        .find(|row| in_column(row))
        .map(|row| here - row.baseline);
    work::add(MAX_ROW_PROBE.min(rows.len()));
    match (above, below) {
        (Some(above), Some(below)) => Some(above.min(below)),
        (one, other) => one.or(other),
    }
}

fn flush_under(marker_x: f64, text_x: f64, next_x: f64, slack: f64) -> bool {
    let off = (next_x - marker_x).abs();
    off <= slack && off < (next_x - text_x).abs()
}

fn continues_above(
    chars: &[TextChar],
    rows: &[Row],
    at: usize,
    marker_x: f64,
    anchor: usize,
    anchor_at: usize,
) -> bool {
    let text = &chars[anchor_at];
    let slack = COLUMN_TOLERANCE * text.size;
    let (left, right) = (marker_x - slack, text.x0 + slack);
    let above = rows[at + 1..]
        .iter()
        .take(MAX_ROW_PROBE)
        .find_map(|row| row.seg_over(left, right).map(|seg| (row, seg)));
    work::add(MAX_ROW_PROBE.min(rows.len()));
    let Some((row, seg)) = above else {
        return false;
    };
    let pitch = row.baseline - rows[at].baseline;
    let start = &chars[row.members[seg.first]];
    let head: String = row.members[seg.first..]
        .iter()
        .take(MARKER_PROBE)
        .map(|&member| &*chars[member].text)
        .collect();
    let flush = pitch > 0.0
        && pitch <= MAX_LINE_PITCH * text.size
        && flush_under(marker_x, text.x0, start.x0, slack)
        && !crate::list::is_marker_glyph(&start.text)
        && crate::list::Marker::parse(&head).is_none();
    if !flush {
        return false;
    }
    let near = at.saturating_sub(MAX_ROW_PROBE)..(at + 1 + MAX_ROW_PROBE).min(rows.len());
    work::add(near.len());
    let edge = rows[near]
        .iter()
        .filter_map(|row| row.seg_over(left, right))
        .fold(seg.end, |edge, seg| edge.max(seg.end));
    let word = rows[at].word_end[anchor] - marker_x;
    seg.end + SPACE * text.size + word > edge
}

fn candidate(
    chars: &[TextChar],
    inks: &[Ink],
    rows: &[Row],
    walls: &Walls,
    body: f64,
    mark: &Mark,
) -> Option<Candidate> {
    let [x0, y0, x1, y1] = mark.bounds;
    let side = mark.side();
    let center = (y0 + y1) / 2.0;
    if ![x0, x1, center].iter().all(|value| value.is_finite()) {
        return None;
    }
    let below = rows
        .partition_point(|row| row.baseline <= center)
        .checked_sub(1)?;
    let members = &rows[below].members;
    let first_right = members.partition_point(|&at| chars[at].x0 < x1 - MIN_SIDE * side);
    let anchor = *members.get(first_right)?;
    let size = chars[anchor].size;
    if crate::list::is_marker_glyph(&chars[anchor].text) {
        return None;
    }
    if let Some(ink) = mark.ink
        && !ink.matches(*inks.get(anchor)?)
    {
        return None;
    }
    let rise = center - chars[anchor].origin_y;
    let gap = chars[anchor].x0 - x1;
    let sized = if mark.shape == Shape::Picture {
        let room = leading(chars, rows, below, &chars[anchor]).unwrap_or(LONE_LINE_LEADING * size);
        side >= MIN_SIDE * size && y1 - y0 <= room
    } else {
        (MIN_SIDE * size..=MAX_SIDE * size).contains(&side)
    };
    let fits = size < HEADING_RATIO * body
        && sized
        && (MIN_RISE * size..=MAX_RISE * size).contains(&rise)
        && (MIN_GAP * size..=MARKER_GAP * size).contains(&gap);
    let starts_line = first_right
        .checked_sub(1)
        .is_none_or(|before| chars[members[before]].x1 < x0 - INLINE_GAP * size);
    let flowing = continues_above(chars, rows, below, x0, first_right, anchor);
    let walled = mark.shape == Shape::Picture && walls.between(x1, chars[anchor].x0, center);
    (fits && starts_line && !walled && !flowing).then_some(Candidate {
        shape: mark.shape,
        anchor,
        bounds: mark.bounds,
        size,
        id: mark.id.clone(),
        look: 0,
    })
}

fn side_of(dot: &Dot) -> f64 {
    (dot.x1 - dot.x0).max(dot.y1 - dot.y0)
}

fn holds(outer: &Dot, inner: &Dot) -> bool {
    outer.x0 <= inner.x0
        && outer.y0 <= inner.y0
        && outer.x1 >= inner.x1
        && outer.y1 >= inner.y1
        && side_of(outer) > NEST_RATIO * side_of(inner)
}

fn hollow(outer: &Dot, inner: &Dot) -> bool {
    outer.filled && !outer.stroked && inner.filled && !inner.stroked && inner.ink.is_white()
}

fn cell_of(dot: &Dot) -> (i64, i64) {
    (
        ((dot.x0 + dot.x1) / (2.0 * NEST_CELL)).floor() as i64,
        ((dot.y0 + dot.y1) / (2.0 * NEST_CELL)).floor() as i64,
    )
}

fn nested(dots: &[Dot]) -> Vec<bool> {
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (at, dot) in dots.iter().enumerate() {
        if [dot.x0, dot.y0, dot.x1, dot.y1]
            .iter()
            .all(|value| value.is_finite())
        {
            let cell = cells.entry(cell_of(dot)).or_default();
            if cell.len() < MAX_PER_CELL {
                cell.push(at);
            }
        }
    }
    work::add(dots.len() * 9);
    let mut marks = vec![false; dots.len()];
    for (at, dot) in dots.iter().enumerate() {
        let (column, row) = cell_of(dot);
        for near in (column - 1..=column + 1).flat_map(|c| (row - 1..=row + 1).map(move |r| (c, r)))
        {
            for &other in cells.get(&near).into_iter().flatten() {
                if !holds(&dots[other], dot) {
                    continue;
                }
                if hollow(&dots[other], dot) {
                    marks[at] = true;
                } else {
                    marks[at] = true;
                    marks[other] = true;
                }
            }
        }
    }
    marks
}

fn assign_looks(candidates: &mut [Candidate]) {
    let step = |value: f64| (value / PLACED_SIZE_STEP).round() as i64;
    let mut looks: HashMap<(PicId, i64, i64), usize> = HashMap::new();
    for candidate in candidates.iter_mut() {
        let Some(id) = candidate.id.clone() else {
            continue;
        };
        let key = (
            id,
            step(candidate.bounds[2] - candidate.bounds[0]),
            step(candidate.bounds[3] - candidate.bounds[1]),
        );
        let next = looks.len();
        candidate.look = *looks.entry(key).or_insert(next);
    }
    work::add(candidates.len());
}

fn in_columns(candidates: &mut [Candidate]) -> Vec<bool> {
    assign_looks(candidates);
    candidates.sort_by(|a, b| {
        a.shape
            .cmp(&b.shape)
            .then(a.look.cmp(&b.look))
            .then(a.bounds[0].total_cmp(&b.bounds[0]))
    });
    let mut keep = vec![false; candidates.len()];
    let mut start = 0;
    while start < candidates.len() {
        let mut end = start + 1;
        while end < candidates.len()
            && candidates[end].shape == candidates[start].shape
            && candidates[end].look == candidates[start].look
            && candidates[end].bounds[0] - candidates[end - 1].bounds[0]
                <= COLUMN_TOLERANCE * candidates[end].size
        {
            end += 1;
        }
        let needed = if candidates[start].shape == Shape::Picture {
            MIN_PICS
        } else {
            2
        };
        if end - start >= needed {
            keep[start..end].fill(true);
        }
        start = end;
    }
    keep
}

/// Puts the bullet glyph a list item is marked with in front of the text of its line when the
/// page draws that bullet as a small shape instead of a glyph, as browsers do for the bullets of
/// a list. A shape counts as a bullet when it is about as high as the middle of a letter, sits
/// just left of the first glyph of a line with nothing near it on its left, is painted in the
/// color of that glyph, and shares its column with another shape of its kind on the page. A
/// shape in front of text larger than the body of the page leads a heading and is no bullet, and
/// neither is a shape in front of a glyph that is a list marker already. A shape that holds a
/// smaller one or sits inside a larger one is a check box or a radio button, not a bullet, unless
/// it is only filled and the smaller one is only filled in white, the color of the paper, which
/// makes a hollow bullet that counts as the one bullet of the larger shape.
/// A shape or image is no bullet when the line right above it in its column, at the pace of
/// running text, carries no marker, starts at the shape's own x, and is full, so that the shape
/// and the first word after it would not have fitted on that line: the shape then sits inside a
/// paragraph that wrapped, as an inline picture does. The last line of the item before a bullet
/// is usually short, and the first item has no line above.
/// A small image the page places counts the same way, no higher than the leading of its line, and
/// it needs another placement of the same image at the same size in its column, no ruled cell wall between it and the
/// text, and, for a stencil mask, the color of the glyph. The pixels are never read.
/// `inks` holds the color of each glyph of `chars`.
pub(crate) fn insert(
    chars: Vec<TextChar>,
    inks: &[Ink],
    dots: &[Dot],
    pics: &[Pic],
    rulings: &[Ruling],
) -> Vec<TextChar> {
    work::add(dots.len() + pics.len());
    if dots.is_empty() && pics.is_empty() {
        return chars;
    }
    let rows = rows_of(&chars);
    let body = body_size(&chars);
    let boxed = nested(dots);
    let walls = if pics.is_empty() {
        Walls { xs: Vec::new() }
    } else {
        Walls::of(rulings)
    };
    let marks = dots
        .iter()
        .zip(boxed)
        .filter(|(dot, boxed)| !boxed && dot.is_squarish())
        .filter_map(|(dot, _)| Mark::of_dot(dot))
        .chain(pics.iter().map(Mark::of_pic));
    let mut found: Vec<Candidate> = marks
        .filter_map(|mark| candidate(&chars, inks, &rows, &walls, body, &mark))
        .collect();
    work::add(found.len());
    found.sort_by_key(|found| found.anchor);
    found.dedup_by_key(|found| found.anchor);
    let keep = in_columns(&mut found);
    let mut placed: Vec<Candidate> = found
        .into_iter()
        .zip(keep)
        .filter_map(|(found, keep)| keep.then_some(found))
        .collect();
    if placed.is_empty() {
        return chars;
    }
    placed.sort_by_key(|found| found.anchor);
    work::add(chars.len() + placed.len());
    let font = Arc::new(FontStyle::bullet());
    let mut out = Vec::with_capacity(chars.len() + placed.len());
    let mut next = placed.iter().peekable();
    for (at, char) in chars.into_iter().enumerate() {
        while let Some(found) = next.next_if(|found| found.anchor == at) {
            out.push(TextChar {
                text: found.shape.glyph().into(),
                x0: found.bounds[0],
                y0: found.bounds[1],
                x1: found.bounds[2],
                y1: found.bounds[3],
                origin_x: found.bounds[0],
                origin_y: char.origin_y,
                size: char.size,
                direction: Direction::Rightward,
                vertical: false,
                font: Arc::clone(&font),
                link: None,
                run: char.run,
                apart: false,
                annotation: char.annotation,
            });
        }
        out.push(char);
    }
    out
}

#[cfg(test)]
#[path = "bullets.test.rs"]
mod tests;
