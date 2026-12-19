use super::*;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;
use crate::text::Direction;
use crate::text::Dot;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::text::Orientation;
use crate::text::Pic;
use crate::text::Ruling;
use crate::text::Shading;
use crate::text::ink::Ink;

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
        ("BaseFont", name("Plain")),
        ("Encoding", name("WinAnsiEncoding")),
    ]))
}

fn measured_font_dict() -> Object {
    let Object::Dictionary(mut font) = font_dict() else {
        unreachable!()
    };
    font.insert(Name(b"FirstChar".to_vec()), Object::Integer(0));
    font.insert(
        Name(b"Widths".to_vec()),
        Object::Array(vec![Object::Integer(500); 256]),
    );
    Object::Dictionary(font)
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

fn page_with(
    objects: HashMap<u32, Object>,
    content: &str,
    resources: &Dictionary,
    geometry: &PageGeometry,
) -> PageContent {
    extract_page(
        &Objects(objects),
        &[std::sync::Arc::from(content.as_bytes().to_vec())],
        resources,
        geometry,
        &PageMarks::untagged(&OptionalContent::default()),
        None,
        Vec::new(),
    )
    .unwrap()
}

fn run_with(
    objects: HashMap<u32, Object>,
    content: &str,
    resources: &Dictionary,
    geometry: &PageGeometry,
) -> Vec<TextChar> {
    page_with(objects, content, resources, geometry).chars
}

fn rulings_of(content: &str) -> Vec<Ruling> {
    page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
    .rulings
}

fn shading_of(content: &str) -> Shading {
    page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
    .shading
}

fn drawings_of(content: &str) -> Vec<(DrawingKind, [f64; 4])> {
    page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
    .drawings
    .iter()
    .map(|drawing| {
        (
            drawing.kind,
            [drawing.x0, drawing.y0, drawing.x1, drawing.y1],
        )
    })
    .collect()
}

fn dots_of(content: &str) -> Vec<Dot> {
    page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
    .dots
}

const CIRCLE: &str =
    "14 20 m 14 22 12 24 10 24 c 8 24 6 22 6 20 c 6 18 8 16 10 16 c 12 16 14 18 14 20 c h";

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
    chars.iter().map(|c| &*c.text).collect()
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
fn a_slanted_glyph_spans_its_advance_along_the_baseline() {
    let chars = run("BT /F1 10 Tf 1 0 0.35 1 20 30 Tm (AB) Tj ET");
    assert!(close(chars[0].x0, 20.0) && close(chars[0].x1, 25.0));
    assert!(close(chars[1].x0, 25.0) && close(chars[1].x1, 30.0));
    assert!(close(chars[0].y0, 28.0) && close(chars[0].y1, 38.0));
}

#[test]
fn a_slanted_glyph_turned_a_quarter_spans_its_advance_along_the_baseline() {
    let chars = run("BT /F1 10 Tf 0 1 -1 0.35 20 30 Tm (AB) Tj ET");
    assert_eq!(chars[0].direction, Direction::Upward);
    assert!(close(chars[0].y0, 30.0) && close(chars[0].y1, 35.0));
    assert!(close(chars[1].y0, 35.0) && close(chars[1].y1, 40.0));
    assert!(close(chars[0].x0, 12.0) && close(chars[0].x1, 22.0));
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
fn a_negative_font_size_turns_the_glyphs_upside_down_and_runs_them_leftward() {
    let chars = run("BT /F1 -10 Tf 100 50 Td (AB) Tj 4 Ts (C) Tj ET");
    assert_eq!(text_of(&chars), "ABC");
    assert!(
        chars
            .iter()
            .all(|char| char.direction == Direction::Leftward)
    );
    assert!(chars.iter().all(|char| close(char.size, 10.0)));
    assert!(close(chars[0].x0, 95.0) && close(chars[0].x1, 100.0));
    assert!(close(chars[1].x0, 90.0) && close(chars[1].x1, 95.0));
    assert!(close(chars[0].y0, 42.0) && close(chars[0].y1, 52.0));
    assert!(close(chars[2].origin_y, 54.0) && close(chars[2].x1, 90.0));
    assert!(close(chars[2].y0, 46.0) && close(chars[2].y1, 56.0));
}

#[test]
fn a_negative_horizontal_scale_mirrors_the_glyphs_and_runs_them_leftward() {
    let chars = run("BT /F1 10 Tf -100 Tz 100 50 Td (AB) Tj ET");
    let mirrored = run("BT /F1 10 Tf -1 0 0 1 100 50 Tm (AB) Tj ET");
    assert_eq!(text_of(&chars), "AB");
    assert!(
        chars
            .iter()
            .all(|char| char.direction == Direction::Leftward)
    );
    for (char, same) in chars.iter().zip(&mirrored) {
        assert_eq!(char.direction, same.direction);
        assert!(close(char.x0, same.x0) && close(char.x1, same.x1));
        assert!(close(char.y0, same.y0) && close(char.y1, same.y1));
        assert!(close(char.origin_x, same.origin_x) && close(char.size, same.size));
    }
    assert!(close(chars[0].x0, 95.0) && close(chars[1].x1, 95.0));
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
    let content = "q ".repeat(4_100) + "BT /F1 10 Tf (A) Tj ET";
    assert_eq!(text_of(&run(&content)), "A");
}

#[test]
fn content_streams_are_joined_with_whitespace() {
    let chars = extract_page(
        &Objects(HashMap::new()),
        &[
            std::sync::Arc::from(b"BT /F1 10 Tf (A) T".to_vec()),
            std::sync::Arc::from(b"j ET".to_vec()),
        ],
        &resources(&[]),
        &page(10.0, 10.0),
        &PageMarks::untagged(&OptionalContent::default()),
        None,
        Vec::new(),
    )
    .unwrap()
    .chars;
    assert!(chars.is_empty());
    let chars = extract_page(
        &Objects(HashMap::new()),
        &[
            std::sync::Arc::from(b"BT /F1 10 Tf (A)".to_vec()),
            std::sync::Arc::from(b"Tj ET".to_vec()),
        ],
        &resources(&[]),
        &page(10.0, 10.0),
        &PageMarks::untagged(&OptionalContent::default()),
        None,
        Vec::new(),
    )
    .unwrap()
    .chars;
    assert_eq!(text_of(&chars), "A");
}

fn horizontal(at: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Horizontal,
        at,
        from,
        to,
        width: 1.0,
    }
}

fn vertical(at: f64, from: f64, to: f64) -> Ruling {
    Ruling {
        orientation: Orientation::Vertical,
        at,
        from,
        to,
        width: 1.0,
    }
}

#[test]
fn a_thin_filled_rectangle_is_one_ruling_along_its_long_axis() {
    assert_eq!(
        rulings_of("10 50 100 1 re f"),
        vec![horizontal(50.5, 10.0, 110.0)]
    );
    assert_eq!(
        rulings_of("10 20 2 60 re f"),
        vec![Ruling {
            width: 2.0,
            ..vertical(11.0, 20.0, 80.0)
        }]
    );
}

#[test]
fn a_stroke_is_as_wide_on_the_page_as_its_line_width_across_each_axis() {
    let widths: Vec<(Orientation, f64)> =
        rulings_of("2 0 0 3 0 0 cm 4 w 5 10 m 40 10 l S 5 5 m 5 30 l S 0 w 5 20 m 40 20 l S")
            .iter()
            .map(|ruling| (ruling.orientation, ruling.width))
            .collect();

    assert_eq!(
        widths,
        vec![
            (Orientation::Horizontal, 12.0),
            (Orientation::Vertical, 8.0),
            (Orientation::Horizontal, 0.0),
        ]
    );
}

#[test]
fn a_graphics_state_sets_the_line_width_until_the_state_is_restored() {
    let mut resources = resources(&[]);
    resources.insert(
        Name(b"ExtGState".to_vec()),
        Object::Dictionary(dict(&[(
            "Wide",
            Object::Dictionary(dict(&[("LW", Object::Real(6.0))])),
        )])),
    );
    let content = "q /Wide gs 10 50 m 90 50 l S Q 10 60 m 90 60 l S /Missing gs 10 70 m 90 70 l S";

    let widths: Vec<f64> = page_with(HashMap::new(), content, &resources, &page(200.0, 100.0))
        .rulings
        .iter()
        .map(|ruling| ruling.width)
        .collect();

    assert_eq!(widths, vec![6.0, 1.0, 1.0]);
}

#[test]
fn a_thin_filled_polygon_with_bevelled_ends_is_one_ruling() {
    assert_eq!(
        rulings_of("10 50 m 110 50 l 109 51 l 11 51 l h f"),
        vec![horizontal(50.5, 10.0, 110.0)]
    );
    assert_eq!(
        rulings_of("10 20 m 10 80 l 11 79 l 11 21 l f"),
        vec![vertical(10.5, 20.0, 80.0)]
    );
}

#[test]
fn a_filled_polygon_that_is_not_thin_is_not_a_ruling() {
    assert!(rulings_of("10 10 m 60 10 l 60 30 l 10 30 l h f").is_empty());
}

#[test]
fn a_filled_frame_drawn_as_one_outline_with_a_hole_gives_its_edges() {
    let rulings = rulings_of(
        "10 10 m 110 10 l 110 60 l 10 60 l 10.7 59.3 l 109.3 59.3 l 109.3 10.7 l 10.7 10.7 l 10.7 59.3 l h f",
    );
    assert!(
        rulings
            .iter()
            .any(|r| r.orientation == Orientation::Horizontal && r.at < 11.0)
    );
    assert!(
        rulings
            .iter()
            .any(|r| r.orientation == Orientation::Horizontal && r.at > 59.0)
    );
    assert!(
        rulings
            .iter()
            .any(|r| r.orientation == Orientation::Vertical && r.at < 11.0)
    );
    assert!(
        rulings
            .iter()
            .any(|r| r.orientation == Orientation::Vertical && r.at > 109.0)
    );
}

#[test]
fn a_small_filled_outline_with_many_sides_gives_no_ruling() {
    assert!(
        rulings_of("0 0 m 6 0 l 6 2 l 4 2 l 4 6 l 6 6 l 6 8 l 0 8 l 0 6 l 2 6 l 2 2 l 0 2 l h f")
            .is_empty()
    );
}

#[test]
fn a_filled_rectangle_that_is_not_thin_is_not_a_ruling() {
    assert!(rulings_of("10 10 50 20 re f").is_empty());
    assert!(rulings_of("10 10 50 4 re f").is_empty());
}

#[test]
fn shaded_cells_that_tile_a_region_are_read_as_the_edges_of_a_grid() {
    let cells = "0.9 g 10 10 40 20 re f 0.8 g 50 10 40 20 re f 0.8 g 10 30 40 20 re f 0.9 g 50 30 40 20 re f";
    let shading = shading_of(cells);
    assert_eq!(shading.grids.len(), 16);
    assert!(shading.bands.is_empty());
    assert!(rulings_of(cells).is_empty());
}

#[test]
fn white_rectangles_and_strokes_are_not_shading() {
    let white = "1 g 10 10 40 20 re f 50 10 40 20 re f 10 30 40 20 re f 50 30 40 20 re f";
    assert!(shading_of(white).grids.is_empty());
    let stroked = "10 10 40 20 re S 50 10 40 20 re S 10 30 40 20 re S 50 30 40 20 re S";
    assert!(shading_of(stroked).grids.is_empty());
}

#[test]
fn shading_outside_the_page_is_dropped() {
    let rows = "0.9 g 500 10 40 20 re f 500 40 40 20 re f 500 70 40 20 re f";
    assert!(shading_of(rows).bands.is_empty());
    let inside = "0.9 g 10 10 40 20 re f 10 40 40 20 re f 10 70 40 20 re f";
    assert_eq!(shading_of(inside).bands.len(), 6);
}

#[test]
fn a_stroked_rectangle_is_four_rulings() {
    let rulings = rulings_of("10 10 50 20 re S");
    assert_eq!(rulings.len(), 4);
    assert!(rulings.contains(&horizontal(10.0, 10.0, 60.0)));
    assert!(rulings.contains(&horizontal(30.0, 10.0, 60.0)));
    assert!(rulings.contains(&vertical(10.0, 10.0, 30.0)));
    assert!(rulings.contains(&vertical(60.0, 10.0, 30.0)));
}

#[test]
fn stroked_straight_segments_are_rulings_and_short_or_slanted_ones_are_not() {
    assert_eq!(
        rulings_of("10 20 m 90 20 l 90 60 l S"),
        vec![horizontal(20.0, 10.0, 90.0), vertical(90.0, 20.0, 60.0)]
    );
    assert!(rulings_of("10 20 m 11 20 l S").is_empty());
    assert!(rulings_of("10 20 m 90 60 l S").is_empty());
    assert_eq!(
        rulings_of("10 20 m 90 20.8 l S"),
        vec![horizontal(20.4, 10.0, 90.0)]
    );
}

#[test]
fn a_closed_path_strokes_its_closing_segment() {
    let rulings = rulings_of("10 10 m 50 10 l 50 40 l 10 40 l s");
    assert_eq!(rulings.len(), 4);
}

#[test]
fn a_subpath_with_a_curve_draws_no_ruling_but_other_subpaths_do() {
    assert!(rulings_of("10 20 m 90 20 l 95 30 100 40 110 50 c S").is_empty());
    assert!(rulings_of("10 20 m 20 30 25 40 v 90 40 l S").is_empty());
    assert_eq!(
        rulings_of("10 20 m 30 20 l 40 30 50 40 60 50 c S 10 70 m 90 70 l S"),
        vec![horizontal(70.0, 10.0, 90.0)]
    );
}

#[test]
fn a_path_that_is_not_painted_draws_nothing() {
    assert!(rulings_of("10 10 50 20 re n").is_empty());
    assert!(rulings_of("10 10 100 1 re W n").is_empty());
    assert!(rulings_of("10 10 100 1 re").is_empty());
    assert!(rulings_of("10 20 m 90 20 l n S").is_empty());
}

#[test]
fn a_clip_before_a_paint_does_not_stop_the_paint() {
    assert_eq!(
        rulings_of("10 50 100 1 re W f"),
        vec![horizontal(50.5, 10.0, 110.0)]
    );
}

#[test]
fn every_painting_operator_paints() {
    for paint in ["S", "s", "f", "F", "f*", "B", "B*", "b", "b*"] {
        let content = format!("10 50 100 1 re {paint}");
        assert!(!rulings_of(&content).is_empty(), "{paint}");
    }
}

#[test]
fn rulings_are_placed_by_the_current_transformation_matrix() {
    assert_eq!(
        rulings_of("q 1 0 0 1 30 5 cm 10 20 m 60 20 l S Q 10 20 m 60 20 l S"),
        vec![horizontal(25.0, 40.0, 90.0), horizontal(20.0, 10.0, 60.0)]
    );
    assert_eq!(
        rulings_of("0 1 -1 0 100 0 cm 10 20 m 60 20 l S"),
        vec![vertical(80.0, 10.0, 60.0)]
    );
}

#[test]
fn a_rotated_page_places_rulings_as_displayed() {
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 100.0],
        rotate: 90,
    };
    let content = page_with(
        HashMap::new(),
        "10 20 m 60 20 l S",
        &resources(&[]),
        &geometry,
    );
    assert_eq!(content.rulings, vec![vertical(20.0, 140.0, 190.0)]);
}

