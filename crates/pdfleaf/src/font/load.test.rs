use std::collections::HashMap;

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

fn bounds(font: &Font) -> (f64, f64) {
    let extent = font.extent(&Objects(HashMap::new()), 0);
    (extent.ascent, extent.descent)
}

fn texts(font: &Font, bytes: &[u8]) -> Vec<String> {
    font.glyphs(bytes)
        .into_iter()
        .map(|glyph| glyph.text.to_string())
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
    let font = named(
        "Frutiger",
        &[
            ("FirstChar", Object::Integer(65)),
            ("Widths", ints(&[600, 700])),
            ("FontDescriptor", Object::Dictionary(descriptor)),
        ],
    );
    let widths: Vec<f64> = font
        .glyphs(b"ABC")
        .iter()
        .map(|glyph| glyph.width)
        .collect();
    for (width, expected) in widths.iter().zip([0.6, 0.7, 0.3]) {
        assert!((width - expected).abs() < 1e-9);
    }
    let bare = named("Frutiger", &[]);
    assert_eq!(bare.glyphs(b"A")[0].width, 0.5);
}

fn named(base_font: &str, extra: &[(&str, Object)]) -> Font {
    let mut entries = vec![("Subtype", name("Type1")), ("BaseFont", name(base_font))];
    entries.extend_from_slice(extra);
    load(&entries)
}

fn width_of(font: &Font, bytes: &[u8]) -> f64 {
    font.glyphs(bytes)[0].width
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-9
}

#[test]
fn times_bold_without_widths_takes_the_afm_advances() {
    let font = named("Times-Bold", &[]);
    assert!(close(width_of(&font, b"D"), 0.722));
    assert!(close(width_of(&font, b"e"), 0.444));
}

#[test]
fn helvetica_without_widths_takes_the_afm_advances() {
    assert!(close(width_of(&type1(&[]), b"m"), 0.833));
}

#[test]
fn metric_compatible_aliases_take_the_widths_of_their_standard_font() {
    let bold = width_of(&named("Helvetica-Bold", &[]), b"m");
    for alias in ["Arial,Bold", "Arial-BoldMT", "Helvetica,Bold"] {
        assert!(close(width_of(&named(alias, &[]), b"m"), bold), "{alias}");
    }
    let times = width_of(&named("Times-BoldItalic", &[]), b"D");
    for alias in [
        "TimesNewRoman,BoldItalic",
        "TimesNewRomanPS-BoldItalicMT",
        "Times,BoldItalic",
        "Times-Roman,BoldItalic",
    ] {
        assert!(close(width_of(&named(alias, &[]), b"D"), times), "{alias}");
    }
    for alias in [
        "CourierNew",
        "CourierNewPSMT",
        "CourierNewPS-BoldMT",
        "Courier-Oblique",
    ] {
        assert!(close(width_of(&named(alias, &[]), b"i"), 0.6), "{alias}");
    }
    assert!(close(width_of(&named("ArialMT", &[]), b"m"), 0.833));
    assert!(close(
        width_of(&named("TimesNewRomanPSMT", &[]), b"e"),
        0.444
    ));
}

#[test]
fn a_subset_prefix_does_not_hide_a_standard_font() {
    assert!(close(
        width_of(&named("ABCDEF+Times-Bold", &[]), b"D"),
        0.722
    ));
}

#[test]
fn a_width_from_the_widths_array_wins_over_the_afm() {
    let font = named(
        "Times-Bold",
        &[("FirstChar", Object::Integer(68)), ("Widths", ints(&[900]))],
    );
    assert!(close(width_of(&font, b"D"), 0.9));
}

#[test]
fn a_code_beyond_the_widths_array_takes_the_afm_advance() {
    let font = named(
        "Times-Bold",
        &[("FirstChar", Object::Integer(68)), ("Widths", ints(&[900]))],
    );
    assert!(close(width_of(&font, b"e"), 0.444));
    assert!(close(width_of(&font, b"A"), 0.722));
}

#[test]
fn the_afm_advance_comes_before_the_missing_width() {
    let descriptor = dict(&[("MissingWidth", Object::Integer(300))]);
    let font = named(
        "Times-Bold",
        &[("FontDescriptor", Object::Dictionary(descriptor))],
    );
    assert!(close(width_of(&font, b"D"), 0.722));
}

#[test]
fn a_glyph_the_standard_font_lacks_keeps_the_fallback_widths() {
    let font = named("Times-Bold", &[]);
    assert!(close(width_of(&font, b"\x01"), 0.5));
}

#[test]
fn a_name_that_is_not_a_standard_font_keeps_half_an_em() {
    for base_font in [
        "Frutiger",
        "Helvetica-Light",
        "Arial-Black",
        "TimesNewRomanX",
    ] {
        assert!(
            close(width_of(&named(base_font, &[]), b"m"), 0.5),
            "{base_font}"
        );
    }
}

#[test]
fn symbol_and_zapf_dingbats_take_widths_through_their_built_in_encodings() {
    assert!(close(width_of(&named("Symbol", &[]), b"a"), 0.631));
    assert!(close(width_of(&named("ZapfDingbats", &[]), b"!"), 0.974));
}

#[test]
fn a_type3_font_never_takes_standard_widths() {
    let font = load(&[("Subtype", name("Type3")), ("BaseFont", name("Helvetica"))]);
    assert!(close(width_of(&font, b"m"), 0.5));
}

