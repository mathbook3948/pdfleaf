fn assemble(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        file.extend_from_slice(body);
        file.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = file.len();
    file.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    file.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    file
}

fn korean_page(encoding: &str, ordering: &str, shown: &[u8]) -> String {
    let hex: String = shown.iter().map(|byte| format!("{byte:02X}")).collect();
    let content = format!("BT /F1 12 Tf 72 700 Td <{hex}> Tj ET");
    let font = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /Batang /Encoding /{encoding} /DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Batang /CIDSystemInfo << /Registry (Adobe) /Ordering ({ordering}) /Supplement 9 >> /DW 1000 >>] >>"
    );
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        font.into_bytes(),
    ];
    let document = pdfleaf::Document::from_bytes(assemble(&objects)).unwrap();
    document.markdown(0..=0).unwrap()
}

#[test]
fn an_adobe_kr_font_without_to_unicode_gives_the_text_of_its_identifiers() {
    let markdown = korean_page("Identity-H", "KR", &[0x0B, 0x13, 0x01, 0x61, 0x07, 0x5F]);
    assert!(markdown.contains("한국어"), "{markdown}");
}

#[test]
fn a_utf8_encoding_cmap_gives_the_text_of_its_bytes() {
    let shown = "한글 \u{20087}".as_bytes();
    let markdown = korean_page("UniKS-UTF8-H", "Korea1", shown);
    assert!(markdown.contains("한글 \u{20087}"), "{markdown}");
}

#[test]
fn malformed_utf8_does_not_stop_the_text_around_it() {
    let mut shown = b"A".to_vec();
    shown.extend([0xED, 0xA0, 0x80, 0xFF, 0xE1]);
    shown.extend("한글".as_bytes());
    let markdown = korean_page("UniKS-UTF8-H", "Korea1", &shown);
    assert!(markdown.contains('A'), "{markdown}");
    assert!(markdown.contains("한글"), "{markdown}");
}
