use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::lines::Mono;
use crate::list::Marker;
use crate::text::Direction;
use crate::work;

pub(super) const SAME_ROW: f64 = 0.3;
pub(super) const MAX_STEP: f64 = 2.6;
const SAME_SIZE: f64 = 1.08;
pub(super) const SAME_PITCH: f64 = 0.05;
pub(super) const ON_GRID: f64 = 0.12;
const MAX_JOIN_COLUMNS: f64 = 12.0;
const OPEN_GROUPS: usize = 32;
const RECENT_PROSE: usize = 32;
const MAX_BODY_RATIO: f64 = 1.1;
const MIN_PROSE_CHARS: usize = 60;
const MIN_PROSE_LINES: usize = 2;
const TAIL_PITCH: f64 = 1.55;
const SYMBOLS: &str = "{}[]();=<>\\$|`";
pub(super) const CODE_ONLY: &str = ";{}`";
const MIN_INDENT: f64 = 2.0;
const MIN_INDENTED_LINES: usize = 2;
const BLANK_STEPS: f64 = 2.0;

struct Seg {
    parts: Vec<usize>,
    rect: Rect,
    baseline: f64,
    size: f64,
    mono: Option<Mono>,
}

struct Group {
    segs: Vec<Seg>,
    rect: Rect,
    last: f64,
    size: f64,
    pitch: f64,
    unit: f64,
    closed: bool,
    below_prose: Option<(f64, f64)>,
}

fn candidate(line: &Line) -> bool {
    line.typed()
}

fn rounded_size(size: f64) -> i64 {
    (size * 2.0).round() as i64
}

fn body_size(lines: &[Line], contrast: bool) -> f64 {
    let mut weights: Vec<(i64, usize)> = Vec::new();
    for line in lines.iter().filter(|line| !contrast || line.mono.is_none()) {
        let key = rounded_size(line.size);
        let weight = line.text.chars().count();
        match weights.iter_mut().find(|(seen, _)| *seen == key) {
            Some((_, total)) => *total += weight,
            None => weights.push((key, weight)),
        }
    }
    weights
        .into_iter()
        .max_by_key(|&(key, weight)| (weight, key))
        .map_or(0.0, |(key, _)| key as f64 / 2.0)
}

fn rows(lines: &[Line]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| {
        lines[b]
            .baseline
            .total_cmp(&lines[a].baseline)
            .then(lines[a].rect.x0.total_cmp(&lines[b].rect.x0))
    });
    work::add(lines.len());
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for at in order {
        let line = &lines[at];
        match rows.last_mut() {
            Some(row)
                if (lines[row[0]].baseline - line.baseline).abs()
                    <= SAME_ROW * line.size.max(lines[row[0]].size) =>
            {
                row.push(at)
            }
            _ => rows.push(vec![at]),
        }
    }
    for row in &mut rows {
        row.sort_by(|&a, &b| lines[a].rect.x0.total_cmp(&lines[b].rect.x0));
    }
    rows
}

fn seg_of(lines: &[Line], at: usize) -> Seg {
    let line = &lines[at];
    Seg {
        parts: vec![at],
        rect: line.rect,
        baseline: line.baseline,
        size: line.size,
        mono: line.mono.as_deref().cloned(),
    }
}

fn spaced(left: &Mono, right: &Mono) -> Option<usize> {
    if (left.pitch - right.pitch).abs() > SAME_PITCH * left.pitch {
        return None;
    }
    let columns = (right.x0 - left.x0) / left.pitch;
    let whole = columns.round();
    let near = (columns - whole).abs() <= ON_GRID;
    let gap = whole - left.cells as f64;
    (near && (0.0..=MAX_JOIN_COLUMNS).contains(&gap)).then_some(whole as usize)
}

fn join_row(lines: &[Line], row: &[usize]) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::with_capacity(row.len());
    for &at in row {
        let line = &lines[at];
        let mut seg = seg_of(lines, at);
        if !candidate(line) {
            seg.mono = None;
        }
        if let Some(last) = segs.last_mut()
            && let (Some(left), Some(right)) = (last.mono.as_mut(), seg.mono.as_ref())
            && let Some(column) = spaced(left, right)
        {
            left.text
                .extend(std::iter::repeat_n(' ', column - left.cells));
            left.text.push_str(&right.text);
            left.cells = column + right.cells;
            left.listed |= right.listed;
            last.parts.push(at);
            last.rect = last.rect.union(line.rect);
            continue;
        }
        segs.push(seg);
    }
    segs
}

fn open_group(seg: Seg, above: Option<(f64, f64)>) -> Group {
    let pitch = seg.mono.as_ref().map_or(0.0, |mono| mono.pitch);
    Group {
        rect: seg.rect,
        last: seg.baseline,
        size: seg.size,
        pitch,
        unit: f64::INFINITY,
        closed: false,
        below_prose: above,
        segs: vec![seg],
    }
}