#[test]
fn a_word_drawn_one_character_at_a_time_in_a_standard_font_stays_whole() {
    use crate::Document;
    use crate::hostile::stream_object;
    use crate::hostile::with_objects;
    let content =
        "BT /F1 20 Tf 72 700 Td (D) Tj 14.4 0 Td (e) Tj 8.8 0 Td (m) Tj 16.6 0 Td (o) Tj ET";
    let file = with_objects(|objects| {
        objects[3] = stream_object("", content);
        objects[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold >>".to_vec();
    });
    let text = Document::from_bytes(file).unwrap().markdown(..).unwrap();
    assert!(text.contains("Demo"), "{text}");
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
    let texts: Vec<&str> = glyphs.iter().map(|glyph| &*glyph.text).collect();
    assert_eq!(texts, ["H", "i", "", " ", ""]);
    let widths: Vec<f64> = glyphs.iter().map(|glyph| glyph.width).collect();
    assert_eq!(widths, [0.25, 0.3, 0.9, 0.5, 0.5]);
    assert!(glyphs.iter().all(|glyph| !glyph.is_word_space));
    assert!(!font.is_vertical());
    assert_eq!(font.style().name, "Foo-Bold");
}

#[test]
fn a_to_unicode_that_is_the_name_identity_reads_each_code_as_its_own_text() {
    for to_unicode in ["Identity-H", "Identity-V"] {
        let font = load(&[
            ("Subtype", name("Type0")),
            ("BaseFont", name("Foo")),
            ("Encoding", name("Identity-H")),
            (
                "DescendantFonts",
                Object::Array(vec![Object::Dictionary(dict(&[]))]),
            ),
            ("ToUnicode", name(to_unicode)),
        ]);
        let found = texts(&font, &[0, 0x41, 0x01, 0x1B]);
        assert_eq!(found, ["A", "\u{11B}"], "{to_unicode}");
    }
    let other = load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name("Identity-H")),
        (
            "DescendantFonts",
            Object::Array(vec![Object::Dictionary(dict(&[]))]),
        ),
        ("ToUnicode", name("Other")),
    ]);
    assert_eq!(texts(&other, &[0, 0x41]), [""]);
}

#[test]
fn a_surrogate_pair_of_codes_reads_as_one_character_on_its_first_glyph() {
    let font = load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name("Identity-H")),
        (
            "DescendantFonts",
            Object::Array(vec![Object::Dictionary(dict(&[]))]),
        ),
        ("ToUnicode", name("Identity-H")),
    ]);
    let paired = [0, 0x48, 0xD8, 0x3D, 0xDE, 0x00, 0, 0x69];
    assert_eq!(texts(&font, &paired), ["H", "\u{1F600}", "", "i"]);
    let lone = [0, 0x41, 0xD8, 0x3D, 0, 0x42, 0xDE, 0x00, 0xDE, 0x00];
    assert_eq!(texts(&font, &lone), ["A", "", "B", "", ""]);
}

#[test]
fn a_type0_font_with_neither_a_descendant_nor_an_encoding_reads_as_a_simple_font() {
    for descendants in [
        None,
        Some(Object::Array(Vec::new())),
        Some(Object::Integer(3)),
    ] {
        let mut entries = vec![("Subtype", name("Type0")), ("BaseFont", name("Helvetica"))];
        entries.extend(descendants.map(|found| ("DescendantFonts", found)));
        let font = load(&entries);
        assert_eq!(texts(&font, b"Go"), ["G", "o"]);
        assert!(font.glyphs(b"Go").iter().all(|glyph| glyph.width > 0.0));
    }
    let coded = load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name("Identity-H")),
        ("ToUnicode", stream("1 beginbfchar <0047> <0058> endbfchar")),
    ]);
    assert_eq!(texts(&coded, b"\0G"), ["X"]);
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
    assert_eq!(bounds(&font), (0.9, -0.3));
    let bad = dict(&[
        ("Ascent", Object::Integer(0)),
        ("Descent", Object::Integer(5)),
    ]);
    let font = type1(&[("FontDescriptor", Object::Dictionary(bad))]);
    assert_eq!(bounds(&font), (0.8, -0.2));
}

#[test]
fn an_empty_dictionary_degrades_to_a_usable_font() {
    let font = load(&[]);
    assert_eq!(font.glyphs(b"A").len(), 1);
}

fn raw_stream(bytes: Vec<u8>) -> Object {
    Object::Stream(Stream {
        dict: Dictionary::new(),
        raw: Arc::from(bytes),
    })
}

fn differences(pairs: &[(i64, &str)]) -> Object {
    let mut items = Vec::new();
    for (code, glyph) in pairs {
        items.push(Object::Integer(*code));
        items.push(name(glyph));
    }
    Object::Dictionary(dict(&[("Differences", Object::Array(items))]))
}

fn type3(extra: &[(&str, Object)]) -> Font {
    let mut entries = vec![("Subtype", name("Type3"))];
    entries.extend_from_slice(extra);
    load(&entries)
}

#[test]
fn type3_names_that_carry_their_own_code_read_as_that_character() {
    let font = type3(&[(
        "Encoding",
        differences(&[
            (32, "g32"),
            (73, "a73"),
            (233, "a233"),
            (66, "a67"),
            (7, "a7"),
        ]),
    )]);
    assert_eq!(
        texts(&font, b" I\xe9BA\x07"),
        [" ", "I", "\u{E9}", "\u{2748}", "A", ""]
    );
}

#[test]
fn type3_code_names_at_control_codes_are_never_read_as_dingbats() {
    let font = type3(&[(
        "Encoding",
        differences(&[(16, "a16"), (17, "a17"), (27, "a27"), (28, "a29")]),
    )]);
    assert_eq!(texts(&font, b"\x10\x11\x1b\x1c"), ["", "", "", "\u{2722}"]);
}

#[test]
fn a_type3_glyph_that_a_name_cannot_read_reads_as_its_printable_code() {
    let font = type3(&[(
        "Encoding",
        differences(&[(97, "square"), (98, "triangle"), (80, "C50"), (1, "square")]),
    )]);
    assert_eq!(texts(&font, b"abP\x01\x7f"), ["a", "b", "P", "", ""]);
    let cmap = "1 begincodespacerange <00> <FF> endcodespacerange
        1 beginbfchar <63> <000D> endbfchar";
    let controls = type3(&[("ToUnicode", stream(cmap))]);
    assert_eq!(texts(&controls, b"c"), ["c"]);
}

#[test]
fn a_type3_code_above_ascii_has_no_reading_of_its_own() {
    let font = type3(&[(
        "Encoding",
        differences(&[(166, "LW010000"), (97, "square")]),
    )]);
    assert_eq!(texts(&font, b"a\xa6"), ["a", ""]);
}

#[test]
fn a_font_that_is_not_type3_does_not_read_a_code_it_has_no_name_for() {
    let font = type1(&[("Encoding", differences(&[(97, "square")]))]);
    assert_eq!(texts(&font, b"a"), [""]);
}

#[test]
fn type3_glyph_names_in_the_glyph_list_still_resolve() {
    let font = type3(&[("Encoding", differences(&[(1, "eacute"), (2, "fi")]))]);
    assert_eq!(texts(&font, &[1, 2]), ["\u{E9}", "fi"]);
}

