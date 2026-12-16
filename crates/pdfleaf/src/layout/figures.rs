use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::aligned::MAX_LINE_PITCH;
use crate::layout::blocks;
use crate::layout::legends;
use crate::layout::legends::Legend;
use crate::list::Marker;
use crate::text::Direction;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::work;

const OPEN_CLUSTERS: usize = 32;
const MAX_FIGURES: usize = 32;
const MIN_FIGURE_DRAWINGS: usize = 3;
const MIN_AXES: usize = 2;
const MIN_CURVE_SLANTS: usize = 3;
const MIN_LABELS: usize = 3;
const MAX_LABEL_WORDS: usize = 4;
const REACH: f64 = 3.0;
const LEGEND_REACH: f64 = 8.0;
const SAME_ROW: f64 = 0.4;
const SAME_COLUMN: f64 = 0.5;
const SAME_EDGE: f64 = 2.0;
const SPAN: f64 = 0.9;
const THIN: f64 = 4.0;
const SIZE_EPSILON: f64 = 0.01;
const MAX_BOXES: usize = 256;
const MAX_TIER: usize = 64;
const EDGE_EPSILON: f64 = 0.01;
const SEAM: f64 = 1.0;
const CJK_CHARS_PER_WORD: usize = 2;
const FILL_SHARE: (usize, usize) = (1, 2);
const MAX_OBSTACLES: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Cluster {
    rect: Rect,
    bent: usize,
    curves: usize,
    figural: usize,
    straight: usize,
    spread: Option<Spread>,
}

#[derive(Clone, Copy, Debug)]
struct Spread {
    low: [f64; 4],
    high: [f64; 4],
}

impl Spread {
    fn of(drawing: &Drawing) -> Spread {
        let edges = [drawing.x0, drawing.y0, drawing.x1, drawing.y1];
        Spread {
            low: edges,
            high: edges,
        }
    }

    fn join(self, other: Spread) -> Spread {
        let mut joined = self;
        for edge in 0..4 {
            joined.low[edge] = self.low[edge].min(other.low[edge]);
            joined.high[edge] = self.high[edge].max(other.high[edge]);
        }
        joined
    }

    fn same(&self, edges: [usize; 2]) -> bool {
        edges
            .iter()
            .all(|&edge| self.high[edge] - self.low[edge] <= SAME_EDGE)
    }

    fn is_strip(&self) -> bool {
        self.same([1, 3]) || self.same([0, 2])
    }
}

fn join_spread(a: Option<Spread>, b: Option<Spread>) -> Option<Spread> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.join(b)),
        (a, b) => a.or(b),
    }
}

/// The painted shapes of a page and the box the page is displayed in.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Drawn<'a> {
    pub(crate) drawings: &'a [Drawing],
    pub(crate) page: Rect,
}

/// The text of one chart or diagram, in the order it reads, with the box it sits in.
#[derive(Debug)]
pub(crate) struct Figure {
    pub(crate) rect: Rect,
    pub(crate) lines: Vec<Line>,
}

impl Figure {
    pub(crate) fn into_block(self) -> Block {
        Block::Text(TextBlock {
            rect: self.rect,
            lines: self.lines,
            tilted: false,
            direction: Direction::Rightward,
            mirrored: false,
            figure: true,
            code: false,
            entry: None,
            right_margin: None,
            vertical: false,
        })
    }
}

impl Cluster {
    fn of(drawing: &Drawing, lines: &[Line]) -> Cluster {
        Cluster {
            rect: Rect {
                x0: drawing.x0,
                y0: drawing.y0,
                x1: drawing.x1,
                y1: drawing.y1,
            },
            bent: usize::from(drawing.kind == DrawingKind::Bent),
            curves: usize::from(is_curve(drawing, lines)),
            figural: usize::from(drawing.kind != DrawingKind::Straight),
            straight: usize::from(drawing.kind == DrawingKind::Straight),
            spread: (drawing.kind != DrawingKind::Straight).then(|| Spread::of(drawing)),
        }
    }

    fn join(self, other: Cluster) -> Cluster {
        Cluster {
            rect: self.rect.union(other.rect),
            bent: self.bent + other.bent,
            curves: self.curves + other.curves,
            figural: self.figural + other.figural,
            straight: self.straight + other.straight,
            spread: join_spread(self.spread, other.spread),
        }
    }

    fn touches(&self, other: &Cluster) -> bool {
        other.rect.x1 >= self.rect.x0
            && other.rect.x0 <= self.rect.x1
            && other.rect.y0 <= self.rect.y1
            && self.rect.y0 <= other.rect.y1
    }

