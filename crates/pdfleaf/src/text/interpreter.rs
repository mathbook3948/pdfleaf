use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use crate::error::Error;
use crate::error::Result;
use crate::font::load::Font;
use crate::retain::retain_kept;
use crate::syntax::content::ContentParser;
use crate::syntax::content::Operation;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::syntax::resolve::dictionary_of;
use crate::syntax::resolve::resolved;
use crate::text::DrawingKind;
use crate::text::Orientation;
use crate::text::PageContent;
use crate::text::Pic;
use crate::text::PicId;
#[cfg(feature = "ocr")]
use crate::text::ScanImage;
use crate::text::Tag;
use crate::text::TextChar;
use crate::text::Toggle;
use crate::text::clip::Clip;
use crate::text::clip::GlyphClip;
use crate::text::geometry::Matrix;
use crate::text::geometry::PageGeometry;
use crate::text::geometry::page_matrix;
use crate::text::ink::Ink;
use crate::text::interpreter::annotations::PageForms;
use crate::text::interpreter::marked::Marks;
use crate::text::interpreter::xobjects::Image;
#[cfg(feature = "ocr")]
use crate::text::interpreter::xobjects::Source;
use crate::text::optional::OptionalContent;
use crate::text::path::Dots;
use crate::text::path::Path;
use crate::text::path::Pen;
use crate::text::path::Rulings;
use crate::work;

pub(crate) mod annotations;
mod glyphs;
mod marked;
mod xobjects;

/// What a page's marked content is read against: the optional content groups the file hides,
/// the tag of each marked-content id from the structure tree, when the page has tags, and the
/// figure each marked-content id paints, when the page has figures.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PageMarks<'a> {
    pub(crate) optional: &'a OptionalContent,
    pub(crate) tags: Option<&'a HashMap<u32, Tag>>,
    pub(crate) figures: Option<&'a HashMap<u32, usize>>,
    pub(crate) annotations: Option<&'a HashMap<ObjRef, usize>>,
}

impl<'a> PageMarks<'a> {
    #[cfg(test)]
    pub(crate) fn untagged(optional: &'a OptionalContent) -> PageMarks<'a> {
        PageMarks {
            optional,
            tags: None,
            figures: None,
            annotations: None,
        }
    }
}

const MAX_STACK: usize = 64;
const MAX_FORM_DEPTH: usize = 12;
const MAX_FORM_CALLS: usize = 10_000;
const MAX_MARKS: usize = 4096;
const MAX_PICS: usize = 2_000;
#[cfg(feature = "ocr")]
pub(crate) const MAX_SCANS: usize = 64;
pub(crate) const MAX_CONTENT_BYTES: usize = 64 << 20;
pub(crate) const QUARTER_TURN_TOLERANCE_DEGREES: f64 = 10.0;

#[derive(Clone, Debug)]
struct GraphicsState {
    ctm: Matrix,
    font: Option<Arc<Font>>,
    size: f64,
    char_space: f64,
    word_space: f64,
    horizontal_scale: f64,
    leading: f64,
    rise: f64,
    fill: Ink,
    stroke: Ink,
    line_width: f64,
    clip: Clip,
    clips_text: bool,
}

impl GraphicsState {
    fn initial(ctm: Matrix) -> GraphicsState {
        GraphicsState {
            ctm,
            font: None,
            size: 0.0,
            char_space: 0.0,
            word_space: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            fill: Ink::BLACK,
            stroke: Ink::BLACK,
            line_width: 1.0,
            clip: Clip::Open,
            clips_text: false,
        }
    }
}

#[derive(Default)]
struct Scope {
    id: u32,
    fonts: Option<Option<Dictionary>>,
    properties: Option<Option<Dictionary>>,
    marks: Marks,
    xobjects: Option<Option<Dictionary>>,
    graphics_states: Option<Option<Dictionary>>,
    line_widths: HashMap<Vec<u8>, Option<f64>>,
    #[cfg(feature = "ocr")]
    color_spaces: Option<Option<Dictionary>>,
    images: HashMap<Vec<u8>, Image>,
    loaded: HashMap<Vec<u8>, Option<Arc<Font>>>,
}

struct Interpreter<'a> {
    resolver: &'a dyn Resolve,
    optional: &'a OptionalContent,
    hidden: usize,
    hidden_by_reference: HashMap<ObjRef, bool>,
    tags: Option<&'a HashMap<u32, Tag>>,
    figures: Option<&'a HashMap<u32, usize>>,
    annotations: Option<&'a HashMap<ObjRef, usize>>,
    annotation_figure: Option<usize>,
    figure_boxes: HashMap<usize, [f64; 4]>,
    mcid: Option<u32>,
    outer_mcid: Option<u32>,
    in_form: usize,
    chars: Vec<TextChar>,
    toggles: Vec<Toggle>,
    inks: Vec<Ink>,
    run: usize,
    path: Path,
    clip_next: Option<[f64; 4]>,
    text_clip: GlyphClip,
    rulings: Rulings,
    dots: Dots,
    pics: Vec<Pic>,
    #[cfg(feature = "ocr")]
    scans: Vec<ScanImage>,
    scopes: u32,
    state: GraphicsState,
    base: Matrix,
    text_matrix: Matrix,
    line_matrix: Matrix,
    page_fonts: HashMap<ObjRef, Arc<Font>>,
    forms_open: Vec<ObjRef>,
    form_calls: usize,
    content_read: usize,
    stopped: Option<Error>,
    values: Vec<f64>,
    annotating: bool,
}