#[test]
fn type3_prefers_the_to_unicode_map_over_names() {
    let cmap = "1 begincodespacerange <00> <FF> endcodespacerange
        1 beginbfchar <49> <0058> endbfchar";
    let font = type3(&[
        ("Encoding", differences(&[(73, "a73")])),
        ("ToUnicode", stream(cmap)),
    ]);
    assert_eq!(texts(&font, b"I"), ["X"]);
}

#[test]
fn only_type3_fonts_take_a_code_from_the_glyph_name() {
    let font = type1(&[("Encoding", differences(&[(73, "b73"), (74, "g74")]))]);
    assert_eq!(texts(&font, b"IJ"), ["", ""]);
    let type3 = type3(&[("Encoding", differences(&[(73, "b73"), (74, "g74")]))]);
    assert_eq!(texts(&type3, b"IJ"), ["I", "J"]);
}

#[test]
fn dingbat_names_resolve_whatever_the_font_is_called() {
    for base_font in ["ZapfDingbats", "Dingbats", "D050000L", "Helvetica"] {
        let font = load(&[
            ("Subtype", name("Type1")),
            ("BaseFont", name(base_font)),
            (
                "Encoding",
                differences(&[(65, "a100"), (66, "a1"), (67, "a10")]),
            ),
        ]);
        assert_eq!(
            texts(&font, b"ABC"),
            ["\u{275E}", "\u{2701}", "\u{2721}"],
            "{base_font}"
        );
    }
}

#[test]
fn the_glyph_list_wins_over_the_dingbat_list() {
    let font = type1(&[("Encoding", differences(&[(65, "eacute")]))]);
    assert_eq!(texts(&font, b"A"), ["\u{E9}"]);
}

#[test]
fn type3_reads_a_name_that_carries_its_code_before_the_dingbat_list_and_never_after_it() {
    let font = type3(&[(
        "Encoding",
        differences(&[(1, "a1"), (73, "a73"), (80, "a1")]),
    )]);
    assert_eq!(texts(&font, &[1, 73, 80]), ["", "I", "\u{2701}"]);
}

#[test]
fn type3_extents_come_from_the_bbox_and_the_matrix() {
    let matrix = Object::Array(vec![
        Object::Real(0.01),
        Object::Integer(0),
        Object::Integer(0),
        Object::Real(0.01),
        Object::Integer(0),
        Object::Integer(0),
    ]);
    let font = type3(&[
        ("FontMatrix", matrix),
        ("FontBBox", ints(&[0, -20, 100, 80])),
    ]);
    let (ascent, descent) = bounds(&font);
    assert!((ascent - 0.8).abs() < 1e-9);
    assert!((descent + 0.2).abs() < 1e-9);
    let degenerate = type3(&[("FontBBox", ints(&[0, 0, 0, 0]))]);
    assert_eq!(bounds(&degenerate), (0.8, -0.2));
}

fn truetype_bytes(subtables: &[(u16, u16, Vec<u8>)], post: Option<Vec<u8>>) -> Vec<u8> {
    use crate::font::test_fonts::cmap;
    use crate::font::test_fonts::sfnt;
    let mut tables = vec![(b"cmap", cmap(subtables))];
    if let Some(post) = post {
        tables.push((b"post", post));
    }
    sfnt(0x0001_0000, &tables)
}

fn composite_with_program(program: Vec<u8>, cid_to_gid: Option<Vec<u8>>, to_unicode: bool) -> Font {
    let mut descendant = vec![
        ("DW", Object::Integer(500)),
        ("FontDescriptor", reference(7)),
    ];
    let mut objects = HashMap::new();
    objects.insert(7, Object::Dictionary(dict(&[("FontFile2", reference(8))])));
    objects.insert(8, raw_stream(program));
    if let Some(map) = cid_to_gid {
        objects.insert(9, raw_stream(map));
        descendant.push(("CIDToGIDMap", reference(9)));
    }
    objects.insert(5, Object::Dictionary(dict(&descendant)));
    let cmap = "1 begincodespacerange <0000> <FFFF> endcodespacerange
        1 beginbfchar <0001> <0058> endbfchar";
    let mut entries = vec![
        ("Subtype", name("Type0")),
        ("Encoding", name("Identity-H")),
        ("DescendantFonts", Object::Array(vec![reference(5)])),
    ];
    if to_unicode {
        entries.push(("ToUnicode", stream(cmap)));
    }
    load_with(&Objects(objects), &entries)
}

#[test]
fn composite_text_comes_from_the_font_program_through_cid_to_gid() {
    use crate::font::test_fonts::format4;
    let program = truetype_bytes(&[(3, 1, format4(&[(0x41, 0x43, 1)]))], None);
    let map = vec![0, 0, 0, 3, 0, 1, 0, 2];
    let font = composite_with_program(program, Some(map), false);
    assert_eq!(texts(&font, &[0, 1, 0, 2, 0, 3, 0, 9]), ["C", "A", "B", ""]);
}

#[test]
fn composite_without_cid_to_gid_map_reads_codes_as_glyph_ids() {
    use crate::font::test_fonts::format4;
    let program = truetype_bytes(&[(3, 1, format4(&[(0x41, 0x43, 1)]))], None);
    let font = composite_with_program(program, None, false);
    assert_eq!(texts(&font, &[0, 1, 0, 3]), ["A", "C"]);
}

#[test]
fn composite_to_unicode_wins_where_it_covers_the_code() {
    use crate::font::test_fonts::format4;
    let program = truetype_bytes(&[(3, 1, format4(&[(0x41, 0x43, 1)]))], None);
    let font = composite_with_program(program, None, true);
    assert_eq!(texts(&font, &[0, 1, 0, 2]), ["X", "B"]);
}

#[test]
fn composite_post_names_fill_in_when_the_cmap_has_none() {
    use crate::font::test_fonts::post_v2;
    let post = post_v2(&[0, 258], &["uni0416"]);
    let program = truetype_bytes(&[], Some(post));
    let font = composite_with_program(program, None, false);
    assert_eq!(texts(&font, &[0, 1]), ["\u{416}"]);
}

