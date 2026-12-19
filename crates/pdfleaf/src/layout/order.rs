use crate::layout::Block;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::list::Lane;
use crate::list::counted_lanes;
use crate::work;
use std::cmp::Ordering;
use std::collections::HashMap;

const MIN_COLUMN_GAP: f64 = 0.8;
const NARROW_GAP: f64 = 0.3;
const MIN_GRID_ROWS: usize = 2;
const EDGE_TOLERANCE: f64 = 0.5;
const GUTTER_LINES: usize = 3;
const GUTTER_SHARE: (usize, usize) = (1, 2);
const MAX_DEPTH: usize = 64;
const SAME_BASELINE: f64 = 0.4;
const MIN_SHARED_ROWS: usize = 3;
const MIN_UNEVEN_ROWS: usize = 2;
const SHARED_ROWS_SHARE: (usize, usize) = (3, 4);

/// One unit to put in reading order: a block of text or a table, or the panels of a grid, which
/// stand for the box of the grid at index `at` of the panel groups of the page. A `Placed` block
/// is text of a mirrored group, laid out in a frame of its own, that takes its place by its box
/// on the page and shows no line to the ordering. An `Obstacle` is the box of a free picture,
/// which takes up room in the cut and is dropped from the order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Block(Block),
    Placed(TextBlock),
    Panels { at: usize, rect: Rect },
    Obstacle(Rect),
}

impl Item {
    pub(crate) fn rect(&self) -> Rect {
        match self {
            Item::Block(block) => block.rect(),
            Item::Placed(block) => block.page_rect(),
            Item::Panels { rect, .. } | Item::Obstacle(rect) => *rect,
        }
    }

    pub(crate) fn as_text(&self) -> Option<&TextBlock> {
        match self {
            Item::Block(block) => block.as_text(),
            Item::Placed(_) | Item::Panels { .. } | Item::Obstacle(_) => None,
        }
    }
}

/// Puts blocks in reading order with a recursive XY cut: a region splits at its leftmost
/// vertical gap that no block crosses and that is a column gap, giving columns read left to
/// right, and where it has no such gap, into its bands between horizontal gaps, read top to
/// bottom. Consecutive bands that share a column gap with prose wrapping at it are cut into
/// columns together, so two columns above or below a full-width figure read column by column.
/// A band whose own column gap a block of the bands above it reaches over starts a new run of
/// bands, so column headings under a centred title open their columns.
/// The lines that start at the right edge of a gap count only against the blocks that could
/// have started there: a block none of whose lines starts at the edge, and which starts inside
/// the extent of the column that is flush at it, as an indented quotation often does, is set in
/// and counts for nothing.
/// A gap is a column gap when it is wider than four fifths of the font size, or when it is
/// narrower and lines of prose wrap at its left edge and start at its right edge. When `rows`
/// is set, a region whose blocks on the two sides of a gap start on shared baselines, as the
/// terms and descriptions of a list do, or whose bands hold a cell on each side that start and
/// end together, is read row by row. Where every block that faces another across a gap starts
/// with a numbered marker, and pairs of blocks whose markers are of one lane count on along a
/// baseline more often than down each side in at least two rows, the blocks are a grid of
/// choices and read row by row, and the parts cut above and below its rows keep that reading
/// while the blocks that face each other in them still start with a marker. Where the markers
/// count on down each side more often, they read by columns whatever the baselines say.
pub(crate) fn reading_order(blocks: Vec<Item>, rows: bool) -> Vec<Item> {
    let mut ordered = Vec::with_capacity(blocks.len());
    cut(blocks, rows, Held::Free, 0, &mut ordered);
    ordered.retain(|item| !is_obstacle(item));
    ordered
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Free,
    Rows,
    Choices,
}

enum Slice {
    Columns(Vec<Item>, f64),
    Rest(Vec<Item>),
}

