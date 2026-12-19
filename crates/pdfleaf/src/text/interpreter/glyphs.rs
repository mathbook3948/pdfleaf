use std::sync::Arc;

use super::Interpreter;
use super::QUARTER_TURN_TOLERANCE_DEGREES;
use super::Scope;
use crate::error::Error;
use crate::font::load::Font;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::dictionary_of;
use crate::syntax::resolve::resolved;
use crate::text::Direction;
use crate::text::TextChar;
use crate::text::geometry::Matrix;
use crate::work;

const MAX_GLYPHS: usize = 1_000_000;

struct Placed {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    origin_x: f64,
    origin_y: f64,
    direction: Option<Direction>,
    cell: Option<[f64; 4]>,
    vertical: bool,
    mirrored: bool,
}

impl Placed {
    fn new(
        matrix: &Matrix,
        corners: [(f64, f64); 2],
        origin: (f64, f64),
        run: (f64, f64),
        vertical: bool,
    ) -> Placed {
        let [(left, low), (right, high)] = corners;
        let points = [
            matrix.apply(left, low),
            matrix.apply(right, low),
            matrix.apply(right, high),
            matrix.apply(left, high),
        ];
        let xs = points.map(|point| point.0);
        let ys = points.map(|point| point.1);
        let (origin_x, origin_y) = matrix.apply(origin.0, origin.1);
        let (reach, rise) = (
            run.0 * matrix.a + run.1 * matrix.c,
            run.0 * matrix.b + run.1 * matrix.d,
        );
        let angle = match (rise == 0.0 && rise.is_sign_positive(), reach) {
            (true, reach) if reach > 0.0 => 0.0,
            (true, reach) if reach < 0.0 => 180.0,
            _ => rise.atan2(reach).to_degrees(),
        };
        let finite = xs.iter().chain(ys.iter()).all(|value| value.is_finite())
            && origin_x.is_finite()
            && origin_y.is_finite();
        let quarter = finite
            .then(|| Direction::nearest(angle, QUARTER_TURN_TOLERANCE_DEGREES))
            .flatten();
        let tilted = match (finite, quarter, vertical) {
            (true, None, false) => Direction::along(matrix.a, matrix.b),
            _ => None,
        };
        let cell = tilted.map(|_| {
            let across = matrix.a.hypot(matrix.b);
            let up = (matrix.a * matrix.d - matrix.b * matrix.c).abs() / across;
            [
                (left - origin.0) * across,
                (low - origin.1) * up,
                (right - origin.0) * across,
                (high - origin.1) * up,
            ]
        });
        let along = [matrix.apply(left, origin.1), matrix.apply(right, origin.1)];
        let xs = match (vertical, quarter) {
            (false, Some(Direction::Rightward | Direction::Leftward)) => {
                [along[0].0, along[1].0, along[0].0, along[1].0]
            }
            _ => xs,
        };
        let ys = match (vertical, quarter) {
            (false, Some(Direction::Upward | Direction::Downward)) => {
                [along[0].1, along[1].1, along[0].1, along[1].1]
            }
            _ => ys,
        };
        Placed {
            x0: xs.iter().copied().fold(f64::INFINITY, f64::min),
            y0: ys.iter().copied().fold(f64::INFINITY, f64::min),
            x1: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            y1: ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            origin_x,
            origin_y,
            direction: quarter.or(tilted),
            cell,
            vertical,
            mirrored: !vertical && matrix.a * matrix.d - matrix.b * matrix.c < 0.0,
        }
    }
}

