use std::sync::Arc;

use crate::syntax::object::ObjRef;
use crate::text::ink::Ink;

pub(crate) mod ink;
pub(crate) mod interpreter;
pub(crate) mod links;
pub(crate) mod optional;
mod path;

/// How a font looks, as far as layout cares: its name and style.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct FontStyle {
    pub(crate) name: String,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) monospace: bool,
}

const BULLET_FONT: &str = "\u{0}bullet";

impl FontStyle {
    /// The font of the glyphs the layout puts in place of a bullet the page draws as a shape.
    pub(crate) fn bullet() -> FontStyle {
        FontStyle {
            name: BULLET_FONT.to_string(),
            ..FontStyle::default()
        }
    }
}

impl TextChar {
    /// Whether the layout put this glyph in place of a bullet the page draws as a shape.
    pub(crate) fn is_bullet(&self) -> bool {
        self.font.name == BULLET_FONT
    }
}

/// Which way a glyph's baseline runs on the upright page, to the nearest quarter turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Direction {
    /// Left to right.
    #[default]
    Rightward,
    /// Bottom to top.
    Upward,
    /// Right to left.
    Leftward,
    /// Top to bottom.
    Downward,
}

impl Direction {
    /// The direction a baseline at `degrees` counterclockwise from rightward runs, or `None`
    /// when it lies more than `tolerance` degrees from every quarter turn.
    pub(crate) fn nearest(degrees: f64, tolerance: f64) -> Option<Direction> {
        let turns = degrees / 90.0;
        let nearest = turns.round();
        if (turns - nearest).abs() * 90.0 > tolerance {
            return None;
        }
        Some(match (nearest as i64).rem_euclid(4) {
            1 => Direction::Upward,
            2 => Direction::Leftward,
            3 => Direction::Downward,
            _ => Direction::Rightward,
        })
    }

    /// Turns a point of the page into the frame where this direction reads left to right.
    pub(crate) fn upright(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Direction::Rightward => (x, y),
            Direction::Upward => (y, -x),
            Direction::Leftward => (-x, -y),
            Direction::Downward => (-y, x),
        }
    }
}

/// One shown glyph, placed on the page.
///
/// `direction` is the way the glyphs of its line follow one another. For horizontal text it is
/// also the way the baseline runs and the glyph is turned with it. A `vertical` glyph is
/// shown in vertical writing mode, stays upright whichever way its column advances, and has
/// `origin_x` on the center line of its column.
///
/// Coordinates are in points on the page as it is displayed: the origin is the lower left
/// corner of the crop box after the page's `/Rotate` is applied, x grows to the right and y
/// grows up. `origin_x` and `origin_y` are where the glyph sits on its baseline. `link` is the
/// address of the web link the glyph sits in, when it sits in one.
///
/// `run` names the text-showing operator that produced the glyph, so the glyphs of one operator
/// share it and are consecutive. `apart` is set on a glyph that starts a piece of text which
/// layout moved away from the glyphs it followed in the stream, so that glyph is never joined to
/// the one before it. `annotation` is set on a glyph drawn from the appearance of an annotation,
/// which no heading is made of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextChar {
    pub(crate) text: Arc<str>,
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) origin_x: f64,
    pub(crate) origin_y: f64,
    pub(crate) size: f64,
    pub(crate) direction: Direction,
    pub(crate) vertical: bool,
    pub(crate) font: Arc<FontStyle>,
    pub(crate) link: Option<Arc<str>>,
    pub(crate) run: usize,
    pub(crate) apart: bool,
    pub(crate) annotation: bool,
}

/// Which way a ruling runs on the displayed page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Orientation {
    Horizontal,
    Vertical,
}

/// A straight horizontal or vertical line the page draws, such as a table border.
///
/// `at` is the y of a horizontal ruling or the x of a vertical one, and `from` and `to` bound
/// it along its length, with `from` at most `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ruling {
    pub(crate) orientation: Orientation,
    pub(crate) at: f64,
    pub(crate) from: f64,
    pub(crate) to: f64,
}

/// A small shape of one closed outline that the page paints, such as the dot in front of a list
/// item, with the box it fits in on the upright page, y growing up.
///
/// A `round` dot has a curve in its outline, and a `filled` one is painted solid. `ink` is the
/// color it is painted in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dot {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) round: bool,
    pub(crate) filled: bool,
    pub(crate) stroked: bool,
    pub(crate) ink: Ink,
}

const MIN_SQUARENESS: f64 = 0.6;

impl Dot {
    /// Whether the box of the dot is roughly square, as a bullet or a check box is and a dash or
    /// a bar of a pattern is not.
    pub(crate) fn is_squarish(&self) -> bool {
        let (width, height) = (self.x1 - self.x0, self.y1 - self.y0);
        width.min(height) >= MIN_SQUARENESS * width.max(height)
    }
}

/// Which image a page places, told without reading its pixels: an image object by its number, an
/// image object that is no indirect object by the name it has in the resources of one content
/// stream, and an inline image by a hash of its dictionary and data.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PicId {
    Object(ObjRef),
    Named { scope: u32, name: Vec<u8> },
    Inline(u64),
}

/// A small image the page places, such as a picture bullet, with the box it covers on the
/// upright page, y growing up. The pixels are never read.
///
/// `ink` is the color a stencil mask is painted in, and unknown for any other image.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pic {
    pub(crate) id: PicId,
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) ink: Ink,
}

/// What a page's content streams show: its glyphs, its rulings, its small shapes, and its small
/// images.
///
/// `inks` holds the color of each glyph of `chars`, in the same order.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageContent {
    pub(crate) chars: Vec<TextChar>,
    pub(crate) inks: Vec<Ink>,
    pub(crate) rulings: Vec<Ruling>,
    pub(crate) dots: Vec<Dot>,
    pub(crate) pics: Vec<Pic>,
}
