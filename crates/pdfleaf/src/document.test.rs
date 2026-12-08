use super::*;
use crate::layout::Block;

fn page_text(page: &Page) -> String {
    page.blocks
        .iter()
        .flat_map(Block::lines)
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn first_x0(page: &Page) -> f64 {
    page.blocks
        .iter()
        .flat_map(Block::lines)
        .next()
        .unwrap()
        .rect
        .x0
}

fn file(objects: &[&str], root: usize) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let start = bytes.len();
    bytes.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{start}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    bytes
}

fn showing(text: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\nBT /F1 12 Tf 72 700 Td ({text}) Tj ET\nendstream",
        text.len() + 31
    )
}

const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

fn one_page_file(page_extra: &str) -> Vec<u8> {
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> >>",
            &format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R {page_extra} >>"),
            &showing("Hello"),
            HELVETICA,
        ],
        1,
    )
}

#[test]
fn a_page_inherits_resources_and_boxes_from_its_parent() {
    let document = Document::from_bytes(one_page_file("")).unwrap();

    assert_eq!(document.page_count(), 1);
    assert_eq!(page_text(&document.page(0).unwrap()), "Hello");
}

#[test]
fn a_crop_box_narrower_than_the_media_box_moves_the_origin() {
    let document = Document::from_bytes(one_page_file("/CropBox [50 50 300 750]")).unwrap();
    let x0 = first_x0(&document.page(0).unwrap());

    assert!((x0 - 22.0).abs() < 1.0, "{x0}");
}

#[test]
fn a_crop_box_outside_the_media_box_is_ignored() {
    let document = Document::from_bytes(one_page_file("/CropBox [900 900 1000 1000]")).unwrap();
    let x0 = first_x0(&document.page(0).unwrap());

    assert!((x0 - 72.0).abs() < 1.0, "{x0}");
}

#[test]
fn a_count_that_is_too_large_falls_back_to_walking_the_tree() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 9 /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            &showing("Hello"),
            HELVETICA,
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();

    assert_eq!(document.page_count(), 1);
}

#[test]
fn a_page_tree_that_loops_ends() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [2 0 R] /Count 1 >>",
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();

    assert_eq!(document.page_count(), 0);
    assert_eq!(
        document.page(0).unwrap_err().kind(),
        ErrorKind::PageOutOfRange
    );
}

#[test]
fn a_catalog_without_a_page_tree_is_damaged() {
    let bytes = file(&["<< /Type /Catalog >>"], 1);

    assert_eq!(
        Document::from_bytes(bytes).unwrap_err().kind(),
        ErrorKind::Damaged
    );
}

#[test]
fn a_page_without_contents_is_empty() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 2 0 R >>",
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();

    assert_eq!(document.markdown(0..1).unwrap(), "<!-- page 1 -->\n");
}

fn two_page_file() -> Document {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 3 0 R] /Count 2 /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            &showing("Hello"),
            HELVETICA,
        ],
        1,
    );
    Document::from_bytes(bytes).unwrap()
}

#[test]
fn link_labels_keep_counting_across_pages_so_each_resolves_to_its_own_address() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [7 0 R] >>",
            &showing("Hello"),
            HELVETICA,
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [8 0 R] >>",
            "<< /Type /Annot /Subtype /Link /Rect [70 695 120 715] /A << /S /URI /URI (https://a.test/one) >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [70 695 120 715] /A << /S /URI /URI (https://a.test/two) >> >>",
        ],
        1,
    );
    let markdown = Document::from_bytes(bytes).unwrap().markdown(..).unwrap();
    assert_eq!(
        markdown,
        "<!-- page 1 -->\n\n[Hello][1]\n\n[1]: https://a.test/one\n\n\
<!-- page 2 -->\n\n[Hello][2]\n\n[2]: https://a.test/two\n"
    );
}

fn out_of_range(result: Result<String>) {
    assert_eq!(result.unwrap_err().kind(), ErrorKind::PageOutOfRange);
}

#[test]
fn a_start_past_the_end_is_out_of_range() {
    let document = two_page_file();

    out_of_range(document.markdown(3..));
    out_of_range(document.markdown(3..4));
    out_of_range(document.markdown((Bound::Excluded(2), Bound::Unbounded)));
}

#[test]
fn an_end_past_the_end_is_out_of_range() {
    let document = two_page_file();

    out_of_range(document.markdown(0..3));
    out_of_range(document.markdown(0..=2));
    out_of_range(document.markdown(..3));
    assert!(document.markdown(0..2).is_ok());
    assert!(document.markdown(0..=1).is_ok());
}

#[test]
fn an_unbounded_end_means_the_last_page() {
    let document = two_page_file();
    let everything = document.markdown(..).unwrap();

    assert_eq!(everything.matches("<!-- page").count(), 2);
    assert_eq!(document.markdown(0..).unwrap(), everything);
    assert_eq!(
        document.markdown(1..).unwrap().matches("<!-- page").count(),
        1
    );
}

#[test]
fn an_empty_range_inside_the_document_is_an_empty_string() {
    let document = two_page_file();

    assert_eq!(document.markdown(1..1).unwrap(), "");
    assert_eq!(document.markdown(2..2).unwrap(), "");
    assert_eq!(document.markdown(2..).unwrap(), "");
}

fn fixture_page(name: &str, index: usize) -> Page {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    Document::open(path).unwrap().page(index).unwrap()
}

#[test]
fn a_page_keeps_every_line_before_furniture_is_decided() {
    let page = fixture_page("running-header-and-page-numbers.pdf", 1);
    let text = page_text(&page);

    assert!(text.starts_with("Quarterly Report\n"), "{text}");
    assert!(text.trim_end().ends_with("\n2"), "{text}");
}

#[test]
fn a_table_gives_its_cells_in_row_major_order() {
    let page = fixture_page("two-row-table.pdf", 0);

    assert_eq!(
        page_text(&page),
        "Table below.\nAlpha\nBeta\nGamma\nDelta\nEpsilon\nZeta"
    );
}

#[test]
fn korean_accents_and_ligature_words_come_back_as_text() {
    let text = page_text(&fixture_page("korean-accents-ligatures.pdf", 0));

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