fn joins(group: &Group, seg: &Seg, pitch: f64) -> Option<f64> {
    let step = group.last - seg.baseline;
    let size = group.size.max(seg.size).max(1.0);
    let ratio = group.size.max(seg.size) / group.size.min(seg.size).max(0.01);
    (!group.closed
        && step > SAME_ROW * size
        && (step <= MAX_STEP * size
            || group.unit.is_finite() && (step / group.unit).round() <= BLANK_STEPS)
        && ratio <= SAME_SIZE
        && (group.pitch - pitch).abs() <= SAME_PITCH * group.pitch
        && group.rect.horizontal_overlap(&seg.rect) > 0.0)
        .then_some(step)
}

fn sweep(lines: &[Line]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut prose_lines: Vec<(Rect, f64, f64)> = Vec::new();
    for row in rows(lines) {
        for seg in join_row(lines, &row) {
            work::add(groups.len().min(OPEN_GROUPS) + RECENT_PROSE + 1);
            let Some(pitch) = seg.mono.as_ref().map(|mono| mono.pitch) else {
                for group in groups.iter_mut().rev().take(OPEN_GROUPS) {
                    if group.rect.horizontal_overlap(&seg.rect) > 0.0 {
                        group.closed = true;
                    }
                }
                prose_lines.push((seg.rect, seg.baseline, seg.size));
                continue;
            };
            let target = groups
                .iter()
                .enumerate()
                .rev()
                .take(OPEN_GROUPS)
                .filter_map(|(at, group)| joins(group, &seg, pitch).map(|step| (at, step)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match target {
                Some((at, step)) => {
                    let group = &mut groups[at];
                    group.unit = group.unit.min(step);
                    group.rect = group.rect.union(seg.rect);
                    group.last = seg.baseline;
                    group.segs.push(seg);
                }
                None => {
                    let above = prose_lines
                        .iter()
                        .rev()
                        .take(RECENT_PROSE)
                        .find(|(rect, _, _)| rect.horizontal_overlap(&seg.rect) > 0.0)
                        .map(|&(_, baseline, size)| (baseline - seg.baseline, size));
                    groups.push(open_group(seg, above));
                }
            }
        }
    }
    groups
}

fn lettered(group: &Group) -> bool {
    group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref())
        .any(|mono| mono.text.chars().any(char::is_alphabetic))
}

fn coded(group: &Group) -> bool {
    indented(group) || symbolic(group)
}

fn symbolic(group: &Group) -> bool {
    let marked = group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref())
        .filter(|mono| mono.text.chars().any(|char| SYMBOLS.contains(char)))
        .count();
    marked >= 1 && marked * 3 >= group.segs.len()
}

fn deeper(from: f64, to: f64, pitch: f64) -> bool {
    let columns = (to - from) / pitch;
    columns >= MIN_INDENT - ON_GRID && (columns - columns.round()).abs() <= ON_GRID
}

fn indented(group: &Group) -> bool {
    if group.pitch <= 0.0 {
        return false;
    }
    let monos: Vec<&Mono> = group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref())
        .collect();
    let left = monos
        .iter()
        .map(|mono| mono.x0)
        .fold(f64::INFINITY, f64::min);
    let deep = monos
        .iter()
        .filter(|mono| deeper(left, mono.x0, group.pitch))
        .count();
    let opened = monos.windows(2).any(|pair| {
        pair[0].text.trim_end().ends_with(':') && deeper(pair[0].x0, pair[1].x0, group.pitch)
    });
    deep >= MIN_INDENTED_LINES || opened
}

fn edge_of_column(group: &Group, lines: &[Line]) -> bool {
    work::add(lines.len());
    let left = lines
        .iter()
        .filter(|line| line.mono.is_none() && line.rect.horizontal_overlap(&group.rect) > 0.0)
        .map(|line| line.rect.x0)
        .fold(f64::INFINITY, f64::min);
    left.is_finite() && group.rect.x0 - left <= group.pitch
}

fn marked_as_code(group: &Group) -> bool {
    group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref())
        .any(|mono| {
            mono.text.contains(|char| CODE_ONLY.contains(char)) || mono.text.starts_with("$ ")
        })
}

fn listed(group: &Group, lines: &[Line]) -> bool {
    let items = group
        .segs
        .iter()
        .filter(|seg| Marker::parse(&lines[seg.parts[0]].text).is_some())
        .count();
    items * 2 >= group.segs.len()
}

fn tail_of_paragraph(group: &Group) -> bool {
    let size = group.size;
    group.below_prose.is_some_and(|(step, above)| {
        step <= TAIL_PITCH * size.max(above)
            && size.max(above) / size.min(above).max(0.01) <= SAME_SIZE
    })
}

