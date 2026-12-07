use super::*;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;
use crate::text::Direction;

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

fn reference(number: u32) -> Object {
    Object::Reference(ObjRef {
        number,
        generation: 0,
    })
}

fn form(content: &str, entries: &[(&str, Object)]) -> Object {
    let mut form_dict = dict(entries);
    form_dict.insert(Name(b"Subtype".to_vec()), name("Form"));
    Object::Stream(Stream {
        dict: form_dict,
        raw: Arc::from(content.as_bytes()),
    })
}

fn font_dict() -> Object {
    Object::Dictionary(dict(&[
        ("Subtype", name("Type1")),
        ("BaseFont", name("Helvetica")),
        ("Encoding", name("WinAnsiEncoding")),
    ]))
}

fn resources(xobjects: &[(&str, Object)]) -> Dictionary {
    dict(&[
        ("Font", Object::Dictionary(dict(&[("F1", font_dict())]))),
        ("XObject", Object::Dictionary(dict(xobjects))),
    ])
}

fn page(width: f64, height: f64) -> PageGeometry {
    PageGeometry {
        crop_box: [0.0, 0.0, width, height],
        rotate: 0,
    }
}

fn run_with(
    objects: HashMap<u32, Object>,
    content: &str,
    resources: &Dictionary,
    geometry: &PageGeometry,
) -> Vec<TextChar> {
    extract_chars(
        &Objects(objects),
        &[std::sync::Arc::from(content.as_bytes().to_vec())],
        resources,
        geometry,
    )
    .unwrap()
}

fn run(content: &str) -> Vec<TextChar> {
    run_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

fn text_of(chars: &[TextChar]) -> String {
    chars.iter().map(|c| c.text.as_str()).collect()
}

#[test]
fn places_glyphs_with_td_and_font_extents() {
    let chars = run("BT /F1 10 Tf 20 30 Td (AB) Tj ET");
    assert_eq!(text_of(&chars), "AB");
    let first = &chars[0];
    assert!(close(first.x0, 20.0) && close(first.x1, 25.0));
    assert!(close(first.y0, 28.0) && close(first.y1, 38.0));
    assert!(close(first.origin_y, 30.0));
    assert!(close(first.size, 10.0));
    assert_eq!(first.direction, Direction::Rightward);
    assert!(close(chars[1].x0, 25.0));
}

#[test]
fn tj_numbers_kern_the_text() {
    let chars = run("BT /F1 10 Tf 0 0 Td [(A) -1000 (B) 500 (C)] TJ ET");
    assert!(close(chars[0].x0, 0.0));
    assert!(close(chars[1].x0, 5.0 + 10.0));
    assert!(close(chars[2].x0, 15.0 + 5.0 - 5.0));
}

#[test]
fn char_word_spacing_and_horizontal_scale() {
    let chars = run("BT /F1 10 Tf 2 Tc 3 Tw (A A) Tj ET");
    assert!(close(chars[1].x0, 5.0 + 2.0));
    assert!(close(chars[2].x0, 7.0 + 5.0 + 2.0 + 3.0));
    let scaled = run("BT /F1 10 Tf 50 Tz 2 Tc (AB) Tj ET");
    assert!(close(scaled[0].x1 - scaled[0].x0, 2.5));
    assert!(close(scaled[1].x0, (5.0 + 2.0) * 0.5));
}

#[test]
fn cm_scales_and_translates() {
    let chars = run("q 2 0 0 3 10 20 cm BT /F1 10 Tf (A) Tj ET Q BT /F1 10 Tf (B) Tj ET");
    let scaled = &chars[0];
    assert!(close(scaled.x0, 10.0) && close(scaled.x1, 20.0));
    assert!(close(scaled.y0, 20.0 - 6.0) && close(scaled.y1, 20.0 + 24.0));
    assert!(close(scaled.size, 30.0));
    assert!(close(chars[1].x0, 0.0));
}

#[test]
fn tm_and_leading_operators() {
    let chars = run("BT /F1 10 Tf 1 0 0 1 50 60 Tm (A) Tj 12 TL T* (B) Tj 5 5 TD (C) Tj (D) ' ET");
    assert!(close(chars[0].origin_y, 60.0));
    assert!(close(chars[1].origin_y, 48.0) && close(chars[1].x0, 50.0));
    assert!(close(chars[2].x0, 55.0) && close(chars[2].origin_y, 53.0));
    assert!(close(chars[3].origin_y, 58.0));
}

#[test]
fn double_quote_sets_spacing_and_shows() {
    let chars = run("BT /F1 10 Tf 10 TL 1 2 (A B) \" ET");
    assert_eq!(text_of(&chars), "A B");
    assert!(close(chars[0].origin_y, -10.0));
    assert!(close(chars[2].x0, 15.0));
}

#[test]
fn rise_lifts_the_glyph() {
    let chars = run("BT /F1 10 Tf 4 Ts (A) Tj ET");
    assert!(close(chars[0].origin_y, 4.0));
    assert!(close(chars[0].y0, 2.0) && close(chars[0].y1, 12.0));
}

#[test]
fn tm_scale_sets_the_effective_size_and_a_quarter_turn_sets_the_direction() {
    let chars = run("BT /F1 10 Tf 2 0 0 2 0 0 Tm (A) Tj 0 1 -1 0 0 0 Tm (B) Tj ET");
    assert!(close(chars[0].size, 20.0));
    assert_eq!(chars[0].direction, Direction::Rightward);
    assert_eq!(chars[1].direction, Direction::Upward);
}

#[test]
fn form_xobject_applies_matrix_and_own_resources() {
    let matrix = Object::Array(vec![
        Object::Integer(2),
        Object::Integer(0),
        Object::Integer(0),
        Object::Integer(2),
        Object::Integer(5),
        Object::Integer(5),
    ]);
    let mut objects = HashMap::new();
    objects.insert(
        7,
        form(
            "BT /F1 10 Tf (A) Tj ET",
            &[
                ("Matrix", matrix),
                ("Resources", Object::Dictionary(resources(&[]))),
            ],
        ),
    );
    let chars = run_with(
        objects,
        "q 1 0 0 1 10 0 cm /X Do Q BT /F1 10 Tf (B) Tj ET",
        &resources(&[("X", reference(7))]),
        &page(200.0, 100.0),
    );
    assert_eq!(text_of(&chars), "AB");
    assert!(close(chars[0].x0, 15.0) && close(chars[0].x1, 25.0));
    assert!(close(chars[1].x0, 0.0));
}

#[test]
fn a_self_referencing_form_terminates() {
    let mut objects = HashMap::new();
    objects.insert(
        9,
        form(
            "BT /F1 10 Tf (A) Tj ET /X Do",
            &[(
                "Resources",
                Object::Dictionary(resources(&[("X", reference(9))])),
            )],
        ),
    );
    let chars = run_with(
        objects,
        "/X Do",
        &resources(&[("X", reference(9))]),
        &page(200.0, 100.0),
    );
    assert_eq!(text_of(&chars), "A");
}

#[test]
fn rotate_90_turns_the_page_clockwise() {
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 100.0],
        rotate: 90,
    };
    let chars = run_with(
        HashMap::new(),
        "BT /F1 10 Tf 20 30 Td (A) Tj ET",
        &resources(&[]),
        &geometry,
    );
    let glyph = &chars[0];
    assert!(close(glyph.x0, 28.0) && close(glyph.x1, 38.0));
    assert!(close(glyph.y0, 200.0 - 25.0) && close(glyph.y1, 200.0 - 20.0));
    assert_eq!(glyph.direction, Direction::Downward);
    let flipped = PageGeometry {
        rotate: -180,
        ..geometry
    };
    let chars = run_with(
        HashMap::new(),
        "BT /F1 10 Tf 20 30 Td (A) Tj ET",
        &resources(&[]),
        &flipped,
    );
    assert!(close(chars[0].origin_y, 70.0));
    assert_eq!(chars[0].direction, Direction::Leftward);
}

