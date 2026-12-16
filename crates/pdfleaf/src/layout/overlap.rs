use crate::layout::Rect;
use crate::work;
use std::cmp::Ordering;

struct Reach {
    order: Vec<usize>,
    from: Vec<f64>,
    to: Vec<f64>,
    rank: Vec<usize>,
    tree: Vec<f64>,
    leaves: usize,
    live: Vec<bool>,
}

impl Reach {
    fn of(boxes: &[Rect]) -> Reach {
        let mut order: Vec<usize> = (0..boxes.len()).collect();
        order.sort_by(|&a, &b| boxes[a].x0.total_cmp(&boxes[b].x0));
        let mut rank = vec![0; boxes.len()];
        for (at, &item) in order.iter().enumerate() {
            rank[item] = at;
        }
        let from: Vec<f64> = order.iter().map(|&item| boxes[item].x0).collect();
        let leaves = boxes.len().next_power_of_two();
        let reach = Reach {
            to: boxes.iter().map(|rect| rect.x1).collect(),
            order,
            from,
            rank,
            tree: vec![f64::NEG_INFINITY; 2 * leaves],
            leaves,
            live: vec![false; boxes.len()],
        };
        work::add(boxes.len().max(1) * reach.depth());
        reach
    }

    fn depth(&self) -> usize {
        self.leaves.ilog2() as usize + 1
    }

    fn insert(&mut self, item: usize) {
        work::add(self.depth());
        self.live[item] = true;
        self.set(item, self.to[item]);
    }

    fn remove(&mut self, item: usize) {
        if self.live[item] {
            work::add(self.depth());
            self.live[item] = false;
            self.set(item, f64::NEG_INFINITY);
        }
    }

    fn set(&mut self, item: usize, to: f64) {
        let mut at = self.leaves + self.rank[item];
        self.tree[at] = to;
        while at > 1 {
            at /= 2;
            self.tree[at] = self.tree[2 * at].max(self.tree[2 * at + 1]);
        }
    }

    fn meeting(&self, x0: f64, x1: f64) -> Option<usize> {
        work::add(2 * self.depth());
        let below = self
            .from
            .partition_point(|from| from.total_cmp(&x1) == Ordering::Less);
        self.first(1, 0, self.leaves, below, x0)
            .filter(|&place| place < self.from.len())
    }

    fn first(&self, node: usize, lo: usize, hi: usize, below: usize, past: f64) -> Option<usize> {
        if lo >= below || self.tree[node] <= past {
            return None;
        }
        if hi - lo == 1 {
            return Some(lo);
        }
        let mid = lo + (hi - lo) / 2;
        self.first(2 * node, lo, mid, below, past)
            .or_else(|| self.first(2 * node + 1, mid, hi, below, past))
    }

    fn item_at(&self, place: usize) -> usize {
        self.order[place]
    }
}

#[derive(Clone, Copy)]
enum Event {
    Leave(usize),
    Ask(usize),
    Enter(usize),
}

fn sweep(events: &mut [(f64, u8, Event)]) {
    work::add(events.len() * (events.len().max(2).ilog2() as usize + 1));
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
}

/// For each of `images`, whether it overlaps any box of `held`, where touching edges do not
/// overlap. Every box has `y0 <= y1`. Costs O((n + m) log (n + m)) however the boxes sit.
pub(crate) fn blocked(held: &[Rect], images: &[Rect]) -> Vec<bool> {
    let mut hit = vec![false; images.len()];
    if held.is_empty() || images.is_empty() {
        return hit;
    }
    let mut events: Vec<(f64, u8, Event)> = Vec::new();
    for (at, rect) in held.iter().enumerate() {
        if rect.y1 > rect.y0 {
            events.push((rect.y0, 2, Event::Enter(at)));
            events.push((rect.y1, 0, Event::Leave(at)));
        }
    }
    for (at, rect) in images.iter().enumerate() {
        let rank = if rect.y1 > rect.y0 { 3 } else { 1 };
        events.push((rect.y0, rank, Event::Ask(at)));
    }
    sweep(&mut events);
    let mut active = Reach::of(held);
    for &(_, _, event) in &events {
        match event {
            Event::Enter(at) => active.insert(at),
            Event::Leave(at) => active.remove(at),
            Event::Ask(at) => {
                hit[at] = active.meeting(images[at].x0, images[at].x1).is_some();
            }
        }
    }
    let mut events: Vec<(f64, u8, Event)> = Vec::new();
    for (at, rect) in images.iter().enumerate() {
        if rect.y1 > rect.y0 {
            events.push((rect.y0, 2, Event::Enter(at)));
            events.push((rect.y1, 0, Event::Leave(at)));
        }
    }
    for (at, rect) in held.iter().enumerate() {
        events.push((rect.y0, 1, Event::Ask(at)));
    }
    sweep(&mut events);
    let mut active = Reach::of(images);
    for &(_, _, event) in &events {
        match event {
            Event::Enter(at) => active.insert(at),
            Event::Leave(at) => active.remove(at),
            Event::Ask(at) => {
                while let Some(place) = active.meeting(held[at].x0, held[at].x1) {
                    let image = active.item_at(place);
                    hit[image] = true;
                    active.remove(image);
                }
            }
        }
    }
    hit
}

#[cfg(test)]
#[path = "overlap.test.rs"]
mod tests;
