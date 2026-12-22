use std::collections::HashMap;
use std::sync::Arc;

use crate::syntax::object::ObjRef;
#[cfg(feature = "ocr")]
use crate::syntax::object::Object;
use crate::text::ink::Ink;

pub(crate) mod alt;
mod clip;
pub(crate) mod geometry;
pub(crate) mod ink;
pub(crate) mod interpreter;
pub(crate) mod links;
pub(crate) mod optional;
mod path;
mod shade;
pub(crate) mod structure;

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

/// The angle of a baseline that is no quarter turn, in radians counterclockwise from rightward,
/// kept as the bits of the number so that equal angles compare and hash alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Tilt(u64);

impl Tilt {
    pub(crate) fn of(radians: f64) -> Tilt {
        Tilt(radians.to_bits())
    }

    pub(crate) fn radians(self) -> f64 {
        f64::from_bits(self.0)
    }
}

/// Which way a glyph's baseline runs on the upright page: one of the four quarter turns, or a
/// tilt of its own.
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
    /// Along a baseline at any other angle.
    Tilted(Tilt),
}

impl Direction {
    /// The quarter turn a baseline at `degrees` counterclockwise from rightward runs along, or
    /// `None` when it lies more than `tolerance` degrees from every quarter turn.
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

    /// The direction of a baseline that advances by `reach` across and `rise` up, or `None`
    /// when it does not advance by a finite amount.
    pub(crate) fn along(reach: f64, rise: f64) -> Option<Direction> {
        let angle = rise.atan2(reach);
        (angle.is_finite() && (reach != 0.0 || rise != 0.0))
            .then(|| Direction::Tilted(Tilt::of(angle)))
    }

    /// Turns a point of the page into the frame where this direction reads left to right.
    pub(crate) fn upright(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Direction::Rightward => (x, y),
            Direction::Upward => (y, -x),
            Direction::Leftward => (-x, -y),
            Direction::Downward => (-y, x),
            Direction::Tilted(tilt) => {
                let (sin, cos) = tilt.radians().sin_cos();
                (x * cos + y * sin, y * cos - x * sin)
            }
        }
    }

    /// Turns a point of the frame where this direction reads left to right back onto the page,
    /// the inverse of [`Direction::upright`].
    pub(crate) fn onto_page(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Direction::Rightward => (x, y),
            Direction::Upward => (-y, x),
            Direction::Leftward => (-x, -y),
            Direction::Downward => (y, -x),
            Direction::Tilted(tilt) => {
                let (sin, cos) = tilt.radians().sin_cos();
                (x * cos - y * sin, x * sin + y * cos)
            }
        }
    }

    /// Whether the baseline runs at an angle that is no quarter turn.
    pub(crate) fn is_tilted(self) -> bool {
        matches!(self, Direction::Tilted(_))
    }

    /// Whether the baseline runs along one of the three quarter turns from rightward.
    pub(crate) fn is_turned(self) -> bool {
        matches!(
            self,
            Direction::Upward | Direction::Leftward | Direction::Downward
        )
    }

    /// A number that tells directions apart: the quarter turn in the low bits, and for a tilt
    /// the bits of its angle mixed in.
    pub(crate) fn code(self) -> u64 {
        match self {
            Direction::Rightward => 0,
            Direction::Upward => 1,
            Direction::Leftward => 2,
            Direction::Downward => 3,
            Direction::Tilted(tilt) => tilt.0.rotate_left(17) | 4,
        }
    }
}

/// What the logical structure of a tagged document says a glyph is part of.
///
/// `Heading` holds the number of the heading type, 0 for `H` and 1 to 6 for `H1` to `H6`.
/// `Paragraph` is the standard type `P`. `Cell` is a cell of a table, named by its place in the
/// cells the structure holds. A glyph the structure does not mention, or places in any other
/// type, has `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Tag {
    #[default]
    None,
    Heading(u8),
    Paragraph,
    Cell(CellId),
}

/// The place of a cell of a table in the cells that the structure holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CellId(pub(crate) u32);

