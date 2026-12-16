use crate::Document;
use crate::hostile::stream_object;
use crate::hostile::type3_font;
use crate::hostile::with_objects;

fn read(content: &str) -> String {
    let file = with_objects(|objects| objects[3] = stream_object("", content));
    Document::from_bytes(file)
        .unwrap()
        .markdown(..)
        .unwrap()
        .replace("<!-- page 1 -->", "")
        .trim()
        .to_string()
}

#[test]
fn lines_under_a_mirrored_matrix_read_top_to_bottom() {
    let text = read(
        "BT /F1 12 Tf 14 TL -1 0 0 1 300 700 Tm (First line here) Tj T* (Second line here) Tj ET",
    );
    assert_eq!(text, "First line here Second line here");
}

#[test]
fn lines_under_a_negative_horizontal_scale_read_top_to_bottom() {
    let text = read(
        "BT /F1 12 Tf 14 TL -100 Tz 300 700 Td (First line here) Tj T* (Second line here) Tj ET",
    );
    assert_eq!(text, "First line here Second line here");
}

#[test]
fn a_half_turned_paragraph_keeps_reading_as_it_did() {
    let text = read(
        "BT /F1 12 Tf 14 TL -1 0 0 -1 300 700 Tm (First line here) Tj T* (Second line here) Tj \
         T* (Third line here) Tj ET",
    );
    assert_eq!(text, "First line here Second line here Third line here");
}

#[test]
fn lines_under_a_vertical_flip_read_in_their_own_order() {
    let text = read(
        "BT /F1 12 Tf 14 TL 1 0 0 -1 300 700 Tm (First line here) Tj T* (Second line here) Tj ET",
    );
    assert_eq!(text, "First line here Second line here");
}

#[test]
fn lines_under_a_tilted_mirrored_matrix_read_top_to_bottom() {
    let text = read(
        "BT /F1 12 Tf 14 TL 0.866 0.5 0.5 -0.866 300 400 Tm (First line here) Tj T* \
         (Second line here) Tj ET",
    );
    assert_eq!(text, "First line here Second line here");
}

#[test]
fn a_flipped_text_matrix_over_a_type3_font_keeps_the_order_of_the_page() {
    let glyph = stream_object("", "40 0 0 -14 38 58 d1 q 0 0 40 72 re f Q");
    let mut objects = type3_font(&[("a", glyph.clone()), ("b", glyph)], "[0 -14 40 58]");
    let font = String::from_utf8(objects[4].clone()).unwrap().replace(
        "/FontMatrix [1 0 0 1 0 0]",
        "/FontMatrix [0.01 0 0 -0.01 0 0]",
    );
    objects[4] = font.into_bytes();
    objects[3] = stream_object(
        "",
        "BT /F1 12 Tf 14 TL 1 0 0 -1 100 700 Tm (ab) Tj 0 14 Td (ba) Tj ET",
    );
    let text = Document::from_bytes(crate::hostile::assemble(&objects))
        .unwrap()
        .markdown(..)
        .unwrap();
    let first = text.find("ab").unwrap();
    let second = text.find("ba").unwrap();
    assert!(first < second, "{text}");
}