fn is_painting(operator: &[u8]) -> bool {
    matches!(
        operator,
        b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*"
    )
}

fn set_number(slot: &mut f64, values: &[f64]) {
    if let [value] = values {
        *slot = *value;
    }
}

impl<'a> Interpreter<'a> {
    fn new(
        resolver: &'a dyn Resolve,
        marks: PageMarks<'a>,
        geometry: &PageGeometry,
        chars: Vec<TextChar>,
    ) -> Self {
        let PageMarks {
            optional,
            tags,
            figures,
            annotations,
        } = marks;
        Interpreter {
            resolver,
            optional,
            hidden: 0,
            hidden_by_reference: HashMap::new(),
            tags,
            figures,
            annotations,
            annotation_figure: None,
            figure_boxes: HashMap::new(),
            mcid: None,
            outer_mcid: None,
            in_form: 0,
            chars,
            toggles: Vec::new(),
            inks: Vec::new(),
            run: 0,
            path: Path::default(),
            clip_next: None,
            text_clip: GlyphClip::default(),
            rulings: Rulings::default(),
            dots: Dots::default(),
            pics: Vec::new(),
            #[cfg(feature = "ocr")]
            scans: Vec::new(),
            scopes: 0,
            state: GraphicsState::initial(page_matrix(geometry)),
            base: page_matrix(geometry),
            text_matrix: Matrix::IDENTITY,
            line_matrix: Matrix::IDENTITY,
            page_fonts: HashMap::new(),
            forms_open: Vec::new(),
            form_calls: 0,
            content_read: 0,
            stopped: None,
            values: Vec::new(),
            annotating: false,
        }
    }

    fn line_width_of(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        scope: &mut Scope,
    ) -> Option<f64> {
        let [Object::Name(name)] = operands else {
            return None;
        };
        if let Some(&known) = scope.line_widths.get(name.as_bytes()) {
            return known;
        }
        let table = scope
            .graphics_states
            .get_or_insert_with(|| dictionary_of(self.resolver, resources, "ExtGState"));
        let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
        let width = table
            .as_ref()
            .and_then(|table| table.get(&key))
            .map(|entry| resolved(self.resolver, entry))
            .and_then(|state| {
                let width = resolved(self.resolver, state.as_dictionary()?.get("LW")?);
                width.as_number().filter(|width| width.is_finite())
            })
            .map(f64::abs);
        scope.line_widths.insert(name.as_bytes().to_vec(), width);
        width
    }

    fn stop(&mut self, error: Error) {
        self.stopped.get_or_insert(error);
    }

    fn run(&mut self, content: &[u8], resources: &Dictionary, depth: usize) {
        self.run_chunks(std::slice::from_ref(&content), resources, depth);
    }

    fn run_chunks(&mut self, chunks: &[&[u8]], resources: &Dictionary, depth: usize) {
        let mut stack: Vec<GraphicsState> = Vec::new();
        self.scopes += 1;
        let mut scope = Scope {
            id: self.scopes,
            ..Scope::default()
        };
        let mut pending = Vec::new();
        for chunk in chunks {
            self.content_read += chunk.len();
            if self.content_read > MAX_CONTENT_BYTES {
                self.stop(Error::limit(
                    "the page runs more content than pdfleaf allows",
                ));
                return;
            }
            work::add(chunk.len());
            let mut parser = ContentParser::resuming(chunk, std::mem::take(&mut pending));
            loop {
                if self.stopped.is_some() {
                    return;
                }
                let Some(operation) = parser.next() else {
                    break;
                };
                self.operate(&operation, resources, depth, &mut stack, &mut scope);
                parser.recycle(operation);
            }
            pending = parser.pending();
        }
        let still_hidden = scope.marks.open.iter().filter(|open| open.hidden).count();
        self.hidden -= still_hidden;
    }