fn simple_with_program(program: Vec<u8>, subtype: &str, extra: &[(&str, Object)]) -> Font {
    let mut objects = HashMap::new();
    let file = if subtype == "TrueType" {
        "FontFile2"
    } else {
        "FontFile3"
    };
    objects.insert(7, Object::Dictionary(dict(&[(file, reference(8))])));
    objects.insert(8, raw_stream(program));
    let mut entries = vec![
        ("Subtype", name(subtype)),
        ("BaseFont", name("ABCDEF+Subset")),
        ("FontDescriptor", reference(7)),
    ];
    entries.extend_from_slice(extra);
    load_with(&Objects(objects), &entries)
}

#[test]
fn simple_truetype_codes_without_a_name_use_the_font_cmap() {
    use crate::font::test_fonts::format4;
    use crate::font::test_fonts::post_v2;
    let program = truetype_bytes(
        &[(3, 0, format4(&[(0xF001, 0xF002, 1)]))],
        Some(post_v2(&[0, 258, 259], &["uni0416", "eacute"])),
    );
    let font = simple_with_program(program, "TrueType", &[]);
    assert_eq!(texts(&font, &[1, 2, 3]), ["\u{416}", "\u{E9}", ""]);
}

#[test]
fn a_cff_font_with_no_encoding_entry_uses_its_own_encoding() {
    use crate::font::test_fonts::CffSpec;
    use crate::font::test_fonts::cff;
    let program = cff(&CffSpec {
        glyph_names: &["uni0416", "fi"],
        encoding: &[65, 66],
    });
    let font = simple_with_program(program.clone(), "Type1", &[]);
    assert_eq!(texts(&font, b"ABC"), ["\u{416}", "fi", "C"]);
    let patched = simple_with_program(
        program,
        "Type1",
        &[("Encoding", differences(&[(66, "Euro")]))],
    );
    assert_eq!(texts(&patched, b"ABC"), ["\u{416}", "\u{20AC}", "C"]);
}

#[test]
fn an_explicit_base_encoding_beats_the_font_encoding() {
    use crate::font::test_fonts::CffSpec;
    use crate::font::test_fonts::cff;
    let program = cff(&CffSpec {
        glyph_names: &["uni0416"],
        encoding: &[65],
    });
    let font = simple_with_program(program, "Type1", &[("Encoding", name("WinAnsiEncoding"))]);
    assert_eq!(texts(&font, b"A"), ["A"]);
}

#[test]
fn unreadable_font_files_leave_the_encoding_in_charge() {
    let font = simple_with_program(vec![9; 50], "Type1", &[]);
    assert_eq!(texts(&font, b"A"), ["A"]);
}

#[test]
fn unicode_coded_predefined_cmaps_give_text_without_to_unicode() {
    let font = load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name("UniJIS-UCS2-H")),
        ("DescendantFonts", Object::Array(vec![])),
    ]);
    let glyphs = font.glyphs(&[0x30, 0x42, 0x00, 0x41]);
    let texts: Vec<&str> = glyphs.iter().map(|glyph| &*glyph.text).collect();
    assert_eq!(texts, ["\u{3042}", "A"]);
    assert!(glyphs.iter().all(|glyph| glyph.width == 1.0));
}

#[test]
fn an_encoding_cmap_that_uses_bfchar_for_identifiers_still_finds_glyphs() {
    use crate::font::test_fonts::format4;
    let program = truetype_bytes(&[(3, 1, format4(&[(0x41, 0x43, 1)]))], None);
    let mut objects = HashMap::new();
    objects.insert(7, Object::Dictionary(dict(&[("FontFile2", reference(8))])));
    objects.insert(8, raw_stream(program));
    objects.insert(
        5,
        Object::Dictionary(dict(&[("FontDescriptor", reference(7))])),
    );
    let encoding = "1 begincodespacerange <0000> <FFFF> endcodespacerange
        2 beginbfchar <0043> <0002> <0044> <0003> endbfchar";
    let font = load_with(
        &Objects(objects),
        &[
            ("Subtype", name("Type0")),
            ("Encoding", stream(encoding)),
            ("DescendantFonts", Object::Array(vec![reference(5)])),
        ],
    );
    assert_eq!(texts(&font, &[0, 0x43, 0, 0x44]), ["B", "C"]);
}

fn cid_font(encoding: &str, ordering: Option<&str>) -> Font {
    let info = ordering.map(|ordering| {
        Object::Dictionary(dict(&[
            ("Registry", Object::String(b"Adobe".to_vec())),
            ("Ordering", Object::String(ordering.as_bytes().to_vec())),
        ]))
    });
    let mut descendant = vec![("Subtype", name("CIDFontType0"))];
    descendant.extend(info.map(|info| ("CIDSystemInfo", info)));
    load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name(encoding)),
        (
            "DescendantFonts",
            Object::Array(vec![Object::Dictionary(dict(&descendant))]),
        ),
    ])
}

#[test]
fn legacy_predefined_cmaps_give_text_through_the_collection() {
    let cases: [(&str, &[u8], &str); 7] = [
        ("GBK-EUC-H", &[0xB0, 0xA1, 0x41], "\u{554A}A"),
        ("B5pc-H", &[0xA4, 0x40], "\u{4E00}"),
        ("ETen-B5-H", &[0xA4, 0x40], "\u{4E00}"),
        ("90ms-RKSJ-H", &[0x82, 0xA0, 0x41], "\u{3042}A"),
        ("EUC-H", &[0xA4, 0xA2], "\u{3042}"),
        ("KSCms-UHC-H", &[0xB0, 0xA1], "\u{AC00}"),
        (
            "UniJIS-UTF16-H",
            &[0x30, 0x42, 0xD8, 0x40, 0xDC, 0x87],
            "\u{3042}\u{20087}",
        ),
    ];
    for (encoding, bytes, expected) in cases {
        let font = cid_font(encoding, None);
        assert_eq!(texts(&font, bytes).concat(), expected, "{encoding}");
    }
}

#[test]
fn an_adobe_kr_font_without_to_unicode_gives_korean_text() {
    let font = cid_font("Identity-H", Some("KR"));
    assert_eq!(
        texts(&font, &[0x0B, 0x13, 0x01, 0x61, 0x07, 0x5F]).concat(),
        "\u{D55C}\u{AD6D}\u{C5B4}"
    );
}

