use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::aligned::MAX_LINE_PITCH;
use crate::layout::figures::is_numeric;
use crate::layout::figures::word_count;
use crate::list::Marker;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::text::ink::Ink;
use crate::work;

const MAX_SWATCHES: usize = 512;
const MAX_SCAN: usize = 32;
const MAX_ENTRY_WORDS: usize = 8;
const SWATCH_HEIGHT: (f64, f64) = (0.4, 1.6);
const SWATCH_WIDTH: (f64, f64) = (0.4, 3.0);
const MIN_SQUARENESS: f64 = 0.6;
const LABEL_GAP: (f64, f64) = (-0.25, 2.0);
const SAME_COLUMN: f64 = 0.3;
const SAME_ROW: f64 = 0.3;
const COLUMN_PITCH: (f64, f64) = (0.9, 3.0);
const ROW_GAP: (f64, f64) = (0.5, 5.0);
const STEADY: f64 = 0.3;
const ROW_BUCKET: f64 = 0.5;
const MIN_ENTRIES: usize = 2;
const MAX_WRAP: usize = 3;
const WRAP_EDGE: f64 = 0.5;

/// A run of small filled boxes or markers of at least two inks, each followed by a short line,
/// that stack at a steady pitch in one column or sit in one row at a steady gap, as the key of a
/// chart does.
#[derive(Clone, Debug)]
pub(super) struct Legend {
    pub(super) rect: Rect,
    pub(super) lines: Vec<usize>,
    pub(super) swatch: Rect,
    pub(super) boxes: usize,
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    swatch: Rect,
    boxed: bool,
    ink: Ink,
    filled: bool,
    line: usize,
    gap: f64,
    order: usize,
}

fn rect_of(drawing: &Drawing) -> Rect {
    Rect {
        x0: drawing.x0,
        y0: drawing.y0,
        x1: drawing.x1,
        y1: drawing.y1,
    }
}

fn middle(rect: &Rect) -> (f64, f64) {
    ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0)
}

fn is_swatch(rect: &Rect, unit: f64) -> bool {
    let (width, height) = (rect.width(), rect.height());
    (SWATCH_HEIGHT.0 * unit..=SWATCH_HEIGHT.1 * unit).contains(&height)
        && (SWATCH_WIDTH.0 * unit..=SWATCH_WIDTH.1 * unit).contains(&width)
}

fn is_marker(drawing: &Drawing, unit: f64) -> bool {
    let (width, height) = (drawing.x1 - drawing.x0, drawing.y1 - drawing.y0);
    drawing.kind == DrawingKind::Bent
        && is_swatch(&rect_of(drawing), unit)
        && width.min(height) >= MIN_SQUARENESS * width.max(height)
}

fn is_handle(drawing: &Drawing, unit: f64) -> bool {
    let (width, height) = (drawing.x1 - drawing.x0, drawing.y1 - drawing.y0);
    drawing.kind == DrawingKind::Straight
        && height < SWATCH_HEIGHT.0 * unit
        && (SWATCH_WIDTH.0 * unit..=SWATCH_WIDTH.1 * unit).contains(&width)
}

fn is_entry(line: &Line) -> bool {
    !line.text.trim().is_empty()
        && word_count(&line.text) <= MAX_ENTRY_WORDS
        && Marker::parse(&line.text).is_none()
}

fn entries_of(
    swatches: &[(Rect, Ink, bool, bool)],
    lines: &[Line],
    by_height: &[(f64, usize)],
    unit: f64,
) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    for (order, &(ref swatch, ink, boxed, filled)) in swatches.iter().enumerate() {
        let height = middle(swatch).1;
        let from = by_height.partition_point(|&(at, _)| at < height - unit);
        let window = by_height[from..]
            .iter()
            .take_while(|&&(at, _)| at <= height + unit)
            .take(MAX_SCAN);
        let mut best: Option<Entry> = None;
        for &(_, at) in window {
            work::add(1);
            let line = &lines[at];
            let gap = line.rect.x0 - swatch.x1;
            let level = (line.rect.y0..=line.rect.y1).contains(&height);
            let near = (LABEL_GAP.0 * unit..=LABEL_GAP.1 * unit).contains(&gap);
            if level && near && best.is_none_or(|held| gap < held.gap) {
                best = Some(Entry {
                    swatch: *swatch,
                    boxed,
                    ink,
                    filled,
                    line: at,
                    gap,
                    order,
                });
            }
        }
        found.extend(best);
    }
    found.sort_by_key(|entry| std::cmp::Reverse(entry.order));
    let mut held: Vec<Option<usize>> = vec![None; lines.len()];
    let mut kept: Vec<Entry> = Vec::new();
    for entry in found {
        match held[entry.line] {
            None => {
                held[entry.line] = Some(kept.len());
                kept.push(entry);
            }
            Some(at) if outranks(&entry, &kept[at]) => kept[at] = entry,
            Some(_) => {}
        }
    }
    kept
}

