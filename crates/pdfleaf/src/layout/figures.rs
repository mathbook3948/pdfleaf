use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::list::Marker;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::work;

const OPEN_CLUSTERS: usize = 32;
const MAX_FIGURES: usize = 32;
const MIN_FIGURE_DRAWINGS: usize = 3;
const MIN_AXES: usize = 2;
const MIN_LABELS: usize = 3;
const MAX_LABEL_WORDS: usize = 4;
const REACH: f64 = 3.0;
const SAME_ROW: f64 = 0.4;
const SAME_COLUMN: f64 = 0.5;
const SAME_EDGE: f64 = 2.0;
const SPAN: f64 = 0.9;
const THIN: f64 = 4.0;
const SIZE_EPSILON: f64 = 0.01;
const CJK_CHARS_PER_WORD: usize = 2;
const FILL_SHARE: (usize, usize) = (1, 2);

#[derive(Clone, Copy, Debug)]
struct Cluster {
    rect: Rect,
    bent: usize,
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
            figure: true,
        })
    }
}

impl Cluster {
    fn of(drawing: &Drawing) -> Cluster {
        Cluster {
            rect: Rect {
                x0: drawing.x0,
                y0: drawing.y0,
                x1: drawing.x1,
                y1: drawing.y1,
            },
            bent: usize::from(drawing.kind == DrawingKind::Bent),
            figural: usize::from(drawing.kind != DrawingKind::Straight),
            straight: usize::from(drawing.kind == DrawingKind::Straight),
            spread: (drawing.kind != DrawingKind::Straight).then(|| Spread::of(drawing)),
        }
    }

    fn join(self, other: Cluster) -> Cluster {
        Cluster {
            rect: self.rect.union(other.rect),
            bent: self.bent + other.bent,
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
        let loose = self.figural < 2 || self.spread.is_some_and(|spread| !spread.is_strip());
        let curved = self.bent >= 1 && (self.figural >= 2 || self.straight >= MIN_AXES);
        (self.figural >= MIN_FIGURE_DRAWINGS || curved) && loose
    }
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

fn clusters(drawings: &[Drawing], page: &Rect, unit: f64) -> Vec<Cluster> {
    work::add(drawings.len());
    let mut order: Vec<Cluster> = drawings
        .iter()
        .map(Cluster::of)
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

fn is_numeric(word: &str) -> bool {
    word.chars().any(|char| char.is_ascii_digit())
        && word
            .chars()
            .all(|char| char.is_ascii_digit() || "%.,-+$()".contains(char))
}

fn is_unplain(char: char) -> bool {
    matches!(char as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3ffff)
}

fn word_count(text: &str) -> usize {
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

fn stands_out(line: &Line, members: &[&Line]) -> bool {
    let bold = members.iter().filter(|member| member.font.bold).count();
    let larger = members
        .iter()
        .filter(|member| !std::ptr::eq(**member, line))
        .all(|member| line.size > member.size + SIZE_EPSILON);
    let bolder = line.font.bold && bold * 2 < members.len();
    !line.text.split_whitespace().all(is_numeric) && (larger || bolder)
}

fn titles(claimed: &[usize], lines: &[Line]) -> Vec<usize> {
    let members: Vec<&Line> = claimed.iter().map(|&at| &lines[at]).collect();
    let (marked, rest): (Vec<usize>, Vec<usize>) = claimed
        .iter()
        .partition(|&&at| stands_out(&lines[at], &members));
    let above = rest
        .iter()
        .map(|&at| center(&lines[at].rect).1)
        .reduce(f64::max);
    marked
        .into_iter()
        .filter(|&at| above.is_some_and(|above| center(&lines[at].rect).1 > above))
        .collect()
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
/// A line of text above all the other labels that is larger than each of them or bolder than they
/// are, and no number, is the title of the figure and stays outside it.
pub(crate) fn detect(drawn: &Drawn, lines: Vec<Line>) -> (Vec<Figure>, Vec<Line>) {
    let page = &drawn.page;
    if lines.is_empty() {
        return (Vec::new(), lines);
    }
    let unit = median_size(&lines.iter().collect::<Vec<_>>());
    let mut found: Vec<Cluster> = clusters(drawn.drawings, page, unit)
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
    let mut claimed: Vec<Vec<usize>> = vec![Vec::new(); found.len()];
    let mut owner: Vec<Option<usize>> = vec![None; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        let taken = found.iter().position(|cluster| {
            contains(&cluster.rect, center(&line.rect))
                || (is_label(line) && gap(&line.rect, &cluster.rect) <= REACH * line.size)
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
        if owner[at].is_some() {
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
    let mut labels: Vec<usize> = vec![0; found.len()];
    for slot in 0..found.len() {
        let heads = titles(&claimed[slot], &lines);
        for at in heads {
            owner[at] = None;
        }
        claimed[slot].retain(|&at| owner[at] == Some(slot));
        labels[slot] = claimed[slot]
            .iter()
            .filter(|&&at| is_label(&lines[at]))
            .count();
    }
    let mut kept = vec![false; found.len()];
    for slot in 0..found.len() {
        let members: Vec<&Line> = claimed[slot].iter().map(|&at| &lines[at]).collect();
        let prose = members.len() - labels[slot];
        let extent = found[slot].rect.width().max(found[slot].rect.height());
        kept[slot] = labels[slot] >= MIN_LABELS
            && prose < labels[slot]
            && extent >= REACH * median_size(&members)
            && scattered(&members);
    }
    let mut parts: Vec<Vec<Line>> = vec![Vec::new(); found.len()];
    let mut rest = Vec::with_capacity(lines.len());
    for (line, owner) in lines.into_iter().zip(owner) {
        match owner {
            Some(slot) if kept[slot] => parts[slot].push(line),
            _ => rest.push(line),
        }
    }
    let figures = found
        .iter()
        .zip(parts)
        .zip(kept)
        .filter(|(_, kept)| *kept)
        .map(|((cluster, lines), _)| {
            let rect = lines
                .iter()
                .fold(cluster.rect, |rect, line| rect.union(line.rect));
            Figure {
                rect,
                lines: reading_order(lines),
            }
        })
        .collect();
    (figures, rest)
}

#[cfg(test)]
#[path = "figures.test.rs"]
mod tests;