#[test]
fn unicode_utf8_and_utf32_cmaps_give_their_code_as_text() {
    let utf8 = "\u{D55C}\u{AE00} A\u{20087}";
    let font = cid_font("UniKS-UTF8-H", None);
    assert_eq!(texts(&font, utf8.as_bytes()).concat(), utf8);
    let utf32: Vec<u8> = utf8
        .chars()
        .flat_map(|c| u32::from(c).to_be_bytes())
        .collect();
    let font = cid_font("UniKS-UTF32-H", Some("Korea1"));
    assert_eq!(texts(&font, &utf32).concat(), utf8);
    let font = cid_font("UniAKR-UTF8-V", Some("KR"));
    assert_eq!(texts(&font, utf8.as_bytes()).concat(), utf8);
}

#[test]
fn malformed_utf8_shows_no_text_for_the_bad_bytes_and_keeps_the_rest() {
    let font = cid_font("UniKS-UTF8-H", None);
    let bytes = [b'A', 0xED, 0xA0, 0x80, 0xFF, 0xE1, b'B'];
    let shown = texts(&font, &bytes);
    assert_eq!(shown.first().map(String::as_str), Some("A"));
    assert_eq!(shown.last().map(String::as_str), Some("B"));
    assert!(shown.iter().all(|text| !text.contains('\u{FFFD}')));
}

#[test]
fn an_adobe_ordering_gives_text_for_identity_encoded_identifiers() {
    let font = cid_font("Identity-H", Some("Japan1"));
    assert_eq!(texts(&font, &[0x03, 0x4B]), ["\u{3042}"]);
    let font = cid_font("Identity-H", Some("GB1"));
    assert_eq!(texts(&font, &[0x03, 0xAC]), ["\u{554A}"]);
}

#[test]
fn an_identity_ordering_gives_no_text_without_help() {
    let font = cid_font("Identity-H", Some("Identity"));
    assert_eq!(texts(&font, &[0x03, 0x4B]), [""]);
}

#[test]
fn to_unicode_wins_over_the_collection() {
    let mut font_entries = vec![
        ("Subtype", name("Type0")),
        ("Encoding", name("90ms-RKSJ-H")),
        ("DescendantFonts", Object::Array(vec![])),
    ];
    font_entries.push((
        "ToUnicode",
        stream("1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfchar <82A0> <0058> endbfchar"),
    ));
    let font = load(&font_entries);
    assert_eq!(texts(&font, &[0x82, 0xA0]), ["X"]);
}

fn vertical_font(descendant: &[(&str, Object)]) -> Font {
    let font = dict(descendant);
    load(&[
        ("Subtype", name("Type0")),
        ("Encoding", name("Identity-V")),
        (
            "DescendantFonts",
            Object::Array(vec![Object::Dictionary(font)]),
        ),
    ])
}

#[test]
fn vertical_glyphs_default_to_a_centered_hang_and_one_em_down() {
    let font = vertical_font(&[("DW", Object::Integer(600))]);
    let glyphs = font.glyphs(&[0, 5]);
    let vertical = glyphs[0].vertical.unwrap();
    assert_eq!(vertical.advance, -1.0);
    assert_eq!(vertical.origin_x, 0.3);
    assert_eq!(vertical.origin_y, 0.88);
}

#[test]
fn dw2_and_w2_set_the_vertical_metrics_of_a_cid() {
    let font = vertical_font(&[
        ("DW2", ints(&[700, -900])),
        (
            "W2",
            Object::Array(vec![
                Object::Integer(1),
                Object::Array(vec![
                    Object::Integer(-500),
                    Object::Integer(100),
                    Object::Integer(200),
                    Object::Integer(-600),
                    Object::Integer(110),
                    Object::Integer(210),
                ]),
                Object::Integer(10),
                Object::Integer(12),
                Object::Integer(-300),
                Object::Integer(400),
                Object::Integer(500),
            ]),
        ),
    ]);
    let found: Vec<(f64, f64, f64)> = font
        .glyphs(&[0, 1, 0, 2, 0, 11, 0, 99])
        .iter()
        .map(|glyph| {
            let vertical = glyph.vertical.unwrap();
            (vertical.advance, vertical.origin_x, vertical.origin_y)
        })
        .collect();
    assert_eq!(
        found,
        [
            (-0.5, 0.1, 0.2),
            (-0.6, 0.11, 0.21),
            (-0.3, 0.4, 0.5),
            (-0.9, 0.5, 0.7)
        ]
    );
}

#[test]
fn a_horizontal_font_has_no_vertical_metrics() {
    let font = identity_font();
    assert!(
        font.glyphs(&[0, 1])
            .iter()
            .all(|glyph| glyph.vertical.is_none())
    );
    assert!(
        type1(&[])
            .glyphs(b"a")
            .iter()
            .all(|glyph| glyph.vertical.is_none())
    );
}

fn japan_font(file: &str, program: Option<Vec<u8>>, map: Option<Vec<u8>>, encoding: &str) -> Font {
    let info = Object::Dictionary(dict(&[
        ("Registry", Object::String(b"Adobe".to_vec())),
        ("Ordering", Object::String(b"Japan1".to_vec())),
    ]));
    let mut descendant = vec![("CIDSystemInfo", info)];
    let mut objects = HashMap::new();
    if let Some(program) = program {
        objects.insert(7, Object::Dictionary(dict(&[(file, reference(8))])));
        objects.insert(8, raw_stream(program));
        descendant.push(("FontDescriptor", reference(7)));
    }
    if let Some(map) = map {
        objects.insert(9, raw_stream(map));
        descendant.push(("CIDToGIDMap", reference(9)));
    }
    objects.insert(5, Object::Dictionary(dict(&descendant)));
    load_with(
        &Objects(objects),
        &[
            ("Subtype", name("Type0")),
            ("Encoding", name(encoding)),
            ("DescendantFonts", Object::Array(vec![reference(5)])),
        ],
    )
}

fn identity_to_glyph_34() -> Vec<u8> {
    let mut map = vec![0u8; 70];
    map[69] = 34;
    map
}

fn x_at_glyph_34() -> Vec<u8> {
    use crate::font::test_fonts::format4;
    truetype_bytes(&[(3, 1, format4(&[(0x58, 0x58, 34)]))], None)
}

#[test]
fn a_collection_keyed_cff_keeps_the_collection_for_identity_encoded_identifiers() {
    use crate::font::test_fonts::cid_keyed_cff;
    let program = cid_keyed_cff("Adobe", "Japan1", &[34]);
    let font = japan_font("FontFile3", Some(program), None, "Identity-H");
    assert_eq!(texts(&font, &[0, 34]), ["A"]);
}

