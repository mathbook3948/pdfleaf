use crate::text::Orientation;
use crate::text::Ruling;

pub(super) const MAX_RAW_RULINGS: usize = 4_000;
const AXIS_TOLERANCE: f64 = 1.0;
const MIN_LENGTH: f64 = 2.0;
const MAX_THIN_SIDE: f64 = 3.0;

pub(super) type Point = (f64, f64);

#[derive(Debug, Default)]
pub(super) struct Rulings {
    found: Vec<Ruling>,
    raw: usize,
    overflowed: bool,
}

impl Rulings {
    pub(super) fn is_overflowed(&self) -> bool {
        self.overflowed
    }

    pub(super) fn into_found(self) -> Vec<Ruling> {
        if self.overflowed {
            Vec::new()
        } else {
            self.found
        }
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

    fn add_stroked(&mut self, from: Point, to: Point) {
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
            });
        } else if dx <= AXIS_TOLERANCE && dy >= MIN_LENGTH {
            self.found.push(Ruling {
                orientation: Orientation::Vertical,
                at: (from.0 + to.0) / 2.0,
                from: from.1.min(to.1),
                to: from.1.max(to.1),
            });
        }
    }

    fn add_filled(&mut self, corners: &[Point; 4]) {
        if !self.count(1) {
            return;
        }
        let xs = corners.map(|corner| corner.0);
        let ys = corners.map(|corner| corner.1);
        let (left, right) = (min_of(&xs), max_of(&xs));
        let (bottom, top) = (min_of(&ys), max_of(&ys));
        let (width, height) = (right - left, top - bottom);
        let upright = (0..4).all(|index| {
            let (from, to) = (corners[index], corners[(index + 1) % 4]);
            (to.0 - from.0).abs() <= AXIS_TOLERANCE || (to.1 - from.1).abs() <= AXIS_TOLERANCE
        });
        let thin = width.min(height) <= MAX_THIN_SIDE;
        if !(upright && thin && width.max(height) >= MIN_LENGTH && width.is_finite()) {
            return;
        }
        if width >= height {
            self.found.push(Ruling {
                orientation: Orientation::Horizontal,
                at: (bottom + top) / 2.0,
                from: left,
                to: right,
            });
        } else {
            self.found.push(Ruling {
                orientation: Orientation::Vertical,
                at: (left + right) / 2.0,
                from: bottom,
                to: top,
            });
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
pub(super) struct Path {
    start: Option<Point>,
    current: Option<Point>,
    open: Vec<(Point, Point)>,
    curved: bool,
    lines: Vec<(Point, Point)>,
    rects: Vec<[Point; 4]>,
    full: bool,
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

    pub(super) fn move_to(&mut self, point: Point) {
        self.end_subpath();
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
        self.current = Some(point);
    }

    pub(super) fn curve_to(&mut self, point: Point) {
        if self.current.is_some() {
            self.curved = true;
            self.current = Some(point);
        }
    }

    pub(super) fn close(&mut self) {
        if let (Some(current), Some(start)) = (self.current, self.start) {
            if self.room() {
                self.open.push((current, start));
            }
            self.current = Some(start);
        }
    }

    pub(super) fn rectangle(&mut self, corners: [Point; 4]) {
        self.end_subpath();
        if self.room() {
            self.rects.push(corners);
        }
        self.start = Some(corners[0]);
        self.current = Some(corners[0]);
    }

    fn end_subpath(&mut self) {
        if self.curved {
            self.open.clear();
        } else {
            self.lines.append(&mut self.open);
        }
        self.curved = false;
    }

    pub(super) fn discard(&mut self) {
        *self = Path::default();
    }

    pub(super) fn paint(&mut self, stroke: bool, fill: bool, out: &mut Rulings) {
        self.end_subpath();
        if self.full {
            out.overflow();
        }
        if stroke {
            for (from, to) in &self.lines {
                out.add_stroked(*from, *to);
            }
            for corners in &self.rects {
                for index in 0..4 {
                    out.add_stroked(corners[index], corners[(index + 1) % 4]);
                }
            }
        }
        if fill {
            for corners in &self.rects {
                out.add_filled(corners);
            }
        }
        self.discard();
    }
}