#[test]
fn a_form_draws_rulings_through_the_same_interpreter() {
    let mut objects = HashMap::new();
    objects.insert(7, form("0 0 m 50 0 l S", &[]));
    let resources = resources(&[("Fm1", reference(7))]);
    let content = page_with(
        objects,
        "q 1 0 0 1 20 30 cm /Fm1 Do Q",
        &resources,
        &page(200.0, 100.0),
    );
    assert_eq!(content.rulings, vec![horizontal(30.0, 20.0, 70.0)]);
}

#[test]
fn a_page_with_too_many_segments_has_no_rulings_but_keeps_its_text() {
    let mut content = String::from("BT /F1 10 Tf 20 30 Td (Hello) Tj ET\n");
    for index in 0..4_001 {
        content.push_str(&format!("{index} 5 20 1 re f\n"));
    }
    let page = page_with(
        HashMap::new(),
        &content,
        &resources(&[]),
        &page(200.0, 100.0),
    );
    assert!(page.rulings.is_empty());
    assert_eq!(text_of(&page.chars), "Hello");
}

#[test]
fn a_page_at_the_segment_cap_keeps_its_rulings() {
    let mut content = String::new();
    for index in 0..4_000 {
        content.push_str(&format!("{index} 5 20 1 re f\n"));
    }
    let wide = page_with(
        HashMap::new(),
        &content,
        &resources(&[]),
        &page(4_000.0, 100.0),
    );
    assert_eq!(wide.rulings.len(), 4_000);
}

#[test]
fn a_single_path_with_too_many_segments_has_no_rulings() {
    let mut content = String::from("0 0 m ");
    for index in 0..9_000 {
        content.push_str(&format!("{} 0 l ", 3 * index));
    }
    content.push('S');
    assert!(rulings_of(&content).is_empty());
}

struct Shared {
    objects: Objects,
    fonts: crate::font::cache::FontCache,
}

impl Resolve for Shared {
    fn resolve(&self, object: &Object) -> Result<Object> {
        self.objects.resolve(object)
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        self.objects.decode(stream)
    }

    fn font_cache(&self) -> Option<&crate::font::cache::FontCache> {
        Some(&self.fonts)
    }
}

fn shared_pages(entry: Object, pages: usize) -> (Shared, Vec<String>) {
    let shared = Shared {
        objects: Objects(HashMap::from([(7, font_dict())])),
        fonts: crate::font::cache::FontCache::default(),
    };
    let resources = dict(&[("Font", Object::Dictionary(dict(&[("F1", entry)])))]);
    let texts = (0..pages)
        .map(|_| {
            let content: Arc<[u8]> = Arc::from(&b"BT /F1 10 Tf (AB) Tj ET"[..]);
            let found = extract_page(
                &shared,
                &[content],
                &resources,
                &page(100.0, 100.0),
                &PageMarks::untagged(&OptionalContent::default()),
                None,
                Vec::new(),
            );
            text_of(&found.unwrap().chars)
        })
        .collect();
    (shared, texts)
}

#[test]
fn pages_sharing_an_indirect_font_load_it_once() {
    let (shared, texts) = shared_pages(reference(7), 50);
    assert_eq!(shared.fonts.loads(), 1);
    assert!(texts.iter().all(|text| text == "AB"));
}

#[test]
fn a_direct_font_dictionary_loads_on_each_page() {
    let (shared, _) = shared_pages(font_dict(), 3);
    assert_eq!(shared.fonts.loads(), 0);
}

fn raw_stream(content: &str) -> Object {
    Object::Stream(Stream {
        dict: Dictionary::new(),
        raw: Arc::from(content.as_bytes()),
    })
}

fn direct_font_over_shared_streams() -> Object {
    Object::Dictionary(dict(&[
        ("Subtype", name("Type1")),
        ("BaseFont", name("Embedded")),
        ("FontDescriptor", reference(8)),
        ("ToUnicode", reference(10)),
    ]))
}

#[test]
fn direct_fonts_sharing_streams_read_each_stream_once() {
    let program =
        "%!PS-AdobeFont-1.0\n/Encoding 256 array\ndup 65 /A put\ndup 66 /B put\nreadonly def\n";
    let to_unicode = "1 begincodespacerange <00> <FF> endcodespacerange\n\
        1 beginbfchar <41> <0058> endbfchar";
    let shared = Shared {
        objects: Objects(HashMap::from([
            (8, Object::Dictionary(dict(&[("FontFile", reference(9))]))),
            (9, raw_stream(program)),
            (10, raw_stream(to_unicode)),
        ])),
        fonts: crate::font::cache::FontCache::default(),
    };
    let resources = dict(&[(
        "Font",
        Object::Dictionary(dict(&[("F1", direct_font_over_shared_streams())])),
    )]);
    for _ in 0..50 {
        let content: Arc<[u8]> = Arc::from(&b"BT /F1 10 Tf (AB) Tj ET"[..]);
        let found = extract_page(
            &shared,
            &[content],
            &resources,
            &page(100.0, 100.0),
            &PageMarks::untagged(&OptionalContent::default()),
            None,
            Vec::new(),
        );
        assert_eq!(text_of(&found.unwrap().chars), "XB");
    }
    assert_eq!(shared.fonts.loads(), 0);
    assert_eq!(shared.fonts.shared_loads(), 2);
}

fn vertical_resources(descendant: &[(&str, Object)]) -> Dictionary {
    let mut entries = vec![
        ("Subtype", name("CIDFontType0")),
        ("BaseFont", name("Mincho")),
        (
            "CIDSystemInfo",
            Object::Dictionary(dict(&[
                ("Registry", Object::String(b"Adobe".to_vec())),
                ("Ordering", Object::String(b"Japan1".to_vec())),
            ])),
        ),
        ("DW", Object::Integer(1000)),
    ];
    entries.extend_from_slice(descendant);
    let font = dict(&[
        ("Subtype", name("Type0")),
        ("BaseFont", name("Mincho")),
        ("Encoding", name("Identity-V")),
        (
            "DescendantFonts",
            Object::Array(vec![Object::Dictionary(dict(&entries))]),
        ),
    ]);
    dict(&[(
        "Font",
        Object::Dictionary(dict(&[("F2", Object::Dictionary(font))])),
    )])
}

