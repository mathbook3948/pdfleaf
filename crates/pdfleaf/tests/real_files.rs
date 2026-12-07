use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn a_report_keeps_its_headings_lists_and_reading_order() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    assert_eq!(document.page_count(), 2);
    let markdown = document.page(0).unwrap().markdown();
    assert!(markdown.starts_with("# Quarterly Report\n"), "{markdown}");
    assert!(markdown.contains("## Findings\n"), "{markdown}");
    assert!(
        markdown.contains("- The first finding, written plainly.\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n1. Open the file.\n2. Read the pages."),
        "{markdown}"
    );
    assert!(
        document
            .page(1)
            .unwrap()
            .markdown()
            .contains("Page two starts here"),
        "second page"
    );
}

#[test]
fn two_columns_read_down_each_column() {
    let document = pdfleaf::Document::open(fixture("two-columns.pdf")).unwrap();
    let text = document.page(0).unwrap().text();
    let left = text.find("Left column first paragraph").unwrap();
    let left_last = text.find("Left column last paragraph").unwrap();
    let right = text.find("Right column first paragraph").unwrap();
    assert!(left < left_last && left_last < right, "{text}");
}

#[test]
fn a_whole_document_is_one_markdown_string_with_page_markers() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    assert!(markdown.starts_with("<!-- page 1 -->\n"), "{markdown}");
    assert!(markdown.contains("\n<!-- page 2 -->\n"), "{markdown}");
}

#[test]
fn every_heading_of_the_report_is_marked_up() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert!(markdown.contains("Numbered steps"), "{markdown}");
    let heading = markdown
        .lines()
        .find(|line| line.contains("Numbered steps"))
        .unwrap();
    assert!(heading.starts_with('#'), "{markdown}");
}