    fn operate(
        &mut self,
        operation: &Operation<'_>,
        resources: &Dictionary,
        depth: usize,
        stack: &mut Vec<GraphicsState>,
        scope: &mut Scope,
    ) {
        let operands = &operation.operands;
        work::add(1 + operands.len());
        let mut values = std::mem::take(&mut self.values);
        values.clear();
        values.extend(operands.iter().filter_map(Object::as_number));
        match operation.operator {
            b"q" => {
                if stack.len() < MAX_STACK {
                    stack.push(self.state.clone());
                }
            }
            b"Q" => {
                if let Some(saved) = stack.pop() {
                    self.state = saved;
                }
            }
            b"cm" => {
                if let Some(matrix) = Matrix::from_numbers(&values) {
                    self.state.ctm = matrix.then(self.state.ctm);
                }
            }
            b"BT" => {
                self.text_matrix = Matrix::IDENTITY;
                self.line_matrix = Matrix::IDENTITY;
                self.text_clip = GlyphClip::default();
            }
            b"ET" => {
                let glyphs = std::mem::take(&mut self.text_clip);
                if let Some(bounds) = glyphs.bounds() {
                    self.state.clip = self.state.clip.narrowed(bounds);
                }
            }
            b"Tr" => {
                if let [mode] = values.as_slice()
                    && (0.0..=7.0).contains(mode)
                    && mode.fract() == 0.0
                {
                    self.state.clips_text = *mode >= 4.0;
                }
            }
            b"Tf" => self.select_font(operands, resources, scope),
            b"w" => {
                if let [width] = values.as_slice()
                    && width.is_finite()
                {
                    self.state.line_width = width.abs();
                }
            }
            b"gs" => {
                if let Some(width) = self.line_width_of(operands, resources, scope) {
                    self.state.line_width = width;
                }
            }
            b"Tc" => set_number(&mut self.state.char_space, &values),
            b"Tw" => set_number(&mut self.state.word_space, &values),
            b"Tz" => {
                if let [scale] = values.as_slice() {
                    self.state.horizontal_scale = scale / 100.0;
                }
            }
            b"TL" => set_number(&mut self.state.leading, &values),
            b"Ts" => set_number(&mut self.state.rise, &values),
            b"Td" => {
                if let [x, y] = values.as_slice() {
                    self.move_line(*x, *y);
                }
            }
            b"TD" => {
                if let [x, y] = values.as_slice() {
                    self.state.leading = -y;
                    self.move_line(*x, *y);
                }
            }
            b"Tm" => {
                if let Some(matrix) = Matrix::from_numbers(&values) {
                    self.text_matrix = matrix;
                    self.line_matrix = matrix;
                }
            }
            b"T*" => self.next_line(),
            b"Tj" => {
                self.run += 1;
                self.show_operand(operands.first());
            }
            b"'" => {
                self.run += 1;
                self.next_line();
                self.show_operand(operands.first());
            }
            b"\"" => {
                if let [word, character, text] = operands.as_slice() {
                    self.run += 1;
                    if let Some(word) = word.as_number() {
                        self.state.word_space = word;
                    }
                    if let Some(character) = character.as_number() {
                        self.state.char_space = character;
                    }
                    self.next_line();
                    self.show_operand(Some(text));
                }
            }
            b"TJ" => {
                self.run += 1;
                if let Some(items) = operands.first().and_then(Object::as_array) {
                    work::add(items.len());
                    for item in items {
                        match item {
                            Object::String(bytes) => self.show(bytes),
                            other => {
                                if let Some(shift) = other.as_number() {
                                    self.kern(shift);
                                }
                            }
                        }
                    }
                }
            }
            b"BMC" => self.open_mark(&mut scope.marks, false, None),
            b"BDC" => self.begin_marked(operands, resources, scope),
            b"EMC" => self.close_mark(&mut scope.marks),
            b"Do" => {
                if let Some(Object::Name(name)) = operands.first() {
                    self.invoke(name.as_bytes(), resources, depth, scope);
                }
            }
            b"BI" => {
                let stencil = operands
                    .first()
                    .and_then(Object::as_dictionary)
                    .is_some_and(|dict| {
                        ["IM", "ImageMask"].iter().any(|key| {
                            dict.get(key)
                                .is_some_and(|value| *value == Object::Boolean(true))
                        })
                    });
                let hash = operands.get(1).and_then(Object::as_integer).unwrap_or(0);
                #[cfg(feature = "ocr")]
                let space = self.inline_space(operands.first(), resources, scope);
                self.place_picture(
                    stencil,
                    PicId::Inline(hash as u64),
                    #[cfg(feature = "ocr")]
                    operands
                        .first()
                        .and_then(Object::as_dictionary)
                        .map(|dict| Source::Inline {
                            dict,
                            data: operation.data,
                            space,
                        }),
                );
            }
            b"g" | b"rg" | b"k" | b"sc" | b"scn" | b"cs" => {
                if let Some(ink) = Ink::from_operator(operation.operator, operands, &values) {
                    self.state.fill = ink;
                }
            }
            b"G" | b"RG" | b"K" | b"SC" | b"SCN" | b"CS" => {
                if let Some(ink) = Ink::from_operator(operation.operator, operands, &values) {
                    self.state.stroke = ink;
                }
            }
            operator => self.path_operator(operator, &values),
        }
        self.values = values;
    }