fn run_vertical(content: &str, descendant: &[(&str, Object)]) -> Vec<TextChar> {
    run_with(
        HashMap::new(),
        content,
        &vertical_resources(descendant),
        &page(200.0, 300.0),
    )
}

#[test]
fn vertical_glyphs_hang_from_the_text_position_and_advance_down() {
    let chars = run_vertical("BT /F2 10 Tf 100 250 Td <034b034d034f> Tj ET", &[]);
    assert_eq!(text_of(&chars), "あいう");
    for (index, char) in chars.iter().enumerate() {
        assert!(char.vertical);
        assert_eq!(char.direction, Direction::Downward);
        assert!(close(char.origin_x, 100.0));
        assert!(close(char.origin_y, 250.0 - 10.0 * index as f64));
        assert!(close(char.x0, 95.0) && close(char.x1, 105.0));
        assert!(close(char.y1, 250.0 - 10.0 * index as f64));
        assert!(close(char.y0, 240.0 - 10.0 * index as f64));
    }
}

#[test]
fn vertical_spacing_kerning_and_scale_act_along_the_column() {
    let chars = run_vertical(
        "BT /F2 10 Tf 50 Tz 2 Tc 100 250 Td [<034b> 500 <034d>] TJ <034f> Tj ET",
        &[],
    );
    assert!(close(chars[0].origin_y, 250.0));
    assert!(close(chars[1].origin_y, 250.0 - 10.0 + 2.0 - 5.0));
    assert!(close(chars[2].origin_y, chars[1].origin_y - 10.0 + 2.0));
    assert!(chars.iter().all(|char| close(char.origin_x, 100.0)));
}

#[test]
fn vertical_metrics_of_a_cid_override_the_defaults() {
    let metrics = [
        ("DW2", ints_object(&[800, -500])),
        ("W2", ints_object(&[843, 843, -1500, 250, 700])),
    ];
    let chars = run_vertical("BT /F2 10 Tf 100 250 Td <034b034d> Tj ET", &metrics);
    assert!(close(chars[0].x0, 97.5) && close(chars[0].x1, 107.5));
    assert!(close(chars[1].origin_y, 250.0 - 15.0));
    assert!(close(chars[1].x0, 95.0));
}

#[test]
fn a_page_turned_a_quarter_makes_the_columns_advance_sideways() {
    let content = "BT /F2 10 Tf 100 250 Td <034b034d> Tj ET";
    let chars = run_with(
        HashMap::new(),
        content,
        &vertical_resources(&[]),
        &PageGeometry {
            crop_box: [0.0, 0.0, 200.0, 300.0],
            rotate: 90,
        },
    );
    assert!(chars.iter().all(|char| char.vertical));
    assert_eq!(chars[0].direction, Direction::Leftward);
    assert!(chars[1].origin_x < chars[0].origin_x);
}

fn ints_object(values: &[i64]) -> Object {
    Object::Array(values.iter().map(|value| Object::Integer(*value)).collect())
}

#[test]
fn a_form_fan_out_that_doubles_at_each_level_stops_at_the_nesting_depth() {
    let levels = 40;
    let form_content = "BT /F1 10 Tf (x) Tj ET /X Do /X Do";
    let direct_font_load = 512;
    let work_per_form = direct_font_load + 2 * form_content.len() as u64;
    let mut objects = HashMap::new();
    for level in 0..levels {
        let next = 10 + level + 1;
        objects.insert(
            10 + level,
            form(
                form_content,
                &[(
                    "Resources",
                    Object::Dictionary(resources(&[("X", reference(next))])),
                )],
            ),
        );
    }
    let resources = resources(&[("X", reference(10))]);
    let contents = [Arc::from(b"/X Do".to_vec())];

    let (result, counted) = crate::work::measure(|| {
        extract_page(
            &Objects(objects),
            &contents,
            &resources,
            &page(200.0, 100.0),
            &PageMarks::untagged(&OptionalContent::default()),
            None,
            Vec::new(),
        )
    });

    assert!(result.is_ok());
    let forms_run = (1u64 << (MAX_FORM_DEPTH + 1)).min(MAX_FORM_CALLS as u64 + 1);
    assert!(counted <= forms_run * work_per_form + 1, "{counted}");
}

#[test]
fn chunks_over_the_content_allowance_run_no_operation() {
    let chunk: Arc<[u8]> = Arc::from(vec![b' '; MAX_CONTENT_BYTES / 2 + 1]);
    let contents = [chunk.clone(), chunk];

    let (result, counted) = crate::work::measure(|| {
        extract_page(
            &Objects(HashMap::new()),
            &contents,
            &resources(&[]),
            &page(200.0, 100.0),
            &PageMarks::untagged(&OptionalContent::default()),
            None,
            Vec::new(),
        )
    });

    assert_eq!(result.unwrap_err().kind(), ErrorKind::LimitExceeded);
    let one_chunk_read_and_lexed = 2 * (MAX_CONTENT_BYTES as u64 / 2 + 1);
    assert!(counted <= one_chunk_read_and_lexed + 100, "{counted}");
}

fn ocg(number: u32) -> (u32, Object) {
    (number, Object::Dictionary(dict(&[("Type", name("OCG"))])))
}

fn config(base_off: bool, on: &[u32], off: &[u32]) -> OptionalContent {
    let refs = |numbers: &[u32]| Object::Array(numbers.iter().map(|n| reference(*n)).collect());
    let mut entries = vec![("ON", refs(on)), ("OFF", refs(off))];
    if base_off {
        entries.push(("BaseState", name("OFF")));
    }
    let catalog = dict(&[(
        "OCProperties",
        Object::Dictionary(dict(&[("D", Object::Dictionary(dict(&entries)))])),
    )]);
    OptionalContent::read(&Objects(HashMap::new()), &catalog)
}

fn run_optional(
    optional: &OptionalContent,
    extra: Vec<(u32, Object)>,
    properties: &[(&str, Object)],
    xobjects: &[(&str, Object)],
    content: &str,
) -> String {
    let mut resources = resources(xobjects);
    resources.insert(
        Name(b"Properties".to_vec()),
        Object::Dictionary(dict(properties)),
    );
    let chars = extract_page(
        &Objects(extra.into_iter().collect()),
        &[Arc::from(content.as_bytes().to_vec())],
        &resources,
        &page(200.0, 100.0),
        &PageMarks::untagged(optional),
        None,
        Vec::new(),
    )
    .unwrap()
    .chars;
    text_of(&chars)
}

const LAYERED: &str = "BT /F1 10 Tf 10 50 Td (A) Tj /OC /L BDC (B) Tj EMC (C) Tj ET";

#[test]
fn text_in_a_group_the_off_array_names_is_skipped_and_the_rest_keeps_its_place() {
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        LAYERED,
    );
    assert_eq!(shown, "AC");
    let chars = extract_page(
        &Objects([ocg(7)].into_iter().collect()),
        &[Arc::from(LAYERED.as_bytes().to_vec())],
        &{
            let mut resources = resources(&[]);
            resources.insert(
                Name(b"Properties".to_vec()),
                Object::Dictionary(dict(&[("L", reference(7))])),
            );
            resources
        },
        &page(200.0, 100.0),
        &PageMarks::untagged(&config(false, &[], &[7])),
        None,
        Vec::new(),
    )
    .unwrap()
    .chars;
    let gap = chars[1].x0 - chars[0].x1;
    assert!(gap > 4.0, "{gap}");
}

#[test]
fn a_group_not_in_the_off_array_is_shown() {
    let shown = run_optional(
        &config(false, &[7], &[]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        LAYERED,
    );
    assert_eq!(shown, "ABC");
}

#[test]
fn a_base_state_of_off_hides_every_group_the_on_array_leaves_out() {
    let hidden = run_optional(
        &config(true, &[], &[]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        LAYERED,
    );
    assert_eq!(hidden, "AC");
    let shown = run_optional(
        &config(true, &[7], &[]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        LAYERED,
    );
    assert_eq!(shown, "ABC");
}

#[test]
fn a_group_in_both_arrays_is_shown() {
    let shown = run_optional(
        &config(false, &[7], &[7]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        LAYERED,
    );
    assert_eq!(shown, "ABC");
}

#[test]
fn marked_content_nests_and_hidden_state_lasts_to_the_matching_emc() {
    let content = "BT /F1 10 Tf (A) Tj /OC /L BDC (B) Tj /Span BMC (C) Tj EMC /P << /K 1 >> BDC (D) Tj EMC (E) Tj /OC /M BDC (F) Tj EMC (G) Tj EMC (H) Tj ET";
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7), ocg(8)],
        &[("L", reference(7)), ("M", reference(8))],
        &[],
        content,
    );
    assert_eq!(shown, "AH");
}

#[test]
fn an_unbalanced_emc_is_tolerated() {
    let content = "BT /F1 10 Tf EMC EMC (A) Tj /OC /L BDC (B) Tj EMC EMC (C) Tj ET";
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        content,
    );
    assert_eq!(shown, "AC");
}

#[test]
fn an_unclosed_hidden_block_does_not_hide_what_follows_its_form() {
    let inner = form("BT /F1 10 Tf /OC /L BDC (X) Tj ET", &[]);
    let content = "BT /F1 10 Tf (A) Tj ET /X Do BT /F1 10 Tf (B) Tj ET";
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7), (9, inner)],
        &[("L", reference(7))],
        &[("X", reference(9))],
        content,
    );
    assert_eq!(shown, "AB");
}

#[test]
fn an_inline_property_dictionary_that_cannot_be_decided_is_shown() {
    let content = "BT /F1 10 Tf (A) Tj /OC << /Type /OCMD /OCGs [] >> BDC (B) Tj EMC ET";
    let shown = run_optional(&config(false, &[], &[7]), vec![ocg(7)], &[], &[], content);
    assert_eq!(shown, "AB");
}

#[test]
fn a_form_with_a_hidden_group_is_not_drawn() {
    let hidden_form = form("BT /F1 10 Tf (X) Tj ET", &[("OC", reference(7))]);
    let shown_form = form("BT /F1 10 Tf (Y) Tj ET", &[("OC", reference(8))]);
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7), ocg(8), (9, hidden_form), (10, shown_form)],
        &[],
        &[("H", reference(9)), ("S", reference(10))],
        "/H Do /S Do",
    );
    assert_eq!(shown, "Y");
}

#[test]
fn a_form_drawn_inside_hidden_marked_content_is_not_drawn() {
    let inner = form("BT /F1 10 Tf (X) Tj ET", &[]);
    let content = "/OC /L BDC /X Do EMC BT /F1 10 Tf (A) Tj ET";
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7), (9, inner)],
        &[("L", reference(7))],
        &[("X", reference(9))],
        content,
    );
    assert_eq!(shown, "A");
}