fn cut(blocks: Vec<Item>, rows: bool, held: Held, depth: usize, ordered: &mut Vec<Item>) {
    work::add(blocks.len());
    if blocks.len() <= 1 || depth >= MAX_DEPTH {
        ordered.extend(sorted(blocks));
        return;
    }
    let size = typical_size(&blocks);
    let blocks = without_slivers(blocks, size);
    let columns = gutter(&blocks, size);
    let blocks = match columns {
        None => match around_obstacle(blocks, size) {
            Around::Parts(parts) => {
                for part in parts {
                    cut(part, rows, Held::Free, depth + 1, ordered);
                }
                return;
            }
            Around::Open(text) => return cut(text, rows, held, depth + 1, ordered),
            Around::Same(blocks) => blocks,
        },
        Some(_) => blocks,
    };
    let bands = first_gap(
        blocks
            .iter()
            .map(|block| (-block.rect().y1, -block.rect().y0)),
        0.0,
    )
    .map(|edge| -edge);
    let mut by_rows = false;
    let mut led = false;
    if let (true, Some(_), Some(x)) = (rows, bands, columns) {
        let numbers = numbering(&blocks, x, size);
        led = numbers.led;
        by_rows = match numbers.order {
            Ordering::Equal => {
                (held == Held::Choices && led) || shares_rows(&blocks, x, size, held != Held::Free)
            }
            counted => counted.is_gt(),
        };
    }
    if let (Some(x), false) = (columns, by_rows) {
        cut_at(blocks, x, rows, depth, ordered);
        return;
    }
    let Some(y) = bands else {
        ordered.extend(sorted(blocks));
        return;
    };
    let blocks = if by_rows {
        blocks
    } else {
        match slices(blocks, rows) {
            Ok(slices) => {
                for slice in slices {
                    match slice {
                        Slice::Columns(blocks, x) => cut_at(blocks, x, rows, depth, ordered),
                        Slice::Rest(blocks) => cut(blocks, rows, Held::Free, depth + 1, ordered),
                    }
                }
                return;
            }
            Err(blocks) if blocks.iter().any(is_obstacle) => {
                let blocks = blocks
                    .into_iter()
                    .filter(|block| !is_obstacle(block))
                    .collect();
                return cut(blocks, rows, held, depth + 1, ordered);
            }
            Err(blocks) => blocks,
        }
    };
    let (below, above) = blocks.into_iter().partition(|block| block.rect().y1 <= y);
    let held = match (by_rows, led) {
        (false, _) => Held::Free,
        (true, false) => Held::Rows,
        (true, true) => Held::Choices,
    };
    cut(above, rows, held, depth + 1, ordered);
    cut(below, rows, held, depth + 1, ordered);
}

enum Around {
    Parts([Vec<Item>; 3]),
    Open(Vec<Item>),
    Same(Vec<Item>),
}

fn around_obstacle(blocks: Vec<Item>, size: f64) -> Around {
    if !blocks.iter().any(is_obstacle) {
        return Around::Same(blocks);
    }
    work::add(blocks.len());
    let (obstacles, text): (Vec<Item>, Vec<Item>) = blocks.into_iter().partition(is_obstacle);
    let Some(x) = gutter(&text, size) else {
        return Around::Same(obstacles.into_iter().chain(text).collect());
    };
    let runs = flows(&text, x, size);
    work::add_product(obstacles.len(), runs.len());
    let mut crossing = obstacles
        .iter()
        .map(Item::rect)
        .filter(|rect| rect.x0 < x && rect.x1 > x)
        .peekable();
    if crossing.peek().is_none() {
        return Around::Same(obstacles.into_iter().chain(text).collect());
    }
    let breaking = crossing
        .filter(|rect| !runs.iter().any(|&run| spans_level(run, rect)))
        .max_by(|a, b| a.y1.total_cmp(&b.y1));
    let Some(obstacle) = breaking else {
        return Around::Open(text);
    };
    let total = obstacles.len() + text.len();
    let mut parts: [Vec<Item>; 3] = Default::default();
    for item in obstacles.into_iter().chain(text) {
        let rect = item.rect();
        let part = match (rect.y0 >= obstacle.y1, rect.y1 <= obstacle.y0) {
            (true, _) => 0,
            (_, true) => 2,
            _ => 1,
        };
        parts[part].push(item);
    }
    match parts[1].len() == total {
        true => Around::Same(parts.into_iter().flatten().collect()),
        false => Around::Parts(parts),
    }
}