    fn is_figural(&self) -> bool {
        let loose = self.figural < 2
            || self.curves > 0
            || self.spread.is_some_and(|spread| !spread.is_strip());
        let curved = self.bent >= 1 && (self.figural >= 2 || self.straight >= MIN_AXES);
        (self.figural >= MIN_FIGURE_DRAWINGS || curved) && loose
    }
}

fn on_text(drawing: &Drawing, line: &Line) -> bool {
    let rect = &line.rect;
    let room = line.size / 2.0;
    drawing.x1 >= rect.x0
        && drawing.x0 <= rect.x1
        && drawing.y0 >= rect.y0 - room
        && drawing.y1 <= rect.y1 + room
}

fn is_curve(drawing: &Drawing, lines: &[Line]) -> bool {
    let slanted = drawing.kind == DrawingKind::Bent && drawing.slants >= MIN_CURVE_SLANTS;
    if slanted {
        work::add(lines.len());
    }
    slanted && !lines.iter().any(|line| on_text(drawing, line))
}

fn covers_half(rect: &Rect, page: &Rect) -> bool {
    rect.width() * rect.height() * 2.0 > page.width() * page.height()
}

fn is_backdrop(cluster: &Cluster, page: &Rect, unit: f64) -> bool {
    let rect = &cluster.rect;
    let wide = rect.width() >= SPAN * page.width() && rect.height() <= THIN * unit;
    let tall = rect.height() >= SPAN * page.height() && rect.width() <= THIN * unit;
    (cluster.figural > 0 && (wide || tall)) || covers_half(rect, page)
}

fn clusters(drawings: &[Drawing], page: &Rect, unit: f64, lines: &[Line]) -> Vec<Cluster> {
    work::add(drawings.len());
    let mut order: Vec<Cluster> = drawings
        .iter()
        .map(|drawing| Cluster::of(drawing, lines))
        .filter(|cluster| !is_backdrop(cluster, page, unit))
        .collect();
    order.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    let mut open: Vec<Cluster> = Vec::new();
    let mut closed: Vec<Cluster> = Vec::new();
    for mut mine in order {
        work::add(open.len());
        open.retain(|other| {
            let behind = other.rect.x1 < mine.rect.x0;
            if behind {
                closed.push(*other);
            }
            !behind
        });
        open.retain(|other| {
            let touches = mine.touches(other);
            if touches {
                mine = mine.join(*other);
            }
            !touches
        });
        open.push(mine);
        if open.len() > OPEN_CLUSTERS {
            closed.push(open.remove(0));
        }
    }
    closed.extend(open);
    closed
}

pub(super) fn is_numeric(word: &str) -> bool {
    word.chars().any(|char| char.is_ascii_digit())
        && word
            .chars()
            .all(|char| char.is_ascii_digit() || "%.,-+$()".contains(char))
}

fn is_unplain(char: char) -> bool {
    matches!(char as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3ffff)
}

pub(super) fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .map(|word| {
            let mut count: usize = 0;
            let mut run: usize = 0;
            let mut plain = false;
            for char in word.chars() {
                if is_unplain(char) {
                    run += 1;
                    count += usize::from(plain);
                    plain = false;
                } else {
                    count += run.div_ceil(CJK_CHARS_PER_WORD);
                    run = 0;
                    plain = true;
                }
            }
            count + run.div_ceil(CJK_CHARS_PER_WORD) + usize::from(plain)
        })
        .sum()
}

fn is_label(line: &Line) -> bool {
    let mut words = line.text.split_whitespace();
    words.clone().next().is_some()
        && (words.all(is_numeric)
            || (word_count(&line.text) <= MAX_LABEL_WORDS && Marker::parse(&line.text).is_none()))
}

fn wrapped_tails(lines: &[Line], found: &[Cluster]) -> Vec<bool> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| lines[b].baseline.total_cmp(&lines[a].baseline));
    let mut tails = vec![false; lines.len()];
    for (place, &at) in order.iter().enumerate() {
        let line = &lines[at];
        if !is_label(line) {
            continue;
        }
        let reach = MAX_LINE_PITCH * line.size.max(1.0);
        tails[at] = order[..place]
            .iter()
            .rev()
            .take_while(|&&above| lines[above].baseline - line.baseline <= reach)
            .any(|&above| {
                let over = &lines[above];
                blocks::wraps_below(over, line)
                    && (tails[above]
                        || (!is_label(over)
                            && !found
                                .iter()
                                .any(|cluster| contains(&cluster.rect, center(&over.rect)))))
            });
    }
    tails
}

fn center(rect: &Rect) -> (f64, f64) {
    ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0)
}