#[test]
fn hidden_marked_content_draws_no_rulings() {
    let optional = config(false, &[], &[7]);
    let content = "/OC /L BDC 0 50 m 100 50 l S EMC 0 20 m 100 20 l S";
    let mut resources = resources(&[]);
    resources.insert(
        Name(b"Properties".to_vec()),
        Object::Dictionary(dict(&[("L", reference(7))])),
    );
    let page_content = extract_page(
        &Objects([ocg(7)].into_iter().collect()),
        &[Arc::from(content.as_bytes().to_vec())],
        &resources,
        &page(200.0, 100.0),
        &PageMarks::untagged(&optional),
        None,
        Vec::new(),
    )
    .unwrap();
    assert_eq!(page_content.rulings.len(), 1);
}

#[test]
fn more_open_marks_than_the_limit_still_close_in_order() {
    let content = format!(
        "BT /F1 10 Tf {} (A) Tj {} /OC /L BDC (B) Tj EMC (C) Tj ET",
        "/Span BMC ".repeat(MAX_MARKS + 10),
        "EMC ".repeat(MAX_MARKS + 10)
    );
    let shown = run_optional(
        &config(false, &[], &[7]),
        vec![ocg(7)],
        &[("L", reference(7))],
        &[],
        &content,
    );
    assert_eq!(shown, "AC");
}

#[test]
fn a_filled_curved_outline_is_a_round_filled_dot_with_the_box_it_fits_in() {
    let dots = dots_of(&format!("{CIRCLE} f"));
    assert_eq!(dots.len(), 1);
    let dot = dots[0];
    assert!(dot.round && dot.filled);
    assert!(close(dot.x0, 6.0) && close(dot.x1, 14.0));
    assert!(close(dot.y0, 16.0) && close(dot.y1, 24.0));
}

#[test]
fn a_filled_rectangle_is_a_square_dot_and_a_stroked_one_is_not_filled() {
    let filled = dots_of("10 10 4 4 re f");
    assert_eq!(filled.len(), 1);
    assert!(!filled[0].round && filled[0].filled);
    let stroked = dots_of(&format!("{CIRCLE} S"));
    assert_eq!(stroked.len(), 1);
    assert!(stroked[0].round && !stroked[0].filled);
}

#[test]
fn a_shape_with_two_outlines_or_a_large_one_is_no_dot() {
    assert!(dots_of(&format!("{CIRCLE} 60 20 m 70 20 l 70 30 l h f")).is_empty());
    assert!(dots_of("10 10 4 4 re 30 10 4 4 re f").is_empty());
    assert!(dots_of("10 10 80 80 re f").is_empty());
    assert!(dots_of("10 10 m 20 10 l S").is_empty());
}

#[test]
fn a_shape_the_page_hides_or_clips_away_without_painting_is_no_dot() {
    assert!(dots_of("10 10 4 4 re n").is_empty());
    assert!(dots_of("10 10 4 4 re W n").is_empty());
}

#[test]
fn a_dot_counts_for_the_page_matrix_at_the_time_it_is_painted() {
    let dots = dots_of("q 2 0 0 2 100 0 cm 10 10 4 4 re f Q");
    assert_eq!(dots.len(), 1);
    assert!(close(dots[0].x0, 120.0) && close(dots[0].x1, 128.0));
}

#[test]
fn every_glyph_and_dot_carries_the_color_it_is_painted_in() {
    let content = "1 0 0 rg 10 10 4 4 re f 0 g BT /F1 10 Tf (A) Tj ET 0 0 1 rg BT /F1 10 Tf (B) Tj ET 0.5 G 20 20 4 4 re S";
    let found = page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    );
    assert_eq!(found.inks.len(), found.chars.len());
    assert!(found.inks[0].matches(Ink::BLACK));
    assert!(!found.inks[1].matches(Ink::BLACK));
    assert!(!found.dots[0].ink.matches(found.inks[1]));
    assert!(!found.dots[0].ink.matches(Ink::BLACK));
    assert!(!found.dots[1].ink.matches(Ink::BLACK));
}

#[test]
fn a_color_set_inside_a_saved_state_is_forgotten_with_it() {
    let found = page_with(
        HashMap::new(),
        "q 1 0 0 rg Q BT /F1 10 Tf (A) Tj ET",
        &resources(&[]),
        &page(200.0, 100.0),
    );
    assert!(found.inks[0].matches(Ink::BLACK));
}

#[test]
fn a_page_that_paints_more_dots_than_pdfleaf_keeps_still_returns_its_text() {
    let content = format!("{CIRCLE} f ").repeat(4_100) + "BT /F1 10 Tf (A) Tj ET";
    let found = page_with(
        HashMap::new(),
        &content,
        &resources(&[]),
        &page(200.0, 100.0),
    );
    assert_eq!(text_of(&found.chars), "A");
    assert!(found.dots.len() < 5_000);
}

#[test]
fn the_control_points_of_every_curve_operator_count_toward_the_box_of_a_dot() {
    for content in [
        "10 10 m 12 10 14 12 14 14 c 10 14 l h f",
        "10 10 m 14 10 14 14 v 10 14 l h f",
        "10 10 m 14 10 14 14 y 10 14 l h f",
    ] {
        let dots = dots_of(content);
        assert_eq!(dots.len(), 1, "{content}");
        assert!(dots[0].round, "{content}");
        assert!(
            close(dots[0].x1, 14.0) && close(dots[0].y1, 14.0),
            "{content}"
        );
    }
}

#[test]
fn dashes_past_the_dot_cap_do_not_crowd_out_the_square_shapes_after_them() {
    let mut content = "10 10 8 1 re f\n".repeat(4_100);
    content.push_str("30 10 4 4 re f");
    let dots = dots_of(&content);
    assert_eq!(dots.len(), 1);
    assert!(dots[0].is_squarish());
}

fn clipped(geometry: &PageGeometry, content: &str) -> PageContent {
    page_with(HashMap::new(), content, &resources(&[]), geometry)
}

#[test]
fn text_wholly_outside_the_crop_box_is_dropped() {
    let content = clipped(
        &page(200.0, 100.0),
        "BT /F1 10 Tf 20 30 Td (A) Tj 300 0 Td (B) Tj ET BT /F1 10 Tf 20 -50 Td (C) Tj ET",
    );
    assert_eq!(text_of(&content.chars), "A");
    assert_eq!(content.inks.len(), 1);
}

#[test]
fn a_string_partly_on_the_page_is_kept_whole() {
    let content = clipped(
        &page(200.0, 100.0),
        "BT /F1 10 Tf 197 30 Td (AB) Tj ET BT /F1 10 Tf -4 60 Td (CD) Tj ET",
    );
    assert_eq!(text_of(&content.chars), "ABCD");
}

#[test]
fn rulings_and_dots_outside_the_page_are_dropped() {
    let content = clipped(
        &page(200.0, 100.0),
        "BT /F1 10 Tf 20 30 Td (A) Tj ET 10 10 m 190 10 l S 250 10 m 400 10 l S \
         10 50 m 10 90 l S 10 120 m 10 180 l S 190 50 m 260 50 l S \
         300 20 8 8 re f 20 20 8 8 re f",
    );
    let mut found: Vec<(Orientation, f64)> = content
        .rulings
        .iter()
        .map(|ruling| (ruling.orientation, ruling.at))
        .collect();
    found.sort_by(|left, right| left.1.total_cmp(&right.1));
    assert_eq!(
        found,
        vec![
            (Orientation::Horizontal, 10.0),
            (Orientation::Vertical, 10.0),
            (Orientation::Horizontal, 50.0),
        ]
    );
    assert_eq!(content.dots.len(), 1);
    assert!(close(content.dots[0].x0, 20.0));
}

#[test]
fn a_rotated_page_clips_in_displayed_space() {
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 100.0],
        rotate: 90,
    };
    let content = clipped(
        &geometry,
        "BT /F1 10 Tf 20 30 Td (A) Tj ET BT /F1 10 Tf 150 30 Td (B) Tj ET \
         BT /F1 10 Tf 250 30 Td (C) Tj ET",
    );
    assert_eq!(text_of(&content.chars), "AB");
}

#[test]
fn a_crop_box_with_an_offset_origin_clips_around_it() {
    let geometry = PageGeometry {
        crop_box: [100.0, 200.0, 300.0, 300.0],
        rotate: 0,
    };
    let content = clipped(
        &geometry,
        "BT /F1 10 Tf 120 230 Td (A) Tj ET BT /F1 10 Tf 20 30 Td (B) Tj ET \
         BT /F1 10 Tf 320 230 Td (C) Tj ET BT /F1 10 Tf 150 310 Td (D) Tj ET",
    );
    assert_eq!(text_of(&content.chars), "A");
}

#[test]
fn a_page_that_shows_no_glyph_keeps_them_all() {
    let content = clipped(&page(200.0, 100.0), "BT /F1 10 Tf 500 500 Td (AB) Tj ET");
    assert_eq!(text_of(&content.chars), "AB");
}

#[test]
fn a_page_box_with_no_area_keeps_everything() {
    let geometry = PageGeometry {
        crop_box: [10.0, 10.0, 10.0, 90.0],
        rotate: 0,
    };
    let content = clipped(&geometry, "BT /F1 10 Tf 500 500 Td (AB) Tj ET");
    assert_eq!(text_of(&content.chars), "AB");
}

#[test]
fn a_baseline_off_every_quarter_turn_is_tilted_and_keeps_the_box_it_fills_upright() {
    let chars = run("BT /F1 10 Tf 0.866025404 0.5 -0.5 0.866025404 50 20 Tm (AB) Tj ET");
    assert_eq!(chars.len(), 2);
    let Direction::Tilted(first) = chars[0].direction else {
        panic!("{:?}", chars[0].direction);
    };
    assert!(close(first.radians(), 30.0_f64.to_radians()));
    assert_eq!(chars[0].direction, chars[1].direction);
    let [left, low, right, high] = chars[0].cell.unwrap();
    assert!(close(left, 0.0) && right > 5.0 && low < 0.0 && high > 5.0);
    assert!(chars[0].x1 - chars[0].x0 > right - left);
}

#[test]
fn a_baseline_within_ten_degrees_of_a_quarter_turn_keeps_its_quarter_turn() {
    let chars = run("BT /F1 10 Tf 0.9998477 0.0174524 -0.0174524 0.9998477 0 0 Tm (A) Tj ET");
    assert_eq!(chars[0].direction, Direction::Rightward);
    assert_eq!(chars[0].cell, None);
}

#[test]
fn every_glyph_of_one_matrix_gets_the_same_quarter_turn_decision_far_from_the_origin() {
    let chars = run(
        "BT /F1 12 Tf 10 Tc 0.984807753012208 0.1736481776669304 -0.1736481776669304 0.984807753012208 100 206.2 Tm (Lorem ipsum dolor sit amet) Tj ET",
    );
    assert_eq!(chars.len(), 26);
    assert!(
        chars
            .iter()
            .all(|char| char.direction == chars[0].direction)
    );
}