fn flows(text: &[Item], x: f64, size: f64) -> Vec<(f64, f64)> {
    let mut runs = Vec::new();
    for right in [false, true] {
        let mut spans: Vec<(f64, f64)> = text
            .iter()
            .map(Item::rect)
            .filter(|rect| (rect.x0 >= x) == right)
            .map(|rect| (rect.y1, rect.y0))
            .collect();
        spans.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut run: Option<(f64, f64)> = None;
        for (top, bottom) in spans {
            run = match run {
                Some((first, last)) if last - top < size => Some((first, last.min(bottom))),
                other => {
                    runs.extend(other);
                    Some((top, bottom))
                }
            };
        }
        runs.extend(run);
    }
    runs
}

fn spans_level((top, bottom): (f64, f64), level: &Rect) -> bool {
    top > level.y1 && bottom < level.y0
}

fn without_slivers(mut blocks: Vec<Item>, size: f64) -> Vec<Item> {
    blocks.retain(|item| {
        let rect = item.rect();
        !is_obstacle(item) || rect.y1 - rect.y0 >= size
    });
    blocks
}

fn is_obstacle(item: &Item) -> bool {
    matches!(item, Item::Obstacle(_))
}

fn cut_at(blocks: Vec<Item>, x: f64, rows: bool, depth: usize, ordered: &mut Vec<Item>) {
    let (left, right) = blocks.into_iter().partition(|block| block.rect().x1 <= x);
    cut(left, rows, Held::Free, depth + 1, ordered);
    cut(right, rows, Held::Free, depth + 1, ordered);
}

fn slices(mut blocks: Vec<Item>, rows: bool) -> Result<Vec<Slice>, Vec<Item>> {
    work::add(blocks.len());
    blocks.sort_by(|a, b| b.rect().y1.total_cmp(&a.rect().y1));
    let mut bands: Vec<Vec<Item>> = Vec::new();
    let mut floor = f64::NEG_INFINITY;
    for block in blocks {
        let rect = block.rect();
        match bands.last_mut() {
            Some(band) if rect.y1 >= floor => {
                floor = floor.min(rect.y0);
                band.push(block);
            }
            _ => {
                floor = rect.y0;
                bands.push(vec![block]);
            }
        }
    }
    let mut out = Vec::new();
    let mut run: Vec<Vec<Item>> = Vec::new();
    let mut common: Vec<(f64, f64)> = Vec::new();
    for band in bands {
        let size = typical_size(&band);
        let gaps = free_space(&band, NARROW_GAP * size);
        let shared = match run.is_empty() {
            true => Vec::new(),
            false => intersect(&common, &gaps, NARROW_GAP * size),
        };
        let opens =
            !bounded(&common) && bounded(&shared) && spans_gap(&run, &gaps, NARROW_GAP * size);
        let closes = shared.is_empty() || (bounded(&common) && !bounded(&shared));
        if closes || opens {
            let top = band
                .iter()
                .map(|item| item.rect().y1)
                .fold(f64::NEG_INFINITY, f64::max);
            let tail = if closes {
                one_sided_tail(&mut run, &common, top)
            } else {
                Vec::new()
            };
            flush(std::mem::take(&mut run), &common, rows, &mut out);
            flush(tail, &[], rows, &mut out);
            common = gaps;
        } else {
            common = shared;
        }
        run.push(band);
    }
    flush(run, &common, rows, &mut out);
    if out.iter().any(|slice| matches!(slice, Slice::Columns(..))) {
        return Ok(out);
    }
    Err(out
        .into_iter()
        .flat_map(|slice| match slice {
            Slice::Columns(blocks, _) | Slice::Rest(blocks) => blocks,
        })
        .collect())
}

