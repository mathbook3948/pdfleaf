use crate::text::Dot;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::text::Shading;
use crate::text::ink::Ink;
use crate::text::shade;
use crate::text::shade::Shade;

pub(super) const MAX_RAW_RULINGS: usize = 4_000;
pub(super) const MAX_SHADES: usize = 2_000;
const MAX_DOTS: usize = 4_000;
pub(super) const MAX_DRAWINGS: usize = 4_000;
const MAX_DOT_SIDE: f64 = 40.0;
const AXIS_TOLERANCE: f64 = 1.0;
const MIN_LENGTH: f64 = 2.0;
const MAX_THIN_SIDE: f64 = 3.0;
const MIN_POLYGON_SIDES: usize = 3;
const MAX_POLYGON_SIDES: usize = 8;
const TURN_EPSILON: f64 = 1e-4;
const MIN_FRAME_SIDES: usize = 8;
const MIN_FRAME_EDGES: usize = 4;
const MIN_FRAME_SIZE: f64 = 4.0 * MAX_THIN_SIDE;

pub(super) type Point = (f64, f64);

/// How wide a stroke paints a horizontal and a vertical line on the page, across the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pen {
    pub(super) horizontal: f64,
    pub(super) vertical: f64,
}

impl Pen {
    pub(super) const HAIRLINE: Pen = Pen {
        horizontal: 0.0,
        vertical: 0.0,
    };
}

#[derive(Debug, Default)]
pub(super) struct Rulings {
    found: Vec<Ruling>,
    shades: Vec<Shade>,
    raw: usize,
    overflowed: bool,
    shades_overflowed: bool,
}

impl Rulings {
    pub(super) fn is_overflowed(&self) -> bool {
        self.overflowed
    }

    pub(super) fn into_found(self) -> (Vec<Ruling>, Shading) {
        if self.overflowed {
            return (Vec::new(), Shading::default());
        }
        let mut shading = Shading::default();
        if !self.shades_overflowed {
            shading = shade::shading(&self.shades);
            if self.found.len() + shading.grids.len() > MAX_RAW_RULINGS {
                shading.grids.clear();
            }
            if shading.bands.len() > MAX_RAW_RULINGS {
                shading.bands.clear();
            }
        }
        (self.found, shading)
    }

    fn overflow(&mut self) {
        self.overflowed = true;
        self.found = Vec::new();
    }

    fn count(&mut self, raw: usize) -> bool {
        self.raw += raw;
        if self.raw > MAX_RAW_RULINGS {
            self.overflow();
        }
        !self.overflowed
    }

    fn add_stroked(&mut self, from: Point, to: Point, pen: Pen) {
        if !self.count(1) {
            return;
        }
        let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        if dy <= AXIS_TOLERANCE && dx >= MIN_LENGTH {
            self.found.push(Ruling {
                orientation: Orientation::Horizontal,
                at: (from.1 + to.1) / 2.0,
                from: from.0.min(to.0),
                to: from.0.max(to.0),
                width: pen.horizontal,
            });
        } else if dx <= AXIS_TOLERANCE && dy >= MIN_LENGTH {
            self.found.push(Ruling {
                orientation: Orientation::Vertical,
                at: (from.0 + to.0) / 2.0,
                from: from.1.min(to.1),
                to: from.1.max(to.1),
                width: pen.vertical,
            });
        }
    }

    fn add_filled(&mut self, corners: &[Point; 4], ink: Ink) {
        let upright = (0..4).all(|index| {
            let (from, to) = (corners[index], corners[(index + 1) % 4]);
            (to.0 - from.0).abs() <= AXIS_TOLERANCE || (to.1 - from.1).abs() <= AXIS_TOLERANCE
        });
        if upright {
            let (xs, ys) = (
                corners.map(|corner| corner.0),
                corners.map(|corner| corner.1),
            );
            self.add_thin_box(xs, ys);
            self.add_shade(xs, ys, ink);
        }
    }