#[test]
fn the_cell_height_of_a_sheared_matrix_is_measured_across_the_baseline() {
    let height_of = |matrix: &str| {
        let chars = run(&format!("BT /F1 1 Tf {matrix} 100 50 Tm (A) Tj ET"));
        let [_, low, _, high] = chars[0].cell.unwrap();
        high - low
    };
    let turned = height_of("0.866025404 0.5 -0.5 0.866025404");
    let sheared = height_of("22.4 -11.2 11.2 11.2");
    let expected = (22.4 * 11.2 + 11.2 * 11.2) / 22.4_f64.hypot(-11.2);
    assert!(close(sheared / turned, expected), "{}", sheared / turned);
}

fn image(entries: &[(&str, Object)]) -> Object {
    let mut image_dict = dict(entries);
    image_dict.insert(Name(b"Subtype".to_vec()), name("Image"));
    Object::Stream(Stream {
        dict: image_dict,
        raw: Arc::from(&b"\0\0\0\0"[..]),
    })
}

fn pics_with(objects: &[(&str, Object)], content: &str) -> Vec<Pic> {
    let table: HashMap<u32, Object> = objects
        .iter()
        .enumerate()
        .map(|(at, (_, object))| (at as u32 + 1, object.clone()))
        .collect();
    let named: Vec<(&str, Object)> = objects
        .iter()
        .enumerate()
        .map(|(at, (key, _))| (*key, reference(at as u32 + 1)))
        .collect();
    page_with(table, content, &resources(&named), &page(200.0, 100.0)).pics
}

#[test]
fn an_image_xobject_is_kept_as_the_box_it_covers() {
    let pics = pics_with(&[("Im1", image(&[]))], "q 8 0 0 8 20 30 cm /Im1 Do Q");
    assert_eq!(pics.len(), 1);
    assert!(close(pics[0].x0, 20.0) && close(pics[0].x1, 28.0));
    assert!(close(pics[0].y0, 30.0) && close(pics[0].y1, 38.0));
    assert!(!pics[0].ink.is_known());
}

#[test]
fn placements_of_one_image_object_share_an_id_and_two_objects_do_not() {
    let pics = pics_with(
        &[("A", image(&[])), ("B", image(&[]))],
        "q 8 0 0 8 20 30 cm /A Do Q q 8 0 0 8 20 50 cm /A Do Q q 8 0 0 8 20 70 cm /B Do Q",
    );
    assert_eq!(pics.len(), 3);
    assert_eq!(pics[0].id, pics[1].id);
    assert_ne!(pics[0].id, pics[2].id);
}

#[test]
fn placements_of_one_inline_image_share_an_id_and_two_images_do_not() {
    let inline = |data: &str, y: u32| {
        format!("q 6 0 0 6 20 {y} cm BI /W 2 /H 2 /CS /G /BPC 8 ID {data} EI Q ")
    };
    let content = inline("abcd", 10) + &inline("abcd", 30) + &inline("abce", 50);
    let pics = pics_with(&[], &content);
    assert_eq!(pics.len(), 3);
    assert_eq!(pics[0].id, pics[1].id);
    assert_ne!(pics[0].id, pics[2].id);
}

#[test]
fn a_hidden_image_drawn_again_and_again_is_not_run_as_a_form() {
    let mut content = String::new();
    for _ in 0..MAX_FORM_CALLS + 10 {
        content.push_str("q 8 0 0 8 20 30 cm /Im1 Do Q ");
    }
    let hidden = image(&[("OC", reference(7))]);
    let found = extract_page(
        &Objects([ocg(7), (1, hidden)].into_iter().collect()),
        &[Arc::from(content.as_bytes().to_vec())],
        &resources(&[("Im1", reference(1))]),
        &page(200.0, 100.0),
        &PageMarks::untagged(&config(false, &[], &[7])),
        None,
        Vec::new(),
    )
    .unwrap();
    assert!(found.pics.is_empty());
}

#[test]
fn an_inline_image_is_kept_as_the_box_it_covers() {
    let pics = pics_with(
        &[],
        "q 6 0 0 6 20 30 cm BI /W 2 /H 2 /CS /G /BPC 8 ID abcd EI Q",
    );
    assert_eq!(pics.len(), 1);
    assert!(close(pics[0].x1 - pics[0].x0, 6.0));
}

#[test]
fn a_stencil_mask_takes_the_fill_color_and_other_images_take_none() {
    let stencil = image(&[("ImageMask", Object::Boolean(true))]);
    let pics = pics_with(
        &[("Im1", stencil)],
        "1 0 0 rg q 8 0 0 8 20 30 cm /Im1 Do Q q 6 0 0 6 40 30 cm BI /W 2 /H 2 /IM true /BPC 1 ID abcd EI Q",
    );
    assert_eq!(pics.len(), 2);
    assert!(pics.iter().all(|pic| pic.ink.is_known()));
}

#[test]
fn a_large_image_or_a_thin_one_is_not_kept() {
    let pics = pics_with(
        &[("Im1", image(&[]))],
        "q 200 0 0 90 0 0 cm /Im1 Do Q q 30 0 0 3 20 30 cm /Im1 Do Q q 0 0 0 0 20 30 cm /Im1 Do Q",
    );
    assert!(pics.is_empty());
}

#[test]
fn a_rotated_image_is_kept_as_its_upright_box() {
    let pics = pics_with(&[("Im1", image(&[]))], "q 0 8 -8 0 30 30 cm /Im1 Do Q");
    assert_eq!(pics.len(), 1);
    assert!(close(pics[0].x0, 22.0) && close(pics[0].x1, 30.0));
}

#[test]
fn an_image_inside_a_form_follows_the_matrix_of_the_form() {
    let drawn = form("q 4 0 0 4 1 1 cm /Im1 Do Q", &[]);
    let pics = pics_with(
        &[("Fm1", drawn), ("Im1", image(&[]))],
        "q 2 0 0 2 10 10 cm /Fm1 Do Q",
    );
    assert_eq!(pics.len(), 1);
    assert!(close(pics[0].x0, 12.0) && close(pics[0].x1, 20.0));
}

#[test]
fn a_page_that_places_more_images_than_pdfleaf_keeps_still_returns_its_text() {
    let mut content = String::from("BT /F1 10 Tf 20 30 Td (A) Tj ET ");
    for _ in 0..MAX_PICS + 10 {
        content.push_str("q 8 0 0 8 20 30 cm /Im1 Do Q ");
    }
    let found = page_with(
        HashMap::from([(1, image(&[]))]),
        &content,
        &resources(&[("Im1", reference(1))]),
        &page(200.0, 100.0),
    );
    assert_eq!(found.pics.len(), MAX_PICS);
    assert_eq!(text_of(&found.chars), "A");
}

#[test]
fn images_outside_the_page_are_dropped() {
    let pics = pics_with(
        &[("Im1", image(&[]))],
        "q 8 0 0 8 20 30 cm /Im1 Do Q q 8 0 0 8 300 30 cm /Im1 Do Q",
    );
    assert_eq!(pics.len(), 1);
}

#[test]
fn a_painted_path_gives_a_drawing_for_each_subpath() {
    assert_eq!(
        drawings_of("10 10 20 30 re 50 10 20 40 re f"),
        vec![
            (DrawingKind::Solid, [10.0, 10.0, 30.0, 40.0]),
            (DrawingKind::Solid, [50.0, 10.0, 70.0, 50.0]),
        ]
    );
}

#[test]
fn a_stroked_axis_parallel_path_is_straight() {
    assert_eq!(
        drawings_of("10 10 m 60 10 l S 10 20 30 30 re S"),
        vec![
            (DrawingKind::Straight, [10.0, 10.0, 60.0, 10.0]),
            (DrawingKind::Straight, [10.0, 20.0, 40.0, 50.0]),
        ]
    );
}

#[test]
fn a_filled_rectangle_as_thin_as_a_rule_is_straight() {
    assert_eq!(
        drawings_of("10 10 50 2 re f"),
        vec![(DrawingKind::Straight, [10.0, 10.0, 60.0, 12.0])]
    );
}

#[test]
fn a_curve_or_a_slanted_segment_is_bent() {
    assert_eq!(
        drawings_of("10 10 m 20 40 l S"),
        vec![(DrawingKind::Bent, [10.0, 10.0, 20.0, 40.0])]
    );
    assert_eq!(
        drawings_of("10 10 m 10 40 40 40 40 10 c S"),
        vec![(DrawingKind::Bent, [10.0, 10.0, 40.0, 40.0])]
    );
}

#[test]
fn a_slanted_segment_in_one_subpath_leaves_the_others_straight() {
    assert_eq!(
        drawings_of("10 10 m 50 10 l 70 10 m 90 40 l S"),
        vec![
            (DrawingKind::Straight, [10.0, 10.0, 50.0, 10.0]),
            (DrawingKind::Bent, [70.0, 10.0, 90.0, 40.0]),
        ]
    );
}

fn page_drawings(content: &str) -> Vec<Drawing> {
    page_with(
        HashMap::new(),
        content,
        &resources(&[]),
        &page(200.0, 100.0),
    )
    .drawings
}

#[test]
fn only_an_open_subpath_counts_its_slanted_segments() {
    let slants = |content: &str| {
        page_drawings(content)
            .iter()
            .map(|drawing| drawing.slants)
            .collect::<Vec<_>>()
    };
    assert_eq!(slants("10 10 m 20 30 l 30 10 l 40 30 l S"), vec![3]);
    assert_eq!(slants("10 10 m 30 10 l 20 30 l h S"), vec![0]);
    assert_eq!(
        slants("10 10 m 20 30 l 30 10 l 20 -10 l 10 10 l S"),
        vec![0]
    );
    assert_eq!(slants("20 10 m 30 20 l 20 30 l 10 20 l h f"), vec![0]);
    let outline =
        "10 10 m 20 30 l 30 10 l 40 30 l 50 10 l 60 30 l 70 10 l 80 30 l 90 10 l 90 5 l h f";
    assert_eq!(slants(outline), vec![9]);
}

#[test]
fn a_closed_polygon_counts_its_slants_only_when_it_is_not_convex() {
    let slants = |content: &str| page_drawings(content)[0].slants;
    let ring = |points: &[(f64, f64)]| {
        let mut path = String::new();
        for (at, (x, y)) in points.iter().enumerate() {
            path += &format!("{x} {y} {} ", if at == 0 { "m" } else { "l" });
        }
        path + "h S"
    };
    let convex: Vec<(f64, f64)> = (0..12)
        .map(|at| {
            let angle = (7.5 + 30.0 * at as f64).to_radians();
            (50.0 + 30.0 * angle.cos(), 50.0 + 30.0 * angle.sin())
        })
        .collect();
    assert_eq!(slants(&ring(&convex)), 0);
    let mut dented = convex.clone();
    dented[3] = (50.0, 50.0);
    assert_eq!(slants(&ring(&dented)), 12);
    let mut collinear = convex;
    let ((x0, y0), (x1, y1)) = (collinear[0], collinear[1]);
    collinear.insert(1, ((x0 * 2.0 + x1) / 3.0, (y0 * 2.0 + y1) / 3.0));
    collinear.insert(2, ((x0 + x1 * 2.0) / 3.0, (y0 + y1 * 2.0) / 3.0));
    assert_eq!(slants(&ring(&collinear)), 0);
}