    fn path_operator(&mut self, operator: &[u8], values: &[f64]) {
        if matches!(operator, b"W" | b"W*") {
            self.clip_next = self.path.bounds();
            return;
        }
        let ends_path = is_painting(operator) || operator == b"n";
        let clip = self.state.clip;
        if let Some(bounds) = self.clip_next.take_if(|_| ends_path) {
            self.state.clip = clip.narrowed(bounds);
        }
        let unseen = is_painting(operator)
            && self
                .path
                .bounds()
                .is_some_and(|[x0, y0, x1, y1]| !clip.touches(x0, y0, x1, y1));
        if (self.hidden > 0 || unseen) && is_painting(operator) {
            self.path.discard();
            return;
        }
        if is_painting(operator)
            && let Some(bounds) = self.path.bounds()
        {
            self.grow_figure(bounds);
        }
        let ctm = self.state.ctm;
        let inks = (self.state.fill, self.state.stroke);
        let pen = Some(Pen {
            horizontal: self.state.line_width * ctm.d.hypot(ctm.b),
            vertical: self.state.line_width * ctm.c.hypot(ctm.a),
        });
        match (operator, values) {
            (b"m", [x, y]) => self.path.move_to(ctm.apply(*x, *y)),
            (b"l", [x, y]) => self.path.line_to(ctm.apply(*x, *y)),
            (b"c", [x1, y1, x2, y2, x, y]) => self.path.curve_to(
                &[ctm.apply(*x1, *y1), ctm.apply(*x2, *y2)],
                ctm.apply(*x, *y),
            ),
            (b"v", [x2, y2, x, y]) => self
                .path
                .curve_to(&[ctm.apply(*x2, *y2)], ctm.apply(*x, *y)),
            (b"y", [x1, y1, x, y]) => self
                .path
                .curve_to(&[ctm.apply(*x1, *y1)], ctm.apply(*x, *y)),
            (b"h", _) => self.path.close(),
            (b"re", [x, y, width, height]) => self.path.rectangle([
                ctm.apply(*x, *y),
                ctm.apply(x + width, *y),
                ctm.apply(x + width, y + height),
                ctm.apply(*x, y + height),
            ]),
            (b"S", _) => self
                .path
                .paint(pen, false, &mut self.rulings, &mut self.dots, inks),
            (b"s", _) => {
                self.path.close();
                self.path
                    .paint(pen, false, &mut self.rulings, &mut self.dots, inks);
            }
            (b"f" | b"F" | b"f*", _) => {
                self.path
                    .paint(None, true, &mut self.rulings, &mut self.dots, inks)
            }
            (b"B" | b"B*", _) => {
                self.path
                    .paint(pen, true, &mut self.rulings, &mut self.dots, inks)
            }
            (b"b" | b"b*", _) => {
                self.path.close();
                self.path
                    .paint(pen, true, &mut self.rulings, &mut self.dots, inks);
            }
            (b"n", _) => self.path.discard(),
            _ => {}
        }
    }
}

fn overlaps(low: f64, high: f64, limit: f64) -> bool {
    low.max(high) >= 0.0 && low.min(high) <= limit
}

