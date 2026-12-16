use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::font::load::Font;
use crate::syntax::content::ContentParser;
use crate::syntax::content::Operation;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::text::Direction;
use crate::text::Drawing;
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
use crate::text::ink::Ink;
use crate::text::interpreter::annotations::PageForms;
use crate::text::optional::OptionalContent;
use crate::text::path::Dots;
use crate::text::path::Path;
use crate::text::path::Rulings;
use crate::work;

pub(crate) mod annotations;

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
const MAX_GLYPHS: usize = 1_000_000;
const MAX_FORM_CALLS: usize = 10_000;
const MAX_MARKS: usize = 4096;
const MAX_PICS: usize = 2_000;
#[cfg(feature = "ocr")]
pub(crate) const MAX_SCANS: usize = 64;

/// The longest side, in points, of a placed image that is kept in `PageContent::pics`. It bounds
/// what the page stores, not what counts as a bullet, which layout decides from the line.
pub(crate) const MAX_STORED_PIC_SIDE: f64 = 40.0;
const MIN_PIC_SQUARENESS: f64 = 0.5;
pub(crate) const MAX_CONTENT_BYTES: usize = 64 << 20;
pub(crate) const QUARTER_TURN_TOLERANCE_DEGREES: f64 = 10.0;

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
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Matrix {
    const IDENTITY: Matrix = Matrix {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    const HALF_TURN: Matrix = Matrix {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: -1.0,
        e: 0.0,
        f: 0.0,
    };

    const MIRROR: Matrix = Matrix {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn translation(x: f64, y: f64) -> Matrix {
        Matrix {
            e: x,
            f: y,
            ..Matrix::IDENTITY
        }
    }

    fn from_numbers(values: &[f64]) -> Option<Matrix> {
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

    fn then(self, next: Matrix) -> Matrix {
        Matrix {
            a: self.a * next.a + self.b * next.c,
            b: self.a * next.b + self.b * next.d,
            c: self.c * next.a + self.d * next.c,
            d: self.c * next.b + self.d * next.d,
            e: self.e * next.a + self.f * next.c + next.e,
            f: self.e * next.b + self.f * next.d + next.f,
        }
    }

    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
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

fn page_matrix(geometry: &PageGeometry) -> Matrix {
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
            clip: Clip::Open,
            clips_text: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Open {
    hidden: bool,
    mcid: Option<u32>,
}

#[derive(Default)]
struct Marks {
    open: Vec<Open>,
    overflow: usize,
}

enum Image {
    Shown { stencil: bool, id: PicId },
    Hidden,
    Other,
}

#[cfg(feature = "ocr")]
enum Source<'a> {
    Entry(&'a Object),
    Inline {
        dict: &'a Dictionary,
        data: &'a [u8],
        space: Option<Object>,
    },
}

#[cfg(feature = "ocr")]
impl Source<'_> {
    fn entry(&self) -> Option<Object> {
        match self {
            Source::Entry(entry) => Some((*entry).clone()),
            Source::Inline { dict, data, space } => {
                crate::scan::inline_stream(dict, space.as_ref(), data).ok()
            }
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

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    let value = resolver.resolve(object).unwrap_or(Object::Null);
    work::add_with(|| value.weight());
    value
}

fn dictionary_of(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Dictionary> {
    resolved(resolver, dict.get(key)?).as_dictionary().cloned()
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

    fn is_hidden(&mut self, entry: &Object) -> bool {
        let Some(reference) = entry.as_reference() else {
            return self.optional.is_hidden(self.resolver, entry);
        };
        if let Some(hidden) = self.hidden_by_reference.get(&reference) {
            return *hidden;
        }
        let hidden = self.optional.is_hidden(self.resolver, entry);
        self.hidden_by_reference.insert(reference, hidden);
        hidden
    }

    fn begin_marked(&mut self, operands: &[Object], resources: &Dictionary, scope: &mut Scope) {
        let [Object::Name(tag), properties] = operands else {
            self.open_mark(&mut scope.marks, false, None);
            return;
        };
        let hidden = tag.is("OC") && {
            let entry = match properties {
                Object::Name(name) => {
                    let table = scope.properties.get_or_insert_with(|| {
                        dictionary_of(self.resolver, resources, "Properties")
                    });
                    let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
                    table.as_ref().and_then(|table| table.get(&key)).cloned()
                }
                other => Some(other.clone()),
            };
            entry.is_some_and(|entry| self.is_hidden(&entry))
        };
        let mcid = match (self.tags.is_some() || self.figures.is_some()) && !tag.is("OC") {
            true => self.mcid_of(properties, resources, scope),
            false => None,
        };
        self.open_mark(&mut scope.marks, hidden, mcid);
    }

    fn mcid_of(
        &mut self,
        properties: &Object,
        resources: &Dictionary,
        scope: &mut Scope,
    ) -> Option<u32> {
        let found;
        let entry = match properties {
            Object::Name(name) => {
                let table = scope
                    .properties
                    .get_or_insert_with(|| dictionary_of(self.resolver, resources, "Properties"));
                let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
                found = table.as_ref().and_then(|table| table.get(&key)).cloned()?;
                &found
            }
            other => other,
        };
        let value = resolved(self.resolver, entry);
        let mcid = resolved(self.resolver, value.as_dictionary()?.get("MCID")?);
        u32::try_from(mcid.as_integer()?).ok()
    }

    fn figure_here(&self) -> Option<usize> {
        if self.hidden > 0 {
            return None;
        }
        if self.annotating {
            return self.annotation_figure;
        }
        let mcid = match self.in_form {
            0 => self.mcid,
            _ => self.outer_mcid,
        };
        mcid.and_then(|mcid| self.figures?.get(&mcid).copied())
    }

    fn grow_figure(&mut self, [x0, y0, x1, y1]: [f64; 4]) {
        let Some(figure) = self.figure_here() else {
            return;
        };
        if ![x0, y0, x1, y1].iter().all(|value| value.is_finite()) {
            return;
        }
        work::add(1);
        self.figure_boxes
            .entry(figure)
            .and_modify(|held| {
                *held = [
                    held[0].min(x0),
                    held[1].min(y0),
                    held[2].max(x1),
                    held[3].max(y1),
                ]
            })
            .or_insert([x0, y0, x1, y1]);
    }

    fn open_mark(&mut self, marks: &mut Marks, hidden: bool, mcid: Option<u32>) {
        if marks.open.len() >= MAX_MARKS {
            marks.overflow += 1;
            return;
        }
        let mcid = mcid.or(self.mcid);
        marks.open.push(Open { hidden, mcid });
        self.mcid = mcid;
        if hidden {
            self.hidden += 1;
        }
    }

    fn close_mark(&mut self, marks: &mut Marks) {
        if marks.overflow > 0 {
            marks.overflow -= 1;
        } else if let Some(closed) = marks.open.pop() {
            self.mcid = marks.open.last().and_then(|open| open.mcid);
            if closed.hidden {
                self.hidden -= 1;
            }
        }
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
                .paint(true, false, &mut self.rulings, &mut self.dots, inks),
            (b"s", _) => {
                self.path.close();
                self.path
                    .paint(true, false, &mut self.rulings, &mut self.dots, inks);
            }
            (b"f" | b"F" | b"f*", _) => {
                self.path
                    .paint(false, true, &mut self.rulings, &mut self.dots, inks)
            }
            (b"B" | b"B*", _) => {
                self.path
                    .paint(true, true, &mut self.rulings, &mut self.dots, inks)
            }
            (b"b" | b"b*", _) => {
                self.path.close();
                self.path
                    .paint(true, true, &mut self.rulings, &mut self.dots, inks);
            }
            (b"n", _) => self.path.discard(),
            _ => {}
        }
    }

    fn select_font(&mut self, operands: &[Object], resources: &Dictionary, scope: &mut Scope) {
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

    fn load_font(&mut self, name: &[u8], fonts: &Dictionary) -> Option<Arc<Font>> {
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

    fn move_line(&mut self, x: f64, y: f64) {
        self.line_matrix = Matrix::translation(x, y).then(self.line_matrix);
        self.text_matrix = self.line_matrix;
    }

    fn next_line(&mut self) {
        self.move_line(0.0, -self.state.leading);
    }

    fn kern(&mut self, shift: f64) {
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

    fn show_operand(&mut self, operand: Option<&Object>) {
        if let Some(bytes) = operand.and_then(Object::as_string) {
            self.show(bytes);
        }
    }

    fn show(&mut self, bytes: &[u8]) {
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
                });
                self.inks.push(state.fill);
                self.grow_figure([placed.x0, placed.y0, placed.x1, placed.y1]);
            }
            self.text_matrix = Matrix::translation(step.0, step.1).then(self.text_matrix);
        }
    }

    fn invoke(&mut self, name: &[u8], resources: &Dictionary, depth: usize, scope: &mut Scope) {
        if depth >= MAX_FORM_DEPTH || self.hidden > 0 {
            return;
        }
        if self.form_calls >= MAX_FORM_CALLS {
            self.stop(Error::limit(
                "the page draws more forms than pdfleaf allows",
            ));
            return;
        }
        let xobjects = scope
            .xobjects
            .get_or_insert_with(|| dictionary_of(self.resolver, resources, "XObject"));
        let key = String::from_utf8_lossy(name).into_owned();
        let Some(entry) = xobjects
            .as_ref()
            .and_then(|xobjects| xobjects.get(&key))
            .cloned()
        else {
            return;
        };
        match scope.images.get(name) {
            Some(Image::Shown { stencil, id }) => {
                let (stencil, id) = (*stencil, id.clone());
                self.place_picture(
                    stencil,
                    id,
                    #[cfg(feature = "ocr")]
                    Some(Source::Entry(&entry)),
                );
                return;
            }
            Some(Image::Hidden) => return,
            Some(Image::Other) => {}
            None => {
                if let Object::Stream(stream) = resolved(self.resolver, &entry) {
                    let is_image = stream
                        .dict
                        .get("Subtype")
                        .map(|subtype| resolved(self.resolver, subtype))
                        .is_some_and(|subtype| {
                            subtype.as_name().is_some_and(|name| name.is("Image"))
                        });
                    if is_image {
                        let hidden = stream
                            .dict
                            .get("OC")
                            .is_some_and(|group| self.is_hidden(group));
                        let stencil = stream
                            .dict
                            .get("ImageMask")
                            .map(|mask| resolved(self.resolver, mask))
                            .is_some_and(|mask| mask == Object::Boolean(true));
                        let id = match entry.as_reference() {
                            Some(reference) => PicId::Object(reference),
                            None => PicId::Named {
                                scope: scope.id,
                                name: name.to_vec(),
                            },
                        };
                        if hidden {
                            scope.images.insert(name.to_vec(), Image::Hidden);
                        } else {
                            scope.images.insert(
                                name.to_vec(),
                                Image::Shown {
                                    stencil,
                                    id: id.clone(),
                                },
                            );
                            self.place_picture(
                                stencil,
                                id,
                                #[cfg(feature = "ocr")]
                                Some(Source::Entry(&entry)),
                            );
                        }
                        return;
                    }
                }
                scope.images.insert(name.to_vec(), Image::Other);
            }
        }
        self.draw_form(&entry, resources, depth);
    }

    #[cfg(feature = "ocr")]
    fn inline_space(
        &self,
        dict: Option<&Object>,
        resources: &Dictionary,
        scope: &mut Scope,
    ) -> Option<Object> {
        if self.hidden > 0 || self.scans.len() >= MAX_SCANS {
            return None;
        }
        let name = crate::scan::inline_resource_space(dict?.as_dictionary()?)?;
        let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
        scope
            .color_spaces
            .get_or_insert_with(|| dictionary_of(self.resolver, resources, "ColorSpace"))
            .as_ref()?
            .get(&key)
            .cloned()
    }

    fn place_picture(
        &mut self,
        stencil: bool,
        id: PicId,
        #[cfg(feature = "ocr")] shown: Option<Source<'_>>,
    ) {
        if self.hidden > 0 {
            return;
        }
        let ctm = self.state.ctm;
        let corners = [
            ctm.apply(0.0, 0.0),
            ctm.apply(1.0, 0.0),
            ctm.apply(1.0, 1.0),
            ctm.apply(0.0, 1.0),
        ];
        let low = |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::INFINITY, f64::min);
        let high =
            |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        let (x0, y0, x1, y1) = (low(|c| c.0), low(|c| c.1), high(|c| c.0), high(|c| c.1));
        let (width, height) = (x1 - x0, y1 - y0);
        let finite = [x0, y0, x1, y1].iter().all(|value| value.is_finite());
        if !self.state.clip.touches(x0, y0, x1, y1) {
            return;
        }
        if finite {
            self.grow_figure([x0, y0, x1, y1]);
        }
        #[cfg(feature = "ocr")]
        if let Some(source) = shown
            && finite
            && width > 0.0
            && height > 0.0
            && self.scans.len() < MAX_SCANS
            && let Some(entry) = source.entry()
        {
            let ctm = self.state.ctm;
            self.scans.push(ScanImage {
                entry,
                ctm: [ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f],
            });
        }
        if finite && width > 0.0 && height > 0.0 {
            self.dots.add_drawing(Drawing {
                x0,
                y0,
                x1,
                y1,
                kind: DrawingKind::Image,
                slants: 0,
                ink: Ink::UNKNOWN,
                filled: true,
            });
        }
        let small = width.max(height) <= MAX_STORED_PIC_SIDE
            && width.min(height) >= MIN_PIC_SQUARENESS * width.max(height)
            && width.min(height) > 0.0;
        if small && finite && self.pics.len() < MAX_PICS {
            self.pics.push(Pic {
                id,
                x0,
                y0,
                x1,
                y1,
                ink: if stencil {
                    self.state.fill
                } else {
                    Ink::UNKNOWN
                },
            });
        }
    }

    fn draw_form(&mut self, entry: &Object, resources: &Dictionary, depth: usize) {
        let reference = entry.as_reference();
        if reference.is_some_and(|reference| self.forms_open.contains(&reference)) {
            return;
        }
        let Object::Stream(stream) = resolved(self.resolver, entry) else {
            return;
        };
        self.draw_stream(entry, &stream, resources, depth);
    }

    fn draw_stream(
        &mut self,
        entry: &Object,
        stream: &Stream,
        resources: &Dictionary,
        depth: usize,
    ) {
        let reference = entry.as_reference();
        if reference.is_some_and(|reference| self.forms_open.contains(&reference)) {
            return;
        }
        let is_form = stream
            .dict
            .get("Subtype")
            .map(|subtype| resolved(self.resolver, subtype))
            .is_some_and(|subtype| subtype.as_name().is_some_and(|name| name.is("Form")));
        if !is_form {
            return;
        }
        if let Some(group) = stream.dict.get("OC")
            && self.is_hidden(group)
        {
            return;
        }
        let content = match entry.as_reference() {
            Some(_) => self.resolver.decode_shared(entry),
            None => self.resolver.decode(stream).map(Arc::from),
        };
        let content = match content {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::LimitExceeded => {
                self.stop(error);
                return;
            }
            Err(_) => return,
        };
        self.form_calls += 1;
        work::add(content.len());
        let matrix = self.form_matrix(&stream.dict);
        let own_resources = dictionary_of(self.resolver, &stream.dict, "Resources");
        let form_resources = own_resources.as_ref().unwrap_or(resources);
        let saved_state = self.state.clone();
        let saved_text = (self.text_matrix, self.line_matrix);
        let saved_path = std::mem::take(&mut self.path);
        let saved_clip = self.clip_next.take();
        let saved_glyph_clip = std::mem::take(&mut self.text_clip);
        self.state.ctm = matrix.then(self.state.ctm);
        if let Some(bounds) = self.form_bounds(&stream.dict) {
            self.state.clip = self.state.clip.narrowed(bounds);
        }
        self.forms_open.extend(reference);
        let saved_mcid = self.mcid.take();
        let saved_outer = self.outer_mcid;
        self.outer_mcid = match self.in_form {
            0 => saved_mcid,
            _ => saved_outer,
        };
        self.in_form += 1;
        self.run(&content, form_resources, depth + 1);
        self.in_form -= 1;
        self.outer_mcid = saved_outer;
        self.mcid = saved_mcid;
        if reference.is_some() {
            self.forms_open.pop();
        }
        self.state = saved_state;
        self.path = saved_path;
        self.clip_next = saved_clip;
        self.text_clip = saved_glyph_clip;
        (self.text_matrix, self.line_matrix) = saved_text;
    }

    fn form_bounds(&self, dict: &Dictionary) -> Option<[f64; 4]> {
        let [x0, y0, x1, y1] = annotations::rectangle(self.resolver, dict, "BBox")?;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let ctm = self.state.ctm;
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| ctm.apply(x, y));
        let low = |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::INFINITY, f64::min);
        let high =
            |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        let bounds = [low(|c| c.0), low(|c| c.1), high(|c| c.0), high(|c| c.1)];
        bounds
            .iter()
            .all(|value| value.is_finite())
            .then_some(bounds)
    }

    fn form_matrix(&self, dict: &Dictionary) -> Matrix {
        let Some(Object::Array(items)) = dict.get("Matrix").map(|m| resolved(self.resolver, m))
        else {
            return Matrix::IDENTITY;
        };
        let values: Vec<f64> = items
            .iter()
            .filter_map(|item| resolved(self.resolver, item).as_number())
            .collect();
        Matrix::from_numbers(&values).unwrap_or(Matrix::IDENTITY)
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
    if keep.contains(&false) {
        let mut index = 0;
        content.chars.retain(|_| {
            index += 1;
            keep[index - 1]
        });
        let mut index = 0;
        content.inks.retain(|_| {
            index += 1;
            keep[index - 1]
        });
    }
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