fn outranks(entry: &Entry, held: &Entry) -> bool {
    let (outer, inner) = (&entry.swatch, &held.swatch);
    let encloses = outer.x0 <= inner.x0
        && outer.y0 <= inner.y0
        && outer.x1 >= inner.x1
        && outer.y1 >= inner.y1;
    if outer == inner {
        entry.filled && !held.filled
    } else {
        encloses
    }
}

fn wraps(above: &Line, below: &Line) -> bool {
    let pitch = above.baseline - below.baseline;
    pitch > SAME_ROW * above.size
        && pitch <= MAX_LINE_PITCH * above.size
        && (above.rect.x0 - below.rect.x0).abs() <= WRAP_EDGE * above.size
        && !below.text.split_whitespace().all(is_numeric)
}

fn wrapped(
    from: usize,
    lines: &[Line],
    by_height: &[(f64, usize)],
    taken: &mut [bool],
) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut last = from;
    while chain.len() < MAX_WRAP {
        let above = &lines[last];
        let level = middle(&above.rect).1;
        let below = by_height.partition_point(|&(at, _)| at < level);
        work::add(MAX_SCAN);
        let next = by_height[..below]
            .iter()
            .rev()
            .take(MAX_SCAN)
            .take_while(|&&(at, _)| level - at <= 2.0 * above.size)
            .map(|&(_, at)| at)
            .find(|&at| !taken[at] && wraps(above, &lines[at]));
        let Some(next) = next else {
            break;
        };
        taken[next] = true;
        chain.push(next);
        last = next;
    }
    chain
}

fn steady(a: f64, b: f64) -> bool {
    (a - b).abs() <= STEADY * a.max(b)
}

fn split_by<K: Fn(&Entry) -> f64>(entries: &mut [Entry], key: K, reach: f64) -> Vec<&mut [Entry]> {
    entries.sort_by(|a, b| key(a).total_cmp(&key(b)));
    let mut groups = Vec::new();
    let mut rest = entries;
    while let Some(first) = rest.first() {
        let start = key(first);
        let end = rest
            .iter()
            .position(|entry| key(entry) - start > reach)
            .unwrap_or(rest.len());
        let (group, tail) = rest.split_at_mut(end);
        groups.push(group);
        rest = tail;
    }
    groups
}

fn runs_of<G: Fn(&Entry, &Entry) -> Option<f64>>(group: &[Entry], step: G) -> Vec<Vec<Entry>> {
    let mut runs: Vec<Vec<Entry>> = Vec::new();
    let mut first_step: Option<f64> = None;
    for &entry in group {
        let last = runs.last().and_then(|run| run.last()).copied();
        let next = last.and_then(|last| step(&last, &entry));
        match (next, first_step) {
            (Some(next), Some(first)) if steady(next, first) => {
                runs.last_mut().unwrap().push(entry);
            }
            (Some(next), None) => {
                first_step = Some(next);
                runs.last_mut().unwrap().push(entry);
            }
            _ => {
                first_step = None;
                runs.push(vec![entry]);
            }
        }
    }
    runs.retain(|run| run.len() >= MIN_ENTRIES && tells_apart(run));
    runs
}

fn tells_apart(run: &[Entry]) -> bool {
    run.iter().any(|entry| !entry.ink.matches(run[0].ink))
}