#[test]
fn a_cff_keyed_by_another_collection_hands_the_text_to_the_font_program() {
    use crate::font::test_fonts::cid_keyed_cff;
    for ordering in ["Identity", "GB1"] {
        let program = cid_keyed_cff("Adobe", ordering, &[34]);
        let font = japan_font("FontFile3", Some(program), None, "Identity-H");
        assert_eq!(texts(&font, &[0, 34]), [""], "{ordering}");
    }
    let program = cid_keyed_cff("Other", "Japan1", &[34]);
    let font = japan_font("FontFile3", Some(program), None, "Identity-H");
    assert_eq!(texts(&font, &[0, 34]), [""]);
}

#[test]
fn a_name_keyed_cff_hands_the_text_to_the_font_program() {
    use crate::font::test_fonts::CffSpec;
    use crate::font::test_fonts::cff;
    let names: Vec<String> = (0..40).map(|index| format!("g{index}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut data = refs.clone();
    data[33] = "uni0416";
    let program = cff(&CffSpec {
        glyph_names: &data,
        encoding: &[],
    });
    let font = japan_font("FontFile3", Some(program), None, "Identity-H");
    assert_eq!(texts(&font, &[0, 34]), ["\u{416}"]);
}

#[test]
fn a_truetype_with_the_identity_map_keeps_the_collection() {
    let font = japan_font("FontFile2", Some(x_at_glyph_34()), None, "Identity-H");
    assert_eq!(texts(&font, &[0, 34]), ["A"]);
}

#[test]
fn a_cid_to_gid_stream_lets_the_font_program_speak_before_the_collection() {
    let font = japan_font(
        "FontFile2",
        Some(x_at_glyph_34()),
        Some(identity_to_glyph_34()),
        "Identity-H",
    );
    assert_eq!(texts(&font, &[0, 34]), ["X"]);
}

#[test]
fn a_cid_to_gid_stream_falls_back_to_the_collection_when_the_program_has_no_text() {
    use crate::font::test_fonts::format4;
    let program = truetype_bytes(&[(3, 1, format4(&[(0x58, 0x58, 35)]))], None);
    let font = japan_font(
        "FontFile2",
        Some(program),
        Some(identity_to_glyph_34()),
        "Identity-H",
    );
    assert_eq!(texts(&font, &[0, 34]), ["A"]);
}

#[test]
fn a_predefined_cmap_keeps_the_collection_ahead_of_the_font_program() {
    let font = japan_font(
        "FontFile2",
        Some(x_at_glyph_34()),
        Some(identity_to_glyph_34()),
        "90ms-RKSJ-H",
    );
    assert_eq!(texts(&font, &[0x82, 0xA0]), ["\u{3042}"]);
}

#[test]
fn a_font_without_a_program_keeps_the_collection_even_with_a_cid_to_gid_stream() {
    let font = japan_font("FontFile2", None, None, "Identity-H");
    assert_eq!(texts(&font, &[0, 34]), ["A"]);
}

#[test]
fn type0_glyphs_read_again_come_back_the_same() {
    let font = identity_font();
    let bytes = [0, 1, 0, 2, 0, 15, 0, 0x20, 0, 99, 0, 1];
    assert_eq!(font.glyphs(&bytes), font.glyphs(&bytes));
}

#[test]
fn shown_glyphs_borrow_from_a_simple_font_and_build_for_a_composite_one() {
    let simple = type1(&[]);
    assert!(
        simple
            .shown(b"AB")
            .all(|glyph| matches!(glyph, Cow::Borrowed(_)))
    );
    let composite = identity_font();
    assert!(
        composite
            .shown(&[0, 1])
            .all(|glyph| matches!(glyph, Cow::Owned(_)))
    );
}

fn procs_font(procs: &[(&str, Object)], codes: &[(i64, &str)], bbox: [i64; 4]) -> (Objects, Font) {
    let mut objects = HashMap::new();
    let mut entries = Vec::new();
    for (index, (glyph, object)) in procs.iter().enumerate() {
        let number = 10 + index as u32;
        objects.insert(number, object.clone());
        entries.push((*glyph, reference(number)));
    }
    objects.insert(9, Object::Dictionary(dict(&entries)));
    let objects = Objects(objects);
    let font = load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("FontBBox", ints(&bbox)),
            ("CharProcs", reference(9)),
            ("Encoding", differences(codes)),
        ],
    );
    (objects, font)
}

#[test]
fn a_type3_glyph_takes_the_box_its_procedure_declares() {
    let (objects, font) = procs_font(
        &[
            ("a", stream("10 0 0 -3 8 40 d1 q Q")),
            ("b", stream("10 0 d0 q Q")),
            ("c", stream("10 0 0 0 0 0 d1")),
            ("d", Object::Integer(7)),
        ],
        &[(97, "a"), (98, "b"), (99, "c"), (100, "d"), (101, "e")],
        [0, 0, 0, 0],
    );
    let of = |code| {
        let extent = font.extent(&objects, code);
        (extent.ascent, extent.descent)
    };
    assert_eq!(of(97), (40.0 * 0.001, -3.0 * 0.001));
    for code in [98, 99, 100, 101, 300] {
        assert_eq!(of(code), (0.8, -0.2));
    }
}

fn identity_matrix() -> Object {
    ints(&[1, 0, 0, 1, 0, 0])
}

fn unnormalized_font(procs: &[(&str, Object)]) -> (Objects, Font) {
    let mut objects = HashMap::new();
    let mut entries = Vec::new();
    for (index, (glyph, object)) in procs.iter().enumerate() {
        let number = 10 + index as u32;
        objects.insert(number, object.clone());
        entries.push((*glyph, reference(number)));
    }
    objects.insert(9, Object::Dictionary(dict(&entries)));
    let objects = Objects(objects);
    let codes: Vec<(i64, &str)> = procs
        .iter()
        .enumerate()
        .map(|(index, (glyph, _))| (97 + index as i64, *glyph))
        .collect();
    let font = load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("FontMatrix", identity_matrix()),
            ("CharProcs", reference(9)),
            ("Encoding", differences(&codes)),
        ],
    );
    (objects, font)
}

