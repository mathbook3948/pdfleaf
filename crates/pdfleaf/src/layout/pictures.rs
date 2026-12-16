use crate::layout::Block;
use crate::layout::order::Item;
use crate::work;
use std::collections::BinaryHeap;

fn placed(block: &Block) -> crate::layout::Rect {
    match block {
        Block::Text(text) => text.page_rect(),
        other => other.rect(),
    }
}

/// Puts each picture into a finished reading order without moving anything in it.
///
/// A picture goes after the last item that holds both its left edge and its top. Else it goes
/// before the first item of the order that lies in its column band, which is the span its left
/// and right edges cover, and that starts at or below the top of the picture. Where no item does,
/// it goes after the last item in its band, and where the band holds none, at the end. Pictures that fall at one place keep the order of their tops, and then of their left
/// edges.
pub(crate) fn insert(ordered: Vec<Item>, pictures: Vec<Block>) -> Vec<Item> {
    work::add(ordered.len() + pictures.len());
    if pictures.is_empty() {
        return ordered;
    }
    let mut by_top: Vec<usize> = (0..pictures.len()).collect();
    work::add(
        pictures
            .len()
            .saturating_mul(pictures.len().ilog2() as usize + 1),
    );
    by_top.sort_by(|&a, &b| {
        let (a, b) = (placed(&pictures[a]), placed(&pictures[b]));
        b.y1.total_cmp(&a.y1).then(a.x0.total_cmp(&b.x0))
    });
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); ordered.len()];
    let mut open = Bands::new(&pictures, &by_top);
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); ordered.len()];
    for (picture, held) in holders(&ordered, &pictures, &by_top)
        .into_iter()
        .enumerate()
    {
        if let Some(at) = held {
            open.finish(picture);
            after[at].push(picture);
        }
    }
    for (at, item) in ordered.iter().enumerate() {
        let rect = item.rect();
        open.take((rect.x0, rect.x1), Some(rect.y1), |picture| {
            before[at].push(picture)
        });
    }
    for (at, item) in ordered.iter().enumerate().rev() {
        let rect = item.rect();
        open.take((rect.x0, rect.x1), None, |picture| after[at].push(picture));
    }
    let mut last = Vec::new();
    open.rest(|picture| last.push(picture));
    let mut slots: Vec<Option<Block>> = pictures.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(ordered.len() + slots.len());
    let mut position = vec![0usize; slots.len()];
    for (place, &picture) in by_top.iter().enumerate() {
        position[picture] = place;
    }
    let mut emit = |list: &mut Vec<usize>, out: &mut Vec<Item>| {
        list.sort_by_key(|&picture| position[picture]);
        work::add(list.len());
        for &picture in list.iter() {
            if let Some(block) = slots[picture].take() {
                out.push(Item::Block(block));
            }
        }
    };
    for (at, item) in ordered.into_iter().enumerate() {
        emit(&mut before[at], &mut out);
        out.push(item);
        emit(&mut after[at], &mut out);
    }
    emit(&mut last, &mut out);
    out
}

fn leaves(xs: &[f64], x0: f64, x1: f64) -> (usize, usize) {
    let low = 2 * xs.partition_point(|&x| x < x0);
    let high = 2 * xs.partition_point(|&x| x < x1) + 1;
    (low, high)
}

fn leaf_of(xs: &[f64], x: f64) -> Option<usize> {
    let below = xs.partition_point(|&held| held <= x);
    match below {
        0 => None,
        _ if xs[below - 1] == x => Some(2 * (below - 1)),
        _ if below == xs.len() => None,
        _ => Some(2 * below - 1),
    }
}

fn decompose(width: usize, low: usize, high: usize, mut visit: impl FnMut(usize)) {
    let (mut l, mut r) = (low + width, high + width);
    while l < r {
        if l & 1 == 1 {
            visit(l);
            l += 1;
        }
        if r & 1 == 1 {
            r -= 1;
            visit(r);
        }
        l >>= 1;
        r >>= 1;
    }
}

fn holders(ordered: &[Item], pictures: &[Block], by_top: &[usize]) -> Vec<Option<usize>> {
    let mut xs: Vec<f64> = ordered
        .iter()
        .flat_map(|item| [item.rect().x0, item.rect().x1])
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let width = 2 * xs.len();
    let mut by_bottom: Vec<usize> = (0..ordered.len()).collect();
    by_bottom.sort_by(|&a, &b| ordered[b].rect().y1.total_cmp(&ordered[a].rect().y1));
    work::add((ordered.len() + 1) * (width.max(2).ilog2() as usize + 1));
    let mut nodes: Vec<BinaryHeap<usize>> = vec![BinaryHeap::new(); 2 * width];
    let mut next = 0;
    let mut held = vec![None; pictures.len()];
    for &picture in by_top {
        let edge = placed(&pictures[picture]);
        while let Some(&at) = by_bottom.get(next) {
            let rect = ordered[at].rect();
            if rect.y1 <= edge.y1 {
                break;
            }
            next += 1;
            let (low, high) = leaves(&xs, rect.x0, rect.x1);
            decompose(width, low, high, |node| nodes[node].push(at));
        }
        let Some(leaf) = leaf_of(&xs, edge.x0) else {
            continue;
        };
        let mut node = leaf + width;
        while node >= 1 {
            while let Some(&at) = nodes[node].peek() {
                if ordered[at].rect().y0 <= edge.y1 {
                    held[picture] = held[picture].max(Some(at));
                    break;
                }
                nodes[node].pop();
                work::add(1);
            }
            node >>= 1;
        }
    }
    held
}