fn one_sided_tail(run: &mut Vec<Vec<Item>>, common: &[(f64, f64)], below: f64) -> Vec<Vec<Item>> {
    let bounded: Vec<(f64, f64)> = common
        .iter()
        .copied()
        .filter(|(lo, hi)| lo.is_finite() && hi.is_finite())
        .collect();
    let [.., above, last] = run.as_slice() else {
        return Vec::new();
    };
    let [item] = last.as_slice() else {
        return Vec::new();
    };
    let rect = item.rect();
    let column = bounded.iter().filter(|(_, hi)| *hi <= rect.x0).count();
    let one_line = item.as_text().is_some_and(|text| text.lines.len() == 1);
    let over = above
        .iter()
        .map(Item::rect)
        .filter(|other| other.x0 < rect.x1 && rect.x0 < other.x1)
        .map(|other| other.y0 - rect.y1)
        .reduce(f64::min);
    let nearer_below = over.is_some_and(|gap| rect.y0 - below < gap);
    if column >= bounded.len() || !one_line || !nearer_below {
        return Vec::new();
    }
    run.split_off(run.len() - 1)
}

fn spans_gap(run: &[Vec<Item>], gaps: &[(f64, f64)], floor: f64) -> bool {
    gaps.iter()
        .filter(|(lo, hi)| lo.is_finite() && hi.is_finite())
        .any(|&(lo, hi)| {
            run.iter()
                .flatten()
                .map(Item::rect)
                .any(|rect| rect.x1.min(hi) - rect.x0.max(lo) > floor)
        })
}

fn bounded(gaps: &[(f64, f64)]) -> bool {
    gaps.iter().any(|(lo, hi)| lo.is_finite() && hi.is_finite())
}

fn flush(run: Vec<Vec<Item>>, common: &[(f64, f64)], rows: bool, out: &mut Vec<Slice>) {
    let lengths: Vec<usize> = run.iter().map(Vec::len).collect();
    let all: Vec<Item> = run.into_iter().flatten().collect();
    if all.is_empty() {
        return;
    }
    let size = typical_size(&all);
    let shared = intersect(common, &gaps(&all, NARROW_GAP * size), NARROW_GAP * size);
    let x = prose_gutter(&all, &shared, size).filter(|&x| {
        !(rows
            && match numbering(&all, x, size).order {
                Ordering::Equal => {
                    shares_rows(&all, x, size, false) || cells_in_rows(&all, &lengths, x, size)
                }
                counted => counted.is_gt(),
            })
    });
    match (x, out.last_mut()) {
        (Some(x), _) => out.push(Slice::Columns(all, x)),
        (None, Some(Slice::Rest(rest))) => rest.extend(all),
        (None, _) => out.push(Slice::Rest(all)),
    }
}

fn cells_in_rows(blocks: &[Item], lengths: &[usize], x: f64, size: f64) -> bool {
    work::add(blocks.len());
    let tolerance = SAME_BASELINE * size;
    let (mut start, mut both, mut aligned) = (0, 0, 0);
    for &length in lengths {
        let band = &blocks[start..start + length];
        start += length;
        let extent = |left: bool| {
            band.iter()
                .map(Item::rect)
                .filter(|rect| (rect.x1 <= x) == left)
                .fold(None, |extent: Option<(f64, f64)>, rect| {
                    let (top, bottom) = extent.unwrap_or((rect.y1, rect.y0));
                    Some((top.max(rect.y1), bottom.min(rect.y0)))
                })
        };
        if let (Some(left), Some(right)) = (extent(true), extent(false)) {
            both += 1;
            aligned += usize::from(
                (left.0 - right.0).abs() <= tolerance && (left.1 - right.1).abs() <= tolerance,
            );
        }
    }
    aligned >= MIN_UNEVEN_ROWS && aligned * 2 >= both
}

