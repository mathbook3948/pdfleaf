//! Maps the words and rules an OCR reader found in an image onto the page, as glyphs and
//! rulings.

use std::sync::Arc;

use crate::scan::mirror::mirrors;
use crate::scan::overlap::Cover;
use crate::text::Direction;
use crate::text::FontStyle;
use crate::text::Orientation;
use crate::text::PageContent;
use crate::text::Ruling;
use crate::text::Tag;
use crate::text::TextChar;
use crate::text::ink::Ink;
use crate::text::interpreter::QUARTER_TURN_TOLERANCE_DEGREES;
use crate::work;

const AXIS_SLOPE: f64 = 0.02;

/// A box in pixels of the image, as left, top, right, and bottom.
pub(crate) type PixelBox = [f64; 4];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) bounds: PixelBox,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) bounds: PixelBox,
    pub(crate) words: Vec<Word>,
}

/// What an OCR reader found: lines of words, rules as their two end points, and the clockwise
/// turn in degrees that makes the image upright.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) lines: Vec<Line>,
    pub(crate) rules: Vec<[f64; 4]>,
    pub(crate) rotation: u16,
}

impl Found {
    pub(crate) fn of(text: &ocrleaf::Text) -> Found {
        let pixels =
            |bounds: ocrleaf::Rect| [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(f64::from);
        Found {
            lines: text
                .lines
                .iter()
                .map(|line| Line {
                    bounds: pixels(line.bounds),
                    words: line
                        .words
                        .iter()
                        .map(|word| Word {
                            text: word.text.clone(),
                            bounds: pixels(word.bounds),
                        })
                        .collect(),
                })
                .collect(),
            rules: text
                .rules
                .iter()
                .map(|rule| [rule.x0, rule.y0, rule.x1, rule.y1].map(f64::from))
                .collect(),
            rotation: text.rotation,
        }
    }
}

/// Where an image lies on the page: its size in pixels and the matrix, as `a b c d e f`, that
/// maps its unit square onto the upright page.
///
/// The pixels a recognizer read are those of the image with each row reversed when the matrix
/// mirrors, so `x` of a pixel stands for `width - x` of the stored image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) ctm: [f64; 6],
    pub(crate) width: f64,
    pub(crate) height: f64,
}

impl Frame {
    fn page(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.ctm;
        let x = if mirrors(&self.ctm) {
            self.width - x
        } else {
            x
        };
        let (across, up) = (x / self.width, 1.0 - y / self.height);
        (a * across + c * up + e, b * across + d * up + f)
    }

    fn vector(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, ..] = self.ctm;
        let x = if mirrors(&self.ctm) { -x } else { x };
        let (across, up) = (x / self.width, -y / self.height);
        (a * across + c * up, b * across + d * up)
    }
}

fn axes(rotation: u16) -> ((f64, f64), (f64, f64)) {
    let reading = match rotation {
        90 => (0.0, -1.0),
        180 => (-1.0, 0.0),
        270 => (0.0, 1.0),
        _ => (1.0, 0.0),
    };
    (reading, (-reading.1, reading.0))
}

fn direction_of(reach: f64, rise: f64) -> Option<Direction> {
    let angle = rise.atan2(reach).to_degrees();
    angle
        .is_finite()
        .then(|| {
            Direction::nearest(angle, QUARTER_TURN_TOLERANCE_DEGREES)
                .or_else(|| Direction::along(reach, rise))
        })
        .flatten()
}

fn corners_of([x0, y0, x1, y1]: PixelBox) -> [(f64, f64); 4] {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn spread(corners: &[(f64, f64); 4], axis: (f64, f64)) -> (f64, f64) {
    corners
        .iter()
        .map(|corner| corner.0 * axis.0 + corner.1 * axis.1)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        })
}

struct Placer<'a> {
    frame: &'a Frame,
    cover: &'a Cover,
    displayed: (f64, f64),
    font: Arc<FontStyle>,
    reading: (f64, f64),
    foot: (f64, f64),
    run: usize,
}

