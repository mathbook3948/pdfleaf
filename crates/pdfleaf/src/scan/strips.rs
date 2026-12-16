//! Joins images, inline or objects, that a scanner wrote as bands of one page into one image.
//!
//! Strips join when they share their width, color space, bits per component, and x axis, have
//! the same row pitch, and touch along the y axis. The distance that still counts as touching,
//! and as the same axis and pitch, is one pixel of the image.

use crate::scan::raster::Header;
use crate::scan::raster::MAX_PIXELS;
use crate::scan::raster::MAX_SIDE;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Stream;
use crate::work;

/// One image with its header and the matrix that places it, and its object number when it has one.
pub(crate) struct Strip {
    pub(crate) key: Option<ObjRef>,
    pub(crate) stream: Stream,
    pub(crate) header: Header,
    pub(crate) ctm: [f64; 6],
}

/// Strips that read as one image, from its top row to its bottom row, and the matrix of the
/// whole.
pub(crate) struct Joined {
    pub(crate) parts: Vec<Strip>,
    pub(crate) ctm: [f64; 6],
    pub(crate) width: usize,
    pub(crate) height: usize,
    unit: [f64; 2],
}

fn same_kind(first: &Header, second: &Header) -> bool {
    first.width == second.width
        && first.bits == second.bits
        && first.colors == second.colors
        && first.decode == second.decode
}

fn origin(ctm: &[f64; 6]) -> [f64; 2] {
    [ctm[4], ctm[5]]
}

fn corner(ctm: &[f64; 6]) -> [f64; 2] {
    [ctm[4] + ctm[2], ctm[5] + ctm[3]]
}

fn close(first: [f64; 2], second: [f64; 2], tolerance: f64) -> bool {
    (first[0] - second[0]).abs() <= tolerance && (first[1] - second[1]).abs() <= tolerance
}

fn per_row(ctm: &[f64; 6], height: usize) -> [f64; 2] {
    [ctm[2] / height as f64, ctm[3] / height as f64]
}

fn pitch(ctm: &[f64; 6], width: usize, height: usize) -> f64 {
    let across = ctm[0].hypot(ctm[1]) / width as f64;
    let down = ctm[2].hypot(ctm[3]) / height as f64;
    across.max(down)
}

impl Joined {
    fn of(strip: Strip) -> Joined {
        Joined {
            unit: per_row(&strip.ctm, strip.header.height),
            ctm: strip.ctm,
            width: strip.header.width,
            height: strip.header.height,
            parts: vec![strip],
        }
    }

    /// The object numbers of the parts, top row first, when every part has one.
    pub(crate) fn keys(&self) -> Option<Vec<ObjRef>> {
        self.parts.iter().map(|part| part.key).collect()
    }

    fn takes(&self, strip: &Strip) -> Option<bool> {
        let [a, b, ..] = self.ctm;
        let [sa, sb, ..] = strip.ctm;
        let first = &self.parts[0].header;
        let rows = self.height + strip.header.height;
        let tolerance = pitch(&self.ctm, self.width, self.height).max(pitch(
            &strip.ctm,
            strip.header.width,
            strip.header.height,
        ));
        let theirs = per_row(&strip.ctm, strip.header.height);
        let scaled = |unit: [f64; 2]| [unit[0] * rows as f64, unit[1] * rows as f64];
        let fits = same_kind(first, &strip.header)
            && rows <= MAX_SIDE
            && (self.width as u64) * (rows as u64) <= MAX_PIXELS
            && close([a, b], [sa, sb], tolerance)
            && close(scaled(self.unit), scaled(theirs), tolerance);
        if !fits {
            return None;
        }
        if close(origin(&self.ctm), corner(&strip.ctm), tolerance) {
            Some(true)
        } else if close(corner(&self.ctm), origin(&strip.ctm), tolerance) {
            Some(false)
        } else {
            None
        }
    }

    fn add(&mut self, strip: Strip, below: bool) {
        let [a, b, ..] = self.ctm;
        let (bottom, top) = if below {
            (origin(&strip.ctm), corner(&self.ctm))
        } else {
            (origin(&self.ctm), corner(&strip.ctm))
        };
        self.ctm = [
            a,
            b,
            top[0] - bottom[0],
            top[1] - bottom[1],
            bottom[0],
            bottom[1],
        ];
        self.height += strip.header.height;
        if below {
            self.parts.push(strip);
        } else {
            self.parts.insert(0, strip);
        }
    }
}

/// The strips grouped into images, each strip in the first image that takes it. A strip that
/// touches no earlier strip is an image of its own.
pub(crate) fn join(strips: Vec<Strip>) -> Vec<Joined> {
    let mut images: Vec<Joined> = Vec::new();
    for strip in strips {
        work::add(images.len());
        let found = images
            .iter()
            .enumerate()
            .find_map(|(at, image)| image.takes(&strip).map(|below| (at, below)));
        match found {
            Some((at, below)) => images[at].add(strip, below),
            None => images.push(Joined::of(strip)),
        }
    }
    images
}

#[cfg(test)]
#[path = "strips.test.rs"]
mod tests;