#[test]
fn a_stroked_path_takes_its_stroke_color_and_a_filled_one_its_fill_color() {
    let red = "1 0 0 RG 0 0 1 rg";
    let stroked = page_drawings(&format!("{red} 10 10 m 60 10 l S"));
    let filled = page_drawings(&format!("{red} 10 10 20 30 re f"));
    let both = page_drawings(&format!("{red} 10 10 20 30 re B"));
    let stroke = page_drawings("1 0 0 RG 10 10 m 60 10 l S")[0].ink;
    let fill = page_drawings("0 0 1 rg 10 10 20 30 re f")[0].ink;
    assert!(!stroke.matches(fill));
    assert!(stroked[0].ink.matches(stroke));
    assert!(filled[0].ink.matches(fill));
    assert!(both[0].ink.matches(fill));
}

#[test]
fn a_white_fill_and_a_path_painted_with_no_ink_give_no_drawing() {
    assert!(drawings_of("1 g 10 10 20 30 re f").is_empty());
    assert!(drawings_of("10 10 20 30 re n").is_empty());
}

#[test]
fn rectangles_that_shade_the_rows_of_a_table_are_no_drawings() {
    let rows = "0.8 g 10 10 100 10 re f 10 30 100 10 re f 10 50 100 10 re f 10 70 40 10 re f";
    assert_eq!(
        drawings_of(rows),
        vec![(DrawingKind::Solid, [10.0, 70.0, 50.0, 80.0])]
    );
}

#[test]
fn a_page_keeps_a_bounded_number_of_drawings() {
    let mut content = String::new();
    for index in 0..(crate::text::path::MAX_DRAWINGS + 50) {
        content.push_str(&format!("0.5 g {} 10 4 4 re f\n", index % 190));
    }
    let drawings = drawings_of(&content);
    assert!(drawings.len() <= crate::text::path::MAX_DRAWINGS);
}

fn shown_in(font: &str, content: &str) -> String {
    let fonts = dict(&[("F1", measured_font_dict()), ("F3", font_dict())]);
    let resources = dict(&[("Font", Object::Dictionary(fonts))]);
    let content = content.replace("/F1", font);
    let chars = run_with(HashMap::new(), &content, &resources, &page(200.0, 100.0));
    text_of(
        &chars
            .into_iter()
            .filter(|char| !char.clipped)
            .collect::<Vec<_>>(),
    )
}

fn read(content: &str) -> String {
    let fonts = dict(&[("F1", measured_font_dict())]);
    let resources = dict(&[("Font", Object::Dictionary(fonts))]);
    let mut chars = run_with(HashMap::new(), content, &resources, &page(200.0, 100.0));
    crate::layout::drop_hidden(&mut chars, &mut Vec::new());
    let blocks = crate::layout::lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    );
    blocks
        .iter()
        .flat_map(|block| block.lines().into_iter().map(|line| line.text.clone()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn shown(content: &str) -> String {
    shown_in("/F1", content)
}

#[test]
fn text_a_rectangle_clip_hides_is_not_read() {
    let content = "q 0 0 50 100 re W n BT /F1 10 Tf 10 30 Td (A) Tj 100 0 Td (B) Tj ET Q";
    assert_eq!(shown(content), "A");
}

#[test]
fn a_glyph_partly_inside_the_clip_is_kept() {
    let content = "0 0 22 100 re W n BT /F1 10 Tf 20 30 Td (AB) Tj ET";
    assert_eq!(shown(content), "A");
}

#[test]
fn q_and_big_q_restore_the_clip() {
    let content = "q 0 0 50 100 re W n Q BT /F1 10 Tf 100 30 Td (A) Tj ET \
                   q 0 0 50 100 re W n BT /F1 10 Tf 100 60 Td (B) Tj ET Q \
                   BT /F1 10 Tf 100 10 Td (C) Tj ET";
    assert_eq!(shown(content), "AC");
}

#[test]
fn a_clip_takes_effect_after_the_path_is_ended() {
    let content = "0 0 50 100 re W BT /F1 10 Tf 100 30 Td (A) Tj ET n \
                   BT /F1 10 Tf 100 60 Td (B) Tj ET";
    assert_eq!(shown(content), "A");
    let painted = "0 0 50 100 re W f BT /F1 10 Tf 100 60 Td (B) Tj ET";
    assert_eq!(shown(painted), "");
}

#[test]
fn nested_clips_intersect() {
    let content = "q 0 0 100 100 re W n 50 0 150 100 re W n \
                   BT /F1 10 Tf 20 30 Td (A) Tj 50 0 Td (B) Tj 50 0 Td (C) Tj ET Q";
    assert_eq!(shown(content), "B");
    let apart = "q 0 0 40 100 re W n 100 0 40 100 re W n \
                 BT /F1 10 Tf 10 30 Td (A) Tj 100 0 Td (B) Tj ET Q";
    assert_eq!(shown(apart), "");
}

#[test]
fn a_clip_follows_the_matrix_it_was_built_under() {
    let content = "q 0 1 -1 0 100 0 cm 0 0 50 100 re W n \
                   BT /F1 10 Tf 10 20 Td (A) Tj 50 0 Td (B) Tj ET Q";
    assert_eq!(shown(content), "A");
}

#[test]
fn an_empty_clip_path_narrows_nothing() {
    assert_eq!(shown("W n BT /F1 10 Tf 10 30 Td (A) Tj ET"), "A");
}

#[test]
fn text_after_a_mode_7_text_object_is_clipped_to_its_glyph_box() {
    let content = "q BT /F1 10 Tf 7 Tr 10 30 Td (A) Tj ET \
                   BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET \
                   BT /F1 10 Tf 0 Tr 10 30 Td (C) Tj ET Q";
    assert_eq!(shown(content), "AC");
}

#[test]
fn a_text_clip_ends_at_big_q() {
    let content = "q BT /F1 10 Tf 7 Tr 10 30 Td (A) Tj ET Q \
                   BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET";
    assert_eq!(shown(content), "AB");
}

#[test]
fn modes_4_to_6_paint_and_clip() {
    for mode in 4..=6 {
        let content = format!(
            "q BT /F1 10 Tf {mode} Tr 10 30 Td (A) Tj ET \
             BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET Q"
        );
        assert_eq!(shown(&content), "A", "mode {mode}");
    }
}

#[test]
fn modes_0_to_3_add_nothing_to_the_text_clip() {
    for mode in 0..=3 {
        let content = format!(
            "q BT /F1 10 Tf {mode} Tr 10 30 Td (A) Tj ET \
             BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET Q"
        );
        assert_eq!(shown(&content), "AB", "mode {mode}");
    }
}

#[test]
fn a_text_clip_is_the_box_of_every_glyph_of_the_text_object() {
    let content = "q BT /F1 10 Tf 7 Tr 10 30 Td (A) Tj 80 0 Td (B) Tj ET \
                   BT /F1 10 Tf 0 Tr 50 33 Td (C) Tj ET Q";
    assert_eq!(shown(content), "ABC");
}

#[test]
fn a_text_clip_waits_for_the_end_of_the_text_object() {
    let content = "q BT /F1 10 Tf 7 Tr 10 30 Td (A) Tj 0 Tr 100 0 Td (B) Tj ET Q";
    assert_eq!(shown(content), "AB");
}

#[test]
fn a_text_clip_hides_the_drawings_outside_its_box() {
    let content = "q BT /F1 10 Tf 7 Tr 10 30 Td (A) Tj ET \
                   0.5 g 10 30 4 4 re f 100 30 4 4 re f Q";
    let fonts = dict(&[("F1", measured_font_dict())]);
    let resources = dict(&[("Font", Object::Dictionary(fonts))]);
    let page = page_with(HashMap::new(), content, &resources, &page(200.0, 100.0));
    let found: Vec<_> = page
        .drawings
        .iter()
        .map(|drawing| [drawing.x0, drawing.y0, drawing.x1, drawing.y1])
        .collect();
    assert_eq!(found, vec![[10.0, 30.0, 14.0, 34.0]]);
}

#[test]
fn a_mode_7_text_object_with_no_glyphs_clips_nothing() {
    let content = "q BT /F1 10 Tf 7 Tr ET BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET Q";
    assert_eq!(shown(content), "B");
}

#[test]
fn a_text_clip_from_a_font_with_no_widths_clips_nothing() {
    let content = "q BT /F3 10 Tf 7 Tr 10 30 Td (A) Tj ET \
                   BT /F1 10 Tf 0 Tr 100 30 Td (B) Tj ET Q";
    assert_eq!(shown(content), "AB");
}

#[test]
fn mode_7_text_is_read_once() {
    assert_eq!(read("BT /F1 10 Tf 7 Tr 10 30 Td (AB) Tj ET"), "AB");
}

#[test]
fn a_clip_leaves_out_the_drawings_it_hides() {
    let content = "0 0 50 100 re W n 0.5 g 10 10 20 20 re f 100 10 20 20 re f";
    assert_eq!(
        drawings_of(content),
        vec![(DrawingKind::Solid, [10.0, 10.0, 30.0, 30.0])]
    );
}

#[test]
fn a_clip_inside_a_form_ends_with_the_form() {
    let mut objects = HashMap::new();
    objects.insert(7, form("0 0 50 100 re W n", &[]));
    let resources = dict(&[
        (
            "Font",
            Object::Dictionary(dict(&[("F1", measured_font_dict())])),
        ),
        ("XObject", Object::Dictionary(dict(&[("X", reference(7))]))),
    ]);
    let content = "/X Do BT /F1 10 Tf 100 30 Td (A) Tj ET";
    let chars = run_with(objects, content, &resources, &page(200.0, 100.0));
    assert_eq!(text_of(&chars), "A");
}

#[test]
fn text_in_a_font_with_no_widths_is_not_clipped_as_its_advances_are_guesses() {
    let content = "0 0 50 100 re W n BT /F1 10 Tf 100 30 Td (A) Tj ET";
    assert_eq!(shown_in("/F3", content), "A");
    assert_eq!(shown_in("/F1", content), "");
}

#[test]
fn a_word_the_clip_edge_cuts_is_kept_whole() {
    let content = "0 0 22 100 re W n BT /F1 10 Tf 20 30 Td (airport) Tj ET";
    assert_eq!(shown(content), "a");
    assert_eq!(read(content), "airport");
}

#[test]
fn a_word_wholly_outside_the_clip_is_dropped() {
    let content = "0 0 50 100 re W n BT /F1 10 Tf 10 30 Td (in) Tj 100 0 Td (airport) Tj ET";
    assert_eq!(read(content), "in");
}

fn numbers(values: &[f64]) -> Object {
    Object::Array(values.iter().map(|value| Object::Real(*value)).collect())
}

fn formed(objects: HashMap<u32, Object>, content: &str) -> Vec<TextChar> {
    let fonts = dict(&[("F1", measured_font_dict())]);
    let resources = dict(&[
        ("Font", Object::Dictionary(fonts)),
        ("XObject", Object::Dictionary(dict(&[("X", reference(7))]))),
    ]);
    run_with(objects, content, &resources, &page(200.0, 100.0))
}

fn in_form(entries: &[(&str, Object)], body: &str, outside: &str) -> String {
    let mut objects = HashMap::new();
    objects.insert(7, form(body, entries));
    let chars = formed(objects, &format!("/X Do {outside}"));
    text_of(
        &chars
            .into_iter()
            .filter(|char| !char.clipped)
            .collect::<Vec<_>>(),
    )
}

const TWO: &str = "BT /F1 10 Tf 10 30 Td (A) Tj 100 0 Td (B) Tj ET";

#[test]
fn text_in_a_form_outside_its_bbox_is_hidden() {
    let bbox = ("BBox", numbers(&[0.0, 0.0, 50.0, 100.0]));
    assert_eq!(in_form(&[bbox], TWO, ""), "A");
}

#[test]
fn a_form_without_a_clip_shows_all_its_text() {
    assert_eq!(in_form(&[], TWO, ""), "AB");
}

#[test]
fn a_word_the_bbox_edge_cuts_is_kept_whole() {
    let bbox = ("BBox", numbers(&[0.0, 0.0, 22.0, 100.0]));
    let body = "BT /F1 10 Tf 20 30 Td (airport) Tj ET";
    assert_eq!(in_form(std::slice::from_ref(&bbox), body, ""), "a");
    let mut objects = HashMap::new();
    objects.insert(7, form(body, &[bbox]));
    let mut chars = formed(objects, "/X Do");
    crate::layout::drop_hidden(&mut chars, &mut Vec::new());
    assert_eq!(text_of(&chars), "airport");
}

#[test]
fn a_bbox_follows_a_scaled_matrix() {
    let entries = [
        ("BBox", numbers(&[0.0, 0.0, 25.0, 50.0])),
        ("Matrix", numbers(&[2.0, 0.0, 0.0, 2.0, 0.0, 0.0])),
    ];
    let body = "BT /F1 5 Tf 5 10 Td (A) Tj 45 0 Td (B) Tj ET";
    assert_eq!(in_form(&entries, body, ""), "A");
}

#[test]
fn a_bbox_follows_a_rotated_matrix_and_the_ctm() {
    let entries = [
        ("BBox", numbers(&[0.0, 0.0, 100.0, 50.0])),
        ("Matrix", numbers(&[0.0, 1.0, -1.0, 0.0, 100.0, 0.0])),
    ];
    let body = "BT /F1 10 Tf 10 20 Td (A) Tj 0 60 Td (B) Tj ET";
    assert_eq!(in_form(&entries, body, ""), "A");
    let shifted = "q 1 0 0 1 50 0 cm /X Do Q";
    let mut objects = HashMap::new();
    objects.insert(7, form(body, &entries));
    let chars = formed(objects, shifted);
    let kept: Vec<_> = chars.iter().filter(|char| !char.clipped).collect();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].x0.min(kept[0].x1) > 100.0 && kept[0].x0.max(kept[0].x1) < 150.0);
}

