/// The part of a page that decides where its glyphs land: the crop box and the rotation.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PageGeometry {
    pub(crate) crop_box: [f64; 4],
    pub(crate) rotate: i64,
}

impl PageGeometry {
    /// The width and height of the displayed page: the crop box turned by the page rotation.
    pub(crate) fn displayed_size(&self) -> (f64, f64) {
        let [x0, y0, x1, y1] = self.crop_box;
        let (width, height) = ((x1 - x0).abs(), (y1 - y0).abs());
        match self.rotate.rem_euclid(360) {
            90 | 270 => (height, width),
            _ => (width, height),
        }
    }

    /// The box on the displayed page of a box in the default user space of the page, as left,
    /// bottom, right, and top.
    pub(crate) fn displayed_box(&self, [x0, y0, x1, y1]: [f64; 4]) -> [f64; 4] {
        let matrix = page_matrix(self);
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| matrix.apply(x, y));
        let low = |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::INFINITY, f64::min);
        let high =
            |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        [low(|c| c.0), low(|c| c.1), high(|c| c.0), high(|c| c.1)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Matrix {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl Matrix {
    pub(super) const IDENTITY: Matrix = Matrix {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub(super) const HALF_TURN: Matrix = Matrix {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: -1.0,
        e: 0.0,
        f: 0.0,
    };

    pub(super) const MIRROR: Matrix = Matrix {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub(super) fn translation(x: f64, y: f64) -> Matrix {
        Matrix {
            e: x,
            f: y,
            ..Matrix::IDENTITY
        }
    }

    pub(super) fn from_numbers(values: &[f64]) -> Option<Matrix> {
        match values {
            [a, b, c, d, e, f] => Some(Matrix {
                a: *a,
                b: *b,
                c: *c,
                d: *d,
                e: *e,
                f: *f,
            }),
            _ => None,
        }
    }

    pub(super) fn then(self, next: Matrix) -> Matrix {
        Matrix {
            a: self.a * next.a + self.b * next.c,
            b: self.a * next.b + self.b * next.d,
            c: self.c * next.a + self.d * next.c,
            d: self.c * next.b + self.d * next.d,
            e: self.e * next.a + self.f * next.c + next.e,
            f: self.e * next.b + self.f * next.d + next.f,
        }
    }

    pub(super) fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            x * self.a + y * self.c + self.e,
            x * self.b + y * self.d + self.f,
        )
    }
}

/// Where the point (`x`, `y`) of default user space lands on the page as it is displayed.
pub(crate) fn displayed_point(geometry: &PageGeometry, x: f64, y: f64) -> (f64, f64) {
    page_matrix(geometry).apply(x, y)
}

pub(super) fn page_matrix(geometry: &PageGeometry) -> Matrix {
    let [x0, y0, x1, y1] = geometry.crop_box;
    let (left, right) = (x0.min(x1), x0.max(x1));
    let (bottom, top) = (y0.min(y1), y0.max(y1));
    let (width, height) = (right - left, top - bottom);
    let shift = Matrix::translation(-left, -bottom);
    let rotation = match geometry.rotate.rem_euclid(360) {
        90 => Matrix {
            a: 0.0,
            b: -1.0,
            c: 1.0,
            d: 0.0,
            e: 0.0,
            f: width,
        },
        180 => Matrix {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: -1.0,
            e: width,
            f: height,
        },
        270 => Matrix {
            a: 0.0,
            b: 1.0,
            c: -1.0,
            d: 0.0,
            e: height,
            f: 0.0,
        },
        _ => Matrix::IDENTITY,
    };
    shift.then(rotation)
}
