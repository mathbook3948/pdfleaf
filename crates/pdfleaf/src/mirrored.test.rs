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

#[test]
fn mirrored_text_above_plain_text_reads_first() {
    let text = read(
        "BT /F1 12 Tf -1 0 0 1 540 700 Tm (Mirrored on top of the plain line, right anchored) \
         Tj ET \
         BT /F1 12 Tf 1 0 0 1 100 600 Tm (Normal text below the mirrored line, running wide) Tj ET",
    );
    assert_eq!(
        text,
        "Mirrored on top of the plain line, right anchored\n\n\
         Normal text below the mirrored line, running wide"
    );
}

#[test]
fn mirrored_text_clear_of_the_plain_text_in_x_reads_as_a_column_of_its_own() {
    let text = read(
        "BT /F1 12 Tf -1 0 0 1 400 700 Tm (Mirrored on top) Tj ET \
         BT /F1 12 Tf 1 0 0 1 100 600 Tm (Normal text below) Tj ET",
    );
    assert_eq!(text, "Normal text below\n\nMirrored on top");
}

#[test]
fn a_mirrored_paragraph_reads_between_the_plain_text_around_it() {
    let text = read(
        "BT /F1 12 Tf 100 700 Td (Normal before the mirrored paragraph, running wide) Tj ET \
         BT /F1 12 Tf 14 TL -100 Tz 540 500 Td \
         (First mirrored line of a right anchored text) Tj T* \
         (Second mirrored line of a right anchored text) Tj ET \
         BT /F1 12 Tf 100 Tz 100 300 Td (Normal after the mirrored paragraph, running wide) Tj ET",
    );
    assert_eq!(
        text,
        "Normal before the mirrored paragraph, running wide\n\n\
         First mirrored line of a right anchored text Second mirrored line of a right anchored \
         text\n\nNormal after the mirrored paragraph, running wide"
    );
}

#[test]
fn a_mirrored_line_in_the_second_column_stays_in_that_column() {
    let mut content = String::new();
    for (at, word) in ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"]
        .iter()
        .enumerate()
    {
        let y = 740 - 20 * at;
        content += &format!(
            "BT /F1 12 Tf 72 {y} Td (Column A {word} line of running prose text) Tj ET \
             BT /F1 12 Tf 320 {y} Td (Column B {word} line of running prose text) Tj ET "
        );
    }
    content += "BT /F1 12 Tf -1 0 0 1 540 680 Tm (Flipped inside B) Tj ET";
    let text = read(&content);
    let flipped = text.find("Flipped inside B").unwrap();
    let last_a = text.find("Column A foxtrot").unwrap();
    let first_b = text.find("Column B alpha").unwrap();
    assert!(last_a < first_b && first_b < flipped, "{text}");
}

#[test]
fn a_vertically_flipped_footer_line_reads_after_the_body() {
    let text = read(
        "BT /F1 12 Tf 100 700 Td (Body text above) Tj ET \
         BT /F1 12 Tf 1 0 0 -1 100 40 Tm (Flipped footer line) Tj ET",
    );
    assert_eq!(text, "Body text above\n\nFlipped footer line");
}

#[test]
fn a_quarter_turned_stamp_keeps_its_place_after_the_body() {
    let text = read(
        "BT /F1 12 Tf 100 700 Td (Body text above) Tj ET \
         BT /F1 12 Tf 0 1 -1 0 30 300 Tm (Stamp) Tj ET",
    );
    assert_eq!(text, "Body text above\n\nStamp");
}

#[test]
fn a_mirrored_line_keeps_its_baseline_with_plain_text_beside_it() {
    let text = read(
        "BT /F1 12 Tf 72 700 Td (Left side) Tj ET \
         BT /F1 12 Tf -1 0 0 1 540 700 Tm (Right side) Tj ET",
    );
    assert_eq!(text, "Left side\n\nRight side");
}

#[test]
fn a_centered_mirrored_line_reads_between_two_full_width_lines() {
    let text = read(
        "BT /F1 12 Tf 72 700 Td (A full width line of plain text that spans the whole page here) \
         Tj ET \
         BT /F1 12 Tf -1 0 0 1 330 650 Tm (Centered flip) Tj ET \
         BT /F1 12 Tf 72 600 Td (Another full width line of plain text that spans the page) Tj ET",
    );
    let flipped = text.find("Centered flip").unwrap();
    assert!(text.find("A full").unwrap() < flipped, "{text}");
    assert!(flipped < text.find("Another full").unwrap(), "{text}");
}
