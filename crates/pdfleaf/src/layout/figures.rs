use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::work;

const SCAN: usize = 32;
const MAX_FIGURES: usize = 32;
const MIN_FIGURE_DRAWINGS: usize = 3;
const MIN_AXES: usize = 2;
const MIN_LABELS: usize = 3;
const MAX_LABEL_WORDS: usize = 4;
const REACH: f64 = 3.0;
const SAME_ROW: f64 = 0.4;
const SAME_COLUMN: f64 = 0.5;
const SAME_EDGE: f64 = 2.0;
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
    fn is_figural(&self) -> bool {
        let loose = self.figural < 2 || self.spread.is_some_and(|spread| !spread.is_strip());
        let curved = self.bent >= 1 && (self.figural >= 2 || self.straight >= MIN_AXES);
        (self.figural >= MIN_FIGURE_DRAWINGS || curved) && loose
    }
}

fn clusters(drawings: &[Drawing], page: &Rect) -> Vec<Cluster> {
    work::add(drawings.len());
    let backdrop = |drawing: &Drawing| {
        let area = (drawing.x1 - drawing.x0) * (drawing.y1 - drawing.y0);
        area * 2.0 > page.width() * page.height()
    };
    let mut order: Vec<&Drawing> = drawings.iter().filter(|d| !backdrop(d)).collect();
    order.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut live: Vec<Cluster> = Vec::new();
    for drawing in order {
        let mut mine = Cluster {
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
        };
        let floor = live.len().saturating_sub(SCAN);
        work::add(live.len() - floor);
        let mut at = live.len();
        while at > floor {
            at -= 1;
            let other = live[at];
            let touches = other.rect.x1 >= drawing.x0
                && other.rect.y0 <= mine.rect.y1
                && mine.rect.y0 <= other.rect.y1;
            if touches {
                mine = Cluster {
                    rect: mine.rect.union(other.rect),
                    bent: mine.bent + other.bent,
                    figural: mine.figural + other.figural,
                    straight: mine.straight + other.straight,
                    spread: join_spread(mine.spread, other.spread),
                };
                live.swap_remove(at);
            }
        }
        live.push(mine);
    }
    live
}

fn is_numeric(word: &str) -> bool {
    word.chars().any(|char| char.is_ascii_digit())
        && word
            .chars()
            .all(|char| char.is_ascii_digit() || "%.,-+$()".contains(char))
}

fn is_label(line: &Line) -> bool {
    let mut words = line.text.split_whitespace();
    let count = words.clone().count();
    count > 0 && (count <= MAX_LABEL_WORDS || words.all(is_numeric))
}

fn center(rect: &Rect) -> (f64, f64) {
    ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0)
}

fn contains(rect: &Rect, (x, y): (f64, f64), reach: f64) -> bool {
    x >= rect.x0 - reach && x <= rect.x1 + reach && y >= rect.y0 - reach && y <= rect.y1 + reach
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
        let same = row.last().is_some_and(|last| {
            last.baseline - line.baseline <= SAME_ROW * last.size.min(line.size)
        });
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
pub(crate) fn detect(drawings: &[Drawing], lines: Vec<Line>) -> (Vec<Figure>, Vec<Line>) {
    let Some(page) = lines.iter().map(|line| line.rect).reduce(Rect::union) else {
        return (Vec::new(), lines);
    };
    let mut found: Vec<Cluster> = clusters(drawings, &page)
        .into_iter()
        .filter(Cluster::is_figural)
        .filter(|cluster| {
            cluster.rect.width() * cluster.rect.height() * 2.0 <= page.width() * page.height()
        })
        .collect();
    if found.is_empty() || lines.is_empty() {
        return (Vec::new(), lines);
    }
    found.sort_by_key(|cluster| std::cmp::Reverse((cluster.figural, cluster.straight)));
    found.truncate(MAX_FIGURES);
    work::add_product(found.len(), lines.len());
    let mut claimed: Vec<Vec<usize>> = vec![Vec::new(); found.len()];
    let mut labels: Vec<usize> = vec![0; found.len()];
    let mut owner: Vec<Option<usize>> = vec![None; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        let middle = center(&line.rect);
        let label = is_label(line);
        let reach = if label { REACH * line.size } else { 0.0 };
        let Some(slot) = found.iter().position(|c| contains(&c.rect, middle, reach)) else {
            continue;
        };
        claimed[slot].push(at);
        owner[at] = Some(slot);
        labels[slot] += usize::from(label);
    }
    let mut kept = vec![false; found.len()];
    for slot in 0..found.len() {
        let members: Vec<&Line> = claimed[slot].iter().map(|&at| &lines[at]).collect();
        let prose = members.len() - labels[slot];
        kept[slot] = labels[slot] >= MIN_LABELS && prose < labels[slot] && scattered(&members);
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