fn legend_of(run: &[Entry], lines: &[Line]) -> Legend {
    let swatch = run.iter().map(|entry| entry.swatch).reduce(Rect::union);
    let rect = run
        .iter()
        .map(|entry| lines[entry.line].rect)
        .fold(swatch.unwrap_or_default(), Rect::union);
    Legend {
        rect,
        lines: run.iter().map(|entry| entry.line).collect(),
        swatch: swatch.unwrap_or_default(),
        boxes: run.iter().filter(|entry| entry.boxed).count(),
    }
}

/// Finds the legends among `lines`: runs of at least two small filled boxes or markers, such as
/// dots, triangles, and crosses, of different inks, about as tall as a line of text, each with a
/// short line that starts just right of it, that stack in one column at a steady pitch or sit in
/// one row at a steady gap. `unit` is the line height of the page.
pub(super) fn find(drawings: &[Drawing], lines: &[Line], unit: f64) -> Vec<Legend> {
    work::add(drawings.len());
    let swatches: Vec<(Rect, Ink, bool, bool)> = drawings
        .iter()
        .map(|drawing| {
            let boxed = match drawing.kind {
                DrawingKind::Solid => is_swatch(&rect_of(drawing), unit),
                DrawingKind::Bent => is_marker(drawing, unit),
                _ => false,
            };
            (drawing, boxed)
        })
        .filter(|&(drawing, boxed)| boxed || is_handle(drawing, unit))
        .map(|(drawing, boxed)| (rect_of(drawing), drawing.ink, boxed, drawing.filled))
        .collect();
    if swatches.len() < MIN_ENTRIES {
        return Vec::new();
    }
    work::add(lines.len());
    let mut by_height: Vec<(f64, usize)> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| is_entry(line))
        .map(|(at, line)| (middle(&line.rect).1, at))
        .collect();
    by_height.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut entries = entries_of(&swatches, lines, &by_height, unit);
    entries.truncate(MAX_SWATCHES);
    work::add(entries.len());
    let mut legends: Vec<Legend> = Vec::new();
    let mut loose: Vec<Entry> = Vec::new();
    let mut used = vec![false; lines.len()];
    for group in split_by(&mut entries, |entry| entry.swatch.x0, SAME_COLUMN * unit) {
        group.sort_by(|a, b| middle(&b.swatch).1.total_cmp(&middle(&a.swatch).1));
        let runs = runs_of(group, |above, below| {
            let pitch = middle(&above.swatch).1 - middle(&below.swatch).1;
            (COLUMN_PITCH.0 * unit..=COLUMN_PITCH.1 * unit)
                .contains(&pitch)
                .then_some(pitch)
        });
        for run in &runs {
            legends.push(legend_of(run, lines));
            for entry in run {
                used[entry.line] = true;
            }
        }
        loose.extend(group.iter().filter(|entry| !used[entry.line]).copied());
    }
    for group in split_by(&mut loose, |entry| middle(&entry.swatch).1, SAME_ROW * unit) {
        group.sort_by(|a, b| a.swatch.x0.total_cmp(&b.swatch.x0));
        for run in runs_of(group, |before, after| {
            let gap = after.swatch.x0 - lines[before.line].rect.x1;
            (ROW_GAP.0 * unit..=ROW_GAP.1 * unit)
                .contains(&gap)
                .then_some(gap)
        }) {
            legends.push(legend_of(&run, lines));
        }
    }
    let mut taken = vec![false; lines.len()];
    for legend in &legends {
        for &at in &legend.lines {
            taken[at] = true;
        }
    }
    for legend in &mut legends {
        let mut all = Vec::with_capacity(legend.lines.len());
        for &at in &legend.lines {
            all.push(at);
            all.extend(wrapped(at, lines, &by_height, &mut taken));
        }
        legend.rect = all
            .iter()
            .map(|&at| lines[at].rect)
            .fold(legend.rect, Rect::union);
        legend.lines = all;
    }
    let row = |legend: &Legend| (middle(&legend.rect).1 / (unit * ROW_BUCKET)).round();
    legends.sort_by(|a, b| {
        row(b)
            .total_cmp(&row(a))
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    legends
}