#[test]
fn nested_forms_intersect_their_bboxes() {
    let mut objects = HashMap::new();
    let outer = ("BBox", numbers(&[0.0, 0.0, 100.0, 100.0]));
    let inner = ("BBox", numbers(&[50.0, 0.0, 150.0, 100.0]));
    let fonts = Object::Dictionary(dict(&[("F1", measured_font_dict())]));
    let resources = Object::Dictionary(dict(&[
        ("Font", fonts),
        ("XObject", Object::Dictionary(dict(&[("Y", reference(8))]))),
    ]));
    objects.insert(7, form("/Y Do", &[outer, ("Resources", resources)]));
    objects.insert(
        8,
        form(
            "BT /F1 10 Tf 20 30 Td (A) Tj 50 0 Td (B) Tj 50 0 Td (C) Tj ET",
            &[inner],
        ),
    );
    let chars = formed(objects, "/X Do");
    let kept: String = chars
        .iter()
        .filter(|char| !char.clipped)
        .map(|char| &*char.text)
        .collect();
    assert_eq!(kept, "B");
}

#[test]
fn the_clip_is_restored_after_the_form() {
    let bbox = ("BBox", numbers(&[0.0, 0.0, 50.0, 100.0]));
    let outside = "BT /F1 10 Tf 100 60 Td (C) Tj ET";
    assert_eq!(
        in_form(&[bbox], "BT /F1 10 Tf 10 30 Td (A) Tj ET", outside),
        "AC"
    );
}

#[test]
fn a_bbox_inside_a_clip_keeps_the_narrower_of_the_two() {
    let bbox = ("BBox", numbers(&[0.0, 0.0, 150.0, 100.0]));
    let outside = "q 0 0 50 100 re W n /X Do Q";
    let mut objects = HashMap::new();
    objects.insert(
        7,
        form("BT /F1 10 Tf 10 30 Td (A) Tj 60 0 Td (B) Tj ET", &[bbox]),
    );
    let chars = formed(objects, outside);
    let kept: String = chars
        .iter()
        .filter(|char| !char.clipped)
        .map(|char| &*char.text)
        .collect();
    assert_eq!(kept, "A");
}

#[test]
fn a_malformed_bbox_narrows_nothing() {
    let cases = [
        numbers(&[0.0, 0.0, 50.0]),
        numbers(&[0.0, 0.0, 0.0, 100.0]),
        numbers(&[0.0, 0.0, 50.0, 0.0]),
        numbers(&[0.0, 0.0, f64::INFINITY, 100.0]),
        numbers(&[0.0, 0.0, f64::NAN, 100.0]),
        Object::Integer(5),
    ];
    for bbox in cases {
        assert_eq!(in_form(&[("BBox", bbox)], TWO, ""), "AB");
    }
}

#[test]
fn a_word_set_with_kerning_that_the_clip_cuts_is_kept_whole() {
    let content = "0 0 22 100 re W n BT /F1 10 Tf 20 30 Td [(ai) -20 (r) 30 (port)] TJ ET";
    assert_eq!(read(content), "airport");
}

#[test]
fn a_word_cut_at_a_columns_clip_edge_does_not_run_into_the_next_column() {
    let content = "q 0 0 22 100 re W n BT /F1 10 Tf 20 30 Td (airport) Tj ET Q \
        q 40 0 100 100 re W n BT /F1 10 Tf 56 30 Td (1074) Tj ET Q";
    assert_eq!(read(content), "airport 1074");
}

fn tagged_run(content: &str, tags: &[(u32, Tag)]) -> Vec<(String, Tag)> {
    let tags: HashMap<u32, Tag> = tags.iter().copied().collect();
    let found = extract_page(
        &Objects(HashMap::new()),
        &[std::sync::Arc::from(content.as_bytes().to_vec())],
        &resources(&[]),
        &page(200.0, 200.0),
        &PageMarks {
            optional: &OptionalContent::default(),
            tags: Some(&tags),
            figures: None,
            annotations: None,
        },
        None,
        Vec::new(),
    )
    .unwrap();
    found
        .chars
        .iter()
        .map(|char| (char.text.to_string(), char.tag))
        .collect()
}

#[test]
fn a_glyph_takes_the_tag_of_the_marked_content_sequence_it_is_drawn_in() {
    let found = tagged_run(
        "BT /F1 10 Tf 10 100 Td /H1 << /MCID 0 >> BDC (A) Tj EMC /P << /MCID 1 >> BDC (B) Tj EMC (C) Tj ET",
        &[(0, Tag::Heading(1)), (1, Tag::Paragraph)],
    );
    let tags: Vec<Tag> = found.iter().map(|(_, tag)| *tag).collect();
    assert_eq!(tags, [Tag::Heading(1), Tag::Paragraph, Tag::None]);
}

#[test]
fn a_nested_sequence_without_an_id_keeps_the_id_around_it() {
    let found = tagged_run(
        "BT /F1 10 Tf 10 100 Td /H2 << /MCID 4 >> BDC (A) Tj /Span BMC (B) Tj /Artifact BDC (C) Tj EMC EMC (D) Tj EMC (E) Tj ET",
        &[(4, Tag::Heading(2))],
    );
    let tags: Vec<Tag> = found.iter().map(|(_, tag)| *tag).collect();
    let heading = Tag::Heading(2);
    assert_eq!(tags, [heading, heading, heading, heading, Tag::None]);
}

#[test]
fn an_inner_id_wins_and_the_outer_id_comes_back_after_it() {
    let found = tagged_run(
        "BT /F1 10 Tf 10 100 Td /H1 << /MCID 0 >> BDC (A) Tj /P << /MCID 1 >> BDC (B) Tj EMC (C) Tj EMC ET",
        &[(0, Tag::Heading(1)), (1, Tag::Paragraph)],
    );
    let tags: Vec<Tag> = found.iter().map(|(_, tag)| *tag).collect();
    assert_eq!(tags, [Tag::Heading(1), Tag::Paragraph, Tag::Heading(1)]);
}

#[test]
fn an_id_looked_up_in_the_properties_resource_tags_its_glyphs() {
    let mut resources = resources(&[]);
    resources.insert(
        Name(b"Properties".to_vec()),
        Object::Dictionary(dict(&[(
            "MC0",
            Object::Dictionary(dict(&[("MCID", Object::Integer(7))])),
        )])),
    );
    let tags: HashMap<u32, Tag> = [(7, Tag::Heading(3))].into();
    let found = extract_page(
        &Objects(HashMap::new()),
        &[std::sync::Arc::from(
            b"BT /F1 10 Tf 10 100 Td /P /MC0 BDC (A) Tj EMC ET".to_vec(),
        )],
        &resources,
        &page(200.0, 200.0),
        &PageMarks {
            optional: &OptionalContent::default(),
            tags: Some(&tags),
            figures: None,
            annotations: None,
        },
        None,
        Vec::new(),
    )
    .unwrap();
    assert_eq!(found.chars[0].tag, Tag::Heading(3));
}