#[test]
fn the_tallest_glyph_box_sets_the_size_of_every_glyph_of_an_unnormalized_font() {
    let (objects, font) = unnormalized_font(&[
        ("a", stream("16 0 0 -14 15 58 d1 q Q")),
        ("b", stream("16 0 0 0 15 30 d1 q Q")),
        ("c", stream("16 0 d0 q Q")),
    ]);
    assert_eq!(font.em(&objects), 72.0);
    assert_eq!(font.extent(&objects, 98).ascent, 30.0);
}

#[test]
fn the_size_of_a_font_does_not_depend_on_which_glyph_is_read_first() {
    let procs = [
        ("a", stream("16 0 0 -14 15 58 d1 q Q")),
        ("b", stream("16 0 0 0 15 30 d1 q Q")),
    ];
    let (objects, first) = unnormalized_font(&procs);
    let (_, second) = unnormalized_font(&procs);
    let _ = first.extent(&objects, 98);
    let _ = second.extent(&objects, 97);
    assert_eq!(first.em(&objects), second.em(&objects));
}

#[test]
fn a_font_without_declared_boxes_takes_the_height_of_its_font_box() {
    let (objects, font) = unnormalized_font(&[("a", stream("16 0 d0 q Q"))]);
    assert_eq!(font.em(&objects), 1.0);
    let objects = Objects(HashMap::from([
        (9, Object::Dictionary(dict(&[("a", reference(10))]))),
        (10, stream("16 0 d0 q Q")),
    ]));
    let font = load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("FontMatrix", identity_matrix()),
            ("FontBBox", ints(&[0, -14, 40, 58])),
            ("CharProcs", reference(9)),
            ("Encoding", differences(&[(97, "a")])),
        ],
    );
    assert_eq!(font.em(&objects), 72.0);
}

#[test]
fn a_type3_font_whose_glyphs_stay_within_two_ems_keeps_the_font_size() {
    let (objects, font) = procs_font(
        &[
            ("a", stream("500 0 0 -300 400 900 d1 q Q")),
            ("b", stream("500 0 0 -300 400 1500 d1 q Q")),
        ],
        &[(97, "a"), (98, "b")],
        [0, 0, 0, 0],
    );
    assert_eq!(font.em(&objects), 1.0);
}

#[test]
fn a_font_that_is_not_type3_keeps_the_font_size() {
    assert_eq!(
        load(&[("Subtype", name("Type1"))]).em(&Objects(HashMap::new())),
        1.0
    );
}

#[test]
fn many_type3_glyphs_naming_one_procedure_read_it_once() {
    let objects = Objects(HashMap::from([
        (
            9,
            Object::Dictionary(dict(&[
                ("a", reference(10)),
                ("b", reference(10)),
                ("c", reference(10)),
            ])),
        ),
        (10, stream("10 0 0 -3 8 40 d1 q Q")),
    ]));
    let font = load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("CharProcs", reference(9)),
            ("Encoding", differences(&[(97, "a"), (98, "b"), (99, "c")])),
        ],
    );
    let (_, first) = crate::work::measure(|| font.extent(&objects, 97));
    let (_, others) = crate::work::measure(|| {
        font.extent(&objects, 98);
        font.extent(&objects, 99);
        font.em(&objects);
    });
    assert!(first > 0);
    assert_eq!(others, 1);
}

#[test]
fn a_type3_glyph_box_is_read_once() {
    let (objects, font) = procs_font(
        &[("a", stream("10 0 0 -3 8 40 d1 q Q"))],
        &[(97, "a")],
        [0, 0, 0, 0],
    );
    let (_, first) = crate::work::measure(|| font.extent(&objects, 97));
    let (_, again) = crate::work::measure(|| font.extent(&objects, 97));
    assert!(first > 0);
    assert_eq!(again, 0);
}

struct Starved {
    objects: Objects,
    spent: std::cell::Cell<bool>,
}

impl Resolve for Starved {
    fn resolve(&self, object: &Object) -> Result<Object> {
        self.objects.resolve(object)
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        self.objects.decode(stream)
    }

    fn decode_prefix(&self, stream: &Stream, limit: usize) -> Result<Vec<u8>> {
        if self.spent.get() {
            Err(crate::error::Error::limit("the page decodes too much"))
        } else {
            self.objects.decode_prefix(stream, limit)
        }
    }
}

#[test]
fn a_box_that_could_not_be_read_for_want_of_budget_is_read_by_a_later_page() {
    let (objects, font) = procs_font(
        &[("a", stream("10 0 0 -3 8 40 d1 q Q"))],
        &[(97, "a")],
        [0, 0, 0, 0],
    );
    let starved = Starved {
        objects,
        spent: std::cell::Cell::new(true),
    };
    assert_eq!(font.extent(&starved, 97).ascent, 0.8);
    starved.spent.set(false);
    assert_eq!(font.extent(&starved, 97).ascent, 40.0 * 0.001);
}

#[test]
fn a_procedure_whose_first_operator_lies_beyond_its_head_declares_no_box() {
    let padded = format!("{}10 0 0 -3 8 40 d1", " ".repeat(FIRST_OPERATOR_BYTES));
    let (objects, font) = procs_font(&[("a", stream(&padded))], &[(97, "a")], [0, 0, 0, 0]);
    assert_eq!(font.extent(&objects, 97).ascent, 0.8);
}

#[test]
fn a_procedure_cut_inside_a_number_declares_no_wrong_box() {
    let head = format!("10 0 0 -3 8 40 d1 {}", "9".repeat(FIRST_OPERATOR_BYTES));
    let (objects, font) = procs_font(&[("a", stream(&head))], &[(97, "a")], [0, 0, 0, 0]);
    assert_eq!(font.extent(&objects, 97).ascent, 40.0 * 0.001);
}

#[test]
fn a_symbol_font_mapped_into_the_private_use_area_reads_as_its_symbol() {
    let cmap = "1 begincodespacerange <00> <FF> endcodespacerange
        2 beginbfchar <B7> <F0B7> <61> <F061> endbfchar";
    let entries = [
        ("Encoding", name("WinAnsiEncoding")),
        ("ToUnicode", stream(cmap)),
    ];
    let symbol = named("DAAAAA+OpenSymbol", &entries);
    assert_eq!(texts(&symbol, b"\xb7a"), ["\u{2022}", "\u{3B1}"]);
    let other = named("Wingdings", &entries);
    assert_eq!(texts(&other, b"\xb7a"), ["\u{F0B7}", "\u{F061}"]);
}

