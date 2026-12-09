use super::super::PageGeometry;
use super::super::extract_page;
use super::*;
use crate::Document;
use crate::error::Result;
use crate::hostile::assemble;
use crate::hostile::stream_object;
use crate::syntax::lexer::Lexer;
use crate::syntax::object::Stream;
use crate::syntax::parser::parse_object;
use crate::text::Direction;
use crate::text::PageContent;
use crate::text::optional::OptionalContent;
use std::collections::HashMap;
use std::sync::Arc;

const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const FORM: &str =
    "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> >>";
const ACRO: &str = "/AcroForm << /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >>";

fn file(catalog: &str, widgets: &[&str], extra: &[Vec<u8>]) -> Vec<u8> {
    let numbers: String = (0..widgets.len())
        .map(|index| format!("{} 0 R ", 6 + index))
        .collect();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [{numbers}] >>").into_bytes(),
        stream_object("", "BT ET"),
        HELVETICA.as_bytes().to_vec(),
    ];
    objects.extend(widgets.iter().map(|widget| widget.as_bytes().to_vec()));
    objects.extend(extra.iter().cloned());
    assemble(&objects)
}

fn read(bytes: Vec<u8>) -> String {
    Document::from_bytes(bytes).unwrap().markdown(..).unwrap()
}

fn text_widget(extra: &str) -> String {
    format!("<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [100 700 200 720] {extra} >>")
}

fn appearance(content: &str) -> Vec<u8> {
    stream_object(FORM, content)
}

const FILLED: &str = "BT /F1 12 Tf 2 5 Td (Filled) Tj ET";

fn count(text: &str, word: &str) -> usize {
    text.matches(word).count()
}

#[test]
fn a_text_field_shows_the_text_its_appearance_draws() {
    let bytes = file(
        "",
        &[&text_widget("/V (Filled) /AP << /N 7 0 R >>")],
        &[appearance(FILLED)],
    );
    assert_eq!(count(&read(bytes), "Filled"), 1);
}

#[test]
fn an_appearance_that_holds_no_text_gives_way_to_the_value() {
    let bytes = file(
        ACRO,
        &[&text_widget("/V (Typed) /AP << /N 7 0 R >>")],
        &[appearance("/Tx BMC EMC")],
    );
    assert_eq!(count(&read(bytes), "Typed"), 1);
}

#[test]
fn a_field_with_only_a_value_places_it_through_the_default_appearance() {
    let bytes = file(ACRO, &[&text_widget("/V (Typed here)")], &[]);
    assert_eq!(count(&read(bytes), "Typed here"), 1);
}

#[test]
fn a_value_is_read_from_the_parent_field() {
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [100 700 200 720] /Parent 7 0 R >>";
    let parent = b"<< /FT /Tx /V (Inherited) /DA (/Helv 9 Tf 0 g) >>".to_vec();
    assert_eq!(
        count(&read(file(ACRO, &[widget], &[parent])), "Inherited"),
        1
    );
}

#[test]
fn a_value_without_a_font_to_draw_it_in_is_left_out() {
    let bytes = file("", &[&text_widget("/V (Typed)")], &[]);
    assert_eq!(count(&read(bytes), "Typed"), 0);
}

#[test]
fn a_password_field_shows_nothing() {
    let widget = text_widget("/Ff 8192 /V (secret) /AP << /N 7 0 R >>");
    let bytes = file(
        ACRO,
        &[&widget],
        &[appearance("BT /F1 12 Tf 2 5 Td (******) Tj ET")],
    );
    let text = read(bytes);
    assert_eq!(count(&text, "secret") + count(&text, "******"), 0);
}

#[test]
fn a_push_button_caption_is_left_out_and_a_check_box_draws_only_its_mark() {
    let button = "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /Rect [10 10 90 30] /AP << /N 8 0 R >> >>";
    let boxed = "<< /Type /Annot /Subtype /Widget /FT /Btn /V /Yes /AS /Off /Rect [10 40 30 60] /AP << /N << /Yes 9 0 R /Off 10 0 R >> >> >>";
    let caption = appearance("BT /F1 12 Tf 2 5 Td (Submit) Tj ET");
    let on = appearance("BT /F1 12 Tf 2 5 Td (X) Tj ET");
    let off = appearance("");
    let text = read(file("", &[button, boxed], &[caption, on, off]));
    assert_eq!(count(&text, "Submit") + count(&text, "X"), 0);
    let checked = boxed
        .replace("/AS /Off", "/AS /Yes")
        .replace("/Yes 9 0 R /Off 10 0 R", "/Yes 8 0 R /Off 9 0 R");
    let on = appearance("BT /F1 12 Tf 2 5 Td (X) Tj ET");
    let text = read(file("", &[&checked], &[appearance(""), on, appearance("")]));
    assert_eq!(count(&text, "X"), 1);
}