impl Interpreter<'_> {
    pub(super) fn select_font(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        scope: &mut Scope,
    ) {
        let [Object::Name(name), size] = operands else {
            return;
        };
        let Some(size) = size.as_number() else {
            return;
        };
        let font = match scope.loaded.get(name.as_bytes()) {
            Some(font) => font.clone(),
            None => {
                let fonts = scope
                    .fonts
                    .get_or_insert_with(|| dictionary_of(self.resolver, resources, "Font"));
                let font = fonts
                    .as_ref()
                    .and_then(|fonts| self.load_font(name.as_bytes(), fonts));
                scope.loaded.insert(name.as_bytes().to_vec(), font.clone());
                font
            }
        };
        self.state.font = font;
        self.state.size = size;
    }

    pub(super) fn load_font(&mut self, name: &[u8], fonts: &Dictionary) -> Option<Arc<Font>> {
        let key = String::from_utf8_lossy(name).into_owned();
        let entry = fonts.get(&key)?;
        let Some(reference) = entry.as_reference() else {
            let dict = resolved(self.resolver, entry).as_dictionary().cloned()?;
            return Some(Arc::new(Font::load(self.resolver, &dict)));
        };
        if let Some(font) = self.page_fonts.get(&reference) {
            return Some(Arc::clone(font));
        }
        let dict = resolved(self.resolver, entry).as_dictionary().cloned()?;
        let load = || Font::load(self.resolver, &dict);
        let font = match self.resolver.font_cache() {
            Some(cache) => cache.get_or_load(reference, load),
            None => Arc::new(load()),
        };
        self.page_fonts.insert(reference, Arc::clone(&font));
        Some(font)
    }

    pub(super) fn move_line(&mut self, x: f64, y: f64) {
        self.line_matrix = Matrix::translation(x, y).then(self.line_matrix);
        self.text_matrix = self.line_matrix;
    }

    pub(super) fn next_line(&mut self) {
        self.move_line(0.0, -self.state.leading);
    }

    pub(super) fn kern(&mut self, shift: f64) {
        let amount = -shift / 1000.0 * self.state.size;
        let step = match self
            .state
            .font
            .as_ref()
            .is_some_and(|font| font.is_vertical())
        {
            true => (0.0, amount),
            false => (amount * self.state.horizontal_scale, 0.0),
        };
        self.text_matrix = Matrix::translation(step.0, step.1).then(self.text_matrix);
    }

    pub(super) fn show_operand(&mut self, operand: Option<&Object>) {
        if let Some(bytes) = operand.and_then(Object::as_string) {
            self.show(bytes);
        }
    }

    pub(super) fn show(&mut self, bytes: &[u8]) {
        let Some(font) = self.state.font.clone() else {
            return;
        };
        let style = font.style();
        for glyph in font.shown(bytes) {
            work::add(1);
            if self.chars.len() >= MAX_GLYPHS {
                self.stop(Error::limit(
                    "the page shows more glyphs than pdfleaf allows",
                ));
                return;
            }
            let state = &self.state;
            let turned = state.size < 0.0;
            let size = state.size.abs();
            let rise = if turned { -state.rise } else { state.rise };
            let scale = state.horizontal_scale;
            let spacing = state.char_space
                + if glyph.is_word_space {
                    state.word_space
                } else {
                    0.0
                };
            let step = match glyph.vertical {
                Some(vertical) => (0.0, vertical.advance * state.size + spacing),
                None => (glyph.width * state.size * scale + spacing * scale, 0.0),
            };
            let matrix = self.text_matrix.then(state.ctm);
            let matrix = if turned {
                Matrix::HALF_TURN.then(matrix)
            } else {
                matrix
            };
            let mirrored = scale < 0.0 && glyph.vertical.is_none();
            let matrix = if mirrored {
                Matrix::MIRROR.then(matrix)
            } else {
                matrix
            };
            let placed = match glyph.vertical {
                Some(vertical) => {
                    let cell = [
                        (-vertical.origin_x * size, vertical.advance * size + rise),
                        ((glyph.width - vertical.origin_x) * size, rise),
                    ];
                    Placed::new(&matrix, cell, (0.0, rise), (0.0, -1.0), true)
                }
                None => {
                    let advance = glyph.width * size * scale.abs();
                    let extent = font.extent(self.resolver, glyph.code);
                    let low = extent.descent * size + rise;
                    let high = extent.ascent * size + rise;
                    Placed::new(
                        &matrix,
                        [(0.0, low), (advance, high)],
                        (0.0, rise),
                        (1.0, 0.0),
                        false,
                    )
                }
            };
            if self.hidden == 0 && state.clips_text {
                self.text_clip.add(
                    [placed.x0, placed.y0, placed.x1, placed.y1],
                    font.is_measured(),
                );
            }
            let painted = [placed.x0, placed.y0, placed.x1, placed.y1];
            let stands_for = self.figure_here().is_some();
            if stands_for && !glyph.text.is_empty() && placed.direction.is_some() {
                self.grow_figure(painted);
            } else if self.hidden == 0
                && !glyph.text.is_empty()
                && let Some(direction) = placed.direction
            {
                self.chars.push(TextChar {
                    text: Arc::clone(&glyph.text),
                    x0: placed.x0,
                    y0: placed.y0,
                    x1: placed.x1,
                    y1: placed.y1,
                    origin_x: placed.origin_x,
                    origin_y: placed.origin_y,
                    size: (size * font.em(self.resolver) * matrix.c.hypot(matrix.d)).abs(),
                    direction,
                    vertical: placed.vertical,
                    mirrored: placed.mirrored && !font.is_type3(),
                    font: Arc::clone(&style),
                    link: None,
                    run: self.run,
                    apart: false,
                    cell: placed.cell,
                    annotation: self.annotating,
                    clipped: font.is_measured()
                        && !state
                            .clip
                            .touches(placed.x0, placed.y0, placed.x1, placed.y1),
                    tag: self
                        .mcid
                        .and_then(|mcid| self.tags?.get(&mcid).copied())
                        .unwrap_or_default(),
                    clip: state
                        .clip
                        .edges_cutting(placed.x0, placed.y0, placed.x1, placed.y1)
                        .filter(|_| font.is_measured()),
                    fixed: false,
                    struck: false,
                });
                self.inks.push(state.fill);
                self.grow_figure([placed.x0, placed.y0, placed.x1, placed.y1]);
            }
            self.text_matrix = Matrix::translation(step.0, step.1).then(self.text_matrix);
        }
    }
}