fn intersect(a: &[(f64, f64)], b: &[(f64, f64)], floor: f64) -> Vec<(f64, f64)> {
    let (mut i, mut j) = (0, 0);
    let mut shared = Vec::new();
    while i < a.len() && j < b.len() {
        let (lo, hi) = (a[i].0.max(b[j].0), a[i].1.min(b[j].1));
        if hi - lo > floor {
            shared.push((lo, hi));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    shared
}

fn gutter(blocks: &[Item], size: f64) -> Option<f64> {
    accepted(blocks, &gaps(blocks, NARROW_GAP * size), size)
}

fn prose_gutter(blocks: &[Item], gaps: &[(f64, f64)], size: f64) -> Option<f64> {
    let evidence = wrapped_at(blocks, gaps, size);
    gaps.iter()
        .zip(evidence)
        .find(|(_, wrapped)| *wrapped)
        .map(|((lo, hi), _)| lo + (hi - lo) / 2.0)
}

fn accepted(blocks: &[Item], gaps: &[(f64, f64)], size: f64) -> Option<f64> {
    let min_gap = MIN_COLUMN_GAP * size;
    let evidence = match gaps.iter().any(|(lo, hi)| hi - lo <= min_gap) {
        true => wrapped_at(blocks, gaps, size),
        false => Vec::new(),
    };
    gaps.iter()
        .enumerate()
        .find(|(index, (lo, hi))| hi - lo > min_gap || evidence[*index])
        .map(|(_, (lo, hi))| lo + (hi - lo) / 2.0)
}

fn wrapped_at(blocks: &[Item], gaps: &[(f64, f64)], size: f64) -> Vec<bool> {
    let reach = EDGE_TOLERANCE * size;
    let mut ends = vec![[0_usize; 2]; gaps.len()];
    let mut starts = vec![[0_usize; 2]; gaps.len()];
    let mut columns = vec![f64::NEG_INFINITY; gaps.len()];
    let mut parts = Vec::new();
    for block in blocks.iter().filter_map(Item::as_text) {
        work::add(block.lines.len());
        if block.lines.len() < 2 {
            continue;
        }
        for pair in block.lines.windows(2) {
            let line = &pair[0];
            let index = gaps.partition_point(|gap| gap.0 < line.rect.x1);
            if let Some(&(lo, _)) = gaps.get(index) {
                ends[index][0] += 1;
                ends[index][1] += usize::from(line.is_full_before(&pair[1], lo));
            }
        }
        let mut at: Vec<(usize, bool, f64, f64)> = block
            .lines
            .iter()
            .filter_map(|line| {
                let index = gaps
                    .partition_point(|gap| gap.1 <= line.rect.x0)
                    .checked_sub(1)?;
                let near = line.rect.x0 - gaps[index].1 <= reach;
                Some((index, near, line.rect.x0, line.rect.x1))
            })
            .collect();
        at.sort_unstable_by_key(|part| part.0);
        for group in at.chunk_by(|a, b| a.0 == b.0) {
            let index = group[0].0;
            let near = group.iter().filter(|part| part.1).count();
            let x0 = group
                .iter()
                .map(|part| part.2)
                .fold(f64::INFINITY, f64::min);
            let x1 = group
                .iter()
                .map(|part| part.3)
                .fold(f64::NEG_INFINITY, f64::max);
            if near > 0 {
                columns[index] = columns[index].max(x1);
            }
            parts.push((index, group.len(), near, x0));
        }
    }
    for (index, all, near, x0) in parts {
        if near > 0 || x0 >= columns[index] {
            starts[index][0] += all;
            starts[index][1] += near;
        }
    }
    let prose = |[all, near]: [usize; 2]| {
        near >= GUTTER_LINES && near * GUTTER_SHARE.1 >= all * GUTTER_SHARE.0
    };
    ends.into_iter()
        .zip(starts)
        .map(|(end, start)| prose(end) && prose(start))
        .collect()
}

fn free_space(blocks: &[Item], floor: f64) -> Vec<(f64, f64)> {
    let mut found = gaps(blocks, floor);
    let left = blocks.iter().map(|block| block.rect().x0);
    let right = blocks.iter().map(|block| block.rect().x1);
    found.insert(0, (f64::NEG_INFINITY, left.fold(f64::INFINITY, f64::min)));
    found.push((right.fold(f64::NEG_INFINITY, f64::max), f64::INFINITY));
    found
}

fn gaps(blocks: &[Item], floor: f64) -> Vec<(f64, f64)> {
    let mut spans: Vec<(f64, f64)> = blocks
        .iter()
        .map(|block| (block.rect().x0, block.rect().x1))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut found = Vec::new();
    let mut reach = f64::NEG_INFINITY;
    for (start, end) in spans {
        if reach.is_finite() && start - reach > floor {
            found.push((reach, start));
        }
        reach = reach.max(end);
    }
    found
}

fn shares_rows(blocks: &[Item], x: f64, size: f64, held: bool) -> bool {
    work::add(blocks.len());
    let mut sides: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for block in blocks.iter().filter_map(Item::as_text) {
        if let Some(first) = block.lines.first() {
            sides[usize::from(block.rect.x1 > x)].push((first.baseline, block.rect.height()));
        }
    }
    for side in &mut sides {
        side.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let tolerance = SAME_BASELINE * size;
    let [left, right] = &sides;
    let (mut a, mut b, mut shared, mut uneven) = (0, 0, 0, 0);
    while a < left.len() && b < right.len() {
        let apart = left[a].0 - right[b].0;
        if apart.abs() <= tolerance {
            shared += 1;
            uneven += usize::from((left[a].1 - right[b].1).abs() > size);
            a += 1;
            b += 1;
        } else if apart > 0.0 {
            a += 1;
        } else {
            b += 1;
        }
    }
    let most = left.len().max(right.len());
    (shared >= MIN_SHARED_ROWS || uneven >= MIN_UNEVEN_ROWS || (held && shared > 0))
        && shared * SHARED_ROWS_SHARE.1 >= most * SHARED_ROWS_SHARE.0
}

struct Numbered {
    value: u32,
    baseline: f64,
    x: f64,
    right: bool,
}

fn facing(blocks: &[Item], x: f64) -> Vec<bool> {
    work::add(blocks.len());
    let mut spans: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for block in blocks {
        let rect = block.rect();
        if (rect.x0 < x && rect.x1 > x) || is_obstacle(block) {
            continue;
        }
        spans[usize::from(rect.x1 > x)].push((rect.y0, rect.y1));
    }
    for side in &mut spans {
        side.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::with_capacity(side.len());
        for &(lo, hi) in side.iter() {
            match merged.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => merged.push((lo, hi)),
            }
        }
        *side = merged;
    }
    blocks
        .iter()
        .map(|block| {
            let rect = block.rect();
            if is_obstacle(block) {
                return false;
            }
            let across = &spans[usize::from(rect.x1 <= x)];
            let at = across.partition_point(|span| span.1 <= rect.y0);
            across.get(at).is_some_and(|span| span.0 < rect.y1)
        })
        .collect()
}

struct Numbers {
    order: Ordering,
    led: bool,
}

fn numbering(blocks: &[Item], x: f64, size: f64) -> Numbers {
    let faced = facing(blocks, x);
    let mut lanes: HashMap<Lane, Vec<Numbered>> = HashMap::new();
    let mut sides = 0;
    let mut marked = [0, 0];
    for (block, faced) in blocks.iter().zip(faced) {
        let rect = block.rect();
        let faced = faced && !(rect.x0 < x && rect.x1 > x);
        sides += usize::from(faced);
        let Some(line) = block.as_text().and_then(|text| text.lines.first()) else {
            continue;
        };
        work::add(1);
        let counted: Vec<(Lane, u32)> = counted_lanes(&line.text).collect();
        marked[usize::from(rect.x1 > x)] += usize::from(faced && !counted.is_empty());
        for (lane, value) in counted {
            lanes.entry(lane).or_default().push(Numbered {
                value,
                baseline: line.baseline,
                x: line.rect.x0,
                right: rect.x1 > x,
            });
        }
    }
    let tolerance = SAME_BASELINE * size;
    let (mut across, mut down) = (0, 0);
    let mut paired = 0;
    let mut each_side = false;
    for mut marks in lanes.into_values() {
        work::add(marks.len());
        marks.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
        let mut rows = Vec::with_capacity(marks.len());
        let mut top = f64::INFINITY;
        let mut row = 0_usize;
        for mark in &marks {
            if top - mark.baseline > tolerance {
                top = mark.baseline;
                row += 1;
            }
            rows.push(row);
        }
        let mut order: Vec<usize> = (0..marks.len()).collect();
        order.sort_by(|&a, &b| {
            rows[a]
                .cmp(&rows[b])
                .then(marks[a].x.total_cmp(&marks[b].x))
        });
        let mut within = 0;
        let mut paired_rows = 0;
        let mut last_paired = usize::MAX;
        for pair in order.windows(2) {
            if rows[pair[0]] == rows[pair[1]]
                && marks[pair[0]].value.checked_add(1) == Some(marks[pair[1]].value)
            {
                within += 1;
                if last_paired != rows[pair[0]] {
                    last_paired = rows[pair[0]];
                    paired_rows += 1;
                }
            }
        }
        across += within;
        paired += paired_rows;
        order.sort_by_key(|&at| marks[at].right);
        let mut sides_down = [0, 0];
        for pair in order.windows(2) {
            if marks[pair[0]].right == marks[pair[1]].right
                && marks[pair[0]].value.checked_add(1) == Some(marks[pair[1]].value)
            {
                sides_down[usize::from(marks[pair[0]].right)] += 1;
            }
        }
        down += sides_down[0] + sides_down[1];
        each_side |= sides_down[0] > 0 && sides_down[1] > 0;
    }
    let led = marked[0] > 0 && marked[1] > 0 && marked[0] + marked[1] == sides;
    let grid = led && paired >= MIN_GRID_ROWS;
    let order = match across.cmp(&down) {
        Ordering::Greater if !grid => Ordering::Equal,
        Ordering::Less if !each_side => Ordering::Equal,
        counted => counted,
    };
    Numbers { order, led }
}

fn sorted(mut blocks: Vec<Item>) -> Vec<Item> {
    blocks.sort_by(|a, b| {
        b.rect()
            .y1
            .total_cmp(&a.rect().y1)
            .then(a.rect().x0.total_cmp(&b.rect().x0))
    });
    blocks
}

fn typical_size(blocks: &[Item]) -> f64 {
    crate::layout::median(
        blocks
            .iter()
            .filter_map(Item::as_text)
            .flat_map(|block| block.lines.iter().map(|line| line.size)),
    )
    .max(1.0)
}

fn first_gap(spans: impl Iterator<Item = (f64, f64)>, min_gap: f64) -> Option<f64> {
    let mut spans: Vec<(f64, f64)> = spans.collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = f64::NEG_INFINITY;
    for (start, end) in spans {
        if reach.is_finite() && start - reach > min_gap {
            return Some(reach + (start - reach) / 2.0);
        }
        reach = reach.max(end);
    }
    None
}

#[cfg(test)]
#[path = "order.test.rs"]
mod tests;