struct Bands {
    xs: Vec<f64>,
    width: usize,
    nodes: Vec<Vec<usize>>,
    heads: Vec<usize>,
    tops: Vec<f64>,
    done: Vec<bool>,
    starts: Vec<f64>,
    seat: Vec<usize>,
    best: Vec<Option<(f64, usize)>>,
}

impl Bands {
    fn new(pictures: &[Block], by_top: &[usize]) -> Bands {
        let mut xs: Vec<f64> = pictures
            .iter()
            .flat_map(|picture| [placed(picture).x0, placed(picture).x1])
            .collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup();
        let width = 2 * xs.len();
        let mut nodes = vec![Vec::new(); 2 * width];
        work::add(by_top.len() * (width.ilog2() as usize + 1));
        for &picture in by_top {
            let rect = placed(&pictures[picture]);
            let (low, high) = leaves(&xs, rect.x0, rect.x1);
            decompose(width, low, high, |node| nodes[node].push(picture));
        }
        let mut left: Vec<usize> = (0..pictures.len()).collect();
        left.sort_by(|&a, &b| placed(&pictures[a]).x0.total_cmp(&placed(&pictures[b]).x0));
        let count = pictures.len();
        let mut seat = vec![0; count];
        let mut best = vec![None; 2 * count];
        for (place, &picture) in left.iter().enumerate() {
            seat[picture] = place;
            best[count + place] = Some((placed(&pictures[picture]).y1, picture));
        }
        for node in (1..count).rev() {
            best[node] = stronger(best[2 * node], best[2 * node + 1]);
        }
        Bands {
            heads: vec![0; nodes.len()],
            tops: pictures.iter().map(|picture| placed(picture).y1).collect(),
            done: vec![false; count],
            starts: left
                .iter()
                .map(|&picture| placed(&pictures[picture]).x0)
                .collect(),
            seat,
            best,
            xs,
            width,
            nodes,
        }
    }

    fn finish(&mut self, picture: usize) {
        self.done[picture] = true;
        let count = self.done.len();
        let mut node = count + self.seat[picture];
        self.best[node] = None;
        while node > 1 {
            node >>= 1;
            self.best[node] = stronger(self.best[2 * node], self.best[2 * node + 1]);
        }
    }

    fn take(&mut self, span: (f64, f64), top: Option<f64>, mut found: impl FnMut(usize)) {
        let enough = |held: f64| top.is_none_or(|top| held >= top);
        if let Some(leaf) = leaf_of(&self.xs, span.0) {
            let mut node = leaf + self.width;
            work::add(node.ilog2() as usize + 1);
            while node >= 1 {
                while let Some(&picture) = self.nodes[node].get(self.heads[node]) {
                    if !enough(self.tops[picture]) {
                        break;
                    }
                    self.heads[node] += 1;
                    work::add(1);
                    if !self.done[picture] {
                        self.finish(picture);
                        found(picture);
                    }
                }
                node >>= 1;
            }
        }
        let count = self.done.len();
        let low = self.starts.partition_point(|&x| x < span.0);
        let high = self.starts.partition_point(|&x| x <= span.1);
        work::add(count.max(1).ilog2() as usize + 1);
        if low >= high {
            return;
        }
        loop {
            let (mut l, mut r) = (low + count, high + count);
            let mut pick = None;
            while l < r {
                if l & 1 == 1 {
                    pick = stronger(pick, self.best[l]);
                    l += 1;
                }
                if r & 1 == 1 {
                    r -= 1;
                    pick = stronger(pick, self.best[r]);
                }
                l >>= 1;
                r >>= 1;
            }
            match pick {
                Some((held, picture)) if enough(held) => {
                    work::add(count.max(1).ilog2() as usize + 1);
                    self.finish(picture);
                    found(picture);
                }
                _ => break,
            }
        }
    }

    fn rest(&mut self, mut found: impl FnMut(usize)) {
        for picture in 0..self.done.len() {
            if !self.done[picture] {
                self.finish(picture);
                found(picture);
            }
        }
    }
}

fn stronger(a: Option<(f64, usize)>, b: Option<(f64, usize)>) -> Option<(f64, usize)> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.0 > a.0 { b } else { a }),
        (a, None) => a,
        (None, b) => b,
    }
}

#[cfg(test)]
#[path = "pictures.test.rs"]
mod tests;