fn contains(rect: &Rect, (x, y): (f64, f64)) -> bool {
    x >= rect.x0 && x <= rect.x1 && y >= rect.y0 && y <= rect.y1
}

fn gap(a: &Rect, b: &Rect) -> f64 {
    let across = (a.x0 - b.x1).max(b.x0 - a.x1).max(0.0);
    let down = (a.y0 - b.y1).max(b.y0 - a.y1).max(0.0);
    across.max(down)
}

fn median_size(lines: &[&Line]) -> f64 {
    let mut sizes: Vec<f64> = lines.iter().map(|line| line.size).collect();
    sizes.sort_by(f64::total_cmp);
    sizes.get(sizes.len() / 2).copied().unwrap_or(0.0)
}

#[derive(Clone, Copy, Debug)]
struct Band {
    baseline: f64,
    size: f64,
    left: f64,
    right: f64,
}

fn bands_of(claimed: &[usize], lines: &[Line]) -> Vec<Band> {
    let mut labels: Vec<&Line> = claimed
        .iter()
        .map(|&at| &lines[at])
        .filter(|line| is_label(line))
        .collect();
    labels.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    let mut bands: Vec<Band> = Vec::new();
    for line in labels {
        match bands.last_mut() {
            Some(band) if band.baseline - line.baseline <= SAME_ROW * band.size.min(line.size) => {
                band.left = band.left.min(line.rect.x1);
                band.right = band.right.max(line.rect.x0);
            }
            _ => bands.push(Band {
                baseline: line.baseline,
                size: line.size,
                left: line.rect.x1,
                right: line.rect.x0,
            }),
        }
    }
    bands
}

fn is_between(line: &Line, bands: &[Band]) -> bool {
    let from = bands.partition_point(|band| band.baseline - line.baseline > SAME_ROW * band.size);
    bands.get(from).is_some_and(|band| {
        (band.baseline - line.baseline).abs() <= SAME_ROW * band.size.min(line.size)
            && band.left <= line.rect.x0
            && band.right >= line.rect.x1
    })
}

fn is_number_only(line: &Line) -> bool {
    line.text.split_whitespace().all(is_numeric)
}

fn sits_in(rect: &Rect, line: &Rect) -> bool {
    let across = rect.x1.min(line.x1) - rect.x0.max(line.x0);
    let down = rect.y1.min(line.y1) - rect.y0.max(line.y0);
    contains(rect, center(line)) && across * 2.0 >= line.width() && down * 2.0 >= line.height()
}

struct Edge {
    at: f64,
    high: bool,
    lo: f64,
    hi: f64,
    image: usize,
}

fn tile_images(images: &[Rect]) -> Vec<Rect> {
    let mut parents: Vec<usize> = (0..images.len()).collect();
    for across in [false, true] {
        let mut edges: Vec<Edge> = images
            .iter()
            .enumerate()
            .flat_map(|(image, rect)| {
                let ((at0, at1), (lo, hi)) = if across {
                    ((rect.y0, rect.y1), (rect.x0, rect.x1))
                } else {
                    ((rect.x0, rect.x1), (rect.y0, rect.y1))
                };
                [
                    Edge {
                        at: at0,
                        high: false,
                        lo,
                        hi,
                        image,
                    },
                    Edge {
                        at: at1,
                        high: true,
                        lo,
                        hi,
                        image,
                    },
                ]
            })
            .collect();
        work::add(edges.len());
        edges.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut start = 0;
        while start < edges.len() {
            let mut end = start + 1;
            while end < edges.len() && edges[end].at - edges[end - 1].at <= SEAM {
                end += 1;
            }
            let group = &mut edges[start..end];
            group.sort_by(|a, b| a.lo.total_cmp(&b.lo));
            let mut lows: Vec<(f64, usize, f64)> = Vec::new();
            let mut highs: Vec<(f64, usize, f64)> = Vec::new();
            for edge in group.iter() {
                work::add(lows.len() + highs.len());
                lows.retain(|&(hi, _, _)| hi > edge.lo + EDGE_EPSILON);
                highs.retain(|&(hi, _, _)| hi > edge.lo + EDGE_EPSILON);
                let (mine, other) = if edge.high {
                    (&mut highs, &lows)
                } else {
                    (&mut lows, &highs)
                };
                for &(_, image, at) in other.iter() {
                    if (edge.at - at).abs() > SEAM {
                        continue;
                    }
                    let a = find(&mut parents, edge.image);
                    let b = find(&mut parents, image);
                    parents[a] = b;
                }
                mine.push((edge.hi, edge.image, edge.at));
            }
            start = end;
        }
    }
    let mut merged: Vec<Option<Rect>> = vec![None; images.len()];
    for (at, rect) in images.iter().enumerate() {
        let root = find(&mut parents, at);
        merged[root] = Some(merged[root].map_or(*rect, |held| held.union(*rect)));
    }
    merged.into_iter().flatten().collect()
}