#[test]
fn hidden_and_no_view_widgets_show_nothing_but_a_print_only_one_does() {
    for (flags, shown) in [(2, 0), (32, 0), (4, 1), (0, 1)] {
        let widget = text_widget(&format!("/F {flags} /AP << /N 7 0 R >>"));
        let text = read(file("", &[&widget], &[appearance(FILLED)]));
        assert_eq!(count(&text, "Filled"), shown, "flags {flags}");
    }
}

#[test]
fn a_widget_in_a_layer_that_is_off_shows_nothing() {
    let catalog = "/OCProperties << /OCGs [8 0 R] /D << /OFF [8 0 R] >> >>";
    let widget = text_widget("/OC 8 0 R /AP << /N 7 0 R >>");
    let layer = b"<< /Type /OCG /Name (Off) >>".to_vec();
    let text = read(file(catalog, &[&widget], &[appearance(FILLED), layer]));
    assert_eq!(count(&text, "Filled"), 0);
}

#[test]
fn free_text_and_stamp_appearances_show_their_text_and_links_do_not() {
    let free = "<< /Type /Annot /Subtype /FreeText /Rect [100 700 200 720] /AP << /N 9 0 R >> >>";
    let stamp = "<< /Type /Annot /Subtype /Stamp /Rect [100 600 200 620] /AP << /N 10 0 R >> >>";
    let link = "<< /Type /Annot /Subtype /Link /Rect [100 500 200 520] /AP << /N 11 0 R >> >>";
    let draw = |word: &str| appearance(&format!("BT /F1 12 Tf 2 5 Td ({word}) Tj ET"));
    let text = read(file(
        "",
        &[free, stamp, link],
        &[draw("Note"), draw("Seal"), draw("Skip")],
    ));
    assert_eq!(count(&text, "Note") + count(&text, "Seal"), 2);
    assert_eq!(count(&text, "Skip"), 0);
}

#[test]
fn a_free_text_set_at_an_angle_is_read_as_a_line_and_never_a_heading() {
    let free = "<< /Type /Annot /Subtype /FreeText /Rect [100 400 300 600] /AP << /N 7 0 R >> >>";
    let tilted = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Matrix [0.866 0.5 -0.5 0.866 0 0] /Resources << /Font << /F1 5 0 R >> >>",
        "BT /F1 24 Tf 2 5 Td (Tilted note) Tj ET",
    );
    let text = read(file("", &[free], &[tilted]));
    assert_eq!(count(&text, "Tilted note"), 1, "{text}");
    assert!(!text.contains('#'), "{text}");
}

#[test]
fn an_appearance_that_draws_itself_is_skipped_and_the_page_still_reads() {
    let looping = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> /XObject << /Me 7 0 R >> >>",
        "/Me Do BT /F1 12 Tf 2 5 Td (Once) Tj ET",
    );
    let text = read(file("", &[&text_widget("/AP << /N 7 0 R >>")], &[looping]));
    assert_eq!(count(&text, "Once"), 1);
}

#[test]
fn a_huge_appearance_ends_the_annotations_and_keeps_the_page() {
    let text = read(crate::hostile::widgets_sharing_appearance_of(1, 100 << 20));
    assert_eq!(count(&text, "Hello damaged world"), 1);
}

#[test]
fn widgets_sharing_one_large_appearance_leave_the_body_text_when_the_budget_runs_out() {
    let text = read(crate::hostile::widgets_sharing_appearance_of(4, 33 << 20));
    assert_eq!(count(&text, "Hello damaged world"), 1);
    assert_eq!(count(&text, "Filled"), 1);
}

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
        Ok(stream.raw.to_vec())
    }
}

fn parsed(text: &str) -> Object {
    parse_object(&mut Lexer::new(text.as_bytes(), 0)).unwrap()
}

fn form_stream(dict: &str, content: &str) -> Object {
    let Object::Dictionary(mut entries) = parsed(dict) else {
        unreachable!()
    };
    entries.insert(Name(b"Subtype".to_vec()), parsed("/Form"));
    Object::Stream(Stream {
        dict: entries,
        raw: Arc::from(content.as_bytes()),
    })
}

fn placed(widget: &str, appearance: Option<(&str, &str)>, rotate: i64) -> PageContent {
    let mut objects = HashMap::new();
    objects.insert(5, parsed(HELVETICA));
    objects.insert(6, parsed(widget));
    if let Some((dict, content)) = appearance {
        objects.insert(7, form_stream(dict, content));
    }
    let catalog = parsed(&format!("<< /Type /Catalog {ACRO} >>"));
    let acro = AcroForm::read(&Objects(objects.clone()), catalog.as_dictionary().unwrap());
    let annotations = parsed("[6 0 R]");
    let forms = PageForms {
        annotations: Some(&annotations),
        form: &acro,
    };
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate,
    };
    extract_page(
        &Objects(objects),
        &[Arc::from(&b""[..])],
        &Dictionary::new(),
        &geometry,
        &OptionalContent::default(),
        Some(&forms),
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn an_appearance_is_mapped_from_its_box_onto_the_rectangle() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 200 90] /AP << /N 7 0 R >> >>";
    let content = placed(
        widget,
        Some((
            "<< /BBox [0 0 50 10] /Resources << /Font << /F1 5 0 R >> >> >>",
            "BT /F1 10 Tf 0 0 Td (A) Tj ET",
        )),
        0,
    );
    let glyph = &content.chars[0];
    assert!((glyph.origin_x - 100.0).abs() < 1e-6, "{}", glyph.origin_x);
    assert!((glyph.origin_y - 50.0).abs() < 1e-6, "{}", glyph.origin_y);
    assert!((glyph.size - 40.0).abs() < 1e-6, "{}", glyph.size);
}

