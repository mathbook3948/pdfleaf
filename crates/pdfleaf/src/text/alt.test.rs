use super::*;

#[test]
fn plain_bytes_read_as_pdf_doc_encoding() {
    assert_eq!(decode(b"Chart of sales"), "Chart of sales");
    assert_eq!(decode(&[0x80, 0x20, 0xE9, 0xA0]), "\u{2022} \u{E9}\u{20AC}");
    assert_eq!(decode(&[0x18, 0x1F]), "\u{2D8}\u{2DC}");
}

#[test]
fn a_byte_order_mark_picks_utf_16_or_utf_8() {
    assert_eq!(decode(&[0xFE, 0xFF, 0x00, 0x41, 0x4E, 0x2D]), "A\u{4E2D}");
    assert_eq!(decode(&[0xFF, 0xFE, 0x41, 0x00]), "A");
    assert_eq!(decode(&[0xEF, 0xBB, 0xBF, 0xE4, 0xB8, 0xAD]), "\u{4E2D}");
}

#[test]
fn a_lone_surrogate_and_an_odd_byte_are_not_fatal() {
    assert_eq!(
        decode(&[0xFE, 0xFF, 0xD8, 0x00, 0x00, 0x41, 0x00]),
        "\u{FFFD}A"
    );
}

#[test]
fn text_is_set_on_one_line() {
    assert_eq!(one_line(b"  a\r\nb\t\tc\x00d  "), "a b c d");
    assert_eq!(one_line(b" \n\t "), "");
}
