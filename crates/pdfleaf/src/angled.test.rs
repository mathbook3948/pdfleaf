use crate::Document;
use crate::hostile::stream_object;
use crate::hostile::turned;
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
fn a_line_at_any_angle_reads_as_a_line() {
    for angle in [30.0, 45.0, -60.0, 135.0, 200.0] {
        let text = read(&format!(
            "BT /F1 12 Tf {} (Hello tilted world) Tj ET",
            turned(angle, 300.0, 400.0)
        ));
        assert_eq!(text, "Hello tilted world", "at {angle}");
    }
}

#[test]
fn a_line_shown_word_by_word_reads_as_a_line() {
    let text = read(&format!(
        "BT /F1 12 Tf {} (Hello) Tj ( ) Tj (tilted) Tj ( ) Tj (world) Tj ET",
        turned(45.0, 300.0, 400.0)
    ));
    assert_eq!(text, "Hello tilted world");
}

#[test]
fn lines_at_one_angle_join_into_a_paragraph() {
    let text = read(&format!(
        "BT /F1 12 Tf {} (First line of the text) Tj {} (second line of the text) Tj ET",
        turned(30.0, 200.0, 300.0),
        turned(30.0, 200.0 + 14.0 * 0.5, 300.0 - 14.0 * 0.866_025_4)
    ));
    assert_eq!(text, "First line of the text second line of the text");
}

#[test]
fn a_diagonal_watermark_reads_after_the_body_and_is_no_heading() {
    let text = read(&format!(
        "BT /F1 12 Tf 72 700 Td (The body text runs along the page) Tj 0 -14 Td (and carries on to a second line) Tj ET \
         BT /F1 90 Tf {} (DRAFT) Tj ET",
        turned(45.0, 150.0, 250.0)
    ));
    assert_eq!(
        text,
        "The body text runs along the page and carries on to a second line\n\nDRAFT"
    );
}

#[test]
fn text_along_an_arc_shown_one_glyph_per_matrix_is_left_out() {
    let mut content = String::from("BT /F1 14 Tf\n");
    for (at, letter) in "CURVEDLABEL".chars().enumerate() {
        let angle = 20.0 + 4.0 * at as f64;
        content.push_str(&format!(
            "{} ({letter}) Tj\n",
            turned(
                angle,
                200.0 + 12.0 * at as f64,
                300.0 + at as f64 * at as f64
            )
        ));
    }
    content.push_str("ET");
    assert_eq!(read(&content), "");
}

#[test]
fn an_arc_does_not_take_the_text_beside_it_along() {
    let mut content = String::from("BT /F1 12 Tf 72 700 Td (Plain body text) Tj ET BT /F1 14 Tf\n");
    for (at, letter) in "ARC".chars().enumerate() {
        content.push_str(&format!(
            "{} ({letter}) Tj\n",
            turned(25.0 + 7.0 * at as f64, 200.0 + 12.0 * at as f64, 300.0)
        ));
    }
    content.push_str("ET");
    assert_eq!(read(&content), "Plain body text");
}

#[test]
fn text_near_a_quarter_turn_keeps_its_frame() {
    let text = read(&format!(
        "BT /F1 12 Tf {} (Sideways caption) Tj ET",
        turned(92.0, 300.0, 100.0)
    ));
    assert_eq!(text, "Sideways caption");
}