#[test]
fn an_appearance_matrix_turns_the_text_to_run_upward() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 120 150] /AP << /N 7 0 R >> >>";
    let dict =
        "<< /BBox [0 0 100 20] /Matrix [0 1 -1 0 0 0] /Resources << /Font << /F1 5 0 R >> >> >>";
    let content = placed(widget, Some((dict, "BT /F1 10 Tf 0 0 Td (AB) Tj ET")), 0);
    assert_eq!(content.chars.len(), 2);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Upward)
    );
    assert!(content.chars[1].origin_y > content.chars[0].origin_y);
}

#[test]
fn a_value_in_a_rotated_widget_runs_upward() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /MK << /R 90 >> /Rect [100 50 120 150] >>";
    let content = placed(widget, None, 0);
    assert_eq!(content.chars.len(), 2);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Upward)
    );
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.x0 >= 100.0 && glyph.x1 <= 120.0)
    );
}

#[test]
fn a_page_rotation_carries_the_widget_text_with_it() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /Rect [100 50 200 70] >>";
    let content = placed(widget, None, 90);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Downward)
    );
}

#[test]
fn a_right_aligned_value_ends_at_the_right_edge() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /Q 2 /Rect [100 50 200 70] >>";
    let content = placed(widget, None, 0);
    let last = content.chars.last().unwrap();
    assert!((last.x1 - 198.0).abs() < 1e-6, "{}", last.x1);
}

#[test]
fn a_multiline_value_wraps_to_the_width_of_the_widget() {
    let widget =
        "<< /Subtype /Widget /FT /Tx /Ff 4096 /V (aaaa bbbb cccc dddd) /Rect [100 50 140 150] >>";
    let content = placed(widget, None, 0);
    let mut rows: Vec<i64> = content
        .chars
        .iter()
        .map(|glyph| glyph.origin_y.round() as i64)
        .collect();
    rows.dedup();
    assert!(rows.len() >= 3, "{rows:?}");
}

#[test]
fn the_value_of_a_field_is_read_as_utf_16_when_it_says_so() {
    assert_eq!(
        decode_text(&[0xfe, 0xff, 0x00, 0x41, 0x00, 0xe9]),
        "A\u{e9}"
    );
    assert_eq!(decode_text(b"plain"), "plain");
}

#[test]
fn parents_that_loop_are_followed_a_bounded_number_of_steps() {
    let widget = "<< /Subtype /Widget /Rect [100 50 200 70] /Parent 7 0 R >>";
    let objects: HashMap<u32, Object> = [
        (5, parsed(HELVETICA)),
        (6, parsed(widget)),
        (7, parsed("<< /Parent 7 0 R >>")),
    ]
    .into();
    let annotation = parsed(widget);
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate: 0,
    };
    let optional = OptionalContent::default();
    let resolver = Objects(objects);
    let interpreter = Interpreter::new(&resolver, &optional, &geometry, Vec::new());
    let mut nodes = HashMap::new();
    let found = interpreter.attributes_of(annotation.as_dictionary().unwrap(), 0, &mut nodes);
    assert!(found.field.is_none());
    assert_eq!(nodes.len(), 1);
}

#[test]
fn a_parent_shared_by_many_widgets_is_read_once() {
    let objects: HashMap<u32, Object> = [
        (7, parsed("<< /FT /Tx /Ff 4096 /Q 1 /V (kept) >>")),
        (8, parsed("<< /Parent 7 0 R /Q 2 >>")),
    ]
    .into();
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate: 0,
    };
    let optional = OptionalContent::default();
    let resolver = Objects(objects);
    let interpreter = Interpreter::new(&resolver, &optional, &geometry, Vec::new());
    let mut nodes = HashMap::new();
    let widget = parsed("<< /Subtype /Widget /Parent 8 0 R >>");
    let first = interpreter.attributes_of(widget.as_dictionary().unwrap(), 0, &mut nodes);
    let counted = crate::work::measure(|| {
        let again = interpreter.attributes_of(widget.as_dictionary().unwrap(), 0, &mut nodes);
        assert_eq!(again.quadding, Some(2));
    })
    .1;
    assert_eq!(first.field, Some(Field::Text));
    assert_eq!(first.flags, Some(4096));
    assert_eq!(first.quadding, Some(2));
    assert_eq!(nodes.len(), 2);
    assert!(counted <= 4, "{counted}");
}