fn clip_to_page(content: &mut PageContent, geometry: &PageGeometry) {
    let (width, height) = geometry.displayed_size();
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return;
    }
    let mut keep = Vec::with_capacity(content.chars.len());
    let mut start = 0;
    while start < content.chars.len() {
        let run = content.chars[start].run;
        let end = content.chars[start..]
            .iter()
            .position(|char| char.run != run)
            .map_or(content.chars.len(), |length| start + length);
        let shown = content.chars[start..end]
            .iter()
            .any(|char| overlaps(char.x0, char.x1, width) && overlaps(char.y0, char.y1, height));
        keep.resize(end, shown);
        start = end;
    }
    if !keep.contains(&true) && !keep.is_empty() {
        return;
    }
    retain_kept(&mut content.chars, &keep);
    retain_kept(&mut content.inks, &keep);
    for rulings in [
        &mut content.rulings,
        &mut content.shading.grids,
        &mut content.shading.bands,
    ] {
        rulings.retain(|ruling| {
            let (across, along) = match ruling.orientation {
                Orientation::Horizontal => (height, width),
                Orientation::Vertical => (width, height),
            };
            overlaps(ruling.at, ruling.at, across) && overlaps(ruling.from, ruling.to, along)
        });
    }
    content
        .dots
        .retain(|dot| overlaps(dot.x0, dot.x1, width) && overlaps(dot.y0, dot.y1, height));
    content
        .pics
        .retain(|pic| overlaps(pic.x0, pic.x1, width) && overlaps(pic.y0, pic.y1, height));
    #[cfg(feature = "ocr")]
    content.scans.retain(|scan| {
        let [a, b, c, d, e, f] = scan.ctm;
        let xs = [e, e + a, e + c, e + a + c];
        let ys = [f, f + b, f + d, f + b + d];
        let reach = |values: [f64; 4]| {
            values
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                    (low.min(*value), high.max(*value))
                })
        };
        let (x0, x1) = reach(xs);
        let (y0, y1) = reach(ys);
        overlaps(x0, x1, width) && overlaps(y0, y1, height)
    });
    content.drawings.retain(|drawing| {
        overlaps(drawing.x0, drawing.x1, width) && overlaps(drawing.y0, drawing.y1, height)
    });
}

/// The glyphs and rulings shown by a page's content streams, placed on the upright page.
///
/// What lies wholly outside the crop box, which is the visible page, is left out.
///
/// Damaged pieces, such as a missing font or a form that draws itself, are skipped. A page
/// that needs more work than pdfleaf allows is refused with `LimitExceeded` instead of
/// being returned with part of its text missing. A page that draws more line segments than
/// pdfleaf collects is returned with no rulings and all its text.
///
/// The glyphs are pushed onto `chars`, which holds none and may have room left from a page
/// read before.
pub(crate) fn extract_page(
    resolver: &dyn Resolve,
    contents: &[Arc<[u8]>],
    resources: &Dictionary,
    geometry: &PageGeometry,
    marks: &PageMarks<'_>,
    forms: Option<&PageForms<'_>>,
    chars: Vec<TextChar>,
) -> Result<PageContent> {
    let chunks: Vec<&[u8]> = contents.iter().map(|content| &content[..]).collect();
    let mut interpreter = Interpreter::new(resolver, *marks, geometry, chars);
    interpreter.run_chunks(&chunks, resources, 0);
    if let Some(forms) = forms {
        interpreter.draw_annotations(forms);
    }
    match interpreter.stopped {
        Some(error) => Err(error),
        None => {
            let (rulings, mut shading) = interpreter.rulings.into_found();
            let (dots, mut drawings) = interpreter.dots.into_found();
            let tiles: HashSet<[u64; 4]> = std::mem::take(&mut shading.tiles)
                .iter()
                .map(|tile| tile.map(f64::to_bits))
                .collect();
            drawings.retain(|drawing| {
                let bits = [drawing.x0, drawing.y0, drawing.x1, drawing.y1].map(f64::to_bits);
                drawing.kind != DrawingKind::Solid || !tiles.contains(&bits)
            });
            let mut content = PageContent {
                chars: interpreter.chars,
                inks: interpreter.inks,
                rulings,
                shading,
                dots,
                pics: interpreter.pics,
                #[cfg(feature = "ocr")]
                scans: interpreter.scans,
                drawings,
                figure_boxes: interpreter.figure_boxes,
                toggles: interpreter.toggles,
            };
            clip_to_page(&mut content, geometry);
            Ok(content)
        }
    }
}

#[cfg(test)]
#[path = "interpreter.test.rs"]
mod tests;