/// A cell of a table of the logical structure: the `table` it is in, counted in the order the
/// file's structure tree reaches the tables, its `row` in that table, and its `col`, which is
/// the sum of the column spans of the cells before it in its row. `row_span` and `col_span` are
/// the number of rows and columns it says it covers, 1 when it says none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TableCell {
    pub(crate) table: u32,
    pub(crate) row: u32,
    pub(crate) col: u32,
    pub(crate) row_span: u32,
    pub(crate) col_span: u32,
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
/// which no heading is made of. `clipped` is set on a glyph whose box has no overlap with the
/// clipping path in force, and the layout leaves out a word only when all its glyphs are clipped.
/// `clip` holds the edges of the clipping path in force on a glyph whose box reaches past them,
/// and the layout pulls such a glyph back onto them. `fixed` is set by the layout on an upright
/// glyph whose font is monospace and keeps one advance on every glyph of the page, so a stretch
/// of such glyphs is inline code. `struck` is set by the layout on an upright glyph that a
/// horizontal line drawn on the page crosses through its middle, so the glyph is struck out.
/// `tag` is what the logical structure of a tagged document makes
/// of the marked content the glyph is drawn in.
///
/// A glyph whose baseline is tilted has in `cell` the box it fills in the frame of its baseline,
/// where it stands upright: its left, lower, right, and upper edges, as offsets from its origin
/// in that frame. The page box above is then the box of the tilted glyph, which says too little
/// about its shape to lay it out.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Default))]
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
    /// Whether the matrix that placed the glyph is mirrored, which reads the run right to left
    /// with the glyph still upright.
    pub(crate) mirrored: bool,
    pub(crate) font: Arc<FontStyle>,
    pub(crate) link: Option<Arc<str>>,
    pub(crate) run: usize,
    pub(crate) apart: bool,
    pub(crate) cell: Option<[f64; 4]>,
    pub(crate) annotation: bool,
    pub(crate) clipped: bool,
    pub(crate) clip: Option<[f64; 4]>,
    pub(crate) fixed: bool,
    pub(crate) struck: bool,
    pub(crate) tag: Tag,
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
/// it along its length, with `from` at most `to`. `width` is how thick it is painted across
/// its length, zero for the thinnest line a device can show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ruling {
    pub(crate) orientation: Orientation,
    pub(crate) at: f64,
    pub(crate) from: f64,
    pub(crate) to: f64,
    pub(crate) width: f64,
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

/// What a painted path or a placed image looks like, which tells a figure from a rule.
///
/// `Straight` is stroked with axis-parallel segments only, as a rule, a frame, or a gridline is.
/// `Solid` is filled with axis-parallel segments only, as a bar or a swatch is. `Bent` has a
/// curve or a slanted segment. `Image` is a placed image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawingKind {
    Straight,
    Solid,
    Bent,
    Image,
}

/// The box of one painted path or one placed image on the upright page, y growing up, with the
/// number of its segments that are neither along an axis nor curves, counted on an open
/// subpath or on a closed one that is not convex and has more sides than a marker, and the
/// color the path is painted in, the stroke color of a path that is only stroked, or an
/// unknown color for an image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawing {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) kind: DrawingKind,
    pub(crate) slants: usize,
    pub(crate) ink: Ink,
    pub(crate) filled: bool,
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

/// What the shaded rectangles of a page show of tables, as rulings.
///
/// `grids` holds the edges of rectangles that tile a region in a grid of cells, and `bands` the
/// top and bottom edges of rectangles that stack as the shaded rows of a zebra table do. `tiles`
/// holds the boxes of those rectangles, as left, bottom, right, and top.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shading {
    pub(crate) grids: Vec<Ruling>,
    pub(crate) bands: Vec<Ruling>,
    pub(crate) tiles: Vec<[f64; 4]>,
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

/// An image the page shows, kept to read its text: the object entry that names the image and the
/// matrix that maps its unit square onto the upright page, as `a b c d e f`.
#[cfg(feature = "ocr")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScanImage {
    pub(crate) entry: Object,
    pub(crate) ctm: [f64; 6],
}

/// What a page's content streams show: its glyphs, its rulings, its small shapes, its shading,
/// and its small images.
///
/// `shading` holds what the filled rectangles of the page show of tables, apart from `rulings`
/// since it is weaker evidence of one.
///
/// `inks` holds the color of each glyph of `chars`, in the same order.
///
/// `figure_boxes` holds, for each figure of the page's structure by index, the box of what its
/// marked content paints, as left, bottom, right, and top.
///
/// `scans` holds the images the page shows that a build with the `ocr` feature may read text from.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageContent {
    pub(crate) chars: Vec<TextChar>,
    pub(crate) inks: Vec<Ink>,
    pub(crate) rulings: Vec<Ruling>,
    pub(crate) shading: Shading,
    pub(crate) dots: Vec<Dot>,
    pub(crate) pics: Vec<Pic>,
    pub(crate) drawings: Vec<Drawing>,
    pub(crate) figure_boxes: HashMap<usize, [f64; 4]>,
    pub(crate) toggles: Vec<Toggle>,
    #[cfg(feature = "ocr")]
    pub(crate) scans: Vec<ScanImage>,
}

/// The mark that stands for the state of a check box or a radio button, `☒` or `☐`, and the
/// runs its appearance drew.
///
/// The glyph's box is the widget's rectangle on the displayed page. The layout puts the glyph
/// beside the text on its line and then leaves out the glyphs whose runs lie in `appearance`,
/// or leaves the glyph out and keeps them when no text is on its line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toggle {
    pub(crate) glyph: TextChar,
    pub(crate) appearance: std::ops::Range<usize>,
}
