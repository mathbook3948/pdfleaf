use super::*;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Stream;

struct Objects(HashMap<u32, Object>);

impl Resolve for Objects {
    fn resolve(&self, object: &Object) -> Result<Object> {
        let mut current = object.clone();
        for _ in 0..8 {
            match current {
                Object::Reference(reference) => {
                    current = self
                        .0
                        .get(&reference.number)
                        .cloned()
                        .unwrap_or(Object::Null);
                }
                other => return Ok(other),
            }
        }
        Ok(Object::Null)
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        crate::filter::decode(&stream.raw, &stream.dict, 1 << 24)
    }
}

fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn dict(entries: &[(&str, Object)]) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), value.clone());
    }
    dict
}

fn stream(text: &str) -> Object {
    Object::Stream(Stream {
        dict: Dictionary::new(),
        raw: Arc::from(text.as_bytes()),
    })
}

fn reference(number: u32) -> Object {
    Object::Reference(ObjRef {
        number,
        generation: 0,
    })
}

fn ints(values: &[i64]) -> Object {
    Object::Array(values.iter().map(|value| Object::Integer(*value)).collect())
}

fn load(entries: &[(&str, Object)]) -> Font {
    load_with(&Objects(HashMap::new()), entries)
}

fn load_with(objects: &Objects, entries: &[(&str, Object)]) -> Font {
    Font::load(objects, &dict(entries))
}

fn texts(font: &Font, bytes: &[u8]) -> Vec<String> {
    font.glyphs(bytes)
        .into_iter()
        .map(|glyph| glyph.text)
        .collect()
}

fn type1(extra: &[(&str, Object)]) -> Font {
    let mut entries = vec![("Subtype", name("Type1")), ("BaseFont", name("Helvetica"))];
    entries.extend_from_slice(extra);
    load(&entries)
}

#[test]
fn win_ansi_decodes_codes() {
    let font = type1(&[("Encoding", name("WinAnsiEncoding"))]);
    assert_eq!(texts(&font, b"A\x93\xe9"), ["A", "\u{201C}", "\u{E9}"]);
}

#[test]
fn standard_encoding_is_the_default() {
    let font = type1(&[]);
    assert_eq!(texts(&font, b"a\xae"), ["a", "fi"]);
}

#[test]
fn differences_override_the_base_encoding() {
    let encoding = dict(&[
        ("BaseEncoding", name("WinAnsiEncoding")),
        (
            "Differences",
            Object::Array(vec![
                Object::Integer(65),
                name("Euro"),
                name("uni0042"),
                Object::Integer(200),
                name("alpha"),
            ]),
        ),
    ]);
    let font = type1(&[("Encoding", Object::Dictionary(encoding))]);
    assert_eq!(texts(&font, b"ABC\xc8"), ["\u{20AC}", "B", "C", "\u{3B1}"]);
}

#[test]
fn to_unicode_overrides_the_encoding() {
    let cmap = "1 begincodespacerange <00> <FF> endcodespacerange
        1 beginbfchar <41> <0058> endbfchar";
    let font = type1(&[
        ("Encoding", name("WinAnsiEncoding")),
        ("ToUnicode", stream(cmap)),
    ]);
    assert_eq!(texts(&font, b"AB"), ["X", "B"]);
}

#[test]
fn symbol_and_zapf_dingbats_use_their_builtin_encodings() {
    let symbol = load(&[
        ("Subtype", name("Type1")),
        ("BaseFont", name("ABCDEF+Symbol")),
    ]);
    assert_eq!(texts(&symbol, b"a"), ["\u{3B1}"]);
    let zapf = load(&[
        ("Subtype", name("Type1")),
        ("BaseFont", name("ZapfDingbats")),
    ]);
    assert_eq!(texts(&zapf, b"\x21"), ["\u{2701}"]);
}

#[test]
fn ligatures_expand_and_controls_drop() {
    let cmap = "1 begincodespacerange <00> <FF> endcodespacerange
        2 beginbfchar <01> <FB01> <02> <0007> endbfchar
        1 beginbfchar <03> <00A0> endbfchar";
    let font = type1(&[("ToUnicode", stream(cmap))]);
    assert_eq!(texts(&font, &[1, 3]), ["fi", " "]);
    assert_eq!(texts(&font, &[2]), [""]);
}

#[test]
fn symbolic_truetype_falls_back_to_printable_latin1() {
    let font = load(&[
        ("Subtype", name("TrueType")),
        ("BaseFont", name("Wingdings")),
    ]);
    assert_eq!(texts(&font, b"A\x01\xa0\x7f"), ["A", "", " ", ""]);
}

#[test]
fn simple_widths_use_first_char_missing_width_and_default() {
    let descriptor = dict(&[("MissingWidth", Object::Integer(300))]);
    let font = type1(&[
        ("FirstChar", Object::Integer(65)),
        ("Widths", ints(&[600, 700])),
        ("FontDescriptor", Object::Dictionary(descriptor)),
    ]);
    let widths: Vec<f64> = font
        .glyphs(b"ABC")
        .iter()
        .map(|glyph| glyph.width)
        .collect();
    for (width, expected) in widths.iter().zip([0.6, 0.7, 0.3]) {
        assert!((width - expected).abs() < 1e-9);
    }
    let bare = type1(&[]);
    assert_eq!(bare.glyphs(b"A")[0].width, 0.5);
}