    fn add_shade(&mut self, xs: [f64; 4], ys: [f64; 4], ink: Ink) {
        let (x0, x1, y0, y1) = (min_of(&xs), max_of(&xs), min_of(&ys), max_of(&ys));
        let thick = (x1 - x0).min(y1 - y0) > MAX_THIN_SIDE;
        if !(thick && (x1 - x0).max(y1 - y0).is_finite()) || ink.is_paper() {
            return;
        }
        if self.shades.len() < MAX_SHADES {
            self.shades.push(Shade {
                x0,
                y0,
                x1,
                y1,
                ink,
            });
        } else {
            self.shades_overflowed = true;
        }
    }

    fn add_polygon(&mut self, [x0, y0, x1, y1]: [f64; 4]) {
        self.add_thin_box([x0, x1, x1, x0], [y0, y0, y1, y1]);
    }

    fn add_thin_box(&mut self, xs: [f64; 4], ys: [f64; 4]) {
        if !self.count(1) {
            return;
        }
        let (left, right) = (min_of(&xs), max_of(&xs));
        let (bottom, top) = (min_of(&ys), max_of(&ys));
        let (width, height) = (right - left, top - bottom);
        let thin = width.min(height) <= MAX_THIN_SIDE;
        if !(thin && width.max(height) >= MIN_LENGTH && width.is_finite()) {
            return;
        }
        if width >= height {
            self.found.push(Ruling {
                orientation: Orientation::Horizontal,
                at: (bottom + top) / 2.0,
                from: left,
                to: right,
                width: height,
            });
        } else {
            self.found.push(Ruling {
                orientation: Orientation::Vertical,
                at: (left + right) / 2.0,
                from: bottom,
                to: top,
                width,
            });
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Dots {
    found: Vec<Dot>,
    drawings: Vec<Drawing>,
}

impl Dots {
    pub(super) fn into_found(self) -> (Vec<Dot>, Vec<Drawing>) {
        (self.found, self.drawings)
    }

    pub(super) fn add_drawing(&mut self, drawing: Drawing) {
        if self.drawings.len() < MAX_DRAWINGS {
            self.drawings.push(drawing);
        }
    }

    fn add(&mut self, dot: Dot) {
        if dot.is_squarish() && self.found.len() < MAX_DOTS {
            self.found.push(dot);
        }
    }
}

fn min_of(values: &[f64; 4]) -> f64 {
    values.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max_of(values: &[f64; 4]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

#[derive(Debug, Default)]
struct Turns {
    first: Option<Point>,
    last: Option<Point>,
    side: f64,
    reflex: bool,
}

impl Turns {
    fn edge(&mut self, from: Point, to: Point) {
        let edge = (to.0 - from.0, to.1 - from.1);
        if edge == (0.0, 0.0) {
            return;
        }
        match self.last {
            Some(last) => self.turn(last, edge),
            None => self.first = Some(edge),
        }
        self.last = Some(edge);
    }

    fn turn(&mut self, (ax, ay): Point, (bx, by): Point) {
        let cross = ax * by - ay * bx;
        if cross.abs() <= TURN_EPSILON * ax.hypot(ay) * bx.hypot(by) {
            return;
        }
        let side = cross.signum();
        if self.side == 0.0 {
            self.side = side;
        } else if self.side != side {
            self.reflex = true;
        }
    }

    fn is_convex_ring(&self) -> bool {
        let mut closed = Turns {
            first: self.first,
            last: self.last,
            side: self.side,
            reflex: self.reflex,
        };
        if let (Some(last), Some(first)) = (self.last, self.first) {
            closed.turn(last, first);
        }
        !closed.reflex
    }
}

#[derive(Debug, Default)]
pub(super) struct Path {
    start: Option<Point>,
    current: Option<Point>,
    open: Vec<(Point, Point)>,
    curved: bool,
    lines: Vec<(Point, Point)>,
    rects: Vec<[Point; 4]>,
    polygons: Vec<[f64; 4]>,
    frames: Vec<(Point, Point)>,
    full: bool,
    bounds: Option<[f64; 4]>,
    subpaths: usize,
    round: bool,
    diagonal: bool,
    slants: usize,
    turns: Turns,
    reach: Option<[f64; 4]>,
    parts: Vec<([f64; 4], bool, usize)>,
}

impl Path {
    fn size(&self) -> usize {
        self.open.len() + self.lines.len() + self.rects.len()
    }

    fn room(&mut self) -> bool {
        if self.size() > MAX_RAW_RULINGS {
            self.full = true;
        }
        !self.full
    }

    fn extend(&mut self, point: Point) {
        let (x, y) = point;
        let grow = |bounds: Option<[f64; 4]>| match bounds {
            Some([x0, y0, x1, y1]) => [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
            None => [x, y, x, y],
        };
        self.bounds = Some(grow(self.bounds));
        self.reach = Some(grow(self.reach));
    }

    pub(super) fn move_to(&mut self, point: Point) {
        self.end_subpath();
        self.subpaths += 1;
        self.extend(point);
        self.start = Some(point);
        self.current = Some(point);
    }

    pub(super) fn line_to(&mut self, point: Point) {
        let Some(current) = self.current else {
            return;
        };
        if self.room() {
            self.open.push((current, point));
        }
        self.note_edge(current, point);
        self.turns.edge(current, point);
        self.extend(point);
        self.current = Some(point);
    }

    fn note_edge(&mut self, from: Point, to: Point) {
        let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
        if dx > AXIS_TOLERANCE && dy > AXIS_TOLERANCE {
            self.diagonal = true;
            self.slants += 1;
        }
    }

    pub(super) fn curve_to(&mut self, controls: &[Point], point: Point) {
        if self.current.is_some() {
            self.curved = true;
            self.round = true;
            self.turns.reflex = true;
            for control in controls {
                self.extend(*control);
            }
            self.extend(point);
            self.current = Some(point);
        }
    }

    pub(super) fn close(&mut self) {
        if let (Some(current), Some(start)) = (self.current, self.start) {
            if self.room() {
                self.open.push((current, start));
            }
            self.note_edge(current, start);
            if (start.0 - current.0).abs() > AXIS_TOLERANCE
                || (start.1 - current.1).abs() > AXIS_TOLERANCE
            {
                self.turns.edge(current, start);
            }
            self.current = Some(start);
        }
    }

    pub(super) fn rectangle(&mut self, corners: [Point; 4]) {
        self.end_subpath();
        self.subpaths += 1;
        for corner in corners {
            self.extend(corner);
        }
        if self.room() {
            self.rects.push(corners);
        }
        self.start = Some(corners[0]);
        self.current = Some(corners[0]);
    }

    fn counts_slants(&self) -> bool {
        let meets = match (self.start, self.current) {
            (Some((x0, y0)), Some((x1, y1))) => {
                (x1 - x0).abs() <= AXIS_TOLERANCE && (y1 - y0).abs() <= AXIS_TOLERANCE
            }
            _ => false,
        };
        !meets || (self.open.len() > MAX_POLYGON_SIDES && !self.turns.is_convex_ring())
    }

    fn end_subpath(&mut self) {
        if let Some(reach) = self.reach.take()
            && (reach[2] > reach[0] || reach[3] > reach[1])
            && self.parts.len() < MAX_DRAWINGS
        {
            let counted = self.counts_slants();
            self.parts.push((
                reach,
                self.curved || self.diagonal,
                if counted { self.slants } else { 0 },
            ));
        }
        self.diagonal = false;
        self.slants = 0;
        self.turns = Turns::default();
        if self.curved {
            self.open.clear();
        } else {
            if (MIN_POLYGON_SIDES..=MAX_POLYGON_SIDES).contains(&self.open.len()) && self.room() {
                let points = self.open.iter().flat_map(|(from, to)| [*from, *to]);
                let bounds = points.fold(
                    [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                    |[x0, y0, x1, y1], (x, y)| [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
                );
                self.polygons.push(bounds);
            }
            self.keep_frame();
            self.lines.append(&mut self.open);
        }
        self.curved = false;
    }

    fn keep_frame(&mut self) {
        if self.open.len() < MIN_FRAME_SIDES || !self.room() {
            return;
        }
        let long = |(from, to): &(Point, Point)| {
            let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
            (dy <= AXIS_TOLERANCE && dx >= MIN_FRAME_SIZE)
                || (dx <= AXIS_TOLERANCE && dy >= MIN_FRAME_SIZE)
        };
        if self.open.iter().filter(|edge| long(edge)).count() >= MIN_FRAME_EDGES {
            self.frames
                .extend(self.open.iter().filter(|edge| long(edge)).copied());
        }
    }

    pub(super) fn bounds(&self) -> Option<[f64; 4]> {
        self.bounds
    }

    pub(super) fn discard(&mut self) {
        *self = Path::default();
    }

    fn dot(&self, stroked: bool, filled: bool, ink: Ink) -> Option<Dot> {
        let [x0, y0, x1, y1] = self.bounds?;
        let small = (x1 - x0).max(y1 - y0) <= MAX_DOT_SIDE;
        (self.subpaths == 1 && small && x1 > x0 && y1 > y0).then_some(Dot {
            x0,
            y0,
            x1,
            y1,
            round: self.round,
            filled,
            stroked,
            ink,
        })
    }

    fn drawings(
        &self,
        fill: bool,
        stroke: bool,
        (fill_ink, stroke_ink): (Ink, Ink),
    ) -> impl Iterator<Item = Drawing> + '_ {
        let ink = if stroke && !fill {
            stroke_ink
        } else {
            fill_ink
        };
        let blank = fill && !stroke && fill_ink.is_paper();
        self.parts
            .iter()
            .filter(move |(bounds, ..)| !blank && bounds.iter().all(|value| value.is_finite()))
            .map(move |&([x0, y0, x1, y1], bent, slants)| Drawing {
                x0,
                y0,
                x1,
                y1,
                kind: match (bent, fill && (x1 - x0).min(y1 - y0) > MAX_THIN_SIDE) {
                    (true, _) => DrawingKind::Bent,
                    (false, true) => DrawingKind::Solid,
                    (false, false) => DrawingKind::Straight,
                },
                slants,
                ink,
                filled: fill,
            })
    }

    pub(super) fn paint(
        &mut self,
        stroke: Option<Pen>,
        fill: bool,
        out: &mut Rulings,
        dots: &mut Dots,
        inks: (Ink, Ink),
    ) {
        self.end_subpath();
        let stroked = stroke.is_some();
        if let Some(dot) = self.dot(stroked, fill, if fill { inks.0 } else { inks.1 }) {
            dots.add(dot);
        }
        for drawing in self.drawings(fill, stroked, inks) {
            dots.add_drawing(drawing);
        }
        if self.full {
            out.overflow();
        }
        if let Some(pen) = stroke.filter(|_| !out.is_overflowed()) {
            for (from, to) in &self.lines {
                out.add_stroked(*from, *to, pen);
            }
            for corners in &self.rects {
                for index in 0..4 {
                    out.add_stroked(corners[index], corners[(index + 1) % 4], pen);
                }
            }
        }
        if fill && !out.is_overflowed() {
            for corners in &self.rects {
                out.add_filled(corners, inks.0);
            }
            for bounds in &self.polygons {
                out.add_polygon(*bounds);
            }
            for (from, to) in &self.frames {
                out.add_stroked(*from, *to, Pen::HAIRLINE);
            }
        }
        self.discard();
    }
}