impl Placer<'_> {
    fn pixel(&self, along: f64, across: f64) -> (f64, f64) {
        (
            along * self.reading.0 + across * self.foot.0,
            along * self.reading.1 + across * self.foot.1,
        )
    }

    fn page(&self, along: f64, across: f64) -> (f64, f64) {
        let (x, y) = self.pixel(along, across);
        self.frame.page(x, y)
    }

    fn rule(&self, [from_x, from_y, to_x, to_y]: [f64; 4], content: &mut PageContent) {
        let (x0, y0) = self.frame.page(from_x, from_y);
        let (x1, y1) = self.frame.page(to_x, to_y);
        let (reach, rise) = (x1 - x0, y1 - y0);
        let length = reach.hypot(rise);
        if !length.is_finite() || length <= 0.0 {
            return;
        }
        if rise.abs() <= AXIS_SLOPE * length {
            content.rulings.push(Ruling {
                orientation: Orientation::Horizontal,
                at: (y0 + y1) / 2.0,
                from: x0.min(x1),
                to: x0.max(x1),
                width: 0.0,
            });
        } else if reach.abs() <= AXIS_SLOPE * length {
            content.rulings.push(Ruling {
                orientation: Orientation::Vertical,
                at: (x0 + x1) / 2.0,
                from: y0.min(y1),
                to: y0.max(y1),
                width: 0.0,
            });
        }
    }

    fn word(&mut self, word: &Word, line: PixelBox, content: &mut PageContent) {
        let letters: Vec<char> = word.text.chars().collect();
        let run = self.run;
        self.run += 1;
        if letters.is_empty() {
            return;
        }
        let (start, end) = spread(&corners_of(word.bounds), self.reading);
        let (head, bottom) = spread(&corners_of(line), self.foot);
        let reach = self.frame.vector(self.reading.0, self.reading.1);
        let drop = self.frame.vector(self.foot.0, self.foot.1);
        let Some(direction) = direction_of(reach.0, reach.1) else {
            return;
        };
        let size = drop.0.hypot(drop.1) * (bottom - head);
        let step = (end - start) / letters.len() as f64;
        let mut built = Vec::with_capacity(letters.len());
        for (index, letter) in letters.iter().enumerate() {
            let (from, to) = (
                start + step * index as f64,
                start + step * (index + 1) as f64,
            );
            let mapped = [(from, head), (to, head), (to, bottom), (from, bottom)]
                .map(|(along, across)| self.page(along, across));
            let xs = mapped.map(|point| point.0);
            let ys = mapped.map(|point| point.1);
            let low = |values: [f64; 4]| values.iter().copied().fold(f64::INFINITY, f64::min);
            let high = |values: [f64; 4]| values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let (origin_x, origin_y) = self.page(from, bottom);
            built.push(TextChar {
                text: Arc::from(letter.to_string()),
                x0: low(xs),
                y0: low(ys),
                x1: high(xs),
                y1: high(ys),
                origin_x,
                origin_y,
                size,
                direction,
                vertical: false,
                mirrored: false,
                font: Arc::clone(&self.font),
                link: None,
                run,
                apart: false,
                cell: direction.is_tilted().then_some([
                    0.0,
                    0.0,
                    step * reach.0.hypot(reach.1),
                    size,
                ]),
                annotation: true,
                clipped: false,
                clip: None,
                fixed: false,
                struck: false,
                tag: Tag::default(),
            });
        }
        let finite = size.is_finite()
            && built.iter().all(|glyph| {
                [glyph.x0, glyph.y0, glyph.x1, glyph.y1]
                    .iter()
                    .all(|v| v.is_finite())
            });
        let (width, height) = self.displayed;
        let on_page = built.iter().any(|glyph| {
            glyph.x1 >= 0.0 && glyph.x0 <= width && glyph.y1 >= 0.0 && glyph.y0 <= height
        });
        let bounds = built.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |[x0, y0, x1, y1], glyph| {
                [
                    x0.min(glyph.x0),
                    y0.min(glyph.y0),
                    x1.max(glyph.x1),
                    y1.max(glyph.y1),
                ]
            },
        );
        if finite && on_page && !self.cover.covers(bounds) {
            work::add(built.len());
            content.inks.extend(built.iter().map(|_| Ink::BLACK));
            content.chars.extend(built);
        }
    }
}

/// Adds the words of `found` to the glyphs of `content` and its rules to the rulings, each word
/// with a run number from `run` on, which is left past the last one used.
///
/// A word that lies wholly outside `displayed`, the size of the displayed page, or that `cover`
/// says lies over text the page draws itself, is left out. The glyphs are marked as annotation
/// glyphs, so none of them makes a heading or counts toward a body size.
pub(crate) fn place(
    found: &Found,
    frame: &Frame,
    displayed: (f64, f64),
    cover: &Cover,
    run: &mut usize,
    content: &mut PageContent,
) {
    let (reading, foot) = axes(found.rotation);
    let mut placer = Placer {
        frame,
        cover,
        displayed,
        font: Arc::new(FontStyle::default()),
        reading,
        foot,
        run: *run,
    };
    for line in &found.lines {
        for word in &line.words {
            placer.word(word, line.bounds, content);
        }
    }
    for rule in &found.rules {
        placer.rule(*rule, content);
    }
    *run = placer.run;
}

#[cfg(test)]
#[path = "place.test.rs"]
mod tests;
