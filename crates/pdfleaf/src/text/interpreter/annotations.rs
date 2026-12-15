use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use super::GraphicsState;
use super::Interpreter;
use super::MAX_FORM_CALLS;
use super::Matrix;
use super::dictionary_of;
use super::resolved;
use crate::font::load::Font;
use crate::syntax::content::ContentParser;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::text::Direction;
use crate::text::TextChar;
use crate::text::alt;
use crate::work;

const MAX_ANNOTATIONS: usize = 16_384;
const MAX_DRAWN: usize = 4096;
const MAX_PARENTS: usize = 32;
const MAX_VALUE_BYTES: usize = 1 << 16;
const MAX_VALUE_LINES: usize = 512;
pub(crate) const HIDDEN: i64 = 1 << 1;
pub(crate) const NO_VIEW: i64 = 1 << 5;
const MULTILINE: i64 = 1 << 12;
const PASSWORD: i64 = 1 << 13;
const PUSH_BUTTON: i64 = 1 << 16;
const PLAIN_ADVANCE: i64 = 500;
const PADDING: f64 = 2.0;
const LINE_STEP: f64 = 1.15;
const DEFAULT_SIZE: f64 = 12.0;
const SMALLEST_SIZE: f64 = 4.0;
const CHECKED: &str = "\u{2612}";
const UNCHECKED: &str = "\u{2610}";
const SEATING_WORK_PER_GLYPH: usize = 32;

/// What the interactive form of the document sets for every field that does not say it itself:
/// the default appearance string, the quadding, and the fonts of the default resources, and
/// whether it asks viewers to rebuild the appearances of its fields.
#[derive(Debug, Default)]
pub(crate) struct AcroForm {
    default_appearance: Option<Arc<Face>>,
    quadding: i64,
    fonts: Option<Object>,
    rebuilds: bool,
}

impl AcroForm {
    /// Reads `/DA`, `/Q`, the `/Font` of `/DR`, and `/NeedAppearances` from the `/AcroForm` of the
    /// document catalog.
    pub(crate) fn read(resolver: &dyn Resolve, catalog: &Dictionary) -> AcroForm {
        let Some(form) = dictionary_of(resolver, catalog, "AcroForm") else {
            return AcroForm::default();
        };
        let default_appearance = form
            .get("DA")
            .and_then(|entry| resolved(resolver, entry).as_string().and_then(font_choice))
            .map(Arc::new);
        let quadding = form
            .get("Q")
            .and_then(|entry| resolved(resolver, entry).as_integer())
            .unwrap_or(0);
        let fonts = dictionary_of(resolver, &form, "DR")
            .and_then(|resources| resources.get("Font").cloned());
        let rebuilds = form
            .get("NeedAppearances")
            .is_some_and(|entry| matches!(resolved(resolver, entry), Object::Boolean(true)));
        AcroForm {
            default_appearance,
            quadding,
            fonts,
            rebuilds,
        }
    }
}

/// The annotations of one page and the form they belong to.
pub(crate) struct PageForms<'a> {
    pub(crate) annotations: Option<&'a Object>,
    pub(crate) form: &'a AcroForm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Text,
    Choice,
    Button,
    Other,
}

#[derive(Clone, Copy)]
enum Kind {
    Widget,
    Markup,
    FreeText,
}