fn broken_by_choice(group: &Group) -> bool {
    let monos: Vec<(&Seg, &Mono)> = group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref().map(|mono| (seg, mono)))
        .collect();
    let right = |mono: &Mono| mono.x0 + mono.cells as f64 * group.pitch;
    let margin = monos
        .iter()
        .map(|(_, mono)| right(mono))
        .fold(f64::NEG_INFINITY, f64::max);
    let pitch_of_line = monos
        .windows(2)
        .map(|pair| pair[0].0.baseline - pair[1].0.baseline)
        .filter(|step| *step > 0.0)
        .fold(f64::INFINITY, f64::min);
    if !pitch_of_line.is_finite() {
        return false;
    }
    let (mut chosen, mut breaks) = (0usize, 0usize);
    for pair in monos.windows(2) {
        let (above, below) = (pair[0], pair[1]);
        let blank = ((above.0.baseline - below.0.baseline) / pitch_of_line).round() >= 2.0;
        let word = below
            .1
            .text
            .split(' ')
            .next()
            .map_or(0, |word| word.chars().count());
        let room = margin - right(above.1) + ON_GRID * group.pitch;
        let fits = (1 + word) as f64 * group.pitch <= room;
        let closed = above.1.text.ends_with(|char| CODE_ONLY.contains(char));
        breaks += 1;
        chosen += usize::from((fits || closed) && !blank);
    }
    breaks > 0 && chosen * 2 > breaks
}

fn evident(group: &Group) -> bool {
    group
        .segs
        .iter()
        .filter_map(|seg| seg.mono.as_ref())
        .any(|mono| mono.listed)
}

fn keeps(group: &Group, lines: &[Line], body: f64, contrast: bool) -> bool {
    let single = group.segs.len() == 1;
    let bold = single && lines[group.segs[0].parts[0]].font.bold;
    let proven = evident(group);
    lettered(group)
        && (proven || (coded(group) && (contrast || broken_by_choice(group))))
        && group.size <= MAX_BODY_RATIO * body
        && !listed(group, lines)
        && !(single && (bold || tail_of_paragraph(group)))
        && !(single && !proven && !marked_as_code(group) && !edge_of_column(group, lines))
}

fn block_of(group: Group, lines: &mut [Option<Line>]) -> TextBlock {
    let mut rect = group.rect;
    let mut rows = Vec::with_capacity(group.segs.len());
    for seg in group.segs {
        let mut parts = seg.parts.into_iter();
        let Some(mut line) = parts.next().and_then(|at| lines[at].take()) else {
            continue;
        };
        for at in parts {
            if let Some(next) = lines[at].take() {
                line = line.joined_with(&next);
            }
        }
        line.rect = seg.rect;
        line.mono = seg.mono.map(Box::new);
        rect = rect.union(seg.rect);
        rows.push(line);
    }
    TextBlock {
        lines: rows,
        rect,
        tilted: false,
        direction: Direction::Rightward,
        mirrored: false,
        figure: false,
        code: true,
        entry: None,
        right_margin: None,
        captions: false,
        vertical: false,
    }
}

/// Whether the lines hold prose that is not set in a fixed font, enough to tell the body of the
/// page from a listing by its face.
pub(super) fn has_prose(lines: &[Line]) -> bool {
    let prose: Vec<&Line> = lines.iter().filter(|line| line.mono.is_none()).collect();
    let chars: usize = prose.iter().map(|line| line.text.chars().count()).sum();
    chars >= MIN_PROSE_CHARS && prose.len() >= MIN_PROSE_LINES
}

/// Takes the listings out of the lines of a page, each a block of the lines that run one under
/// the other, and leaves the other lines.
///
/// A listing is a run of lines whose glyphs that show ink are all in a monospace font at one
/// advance, the lines a little more than a line pitch apart, or a few pitches where blank lines
/// fall, or up to two of the smallest steps already in the listing, overlapping across, and of one size and one advance, with no line of any other kind
/// between two of them. A line that a gap wider than a word space cut in two on the page is
/// whole again when the gap fills whole columns of its grid. A listing holds a letter, and
/// either a bracket, a semicolon, an equals sign, an angle bracket, a backslash, a dollar sign,
/// a bar, or a backtick in at least a third of its lines, or indentation, which is two lines that
/// start two columns or more right of the left edge of the block on its grid, or a line that ends
/// in a colon followed by one two columns or more right of it. It is no larger than the body of
/// the page, is no list of items, and, when it is one line, is neither bold nor the tail of the
/// paragraph above it, and starts at the left edge of the prose it lies across or holds a
/// semicolon, a brace, a backtick, or a leading dollar sign and space. A page with less than two
/// lines and sixty characters of other text has a listing only where most of the line breaks
/// of the block are the writer's, so a page typed in one fixed font reads as prose. A group with
/// a line that the aligned-column pass marked as code, because a column of it opens with one
/// comment mark or one operator, is a listing without the symbol, indentation, and prose tests.
pub(crate) fn detect(lines: Vec<Line>) -> (Vec<TextBlock>, Vec<Line>) {
    if !lines.iter().any(candidate) {
        return (Vec::new(), lines);
    }
    work::add(lines.len());
    let contrast = has_prose(&lines);
    let body = body_size(&lines, contrast);
    let groups: Vec<Group> = sweep(&lines)
        .into_iter()
        .filter(|group| keeps(group, &lines, body, contrast))
        .collect();
    if groups.is_empty() {
        return (Vec::new(), lines);
    }
    let mut slots: Vec<Option<Line>> = lines.into_iter().map(Some).collect();
    let blocks = groups
        .into_iter()
        .map(|group| block_of(group, &mut slots))
        .collect();
    (blocks, slots.into_iter().flatten().collect())
}

#[cfg(test)]
#[path = "code.test.rs"]
mod tests;
