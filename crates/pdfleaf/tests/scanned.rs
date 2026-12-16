use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn markdown(name: &str) -> String {
    pdfleaf::Document::open(fixture(name))
        .unwrap()
        .markdown(..)
        .unwrap()
}

#[cfg(feature = "ocr")]
const SENTENCES: [&str; 3] = [
    "The harvest report covers the",
    "Apples ripened early because summer stayed warm,",
    "while pears needed another fortnight of sunshine",
];

#[cfg(feature = "ocr")]
#[test]
fn a_group_4_scan_reads_as_its_text() {
    let text = markdown("scanned-g4.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_four_line_group_4_scan_drawn_with_a_half_turn_reads_as_its_text() {
    let text = markdown("scanned-g4-turned.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-g4.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn a_gray_flate_scan_reads_as_its_text() {
    let text = markdown("scanned-gray.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_jpeg_scan_under_flate_reads_as_its_text() {
    let text = markdown("scanned-jpeg.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_jbig2_scan_with_globals_reads_as_its_text() {
    let text = markdown("scanned-jbig2.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_generic_region_jbig2_scan_reads_as_its_text() {
    let text = markdown("scanned-jbig2-generic.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn an_inline_group_4_scan_reads_as_its_text() {
    let text = markdown("scanned-inline.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-g4.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn a_scan_cut_into_inline_strips_reads_as_its_text_whole() {
    let text = markdown("scanned-strips.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-gray.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn a_scan_cut_into_image_objects_reads_as_its_text_whole() {
    let text = markdown("scanned-xstrips.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-gray.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn image_objects_of_flate_and_jpeg_strips_read_as_one_page() {
    let text = markdown("scanned-xstrips-mixed.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_scan_drawn_with_a_negative_d_reads_as_the_page_it_shows() {
    let text = markdown("scanned-gray-flipped.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-gray.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn a_scan_drawn_with_a_negative_a_reads_as_the_page_it_shows() {
    let text = markdown("scanned-gray-mirrored.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-gray.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn inline_strips_drawn_with_a_negative_d_read_as_the_page_they_show() {
    let text = markdown("scanned-strips-flipped.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
    assert_eq!(text, markdown("scanned-gray.pdf"));
}

#[cfg(feature = "ocr")]
#[test]
fn a_scan_keeps_its_lines_in_reading_order() {
    let text = markdown("scanned-g4.pdf");
    let first = text.find("harvest").unwrap();
    let second = text.find("Apples").unwrap();
    let third = text.find("pears").unwrap();
    assert!(first < second && second < third, "{text}");
}

#[cfg(not(feature = "ocr"))]
#[test]
fn without_the_ocr_feature_a_scan_has_no_text() {
    for name in [
        "scanned-g4.pdf",
        "scanned-gray.pdf",
        "scanned-jpeg.pdf",
        "scanned-jpx.pdf",
        "scanned-jbig2.pdf",
        "scanned-jbig2-generic.pdf",
        "scanned-inline.pdf",
        "scanned-strips.pdf",
        "scanned-xstrips.pdf",
        "scanned-xstrips-mixed.pdf",
    ] {
        assert_eq!(markdown(name).trim(), "<!-- page 1 -->", "{name}");
    }
}

#[cfg(feature = "ocr")]
#[test]
fn a_jpeg_2000_scan_reads_as_its_text() {
    let text = markdown("scanned-jpx.pdf");
    for sentence in SENTENCES {
        assert!(text.contains(sentence), "{sentence} not in\n{text}");
    }
}