fn with_type1_program(base_font: &str, program: &str) -> Font {
    let mut objects = HashMap::new();
    objects.insert(7, Object::Dictionary(dict(&[("FontFile", reference(8))])));
    objects.insert(8, stream(program));
    let entries = [
        ("Subtype", name("Type1")),
        ("BaseFont", name(base_font)),
        ("FontDescriptor", reference(7)),
    ];
    load_with(&Objects(objects), &entries)
}

#[test]
fn a_font_whose_program_names_a_bold_weight_is_bold() {
    let program = "%!PS-AdobeFont-1.0: CMBX10\n/FontInfo 7 dict dup begin\n/Weight (Bold) readonly def\nend readonly def\ncurrentfile eexec";
    assert!(with_type1_program("ABCDEF+CMBX10", program).style.bold);
    let regular = program.replace("(Bold)", "(Medium)");
    assert!(!with_type1_program("ABCDEF+CMR10", &regular).style.bold);
}

fn truetype_with_weight_class(class: u16, descriptor_weight: Option<i64>) -> Font {
    use crate::font::test_fonts::cmap;
    use crate::font::test_fonts::format4;
    use crate::font::test_fonts::sfnt;
    let [high, low] = class.to_be_bytes();
    let os2 = vec![0, 4, 0, 0, high, low, 0, 5];
    let cmap_table = cmap(&[(3, 1, format4(&[(0x41, 0x41, 1)]))]);
    let program = sfnt(0x0001_0000, &[(b"cmap", cmap_table), (b"OS/2", os2)]);
    let mut descriptor = vec![("FontFile2", reference(8))];
    if let Some(weight) = descriptor_weight {
        descriptor.push(("FontWeight", Object::Integer(weight)));
    }
    let mut objects = HashMap::new();
    objects.insert(7, Object::Dictionary(dict(&descriptor)));
    objects.insert(8, raw_stream(program));
    let entries = [
        ("Subtype", name("TrueType")),
        ("BaseFont", name("ABCDEF+Subset")),
        ("FontDescriptor", reference(7)),
    ];
    load_with(&Objects(objects), &entries)
}

#[test]
fn a_bold_os2_weight_class_makes_a_font_bold_when_the_descriptor_states_no_weight() {
    assert!(truetype_with_weight_class(700, None).style.bold);
    assert!(!truetype_with_weight_class(400, None).style.bold);
}

#[test]
fn a_descriptor_font_weight_wins_over_the_os2_weight_class() {
    assert!(!truetype_with_weight_class(700, Some(400)).style.bold);
    assert!(truetype_with_weight_class(400, Some(700)).style.bold);
}

fn alternates_font(raised: &str, width: i64) -> Font {
    let colon = "590 0 160 -1066 430 13 d1 295 13 m 430 -122 l 160 -122 l h \
                 295 -796 m 430 -931 l 160 -931 l h f";
    let objects = Objects(HashMap::from([
        (
            9,
            Object::Dictionary(dict(&[("colon", reference(10)), ("alt", reference(11))])),
        ),
        (10, stream(colon)),
        (11, stream(raised)),
    ]));
    load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("FontBBox", ints(&[0, 0, 0, 0])),
            ("CharProcs", reference(9)),
            ("Encoding", differences(&[(97, "colon"), (98, "alt")])),
            ("FirstChar", Object::Integer(97)),
            ("Widths", ints(&[590, width])),
            (
                "ToUnicode",
                stream("2 beginbfchar <61> <003A> <62> <E092> endbfchar"),
            ),
        ],
    )
}

#[test]
fn a_private_use_glyph_drawn_like_another_glyph_reads_as_that_glyph() {
    let raised = "590 0 160 -1284 430 -205 d1 295 -205 m 430 -340 l 160 -340 l h \
                  295 -1014 m 430 -1149 l 160 -1149 l h f";
    assert_eq!(texts(&alternates_font(raised, 590), b"ab"), vec![":", ":"]);
    assert_eq!(
        texts(&alternates_font(raised, 600), b"ab"),
        vec![":", "\u{E092}"]
    );
    let other = "590 0 160 -1284 430 -205 d1 295 -205 m 430 -340 l 150 -340 l h \
                 295 -1014 m 430 -1149 l 160 -1149 l h f";
    assert_eq!(
        texts(&alternates_font(other, 590), b"ab"),
        vec![":", "\u{E092}"]
    );
}

#[test]
fn a_private_use_glyph_drawn_with_rectangles_like_another_glyph_reads_as_that_glyph() {
    let colon = "590 0 160 -1066 430 13 d1 160 -257 270 270 re 160 -1066 270 270 re f";
    let raised = "590 0 160 -1284 430 -205 d1 160 -475 270 270 re 160 -1284 270 270 re f";
    let objects = Objects(HashMap::from([
        (
            9,
            Object::Dictionary(dict(&[("colon", reference(10)), ("alt", reference(11))])),
        ),
        (10, stream(colon)),
        (11, stream(raised)),
    ]));
    let font = load_with(
        &objects,
        &[
            ("Subtype", name("Type3")),
            ("FontBBox", ints(&[0, 0, 0, 0])),
            ("CharProcs", reference(9)),
            ("Encoding", differences(&[(97, "colon"), (98, "alt")])),
            ("FirstChar", Object::Integer(97)),
            ("Widths", ints(&[590, 590])),
            (
                "ToUnicode",
                stream("2 beginbfchar <61> <003A> <62> <E092> endbfchar"),
            ),
        ],
    );
    assert_eq!(texts(&font, b"ab"), vec![":", ":"]);
}

#[test]
fn a_private_use_glyph_drawn_like_another_glyph_moved_clear_of_it_keeps_its_text() {
    let lifted = "590 0 160 -2600 430 -1300 d1 295 -1300 m 430 -1435 l 160 -1435 l h \
                  295 -2109 m 430 -2244 l 160 -2244 l h f";
    assert_eq!(
        texts(&alternates_font(lifted, 590), b"ab"),
        vec![":", "\u{E092}"]
    );
    let beside = "590 0 600 -1066 870 13 d1 735 13 m 870 -122 l 600 -122 l h \
                  735 -796 m 870 -931 l 600 -931 l h f";
    assert_eq!(
        texts(&alternates_font(beside, 590), b"ab"),
        vec![":", "\u{E092}"]
    );
}
