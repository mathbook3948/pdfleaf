use std::ops::Range;
use std::sync::Arc;

use super::super::GraphicsState;
use super::super::Interpreter;
use super::AcroForm;
use super::Cache;
use super::Field;
use super::Inherited;
use super::MAX_VALUE_LINES;
use super::Value;
use super::decode_text;
use crate::font::load::Font;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::Object;
use crate::syntax::resolve::resolved;
use crate::text::TextChar;
use crate::text::Toggle;
use crate::text::geometry::Matrix;
use crate::work;

const MULTILINE: i64 = 1 << 12;
const PLAIN_ADVANCE: i64 = 500;
const PADDING: f64 = 2.0;
const LINE_STEP: f64 = 1.15;
const DEFAULT_SIZE: f64 = 12.0;
const SMALLEST_SIZE: f64 = 4.0;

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

impl Interpreter<'_> {
    pub(super) fn place_mark(
        &mut self,
        annotation: &Dictionary,
        mark: &str,
        rect: [f64; 4],
        appearance: Range<usize>,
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
        let glyphs: Vec<TextChar> = self.chars.drain(before..).collect();
        self.inks.truncate(before);
        self.toggles.extend(glyphs.into_iter().map(|glyph| Toggle {
            glyph: TextChar {
                x0: left,
                y0: low,
                x1: right,
                y1: high,
                ..glyph
            },
            appearance: appearance.clone(),
        }));
    }

    pub(super) fn place_contents(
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

    pub(super) fn place_value(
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