#[test]
fn crop_box_origin_is_subtracted() {
    let geometry = PageGeometry {
        crop_box: [100.0, 50.0, 300.0, 150.0],
        rotate: 0,
    };
    let chars = run_with(
        HashMap::new(),
        "BT /F1 10 Tf 120 60 Td (A) Tj ET",
        &resources(&[]),
        &geometry,
    );
    assert!(close(chars[0].x0, 20.0));
    assert!(close(chars[0].origin_y, 10.0));
}

#[test]
fn malformed_input_is_skipped() {
    let chars = run("Q Q BT /Nope 10 Tf (A) Tj (B Tj 1 2 Td /F1 x Tf [ (C) ] TJ 1 0 0 cm ET");
    assert!(chars.is_empty());
    let chars = run("BT /F1 10 Tf (A) Tj 1 Tm (B) Tj ET");
    assert_eq!(text_of(&chars), "AB");
}

#[test]
fn many_unclosed_saves_stay_bounded() {
    let content = "q ".repeat(500) + "BT /F1 10 Tf (A) Tj ET";
    assert_eq!(text_of(&run(&content)), "A");
}

#[test]
fn content_streams_are_joined_with_whitespace() {
    let chars = extract_chars(
        &Objects(HashMap::new()),
        &[
            std::sync::Arc::from(b"BT /F1 10 Tf (A) T".to_vec()),
            std::sync::Arc::from(b"j ET".to_vec()),
        ],
        &resources(&[]),
        &page(10.0, 10.0),
    )
    .unwrap();
    assert!(chars.is_empty());
    let chars = extract_chars(
        &Objects(HashMap::new()),
        &[
            std::sync::Arc::from(b"BT /F1 10 Tf (A)".to_vec()),
            std::sync::Arc::from(b"Tj ET".to_vec()),
        ],
        &resources(&[]),
        &page(10.0, 10.0),
    )
    .unwrap();
    assert_eq!(text_of(&chars), "A");
}
