/// The part of the page a clipping path leaves visible, kept as a box on the displayed page.
///
/// A box is exact for a clip drawn as an upright rectangle and a superset of any other clip, so
/// a glyph the box rules out is hidden whatever shape the clip has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Clip {
    Open,
    Within([f64; 4]),
    Empty,
}

impl Clip {
    /// This clip cut down to what a clipping path with the box `bounds` also leaves visible.
    ///
    /// A box that is not finite narrows nothing.
    pub(super) fn narrowed(self, bounds: [f64; 4]) -> Clip {
        if !bounds.iter().all(|value| value.is_finite()) {
            return self;
        }
        let [x0, y0, x1, y1] = bounds;
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        match self {
            Clip::Open => Clip::Within([x0, y0, x1, y1]),
            Clip::Empty => Clip::Empty,
            Clip::Within([a0, b0, a1, b1]) => {
                let (x0, y0, x1, y1) = (x0.max(a0), y0.max(b0), x1.min(a1), y1.min(b1));
                if x0 > x1 || y0 > y1 {
                    Clip::Empty
                } else {
                    Clip::Within([x0, y0, x1, y1])
                }
            }
        }
    }

    /// The edges of the clip when the box `x0, y0, x1, y1` is not wholly inside it.
    pub(super) fn edges_cutting(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> Option<[f64; 4]> {
        match self {
            Clip::Within(edges @ [a0, b0, a1, b1])
                if x0.min(x1) < *a0 || x0.max(x1) > *a1 || y0.min(y1) < *b0 || y0.max(y1) > *b1 =>
            {
                Some(*edges)
            }
            _ => None,
        }
    }

    /// Whether any part of the box `x0, y0, x1, y1` lies inside the clip.
    pub(super) fn touches(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
        match self {
            Clip::Open => true,
            Clip::Empty => false,
            Clip::Within([a0, b0, a1, b1]) => {
                x1.max(x0) >= *a0 && x0.min(x1) <= *a1 && y1.max(y0) >= *b0 && y0.min(y1) <= *b1
            }
        }
    }
}

/// The glyph boxes that text rendering modes 4 to 7 add to the clipping path of a text object.
///
/// Without outlines the clip is the bounding box of the union of the glyph boxes. A glyph whose
/// box is a guess, or not finite, makes the whole clip unknown, which narrows nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct GlyphClip {
    bounds: Option<[f64; 4]>,
    unknown: bool,
}

impl GlyphClip {
    /// Adds the box of one glyph, which is a guess unless `measured`.
    pub(super) fn add(&mut self, glyph: [f64; 4], measured: bool) {
        if !measured || !glyph.iter().all(|value| value.is_finite()) {
            self.unknown = true;
            return;
        }
        let [x0, y0, x1, y1] = glyph;
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        self.bounds = Some(match self.bounds {
            None => [x0, y0, x1, y1],
            Some([a0, b0, a1, b1]) => [x0.min(a0), y0.min(b0), x1.max(a1), y1.max(b1)],
        });
    }

    /// The box of the clip, when at least one glyph was added and every box was known.
    pub(super) fn bounds(&self) -> Option<[f64; 4]> {
        self.bounds.filter(|_| !self.unknown)
    }
}