#[test]
fn type3_widths_scale_by_the_font_matrix() {
    let font = load(&[
        ("Subtype", name("Type3")),
        (
            "FontMatrix",
            Object::Array(vec![
                Object::Real(0.01),
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(0.01),
                Object::Integer(0),
                Object::Integer(0),
            ]),
        ),
        ("FirstChar", Object::Integer(97)),
        ("Widths", ints(&[50])),
    ]);
    assert!((font.glyphs(b"a")[0].width - 0.5).abs() < 1e-9);
}

#[test]
fn only_single_byte_space_is_a_word_space() {
    let font = type1(&[]);
    let glyphs = font.glyphs(b" a");
    assert!(glyphs[0].is_word_space);
    assert!(!glyphs[1].is_word_space);
}

fn identity_font() -> Font {
    let mut objects = HashMap::new();
    objects.insert(
        5,
        Object::Dictionary(dict(&[
            ("DW", Object::Integer(500)),
            (
                "W",
                Object::Array(vec![
                    Object::Integer(1),
                    Object::Array(vec![Object::Integer(250), Object::Integer(300)]),
                    Object::Integer(10),
                    Object::Integer(20),
                    Object::Integer(900),
                ]),
            ),
        ])),
    );
    let cmap = "1 begincodespacerange <0000> <FFFF> endcodespacerange
        2 beginbfchar <0001> <0048> <0002> <0069> endbfchar
        1 beginbfchar <0020> <0020> endbfchar";
    load_with(
        &Objects(objects),
        &[
            ("Subtype", name("Type0")),
            ("BaseFont", name("AAAAAA+Foo-Bold")),
            ("Encoding", name("Identity-H")),
            ("DescendantFonts", Object::Array(vec![reference(5)])),
            ("ToUnicode", stream(cmap)),
        ],
    )
}

#[test]
fn type0_identity_h_reads_two_byte_codes_with_widths() {
    let font = identity_font();
    let glyphs = font.glyphs(&[0, 1, 0, 2, 0, 15, 0, 0x20, 0, 99]);
    let texts: Vec<&str> = glyphs.iter().map(|glyph| glyph.text.as_str()).collect();
    assert_eq!(texts, ["H", "i", "", " ", ""]);
    let widths: Vec<f64> = glyphs.iter().map(|glyph| glyph.width).collect();
    assert_eq!(widths, [0.25, 0.3, 0.9, 0.5, 0.5]);
    assert!(glyphs.iter().all(|glyph| !glyph.is_word_space));
    assert!(!font.is_vertical());
    assert_eq!(font.style().name, "Foo-Bold");
}

#[test]
fn type0_odd_trailing_byte_still_makes_progress() {
    let font = identity_font();
    assert_eq!(font.glyphs(&[0, 1, 0]).len(), 2);
}

#[test]
fn type0_embedded_cmap_and_vertical_names() {
    let embedded = "/CIDInit /ProcSet findresource begin
        1 begincodespacerange <00> <FF> endcodespacerange
        1 begincidrange <20> <7E> 1 endcidrange
        /WMode 1 def";
    let font = load(&[
        ("Subtype", name("Type0")),
        ("Encoding", stream(embedded)),
        ("DescendantFonts", Object::Array(vec![])),
    ]);
    assert!(font.is_vertical());
    assert_eq!(font.glyphs(b"AB").len(), 2);
    let vertical = load(&[("Subtype", name("Type0")), ("Encoding", name("Identity-V"))]);
    assert!(vertical.is_vertical());
}

#[test]
fn style_comes_from_flags_weight_angle_and_name() {
    let flagged = dict(&[(
        "Flags",
        Object::Integer(FLAG_FIXED_PITCH | FLAG_ITALIC | FLAG_FORCE_BOLD),
    )]);
    let style = type1(&[("FontDescriptor", Object::Dictionary(flagged))]).style();
    assert_eq!(
        (style.bold, style.italic, style.monospace),
        (true, true, true)
    );
    let weighted = dict(&[
        ("FontWeight", Object::Integer(700)),
        ("ItalicAngle", Object::Integer(-12)),
    ]);
    let style = type1(&[("FontDescriptor", Object::Dictionary(weighted))]).style();
    assert_eq!(
        (style.bold, style.italic, style.monospace),
        (true, true, false)
    );
    let named = load(&[
        ("Subtype", name("Type1")),
        ("BaseFont", name("QWERTY+Courier-BoldOblique")),
    ])
    .style();
    assert_eq!(named.name, "Courier-BoldOblique");
    assert_eq!(
        (named.bold, named.italic, named.monospace),
        (true, true, true)
    );
    let plain = type1(&[]).style();
    assert_eq!(
        (plain.bold, plain.italic, plain.monospace),
        (false, false, false)
    );
}

#[test]
fn ascent_and_descent_come_from_the_descriptor_when_plausible() {
    let good = dict(&[
        ("Ascent", Object::Integer(900)),
        ("Descent", Object::Integer(-300)),
    ]);
    let font = type1(&[("FontDescriptor", Object::Dictionary(good))]);
    assert_eq!((font.ascent(), font.descent()), (0.9, -0.3));
    let bad = dict(&[
        ("Ascent", Object::Integer(0)),
        ("Descent", Object::Integer(5)),
    ]);
    let font = type1(&[("FontDescriptor", Object::Dictionary(bad))]);
    assert_eq!((font.ascent(), font.descent()), (0.8, -0.2));
}

#[test]
fn an_empty_dictionary_degrades_to_a_usable_font() {
    let font = load(&[]);
    assert_eq!(font.glyphs(b"A").len(), 1);
}