#[test]
fn a_form_does_not_take_the_id_of_the_sequence_it_is_drawn_in() {
    let objects: HashMap<u32, Object> = [(7, form("BT /F1 10 Tf 0 0 Td (F) Tj ET", &[]))].into();
    let tags: HashMap<u32, Tag> = [(0, Tag::Heading(1))].into();
    let resources = resources(&[(
        "X1",
        Object::Reference(ObjRef {
            number: 7,
            generation: 0,
        }),
    )]);
    let found = extract_page(
        &Objects(objects),
        &[std::sync::Arc::from(
            b"BT /F1 10 Tf 10 100 Td /H1 << /MCID 0 >> BDC (A) Tj ET /X1 Do BT (B) Tj ET EMC"
                .to_vec(),
        )],
        &resources,
        &page(200.0, 200.0),
        &PageMarks {
            optional: &OptionalContent::default(),
            tags: Some(&tags),
            figures: None,
            annotations: None,
        },
        None,
        Vec::new(),
    )
    .unwrap();
    let tags: Vec<(String, Tag)> = found
        .chars
        .iter()
        .map(|char| (char.text.to_string(), char.tag))
        .collect();
    assert_eq!(
        tags,
        [
            ("A".to_string(), Tag::Heading(1)),
            ("F".to_string(), Tag::None),
            ("B".to_string(), Tag::Heading(1)),
        ]
    );
}

#[test]
fn a_page_with_no_tags_leaves_every_glyph_untagged() {
    let found = run_with(
        HashMap::new(),
        "BT /F1 10 Tf 10 100 Td /H1 << /MCID 0 >> BDC (A) Tj EMC ET",
        &resources(&[]),
        &page(200.0, 200.0),
    );
    assert!(found.iter().all(|char| char.tag == Tag::None));
}

#[cfg(feature = "ocr")]
fn scans_with(objects: &[(&str, Object)], content: &str) -> Vec<ScanImage> {
    let table: HashMap<u32, Object> = objects
        .iter()
        .enumerate()
        .map(|(at, (_, object))| (at as u32 + 1, object.clone()))
        .collect();
    let named: Vec<(&str, Object)> = objects
        .iter()
        .enumerate()
        .map(|(at, (key, _))| (*key, reference(at as u32 + 1)))
        .collect();
    page_with(table, content, &resources(&named), &page(200.0, 100.0)).scans
}

#[cfg(feature = "ocr")]
#[test]
fn a_shown_image_is_kept_with_its_object_and_matrix() {
    let scans = scans_with(&[("Im1", image(&[]))], "q 150 0 0 90 20 5 cm /Im1 Do Q");
    assert_eq!(scans.len(), 1);
    assert_eq!(scans[0].entry, reference(1));
    assert_eq!(scans[0].ctm, [150.0, 0.0, 0.0, 90.0, 20.0, 5.0]);
}

#[cfg(feature = "ocr")]
#[test]
fn a_stencil_mask_and_an_image_in_a_form_are_kept_too() {
    let mask = image(&[("ImageMask", Object::Boolean(true))]);
    let drawn = form("q 2 0 0 2 1 1 cm /Im1 Do Q", &[]);
    let scans = scans_with(
        &[("Im1", mask), ("Fm1", drawn)],
        "q 50 0 0 50 10 10 cm /Fm1 Do Q",
    );
    assert_eq!(scans.len(), 1);
    assert_eq!(scans[0].ctm, [100.0, 0.0, 0.0, 100.0, 60.0, 60.0]);
}

#[cfg(feature = "ocr")]
#[test]
fn an_image_drawn_twice_is_kept_twice() {
    let scans = scans_with(
        &[("Im1", image(&[]))],
        "q 20 0 0 20 0 0 cm /Im1 Do Q q 20 0 0 20 50 0 cm /Im1 Do Q",
    );
    assert_eq!(scans.len(), 2);
}

#[cfg(feature = "ocr")]
#[test]
fn an_image_outside_the_page_or_the_clip_or_in_hidden_content_is_not_kept() {
    let outside = scans_with(&[("Im1", image(&[]))], "q 20 0 0 20 500 500 cm /Im1 Do Q");
    assert!(outside.is_empty());
    let clipped = scans_with(
        &[("Im1", image(&[]))],
        "0 0 10 10 re W n q 20 0 0 20 100 50 cm /Im1 Do Q",
    );
    assert!(clipped.is_empty());
    let mut resources = resources(&[("Im1", reference(1))]);
    resources.insert(
        Name(b"Properties".to_vec()),
        Object::Dictionary(dict(&[("L", reference(7))])),
    );
    let hidden = extract_page(
        &Objects([(1, image(&[])), ocg(7)].into_iter().collect()),
        &[Arc::from(
            &b"/OC /L BDC q 20 0 0 20 10 10 cm /Im1 Do Q EMC"[..],
        )],
        &resources,
        &page(200.0, 100.0),
        &PageMarks::untagged(&config(false, &[], &[7])),
        None,
        Vec::new(),
    )
    .unwrap();
    assert!(hidden.scans.is_empty());
}

#[cfg(feature = "ocr")]
#[test]
fn an_image_with_an_optional_content_group_that_is_off_is_not_kept() {
    let hidden = image(&[("OC", reference(7))]);
    let objects: HashMap<u32, Object> = [(1, hidden), ocg(7)].into_iter().collect();
    let found = extract_page(
        &Objects(objects),
        &[Arc::from(&b"q 20 0 0 20 10 10 cm /Im1 Do Q"[..])],
        &resources(&[("Im1", reference(1))]),
        &page(200.0, 100.0),
        &PageMarks::untagged(&config(false, &[], &[7])),
        None,
        Vec::new(),
    )
    .unwrap();
    assert!(found.scans.is_empty());
}

#[cfg(feature = "ocr")]
#[test]
fn the_images_kept_for_reading_are_capped() {
    let mut content = String::new();
    for _ in 0..MAX_SCANS + 20 {
        content.push_str("q 20 0 0 20 10 10 cm /Im1 Do Q ");
    }
    let scans = scans_with(&[("Im1", image(&[]))], &content);
    assert_eq!(scans.len(), MAX_SCANS);
}

#[cfg(feature = "ocr")]
fn inline_scans(content: &str, spaces: &[(&str, Object)]) -> Vec<ScanImage> {
    let mut found = resources(&[]);
    found.insert(
        Name(b"ColorSpace".to_vec()),
        Object::Dictionary(dict(spaces)),
    );
    let content = Arc::from(content.as_bytes());
    extract_page(
        &Objects(HashMap::new()),
        &[content],
        &found,
        &page(200.0, 100.0),
        &PageMarks::untagged(&config(false, &[], &[])),
        None,
        Vec::new(),
    )
    .unwrap()
    .scans
}

#[cfg(feature = "ocr")]
#[test]
fn an_inline_image_is_kept_with_its_bytes_expanded_dictionary_and_matrix() {
    let scans = inline_scans(
        "q 60 0 0 30 40 30 cm BI /W 2 /H 2 /BPC 8 /CS /G /F /AHx ID 00 ff 00 ff> EI Q",
        &[],
    );
    assert_eq!(scans.len(), 1);
    assert_eq!(scans[0].ctm, [60.0, 0.0, 0.0, 30.0, 40.0, 30.0]);
    let Object::Stream(stream) = &scans[0].entry else {
        panic!("{:?}", scans[0].entry);
    };
    assert!(stream.raw.starts_with(b"00 ff 00 ff>"));
    assert_eq!(stream.dict.get("Width"), Some(&Object::Integer(2)));
    assert_eq!(
        stream.dict.get("ColorSpace"),
        Some(&Object::Name(Name(b"DeviceGray".to_vec())))
    );
    assert_eq!(
        stream.dict.get("Filter"),
        Some(&Object::Name(Name(b"ASCIIHexDecode".to_vec())))
    );
}

#[cfg(feature = "ocr")]
#[test]
fn an_inline_image_takes_a_named_color_space_from_the_resources() {
    let space = Object::Array(vec![
        Object::Name(Name(b"Indexed".to_vec())),
        Object::Name(Name(b"DeviceRGB".to_vec())),
        Object::Integer(1),
        Object::String(vec![0, 0, 0, 255, 255, 255]),
    ]);
    let scans = inline_scans(
        "q 20 0 0 20 10 10 cm BI /W 1 /H 1 /BPC 8 /CS /Cs1 ID \x01 EI Q",
        &[("Cs1", space.clone())],
    );
    let Object::Stream(stream) = &scans[0].entry else {
        panic!("no stream");
    };
    assert_eq!(stream.dict.get("ColorSpace"), Some(&space));
}

#[cfg(feature = "ocr")]
#[test]
fn an_inline_jbig2_image_is_not_kept() {
    let scans = inline_scans(
        "q 20 0 0 20 10 10 cm BI /W 8 /H 8 /BPC 1 /CS /G /F /JBIG2Decode ID abcdefgh EI Q",
        &[],
    );
    assert!(scans.is_empty());
}

#[cfg(feature = "ocr")]
#[test]
fn an_inline_image_outside_the_page_or_the_clip_is_not_kept() {
    let image = "BI /W 1 /H 1 /BPC 8 /CS /G ID \x01 EI";
    assert!(inline_scans(&format!("q 20 0 0 20 500 500 cm {image} Q"), &[]).is_empty());
    assert!(
        inline_scans(
            &format!("0 0 10 10 re W n q 20 0 0 20 100 50 cm {image} Q"),
            &[]
        )
        .is_empty()
    );
}

#[cfg(feature = "ocr")]
#[test]
fn the_inline_images_kept_for_reading_are_capped() {
    let image = "q 20 0 0 20 10 10 cm BI /W 1 /H 1 /BPC 8 /CS /G ID \x01 EI Q ";
    let scans = inline_scans(&image.repeat(MAX_SCANS + 20), &[]);
    assert_eq!(scans.len(), MAX_SCANS);
}

#[test]
fn a_glyph_placed_by_a_mirrored_matrix_is_marked_mirrored() {
    let flags =
        |content: &str| -> Vec<bool> { run(content).iter().map(|char| char.mirrored).collect() };
    assert_eq!(
        flags("BT /F1 10 Tf -1 0 0 1 100 50 Tm (AB) Tj ET"),
        [true, true]
    );
    assert_eq!(flags("BT /F1 10 Tf -100 Tz 100 50 Td (A) Tj ET"), [true]);
    assert_eq!(flags("BT /F1 10 Tf 1 0 0 -1 100 50 Tm (A) Tj ET"), [true]);
    assert_eq!(flags("BT /F1 10 Tf 100 50 Td (A) Tj ET"), [false]);
    assert_eq!(flags("BT /F1 -10 Tf 100 50 Td (A) Tj ET"), [false]);
    assert_eq!(flags("BT /F1 10 Tf -1 0 0 -1 100 50 Tm (A) Tj ET"), [false]);
    assert_eq!(
        flags("BT /F1 10 Tf -100 Tz -1 0 0 1 100 50 Tm (A) Tj ET"),
        [false]
    );
}