#[test]
fn wrapped_bullets_and_numbers_keep_their_markers() {
    let document = pdfleaf::Document::open(fixture("bullet-and-numbered-lists.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert!(
        markdown.contains("- Bullet one. This item is deliberately long"),
        "{markdown}"
    );
    assert!(markdown.contains("\n- Bullet two."), "{markdown}");
    assert!(markdown.contains("\n1. Numbered one."), "{markdown}");
    assert!(markdown.contains("\n2. Numbered two."), "{markdown}");
    assert!(markdown.contains("for the test."), "{markdown}");
}

#[test]
fn a_ruled_table_comes_out_as_a_github_table_after_its_paragraph() {
    let document = pdfleaf::Document::open(fixture("two-row-table.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert_eq!(
        markdown,
        "Table below.\n\n| Alpha | Beta | Gamma |\n| --- | --- | --- |\n| Delta | Epsilon | Zeta |\n"
    );
}

#[test]
fn a_table_is_plain_text_one_row_per_line_with_tabs_between_cells() {
    let document = pdfleaf::Document::open(fixture("two-row-table.pdf")).unwrap();
    let page = document.page(0).unwrap();
    assert_eq!(
        page.text(),
        "Table below.\n\nAlpha\tBeta\tGamma\nDelta\tEpsilon\tZeta"
    );
    let lines: Vec<String> = page.lines().map(|line| line.text().to_string()).collect();
    assert_eq!(
        lines,
        vec![
            "Table below.",
            "Alpha",
            "Beta",
            "Gamma",
            "Delta",
            "Epsilon",
            "Zeta"
        ]
    );
}

#[test]
fn a_bordered_table_with_a_spanning_header_keeps_the_text_around_it() {
    let document =
        pdfleaf::Document::open(fixture("bordered-table-with-colspan-header.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert_eq!(
        markdown,
        "Before the table.\n\n| Fruit prices | | Unit |\n| --- | --- | --- |\n| Apple | 1.20 | kg |\n| Pear | 2.50 | kg |\n\nAfter the table.\n"
    );
}

#[test]
fn table_cells_of_two_lines_are_joined_with_a_space() {
    let document =
        pdfleaf::Document::open(fixture("bordered-table-with-two-line-cells.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert_eq!(
        markdown,
        "| Name | Address |\n| --- | --- |\n| Alice | 12 Oak Street Springfield |\n| Bob | 7 Pine Road Shelbyville |\n"
    );
}

#[test]
fn a_landscape_page_keeps_its_text() {
    let document = pdfleaf::Document::open(fixture("landscape-page.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert!(markdown.contains("Landscape"), "{markdown}");
    assert!(
        markdown.contains("plenty of text on a wide line to check the geometry handling."),
        "{markdown}"
    );
}

#[test]
fn a_page_with_rotate_keeps_its_text() {
    let document = pdfleaf::Document::open(fixture("rotated-90-page.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert!(markdown.contains("Bold Heading Here"), "{markdown}");
    assert!(
        markdown.contains("Body text follows the heading"),
        "{markdown}"
    );
}

#[test]
fn a_page_range_returns_exactly_those_pages() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    assert_eq!(document.page_count(), 5);
    let markdown = document.markdown(1..3).unwrap();
    assert!(markdown.starts_with("<!-- page 2 -->\n"), "{markdown}");
    assert!(markdown.contains("\n<!-- page 3 -->\n"), "{markdown}");
    assert!(markdown.contains("Chapter 2"), "{markdown}");
    assert!(markdown.contains("Chapter 3"), "{markdown}");
    for absent in [
        "<!-- page 1 -->",
        "<!-- page 4 -->",
        "Chapter 1",
        "Chapter 4",
    ] {
        assert!(!markdown.contains(absent), "{absent} in {markdown}");
    }
    assert_eq!(markdown.matches("<!-- page").count(), 2);
}

#[test]
fn a_chapter_heading_at_the_top_of_every_page_is_not_a_running_header() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    for number in 1..=5 {
        let heading = format!("# Chapter {number}\n");
        assert!(
            markdown.contains(&heading),
            "{heading} missing in {markdown}"
        );
    }
}

#[test]
fn a_page_past_the_end_is_out_of_range() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    let error = document.page(99).unwrap_err();
    assert_eq!(error.kind(), pdfleaf::ErrorKind::PageOutOfRange);
    assert!(document.page(4).is_ok());
    assert_eq!(
        document.page(5).unwrap_err().kind(),
        pdfleaf::ErrorKind::PageOutOfRange
    );
}

#[test]
fn korean_accents_and_ligature_words_come_back_exactly() {
    let document = pdfleaf::Document::open(fixture("korean-accents-ligatures.pdf")).unwrap();
    let text = document.page(0).unwrap().text();
    for expected in [
        "한국어 문장입니다. 안녕하세요.",
        "Café naïve résumé Zürich",
        "efficient",
        "fjord",
        "office",
        "fluffy waffle",
    ] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
}

#[test]
fn a_bold_heading_is_marked_up_and_the_body_is_not() {
    let document = pdfleaf::Document::open(fixture("bold-heading-and-body.pdf")).unwrap();
    let markdown = document.page(0).unwrap().markdown();
    assert!(markdown.starts_with("# Bold Heading Here\n"), "{markdown}");
    let body = markdown
        .lines()
        .find(|line| line.contains("Body text follows"))
        .unwrap();
    assert!(!body.starts_with('#'), "{markdown}");
}

const BODY_PARAGRAPHS: usize = 40;

fn numbered_paragraph_positions(text: &str) -> Vec<usize> {
    (1..=BODY_PARAGRAPHS)
        .map(|number| {
            text.find(&format!("Paragraph {number}. "))
                .unwrap_or_else(|| panic!("paragraph {number} is missing: {text}"))
        })
        .collect()
}

#[test]
fn a_document_leaves_out_its_running_header_and_page_numbers() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    assert_eq!(document.page_count(), 4);
    let markdown = document.markdown(..).unwrap();
    assert!(!markdown.contains("Quarterly Report"), "{markdown}");
    let bare_numbers = markdown
        .lines()
        .filter(|line| line.trim().parse::<usize>().is_ok())
        .count();
    assert_eq!(bare_numbers, 0, "{markdown}");
    let positions = numbered_paragraph_positions(&markdown);
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{markdown}"
    );
}

#[test]
fn a_paragraph_across_a_page_break_is_not_interrupted_by_furniture() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    let marker = markdown.find("<!-- page 2 -->\n\n").unwrap();
    let before = markdown[..marker].trim_end();
    let after = markdown[marker + "<!-- page 2 -->\n\n".len()..].trim_start();
    assert!(before.ends_with("The quick survey"), "{before}");
    assert!(after.starts_with("of the quarter shows"), "{after}");
}

#[test]
fn a_page_alone_drops_its_number_but_keeps_its_header() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    let page = document.page(1).unwrap();
    let markdown = page.markdown();
    assert!(markdown.starts_with("Quarterly Report\n"), "{markdown}");
    assert!(!markdown.trim_end().ends_with('2'), "{markdown}");
    let text = page.text();
    assert!(text.starts_with("Quarterly Report\n"), "{text}");
    assert!(text.trim_end().ends_with("\n\n2"), "{text}");
    let mut lines = page.lines();
    assert_eq!(
        lines.next().map(|line| line.text().to_string()).as_deref(),
        Some("Quarterly Report")
    );
    assert_eq!(
        lines.last().map(|line| line.text().to_string()).as_deref(),
        Some("2")
    );
}