#[derive(Debug)]
struct Face {
    name: Vec<u8>,
    size: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Value {
    bytes: Arc<[u8]>,
    whole: bool,
}

#[derive(Clone, Default)]
struct Inherited {
    field: Option<Option<Field>>,
    flags: Option<Option<i64>>,
    value: Option<Option<Value>>,
    state: Option<Option<Arc<[u8]>>>,
    face: Option<Option<Arc<Face>>>,
    quadding: Option<Option<i64>>,
}

impl Inherited {
    fn under(self, parent: &Inherited) -> Inherited {
        Inherited {
            field: self.field.or(parent.field),
            flags: self.flags.or(parent.flags),
            value: self.value.or_else(|| parent.value.clone()),
            state: self.state.or_else(|| parent.state.clone()),
            face: self.face.or_else(|| parent.face.clone()),
            quadding: self.quadding.or(parent.quadding),
        }
    }
}

#[derive(Clone)]
struct Resolved {
    attributes: Inherited,
    level: usize,
}

impl Resolved {
    fn compose(own: Inherited, above: Option<&Resolved>) -> Resolved {
        let level = above.map_or(0, |above| (above.level + 1).min(MAX_PARENTS));
        match above {
            Some(above) if level < MAX_PARENTS => Resolved {
                attributes: own.under(&above.attributes),
                level,
            },
            _ => Resolved {
                attributes: own,
                level,
            },
        }
    }
}

struct Link {
    key: Option<ObjRef>,
    own: Inherited,
}

#[derive(Default)]
struct Cache {
    nodes: HashMap<ObjRef, Resolved>,
    resources: Option<Option<Dictionary>>,
    plain: Option<Arc<Font>>,
    marks: Vec<Mark>,
}

struct Mark {
    glyph: TextChar,
    annotation: Dictionary,
    rect: [f64; 4],
    figure: Option<usize>,
}

pub(crate) fn rectangle(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<[f64; 4]> {
    let entry = dict.get(key)?;
    let value = resolved(resolver, entry);
    let items = value.as_array()?;
    if items.len() != 4 {
        return None;
    }
    let mut numbers = [0.0; 4];
    for (slot, item) in numbers.iter_mut().zip(items) {
        *slot = resolved(resolver, item).as_number()?;
    }
    let [x0, y0, x1, y1] = numbers;
    let normal = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
    normal
        .iter()
        .all(|value| value.is_finite())
        .then_some(normal)
}

fn decode_text(bytes: &[u8]) -> String {
    alt::decode(&bytes[..bytes.len().min(MAX_VALUE_BYTES)])
}

fn font_bytes(text: &str) -> Vec<u8> {
    text.chars()
        .filter_map(|char| u8::try_from(u32::from(char)).ok())
        .filter(|byte| *byte >= 0x20)
        .collect()
}

fn escaped(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 2);
    for byte in bytes {
        if matches!(byte, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(*byte);
    }
    out
}

fn text_width(font: &Font, size: f64, bytes: &[u8]) -> f64 {
    work::add(bytes.len());
    font.shown(bytes).map(|glyph| glyph.width).sum::<f64>() * size
}

fn wrap(font: &Font, size: f64, bytes: &[u8], limit: f64) -> Vec<Vec<u8>> {
    let space = text_width(font, size, b" ");
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut used = 0.0;
    for word in bytes
        .split(|byte| *byte == b' ')
        .filter(|word| !word.is_empty())
    {
        let width = text_width(font, size, word);
        if !current.is_empty() && used + space + width > limit {
            lines.push(std::mem::take(&mut current));
            used = 0.0;
        }
        if !current.is_empty() {
            current.push(b' ');
            used += space;
        }
        current.extend_from_slice(word);
        used += width;
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn local_matrix(rect: [f64; 4], quarter_turns: i64) -> (Matrix, f64, f64) {
    let [x0, y0, x1, y1] = rect;
    let (width, height) = (x1 - x0, y1 - y0);
    let turn = |a, b, c, d, e, f| Matrix { a, b, c, d, e, f };
    match quarter_turns.rem_euclid(4) {
        1 => (turn(0.0, 1.0, -1.0, 0.0, x1, y0), height, width),
        2 => (turn(-1.0, 0.0, 0.0, -1.0, x1, y1), width, height),
        3 => (turn(0.0, -1.0, 1.0, 0.0, x0, y1), height, width),
        _ => (turn(1.0, 0.0, 0.0, 1.0, x0, y0), width, height),
    }
}

impl Interpreter<'_> {
    pub(super) fn draw_annotations(&mut self, forms: &PageForms<'_>) {
        if self.stopped.is_some() {
            return;
        }
        let Some(Ok(Object::Array(entries))) =
            forms.annotations.map(|entry| self.resolver.resolve(entry))
        else {
            return;
        };
        work::add(entries.len().min(MAX_ANNOTATIONS));
        self.content_read = 0;
        self.annotating = true;
        let mut cache = Cache::default();
        let mut drawn = 0;
        for entry in entries.iter().take(MAX_ANNOTATIONS) {
            if drawn >= MAX_DRAWN || self.form_calls >= MAX_FORM_CALLS {
                break;
            }
            let Ok(resolved) = self.resolver.resolve(entry) else {
                continue;
            };
            let Some(annotation) = resolved.as_dictionary() else {
                continue;
            };
            let Some(kind) = self.kind_of(annotation) else {
                continue;
            };
            if self.is_unseen(annotation) {
                continue;
            }
            let Some(rect) = rectangle(self.resolver, annotation, "Rect") else {
                continue;
            };
            if rect[2] <= rect[0] || rect[3] <= rect[1] {
                continue;
            }
            drawn += 1;
            work::add(1);
            self.annotation_figure = entry
                .as_reference()
                .and_then(|reference| self.annotations?.get(&reference).copied());
            self.draw_annotation(annotation, (kind, rect), forms.form, &mut cache);
            if self.stopped.take().is_some() {
                break;
            }
        }
        let (glyphs, marks): (Vec<TextChar>, Vec<Mark>) = cache
            .marks
            .into_iter()
            .map(|mark| (mark.glyph.clone(), mark))
            .unzip();
        for at in seat_marks(&mut self.chars, glyphs) {
            let mark = &marks[at];
            self.annotation_figure = mark.figure;
            if let Some((entry, stream)) = self.appearance(&mark.annotation) {
                self.draw_appearance(&entry, &stream, mark.rect);
            }
            if self.stopped.take().is_some() {
                break;
            }
        }
        self.annotating = false;
        self.annotation_figure = None;
    }

    fn kind_of(&self, annotation: &Dictionary) -> Option<Kind> {
        let subtype = resolved(self.resolver, annotation.get("Subtype")?);
        let name = subtype.as_name()?;
        if name.is("Widget") {
            Some(Kind::Widget)
        } else if name.is("FreeText") {
            Some(Kind::FreeText)
        } else if name.is("Stamp") {
            Some(Kind::Markup)
        } else {
            None
        }
    }

    fn is_unseen(&mut self, annotation: &Dictionary) -> bool {
        let flags = annotation
            .get("F")
            .and_then(|entry| resolved(self.resolver, entry).as_integer())
            .unwrap_or(0);
        if flags & (HIDDEN | NO_VIEW) != 0 {
            return true;
        }
        annotation
            .get("OC")
            .is_some_and(|group| self.is_hidden(group))
    }

    fn own_attributes<'d>(&self, node: &'d Dictionary) -> (Inherited, Option<&'d Object>) {
        let mut own = Inherited::default();
        let mut parent = None;
        for (name, entry) in node.iter() {
            work::add(1);
            let key = name.as_bytes();
            if key == b"Parent" {
                parent = Some(entry);
                continue;
            }
            if !matches!(key, b"FT" | b"Ff" | b"Q" | b"V" | b"DA") {
                continue;
            }
            let value = resolved(self.resolver, entry);
            if matches!(value, Object::Null) {
                continue;
            }
            match key {
                b"FT" => {
                    own.field = Some(value.as_name().map(|name| {
                        if name.is("Tx") {
                            Field::Text
                        } else if name.is("Ch") {
                            Field::Choice
                        } else if name.is("Btn") {
                            Field::Button
                        } else {
                            Field::Other
                        }
                    }));
                }
                b"Ff" => own.flags = Some(value.as_integer()),
                b"Q" => own.quadding = Some(value.as_integer()),
                b"V" => {
                    own.value = Some(value_bytes(self.resolver, &value));
                    own.state = Some(value.as_name().map(|name| Arc::from(name.as_bytes())));
                }
                _ => {
                    own.face = Some(value.as_string().and_then(font_choice).map(Arc::new));
                }
            }
        }
        (own, parent)
    }

    fn attributes_of(&self, node: &Dictionary, nodes: &mut HashMap<ObjRef, Resolved>) -> Inherited {
        let (own, parent) = self.own_attributes(node);
        let above = parent.and_then(|parent| self.ancestors(parent.clone(), nodes));
        Resolved::compose(own, above.as_ref()).attributes
    }

    fn ancestors(&self, start: Object, nodes: &mut HashMap<ObjRef, Resolved>) -> Option<Resolved> {
        let mut links: Vec<Link> = Vec::new();
        let mut seen: HashSet<ObjRef> = HashSet::new();
        let mut base = None;
        let mut next = Some(start);
        while let Some(entry) = next.take() {
            let (key, node) = match entry {
                Object::Reference(reference) => {
                    if let Some(known) = nodes.get(&reference) {
                        base = Some(known.clone());
                        break;
                    }
                    if !seen.insert(reference) {
                        let from = links.iter().position(|link| link.key == Some(reference));
                        let root = links
                            .iter()
                            .enumerate()
                            .skip(from.unwrap_or(0))
                            .filter_map(|(index, link)| link.key.map(|key| (key, index)))
                            .min();
                        links.truncate(root.map_or(0, |(_, index)| index + 1));
                        break;
                    }
                    match self.resolver.resolve(&Object::Reference(reference)) {
                        Ok(Object::Dictionary(node)) => (Some(reference), node),
                        _ => break,
                    }
                }
                Object::Dictionary(node) => (None, node),
                _ => break,
            };
            let (own, parent) = self.own_attributes(&node);
            next = parent.cloned();
            links.push(Link { key, own });
        }
        let mut above = base;
        for link in links.into_iter().rev() {
            let found = Resolved::compose(link.own, above.as_ref());
            if let Some(key) = link.key {
                nodes.insert(key, found.clone());
            }
            above = Some(found);
        }
        above
    }

    fn appearance(&self, annotation: &Dictionary) -> Option<(Object, Stream)> {
        let appearances = resolved(self.resolver, annotation.get("AP")?);
        let normal = appearances.as_dictionary()?.get("N")?;
        let (entry, found) = match resolved(self.resolver, normal) {
            Object::Dictionary(states) => {
                let state = resolved(self.resolver, annotation.get("AS")?);
                let key = String::from_utf8_lossy(state.as_name()?.as_bytes()).into_owned();
                let entry = states.get(&key)?;
                (entry.clone(), resolved(self.resolver, entry))
            }
            other => (normal.clone(), other),
        };
        match found {
            Object::Stream(stream) => Some((entry, stream)),
            _ => None,
        }
    }

    fn draw_annotation(
        &mut self,
        annotation: &Dictionary,
        (kind, rect): (Kind, [f64; 4]),
        form: &AcroForm,
        cache: &mut Cache,
    ) {
        let mut attributes = self.attributes_of(annotation, &mut cache.nodes);
        if matches!(kind, Kind::Markup | Kind::FreeText) {
            attributes.field = Some(Some(Field::Other));
        }
        let field = attributes.field.flatten().unwrap_or(Field::Other);
        let flags = attributes.flags.flatten().unwrap_or(0);
        let secret = flags & PASSWORD != 0 && field != Field::Button;
        if secret || field == Field::Button && flags & PUSH_BUTTON != 0 {
            return;
        }
        if matches!(kind, Kind::Widget) && field == Field::Button {
            let mark = if self.is_chosen(annotation, &attributes) {
                CHECKED
            } else {
                UNCHECKED
            };
            self.place_mark(annotation, mark, rect, cache);
            return;
        }
        let rebuilt = form.rebuilds
            && matches!(kind, Kind::Widget)
            && field == Field::Text
            && matches!(&attributes.value, Some(Some(value)) if value.whole);
        if rebuilt && self.place_value(annotation, &attributes, rect, (form, cache)) {
            return;
        }
        let appearance = self.appearance(annotation);
        let has_appearance = appearance.is_some();
        let drew =
            appearance.is_some_and(|(entry, stream)| self.draw_appearance(&entry, &stream, rect));
        if self.stopped.is_some() {
            return;
        }
        if matches!(kind, Kind::FreeText) && !has_appearance {
            self.place_contents(annotation, &attributes, rect, cache);
        } else if !drew && matches!(field, Field::Text | Field::Choice) {
            self.place_value(annotation, &attributes, rect, (form, cache));
        }
    }

    fn is_chosen(&self, annotation: &Dictionary, attributes: &Inherited) -> bool {
        let shown = |name: &[u8]| name != b"Off";
        if let Some(state) = annotation.get("AS") {
            return resolved(self.resolver, state)
                .as_name()
                .is_some_and(|name| shown(name.as_bytes()));
        }
        let Some(Some(value)) = &attributes.state else {
            return false;
        };
        if !shown(value) {
            return false;
        }
        let states = dictionary_of(self.resolver, annotation, "AP").and_then(|appearances| {
            appearances
                .get("N")
                .map(|normal| resolved(self.resolver, normal))
        });
        match states {
            Some(Object::Dictionary(states)) => {
                states.get(&String::from_utf8_lossy(value)).is_some()
            }
            _ => true,
        }
    }

    fn quarter_turns(&self, annotation: &Dictionary) -> i64 {
        dictionary_of(self.resolver, annotation, "MK")
            .and_then(|style| {
                style
                    .get("R")
                    .and_then(|turn| resolved(self.resolver, turn).as_integer())
            })
            .map_or(0, |degrees| degrees / 90)
    }

    fn place_mark(
        &mut self,
        annotation: &Dictionary,
        mark: &str,
        rect: [f64; 4],
        cache: &mut Cache,
    ) {
        let resolver = self.resolver;
        let font = Arc::clone(
            cache
                .plain
                .get_or_insert_with(|| Arc::new(Font::load(resolver, &plain_font()))),
        );
        let (local, width, height) = local_matrix(rect, self.quarter_turns(annotation));
        let size = height.clamp(SMALLEST_SIZE, DEFAULT_SIZE);
        let Some(content) =
            line_content(&font, size, &text_lines(mark), (width, height), (1, false))
        else {
            return;
        };
        let before = self.chars.len();
        self.run_content(&content, local, (font, size));
        let [x0, y0, x1, y1] = rect;
        let corners = [(x0, y0), (x1, y1)].map(|(x, y)| self.base.apply(x, y));
        let (left, right) = (
            corners[0].0.min(corners[1].0),
            corners[0].0.max(corners[1].0),
        );
        let (low, high) = (
            corners[0].1.min(corners[1].1),
            corners[0].1.max(corners[1].1),
        );
        let figure = self.annotation_figure;
        cache
            .marks
            .extend(self.chars.drain(before..).map(|glyph| Mark {
                glyph: TextChar {
                    x0: left,
                    y0: low,
                    x1: right,
                    y1: high,
                    ..glyph
                },
                annotation: annotation.clone(),
                rect,
                figure,
            }));
    }

    fn place_contents(
        &mut self,
        annotation: &Dictionary,
        attributes: &Inherited,
        rect: [f64; 4],
        cache: &mut Cache,
    ) {
        let Some(contents) = annotation
            .get("Contents")
            .and_then(|entry| resolved(self.resolver, entry).as_string().map(decode_text))
        else {
            return;
        };
        if contents.trim().is_empty() {
            return;
        }
        let lines = text_lines(&contents);
        let size = attributes
            .face
            .as_ref()
            .and_then(Option::as_ref)
            .map(|face| face.size)
            .filter(|size| *size > 0.0 && size.is_finite())
            .unwrap_or(DEFAULT_SIZE);
        let turns = annotation
            .get("Rotate")
            .and_then(|turn| resolved(self.resolver, turn).as_integer())
            .map_or(0, |degrees| degrees / 90);
        let resolver = self.resolver;
        let font = Arc::clone(
            cache
                .plain
                .get_or_insert_with(|| Arc::new(Font::load(resolver, &plain_font()))),
        );
        let quadding = attributes.quadding.flatten().unwrap_or(0);
        let (local, width, height) = local_matrix(rect, turns);
        let Some(content) = line_content(&font, size, &lines, (width, height), (quadding, true))
        else {
            return;
        };
        self.run_content(&content, local, (font, size));
    }

    fn run_content(&mut self, content: &[u8], local: Matrix, (font, size): (Arc<Font>, f64)) {
        let mut state = GraphicsState::initial(local.then(self.base));
        state.font = Some(font);
        state.size = size;
        let saved = std::mem::replace(&mut self.state, state);
        let saved_text = (self.text_matrix, self.line_matrix);
        self.run(content, &Dictionary::new(), 1);
        self.state = saved;
        (self.text_matrix, self.line_matrix) = saved_text;
    }

    fn draw_appearance(&mut self, entry: &Object, stream: &Stream, rect: [f64; 4]) -> bool {
        let Some([bx0, by0, bx1, by1]) = rectangle(self.resolver, &stream.dict, "BBox") else {
            return false;
        };
        let matrix = self.form_matrix(&stream.dict);
        let corners =
            [(bx0, by0), (bx1, by0), (bx1, by1), (bx0, by1)].map(|(x, y)| matrix.apply(x, y));
        let xs = corners.map(|corner| corner.0);
        let ys = corners.map(|corner| corner.1);
        let low = |values: [f64; 4]| values.iter().copied().fold(f64::INFINITY, f64::min);
        let high = |values: [f64; 4]| values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (width, height) = (high(xs) - low(xs), high(ys) - low(ys));
        if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
            return false;
        }
        let (scale_x, scale_y) = ((rect[2] - rect[0]) / width, (rect[3] - rect[1]) / height);
        let place = Matrix {
            a: scale_x,
            b: 0.0,
            c: 0.0,
            d: scale_y,
            e: rect[0] - low(xs) * scale_x,
            f: rect[1] - low(ys) * scale_y,
        };
        let saved = std::mem::replace(
            &mut self.state,
            GraphicsState::initial(place.then(self.base)),
        );
        let before = self.chars.len();
        self.draw_stream(entry, stream, &Dictionary::new(), 0);
        self.state = saved;
        self.chars.len() > before
    }

    fn place_value(
        &mut self,
        annotation: &Dictionary,
        attributes: &Inherited,
        rect: [f64; 4],
        (form, cache): (&AcroForm, &mut Cache),
    ) -> bool {
        let Some(Some(Value { bytes: value, .. })) = &attributes.value else {
            return false;
        };
        let face = match &attributes.face {
            Some(face) => face.clone(),
            None => form.default_appearance.clone(),
        };
        let Some(face) = face else {
            return false;
        };
        let resources = cache.resources.get_or_insert_with(|| {
            let fonts = form.fonts.as_ref()?;
            let Object::Dictionary(fonts) = resolved(self.resolver, fonts) else {
                return None;
            };
            let mut resources = Dictionary::new();
            resources.insert(Name(b"Font".to_vec()), Object::Dictionary(fonts));
            Some(resources)
        });
        let Some(resources) = resources.as_ref() else {
            return false;
        };
        let Some(fonts) = resources.get("Font").and_then(Object::as_dictionary) else {
            return false;
        };
        let Some(font) = self.load_font(&face.name, fonts) else {
            return false;
        };
        let quadding = attributes.quadding.flatten().unwrap_or(form.quadding);
        let flags = attributes.flags.flatten().unwrap_or(0);
        let (local, width, height) = local_matrix(rect, self.quarter_turns(annotation));
        let multiline = attributes.field.flatten() == Some(Field::Text) && flags & MULTILINE != 0;
        let size = if face.size > 0.0 && face.size.is_finite() {
            face.size
        } else if multiline {
            DEFAULT_SIZE
        } else {
            (height - 2.0 * PADDING).clamp(SMALLEST_SIZE, DEFAULT_SIZE)
        };
        let lines = value_lines(&font, size, value, multiline, width - 2.0 * PADDING);
        let Some(content) =
            line_content(&font, size, &lines, (width, height), (quadding, multiline))
        else {
            return false;
        };
        self.run_content(&content, local, (font, size));
        true
    }
}

fn baseline_key(y: f64) -> i64 {
    y.floor() as i64
}

fn seat_marks(chars: &mut Vec<TextChar>, marks: Vec<TextChar>) -> Vec<usize> {
    let mut lone = Vec::new();
    if marks.is_empty() {
        return lone;
    }
    work::add(chars.len() + marks.len());
    let mut rows: BTreeMap<i64, Vec<(f64, usize)>> = BTreeMap::new();
    for (at, char) in chars.iter().enumerate() {
        let inked = char.text.chars().any(|piece| !piece.is_whitespace());
        if inked
            && char.direction == Direction::Rightward
            && !char.vertical
            && char.origin_y.is_finite()
        {
            rows.entry(baseline_key(char.origin_y))
                .or_default()
                .push((char.x0, at));
        }
    }
    for row in rows.values_mut() {
        work::add(row.len());
        row.sort_by(|left, right| left.0.total_cmp(&right.0));
    }
    let mut budget = SEATING_WORK_PER_GLYPH.saturating_mul(chars.len() + marks.len());
    let mut seated: Vec<(usize, TextChar)> = Vec::with_capacity(marks.len());
    for (index, mut mark) in marks.into_iter().enumerate() {
        let mut best: Option<(f64, usize, usize)> = None;
        let upright = mark.direction == Direction::Rightward && !mark.vertical;
        if upright && mark.y0 <= mark.y1 && budget > 0 {
            let middle = (mark.x0 + mark.x1) / 2.0;
            let centre = (mark.y0 + mark.y1) / 2.0;
            let within = |at: &usize| {
                let char = &chars[*at];
                (mark.y0..=mark.y1).contains(&char.origin_y)
                    && (char.y0..=char.y1).contains(&centre)
            };
            let mut steps = 0;
            for row in rows.range(baseline_key(mark.y0)..=baseline_key(mark.y1)) {
                let row = row.1;
                steps += 1 + row.len().ilog2() as usize;
                let split = row.partition_point(|(x0, _)| *x0 < middle);
                let right = row[split..].iter().map(|item| item.1);
                let left = row[..split].iter().rev().map(|item| item.1);
                let right = right.inspect(|_| steps += 1).find(within);
                let left = left.inspect(|_| steps += 1).find(within);
                let candidates = [
                    right.map(|at| (chars[at].x0 - mark.x1, at, at)),
                    left.map(|at| (mark.x0 - chars[at].x1, at + 1, at)),
                ];
                for candidate in candidates.into_iter().flatten() {
                    if best.is_none_or(|known| candidate.0 < known.0) {
                        best = Some(candidate);
                    }
                }
                if steps >= budget {
                    break;
                }
            }
            work::add(steps);
            budget = budget.saturating_sub(steps);
        }
        let place = match best {
            Some((_, place, neighbour)) => {
                mark.annotation = chars[neighbour].annotation;
                mark.text = match place == neighbour {
                    true => format!("{} ", mark.text),
                    false => format!(" {}", mark.text),
                }
                .into();
                place
            }
            None => {
                lone.push(index);
                continue;
            }
        };
        seated.push((place, mark));
    }
    seated.sort_by_key(|(place, _)| *place);
    let mut out = Vec::with_capacity(chars.len() + seated.len());
    let mut pending = seated.into_iter().peekable();
    for (at, char) in std::mem::take(chars).into_iter().enumerate() {
        while let Some((_, mark)) = pending.next_if(|(place, _)| *place == at) {
            out.push(mark);
        }
        out.push(char);
    }
    out.extend(pending.map(|(_, mark)| mark));
    *chars = out;
    lone
}

fn value_bytes(resolver: &dyn Resolve, value: &Object) -> Option<Value> {
    let text = match value {
        Object::String(bytes) => decode_text(bytes),
        Object::Array(items) => {
            work::add(items.len().min(MAX_VALUE_LINES));
            let parts: Vec<String> = items
                .iter()
                .take(MAX_VALUE_LINES)
                .filter_map(|item| resolved(resolver, item).as_string().map(decode_text))
                .collect();
            parts.join(", ")
        }
        _ => return None,
    };
    let bytes = font_bytes_keeping_breaks(&text);
    let whole = bytes.len() == text.chars().count();
    (!bytes.iter().all(|byte| byte.is_ascii_whitespace())).then(|| Value {
        bytes: Arc::from(bytes),
        whole,
    })
}

fn font_bytes_keeping_breaks(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut piece = String::new();
    for char in text.chars() {
        if char == '\r' || char == '\n' {
            out.extend(font_bytes(&piece));
            out.push(b'\n');
            piece.clear();
        } else {
            piece.push(char);
        }
    }
    out.extend(font_bytes(&piece));
    out
}

fn text_lines(text: &str) -> Vec<Vec<u8>> {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    unified
        .split('\n')
        .take(MAX_VALUE_LINES)
        .map(|line| line.encode_utf16().flat_map(u16::to_be_bytes).collect())
        .collect()
}

fn plain_font() -> Dictionary {
    let name = |text: &str| Object::Name(Name(text.as_bytes().to_vec()));
    let put = |dict: &mut Dictionary, key: &str, value: Object| {
        dict.insert(Name(key.as_bytes().to_vec()), value);
    };
    let mut descendant = Dictionary::new();
    put(&mut descendant, "Type", name("Font"));
    put(&mut descendant, "Subtype", name("CIDFontType2"));
    put(&mut descendant, "BaseFont", name("Helvetica"));
    put(&mut descendant, "DW", Object::Integer(PLAIN_ADVANCE));
    let mut face = Dictionary::new();
    put(&mut face, "Type", name("Font"));
    put(&mut face, "Subtype", name("Type0"));
    put(&mut face, "BaseFont", name("Helvetica"));
    put(&mut face, "Encoding", name("Identity-H"));
    put(&mut face, "ToUnicode", name("Identity-H"));
    put(
        &mut face,
        "DescendantFonts",
        Object::Array(vec![Object::Dictionary(descendant)]),
    );
    face
}

fn font_choice(default_appearance: &[u8]) -> Option<Face> {
    let mut parser = ContentParser::resuming(default_appearance, Vec::new());
    let mut found = None;
    while let Some(operation) = parser.next() {
        work::add(1 + operation.operands.len());
        if operation.operator == b"Tf"
            && let [Object::Name(name), size] = operation.operands.as_slice()
            && let Some(size) = size.as_number()
            && name
                .as_bytes()
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
        {
            found = Some(Face {
                name: name.as_bytes().to_vec(),
                size,
            });
        }
        parser.recycle(operation);
    }
    found
}

fn value_lines(font: &Font, size: f64, value: &[u8], multiline: bool, limit: f64) -> Vec<Vec<u8>> {
    if !multiline {
        let flat: Vec<u8> = value
            .iter()
            .map(|byte| if *byte == b'\n' { b' ' } else { *byte })
            .collect();
        return vec![flat];
    }
    let mut lines = Vec::new();
    for paragraph in value.split(|byte| *byte == b'\n') {
        lines.extend(wrap(font, size, paragraph, limit));
        if lines.len() >= MAX_VALUE_LINES {
            lines.truncate(MAX_VALUE_LINES);
            break;
        }
    }
    lines
}

fn line_content(
    font: &Font,
    size: f64,
    lines: &[Vec<u8>],
    (width, height): (f64, f64),
    (quadding, multiline): (i64, bool),
) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let used = text_width(font, size, line);
        let x = match quadding {
            1 => (width - used) / 2.0,
            2 => width - PADDING - used,
            _ => PADDING,
        };
        let y = if multiline {
            height - PADDING - size * 0.9 - index as f64 * size * LINE_STEP
        } else {
            (height - size) / 2.0 + size * 0.22
        };
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        content.extend_from_slice(format!("1 0 0 1 {x} {y} Tm (").as_bytes());
        content.extend_from_slice(&escaped(line));
        content.extend_from_slice(b") Tj\n");
    }
    if content.is_empty() {
        return None;
    }
    let mut block = b"BT\n".to_vec();
    block.extend_from_slice(&content);
    block.extend_from_slice(b"ET\n");
    Some(block)
}

#[cfg(test)]
#[path = "annotations.test.rs"]
mod tests;