/// The boxes of the images a page places that stand free: not a backdrop, not inside one of the
/// `figures`, and clear of every box in `held`, the lines of text and the boxes of the tables of
/// the page. At most a fixed number are kept, the largest first, among those that pass.
pub(crate) fn free_images(
    drawn: &Drawn,
    held: &[Rect],
    figures: &[Rect],
    mut sizes: Vec<f64>,
) -> Vec<Rect> {
    let page = &drawn.page;
    sizes.sort_by(f64::total_cmp);
    let unit = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
    work::add(drawn.drawings.len());
    let mut found: Vec<Rect> = drawn
        .drawings
        .iter()
        .filter(|drawing| drawing.kind == DrawingKind::Image)
        .filter(|drawing| !is_backdrop(&Cluster::of(drawing, &[]), page, unit))
        .map(box_of)
        .filter(|rect| !figures.iter().any(|figure| contains(figure, center(rect))))
        .collect();
    work::add_product(drawn.drawings.len(), figures.len());
    found.sort_by(|a, b| (b.width() * b.height()).total_cmp(&(a.width() * a.height())));
    let held = Overlaps::of(held);
    let mut free = Vec::new();
    for rect in found {
        work::add(held.rects.len().max(1).ilog2() as usize + 1);
        if !held.any(&rect) {
            free.push(rect);
            if free.len() == MAX_OBSTACLES {
                break;
            }
        }
    }
    free
}

struct Overlaps {
    rects: Vec<Rect>,
    reach: Vec<f64>,
}

impl Overlaps {
    fn of(held: &[Rect]) -> Overlaps {
        work::add(held.len());
        let mut rects = held.to_vec();
        rects.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        let mut reach = vec![f64::NEG_INFINITY; rects.len()];
        Self::fill(&rects, &mut reach, 0, rects.len());
        Overlaps { rects, reach }
    }

    fn fill(rects: &[Rect], reach: &mut [f64], lo: usize, hi: usize) -> f64 {
        if lo >= hi {
            return f64::NEG_INFINITY;
        }
        let mid = lo + (hi - lo) / 2;
        let above = Self::fill(rects, reach, lo, mid);
        let below = Self::fill(rects, reach, mid + 1, hi);
        reach[mid] = rects[mid].y1.max(above).max(below);
        reach[mid]
    }

    fn any(&self, rect: &Rect) -> bool {
        self.search(rect, 0, self.rects.len())
    }

