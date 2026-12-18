use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use super::GraphicsState;
use super::Interpreter;
use super::MAX_FORM_CALLS;
use crate::font::load::Font;
use crate::syntax::content::ContentParser;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;
use crate::syntax::resolve::dictionary_of;
use crate::syntax::resolve::resolved;
use crate::text::alt;
use crate::text::geometry::Matrix;
use crate::work;

const MAX_ANNOTATIONS: usize = 16_384;
const MAX_DRAWN: usize = 4096;
const MAX_PARENTS: usize = 32;
const MAX_VALUE_BYTES: usize = 1 << 16;
const MAX_VALUE_LINES: usize = 512;
pub(crate) const HIDDEN: i64 = 1 << 1;
pub(crate) const NO_VIEW: i64 = 1 << 5;
const PASSWORD: i64 = 1 << 13;
const PUSH_BUTTON: i64 = 1 << 16;
const CHECKED: &str = "\u{2612}";
const UNCHECKED: &str = "\u{2610}";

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
            let drawn_from = self.chars.len();
            if let Some((entry, stream)) = self.appearance(annotation) {
                self.draw_appearance(&entry, &stream, rect);
            }
            let runs = self.chars[drawn_from..].iter().map(|char| char.run);
            let appearance = match (runs.clone().min(), runs.max()) {
                (Some(first), Some(last)) => first..last + 1,
                _ => 0..0,
            };
            let mark = if self.is_chosen(annotation, &attributes) {
                CHECKED
            } else {
                UNCHECKED
            };
            self.place_mark(annotation, mark, rect, appearance, cache);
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

mod text;

#[cfg(test)]
#[path = "annotations.test.rs"]
mod tests;
