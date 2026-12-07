use super::*;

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
    assert_eq!(document.page(0).unwrap().text(), "Hello");
}

#[test]
fn a_crop_box_narrower_than_the_media_box_moves_the_origin() {
    let document = Document::from_bytes(one_page_file("/CropBox [50 50 300 750]")).unwrap();
    let page = document.page(0).unwrap();
    let line = page.lines().next().unwrap();

    assert!((line.x0() - 22.0).abs() < 1.0, "{}", line.x0());
}

#[test]
fn a_crop_box_outside_the_media_box_is_ignored() {
    let document = Document::from_bytes(one_page_file("/CropBox [900 900 1000 1000]")).unwrap();
    let page = document.page(0).unwrap();
    let line = page.lines().next().unwrap();

    assert!((line.x0() - 72.0).abs() < 1.0, "{}", line.x0());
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

    assert_eq!(document.page(0).unwrap().markdown(), "");
}

#[test]
fn a_range_past_the_last_page_is_cut_to_the_pages_that_exist() {
    let document = Document::from_bytes(one_page_file("")).unwrap();

    assert_eq!(
        document.markdown(0..9).unwrap(),
        "<!-- page 1 -->\n\nHello\n"
    );
    assert_eq!(document.markdown(5..9).unwrap(), "");
}