    fn search(&self, rect: &Rect, lo: usize, hi: usize) -> bool {
        if lo >= hi {
            return false;
        }
        let mid = lo + (hi - lo) / 2;
        if self.reach[mid] <= rect.y0 {
            return false;
        }
        if self.rects[mid].y0 >= rect.y1 {
            return self.search(rect, lo, mid);
        }
        overlaps(rect, &self.rects[mid])
            || self.search(rect, lo, mid)
            || self.search(rect, mid + 1, hi)
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn figural_boxes(cluster: &Cluster, drawings: &[Drawing], page: &Rect, unit: f64) -> Vec<Rect> {
    work::add(drawings.len());
    let held: Vec<&Drawing> = drawings
        .iter()
        .filter(|drawing| !is_backdrop(&Cluster::of(drawing, &[]), page, unit))
        .filter(|drawing| contains(&cluster.rect, center(&box_of(drawing))))
        .take(MAX_BOXES)
        .collect();
    let (images, others): (Vec<&Drawing>, Vec<&Drawing>) = held
        .into_iter()
        .partition(|drawing| drawing.kind == DrawingKind::Image);
    let images: Vec<Rect> = images.into_iter().map(box_of).collect();
    let mut rects: Vec<Rect> = others.into_iter().map(box_of).collect();
    rects.extend(tile_images(&images));
    rects
}

fn box_of(drawing: &Drawing) -> Rect {
    Rect {
        x0: drawing.x0,
        y0: drawing.y0,
        x1: drawing.x1,
        y1: drawing.y1,
    }
}

fn stacks(above: &Line, below: &Line) -> bool {
    let pitch = above.baseline - below.baseline;
    pitch > SAME_ROW * above.size
        && pitch <= MAX_LINE_PITCH * above.size
        && above.rect.x0 < below.rect.x1
        && below.rect.x0 < above.rect.x1
}

fn runs_of(tier: &[usize], lines: &[Line]) -> Vec<usize> {
    let capped = tier.len().min(MAX_TIER);
    work::add_product(capped, capped);
    let mut parents: Vec<usize> = (0..tier.len()).collect();
    for first in 0..capped {
        for second in first + 1..capped {
            let (a, b) = (&lines[tier[first]], &lines[tier[second]]);
            let (above, below) = if a.baseline >= b.baseline {
                (a, b)
            } else {
                (b, a)
            };
            if stacks(above, below) {
                let (x, y) = (find(&mut parents, first), find(&mut parents, second));
                parents[x] = y;
            }
        }
    }
    (0..tier.len()).map(|at| find(&mut parents, at)).collect()
}

fn titles(claimed: &[usize], lines: &[Line], boxes: &[Rect]) -> Vec<usize> {
    let largest = claimed
        .iter()
        .filter(|&&at| !is_number_only(&lines[at]))
        .map(|&at| lines[at].size)
        .reduce(f64::max);
    let Some(largest) = largest else {
        return Vec::new();
    };
    let (tier, rest): (Vec<usize>, Vec<usize>) = claimed
        .iter()
        .partition(|&&at| lines[at].size >= largest - SIZE_EPSILON && !is_number_only(&lines[at]));
    work::add_product(boxes.len(), claimed.len());
    let held: Vec<usize> = boxes
        .iter()
        .map(|rect| {
            claimed
                .iter()
                .filter(|&&at| sits_in(rect, &lines[at].rect))
                .count()
        })
        .collect();
    work::add_product(boxes.len(), tier.len().min(MAX_TIER));
    let inside: Vec<bool> = tier
        .iter()
        .enumerate()
        .map(|(nth, &at)| {
            nth < MAX_TIER
                && boxes
                    .iter()
                    .zip(&held)
                    .any(|(rect, &held)| held == 1 && sits_in(rect, &lines[at].rect))
        })
        .collect();
    let run_of = runs_of(&tier, lines);
    let mut labelled = vec![false; tier.len()];
    for (nth, &run) in run_of.iter().enumerate() {
        labelled[run] |= inside[nth];
    }
    let tier: Vec<usize> = tier
        .iter()
        .zip(&run_of)
        .filter(|&(_, &run)| !labelled[run])
        .map(|(&at, _)| at)
        .collect();
    let smallest = tier
        .iter()
        .map(|&at| lines[at].size)
        .fold(largest, f64::min);
    let set_apart = !tier.is_empty()
        && !rest.is_empty()
        && rest
            .iter()
            .all(|&at| lines[at].size < smallest - SIZE_EPSILON);
    if set_apart { tier } else { Vec::new() }
}

struct Heads<'a> {
    lines: &'a [Line],
    order: Vec<usize>,
    starts: Vec<usize>,
}

impl<'a> Heads<'a> {
    fn of(mut heads: Vec<usize>, lines: &'a [Line]) -> Heads<'a> {
        heads.sort_by(|&a, &b| lines[b].baseline.total_cmp(&lines[a].baseline));
        let mut order = Vec::with_capacity(heads.len());
        let mut starts = Vec::new();
        let mut row: Vec<usize> = Vec::new();
        for at in heads {
            if row
                .last()
                .is_some_and(|&last| !same_row(&lines[last], &lines[at]))
            {
                row.sort_by(|&a, &b| lines[a].rect.x0.total_cmp(&lines[b].rect.x0));
                starts.push(order.len());
                order.append(&mut row);
            }
            row.push(at);
        }
        row.sort_by(|&a, &b| lines[a].rect.x0.total_cmp(&lines[b].rect.x0));
        starts.push(order.len());
        order.append(&mut row);
        Heads {
            lines,
            order,
            starts,
        }
    }

    fn owner(&self, (x, y): (f64, f64)) -> Option<usize> {
        let row = self
            .starts
            .partition_point(|&start| self.lines[self.order[start]].baseline > y)
            .checked_sub(1)?;
        let from = self.starts[row];
        let to = self
            .starts
            .get(row + 1)
            .copied()
            .unwrap_or(self.order.len());
        let apart = |at: usize| (center(&self.lines[self.order[at]].rect).0 - x).abs();
        let next =
            from + self.order[from..to].partition_point(|&at| center(&self.lines[at].rect).0 < x);
        let before = next.checked_sub(1).filter(|&at| at >= from);
        let after = Some(next).filter(|&at| at < to);
        match (before, after) {
            (Some(a), Some(b)) => Some(if apart(a) <= apart(b) { a } else { b }),
            (a, b) => a.or(b),
        }
    }

    fn head(&self, at: usize) -> &Line {
        &self.lines[self.order[at]]
    }
}

#[derive(Debug, Default)]
struct Group {
    members: Vec<usize>,
    base: Option<Rect>,
}

fn join_rect(a: Option<Rect>, b: Rect) -> Option<Rect> {
    Some(a.map_or(b, |a| a.union(b)))
}

fn panels(
    cluster: &Cluster,
    drawings: &[Drawing],
    members: &[usize],
    heads: Vec<usize>,
    lines: &[Line],
) -> Vec<Group> {
    work::add_product(1, drawings.len());
    let heads = Heads::of(heads, lines);
    let mut groups: Vec<Group> = (0..=heads.order.len()).map(|_| Group::default()).collect();
    for &at in members {
        let panel = heads
            .owner(center(&lines[at].rect))
            .map_or(0, |head| head + 1);
        groups[panel].members.push(at);
    }
    for drawing in drawings {
        let rect = Rect {
            x0: drawing.x0,
            y0: drawing.y0,
            x1: drawing.x1,
            y1: drawing.y1,
        };
        if !contains(&cluster.rect, center(&rect)) {
            continue;
        }
        let owner = heads.owner(center(&rect));
        if owner.is_none_or(|head| rect.y1 <= heads.head(head).rect.y0) {
            let group = &mut groups[owner.map_or(0, |head| head + 1)];
            group.base = join_rect(group.base, rect);
        }
    }
    groups
}

fn same_row(a: &Line, b: &Line) -> bool {
    (a.baseline - b.baseline).abs() <= SAME_ROW * a.size.min(b.size)
}

pub(super) fn rows(lines: &[Line]) -> Vec<&[Line]> {
    let mut rows = Vec::new();
    let mut from = 0;
    for at in 1..lines.len() {
        if !same_row(&lines[at - 1], &lines[at]) {
            rows.push(&lines[from..at]);
            from = at;
        }
    }
    if from < lines.len() {
        rows.push(&lines[from..]);
    }
    rows
}

fn rows_of(lines: &[&Line]) -> usize {
    let mut baselines: Vec<(f64, f64)> = lines.iter().map(|l| (l.baseline, l.size)).collect();
    baselines.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut rows = 0;
    let mut last: Option<(f64, f64)> = None;
    for (baseline, size) in baselines {
        let same = last.is_some_and(|(at, above)| at - baseline <= SAME_ROW * size.min(above));
        if !same {
            rows += 1;
        }
        last = Some((baseline, size));
    }
    rows
}

fn find(parents: &mut [usize], mut at: usize) -> usize {
    while parents[at] != at {
        parents[at] = parents[parents[at]];
        at = parents[at];
    }
    at
}

fn columns_of(lines: &[&Line]) -> usize {
    let mut parents: Vec<usize> = (0..lines.len()).collect();
    for edge in [
        (|r: &Rect| r.x0) as fn(&Rect) -> f64,
        |r: &Rect| r.x1,
        |r: &Rect| (r.x0 + r.x1) / 2.0,
    ] {
        let mut order: Vec<usize> = (0..lines.len()).collect();
        order.sort_by(|a, b| edge(&lines[*a].rect).total_cmp(&edge(&lines[*b].rect)));
        for pair in order.windows(2) {
            let (a, b) = (lines[pair[0]], lines[pair[1]]);
            let reach = SAME_COLUMN * a.size.min(b.size);
            if edge(&b.rect) - edge(&a.rect) <= reach {
                let (ra, rb) = (find(&mut parents, pair[0]), find(&mut parents, pair[1]));
                parents[ra] = rb;
            }
        }
    }
    (0..lines.len())
        .filter(|&at| find(&mut parents, at) == at)
        .count()
}

fn scattered(lines: &[&Line]) -> bool {
    work::add(lines.len());
    let (rows, columns) = (rows_of(lines), columns_of(lines));
    rows >= 2
        && columns >= 2
        && lines.len() * FILL_SHARE.1 <= rows.saturating_mul(columns) * FILL_SHARE.0
}

fn holds_only(cluster: &Cluster, legend: &Legend) -> bool {
    contains(&cluster.rect, center(&legend.swatch)) && cluster.figural <= legend.boxes + 1
}

fn host_of(legend: &Legend, found: &[Cluster], holders: &[bool], unit: f64) -> Option<usize> {
    work::add(found.len());
    found
        .iter()
        .enumerate()
        .filter(|&(slot, _)| !holders[slot])
        .map(|(slot, cluster)| (slot, gap(&legend.rect, &cluster.rect)))
        .filter(|&(_, apart)| apart <= LEGEND_REACH * unit)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(slot, _)| slot)
}

fn extent_of(group: &Group, lines: &[Line]) -> Option<Rect> {
    group.base.or_else(|| {
        group
            .members
            .iter()
            .map(|&at| lines[at].rect)
            .reduce(Rect::union)
    })
}

fn reading_order(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    let mut ordered = Vec::with_capacity(lines.len());
    let mut row: Vec<Line> = Vec::new();
    for line in lines {
        let same = row.last().is_some_and(|last| same_row(last, &line));
        if !same {
            row.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
            ordered.append(&mut row);
        }
        row.push(line);
    }
    row.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    ordered.append(&mut row);
    ordered
}

/// Takes the lines that are the labels of a chart or a diagram out of `lines`.
///
/// A figure is a cluster of painted shapes that are not rules, or of images, with short lines of
/// text inside and around it that sit scattered about it and fill no grid of rows and columns.
/// The lines of the largest size of a figure, no numbers, that are larger than every other line of
/// it, are its titles and stay outside it, unless some drawing of it takes in at least half of the
/// line each way and no other line of it, which makes them labels, with images that meet edge to
/// edge taken as one drawing and lines that stack as one wrapped run that shares one fate. Titles split the figure into
/// panels, one for each, that take the labels and drawings below it up to the next title.
pub(crate) fn detect(drawn: &Drawn, lines: Vec<Line>) -> (Vec<Figure>, Vec<Line>) {
    let page = &drawn.page;
    if lines.is_empty() {
        return (Vec::new(), lines);
    }
    let unit = median_size(&lines.iter().collect::<Vec<_>>());
    let mut found: Vec<Cluster> = clusters(drawn.drawings, page, unit, &lines)
        .into_iter()
        .filter(Cluster::is_figural)
        .filter(|cluster| !covers_half(&cluster.rect, page))
        .collect();
    if found.is_empty() {
        return (Vec::new(), lines);
    }
    found.sort_by_key(|cluster| std::cmp::Reverse((cluster.figural, cluster.straight)));
    found.truncate(MAX_FIGURES);
    work::add_product(found.len(), lines.len());
    let legends = legends::find(drawn.drawings, &lines, unit);
    work::add_product(legends.len(), found.len());
    let holders: Vec<bool> = found
        .iter()
        .map(|cluster| legends.iter().any(|legend| holds_only(cluster, legend)))
        .collect();
    let hosts: Vec<Option<usize>> = legends
        .iter()
        .map(|legend| host_of(legend, &found, &holders, unit))
        .collect();
    let mut tail_key: Vec<Option<(usize, usize)>> = vec![None; lines.len()];
    for (nth, legend) in legends.iter().enumerate() {
        if hosts[nth].is_some() {
            for (place, &at) in legend.lines.iter().enumerate() {
                tail_key[at] = Some((nth, place));
            }
        }
    }
    let wrapped = wrapped_tails(&lines, &found);
    let mut claimed: Vec<Vec<usize>> = vec![Vec::new(); found.len()];
    let mut owner: Vec<Option<usize>> = vec![None; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        if tail_key[at].is_some() {
            continue;
        }
        let taken = found.iter().position(|cluster| {
            contains(&cluster.rect, center(&line.rect))
                || (is_label(line)
                    && !wrapped[at]
                    && gap(&line.rect, &cluster.rect) <= REACH * line.size)
        });
        if let Some(slot) = taken {
            claimed[slot].push(at);
            owner[at] = Some(slot);
        }
    }
    let bands: Vec<Vec<Band>> = claimed
        .iter()
        .map(|claimed| bands_of(claimed, &lines))
        .collect();
    for (at, line) in lines.iter().enumerate() {
        if owner[at].is_some() || tail_key[at].is_some() || wrapped[at] {
            continue;
        }
        let between = found.iter().enumerate().position(|(slot, cluster)| {
            gap(&line.rect, &cluster.rect) <= REACH * line.size && is_between(line, &bands[slot])
        });
        if let Some(slot) = between {
            claimed[slot].push(at);
            owner[at] = Some(slot);
        }
    }
    let mut heads: Vec<Vec<usize>> = claimed
        .iter()
        .enumerate()
        .map(|(slot, claimed)| {
            let boxes = figural_boxes(&found[slot], drawn.drawings, page, unit);
            titles(claimed, &lines, &boxes)
        })
        .collect();
    let mut adopted: Vec<Vec<usize>> = vec![Vec::new(); found.len()];
    for (slot, heads) in heads.iter().enumerate() {
        for &at in heads {
            let host = found.iter().enumerate().position(|(other, cluster)| {
                other != slot && contains(&cluster.rect, center(&lines[at].rect))
            });
            if let Some(host) = host {
                adopted[host].push(at);
            }
        }
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut slot_groups: Vec<std::ops::Range<usize>> = Vec::new();
    for (slot, mut heads) in heads.drain(..).enumerate() {
        let first = groups.len();
        heads.append(&mut adopted[slot]);
        if heads.is_empty() {
            groups.push(Group {
                members: std::mem::take(&mut claimed[slot]),
                base: Some(found[slot].rect),
            });
            slot_groups.push(first..groups.len());
            continue;
        }
        let mut titled = vec![false; lines.len()];
        for &at in &heads {
            titled[at] = true;
        }
        let members: Vec<usize> = claimed[slot]
            .iter()
            .copied()
            .filter(|&at| !titled[at])
            .collect();
        groups.extend(panels(
            &found[slot],
            drawn.drawings,
            &members,
            heads,
            &lines,
        ));
        slot_groups.push(first..groups.len());
    }
    let mut slot_of: Vec<usize> = vec![0; groups.len()];
    for (slot, range) in slot_groups.iter().enumerate() {
        for group in range.clone() {
            slot_of[group] = slot;
        }
    }
    let mut group_of: Vec<Option<usize>> = vec![None; lines.len()];
    for (slot, group) in groups.iter().enumerate() {
        for &at in &group.members {
            group_of[at] = Some(slot);
        }
    }
    let extents: Vec<Option<Rect>> = groups
        .iter()
        .map(|group| extent_of(group, &lines))
        .collect();
    work::add(groups.len() + lines.len());
    let mut legends_in: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    for (nth, legend) in legends.iter().enumerate() {
        let Some(host) = hosts[nth] else {
            continue;
        };
        work::add(slot_groups[host].len());
        let apart = |at: usize| extents[at].map_or(f64::MAX, |rect| gap(&legend.rect, &rect));
        let nearest = slot_groups[host]
            .clone()
            .min_by(|&a, &b| apart(a).total_cmp(&apart(b)));
        if let Some(group) = nearest {
            legends_in[group].push(nth);
            for &at in &legend.lines {
                group_of[at] = Some(group);
            }
        }
    }
    let kept: Vec<bool> = groups
        .iter()
        .enumerate()
        .map(|(slot, group)| {
            let own: Vec<&Line> = group.members.iter().map(|&at| &lines[at]).collect();
            let key: Vec<&Line> = legends_in[slot]
                .iter()
                .flat_map(|&nth| legends[nth].lines.iter().map(|&at| &lines[at]))
                .collect();
            let labels = own.iter().filter(|line| is_label(line)).count();
            let prose = own.len() - labels;
            let labels = labels + key.len();
            let mut members = own;
            members.extend(key.iter().copied());
            let extent = extents[slot].map_or(0.0, |rect| rect.width().max(rect.height()));
            let wedges = found[slot_of[slot]].bent >= MIN_FIGURE_DRAWINGS;
            labels >= MIN_LABELS
                && prose < labels
                && extent >= REACH * median_size(&members)
                && (scattered(&members) || (wedges && key.len() >= MIN_LABELS))
        })
        .collect();
    let mut parts: Vec<Vec<Line>> = vec![Vec::new(); groups.len()];
    let mut tails: Vec<Vec<((usize, usize), Line)>> = vec![Vec::new(); groups.len()];
    let mut rest = Vec::with_capacity(lines.len());
    for (at, (line, group)) in lines.into_iter().zip(group_of).enumerate() {
        match (group, tail_key[at]) {
            (Some(slot), Some(key)) if kept[slot] => tails[slot].push((key, line)),
            (Some(slot), None) if kept[slot] => parts[slot].push(line),
            _ => rest.push(line),
        }
    }
    let figures: Vec<Figure> = groups
        .iter()
        .enumerate()
        .zip(parts)
        .zip(tails)
        .filter(|(((slot, _), _), _)| kept[*slot])
        .map(|(((slot, group), lines), mut tail)| {
            let rect = lines
                .iter()
                .map(|line| line.rect)
                .chain(tail.iter().map(|(_, line)| line.rect))
                .chain(legends_in[slot].iter().map(|&nth| legends[nth].rect))
                .fold(group.base, join_rect)
                .unwrap_or_default();
            tail.sort_by_key(|&(key, _)| key);
            let mut ordered = reading_order(lines);
            ordered.extend(tail.into_iter().map(|(_, line)| line));
            Figure {
                rect,
                lines: ordered,
            }
        })
        .collect();
    (figures, rest)
}

#[cfg(test)]
#[path = "figures.test.rs"]
mod tests;
