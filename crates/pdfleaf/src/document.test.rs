use super::*;
use crate::footnote;
use crate::heading::Survey;
use crate::layout::Block;
use crate::markdown;
use std::ops::Range;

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

#[test]
fn a_content_stream_that_cannot_be_decoded_is_skipped_and_the_others_run() {
    let document = Document::from_bytes(file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] /Resources << /Font << /F1 7 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents [4 0 R 5 0 R 6 0 R] >>",
            "<< /Length 4 /Filter /JBIG2Decode >>\nstream\nabcd\nendstream",
            &showing("Kept"),
            "<< /Length 4 /Filter /NoSuchFilter >>\nstream\nabcd\nendstream",
            HELVETICA,
        ],
        1,
    ))
    .unwrap();

    assert_eq!(page_text(&document.page(0).unwrap()), "Kept");
}

#[test]
fn a_page_whose_only_content_stream_is_an_image_filter_is_empty() {
    let document = Document::from_bytes(file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            "<< /Length 4 /Filter /DCTDecode >>\nstream\nabcd\nendstream",
        ],
        1,
    ))
    .unwrap();

    assert_eq!(page_text(&document.page(0).unwrap()), "");
}

#[test]
fn contents_that_are_not_a_stream_or_resolve_to_damage_are_skipped() {
    let document = Document::from_bytes(file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /Contents [9 0 R 4 0 R] >>",
            "<< /Length 4 /Filter /FlateDecode >>\nstream\nabcd\nendstream",
        ],
        1,
    ))
    .unwrap();

    assert_eq!(page_text(&document.page(0).unwrap()), "");
}

#[test]
fn a_catalog_without_pages_falls_back_to_the_page_objects_in_the_file() {
    let bytes = file(
        &[
            "<< /Type /Catalog >>",
            "<< /Type /Pages /MediaBox [0 0 612 792] /Resources << /Font << /F1 7 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>",
            &showing("Second"),
            &showing("First"),
            HELVETICA,
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();

    assert_eq!(document.page_count(), 2);
    assert_eq!(page_text(&document.page(0).unwrap()), "First");
    assert_eq!(page_text(&document.page(1).unwrap()), "Second");
}

fn commented_file() -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let objects = [
        "1 0 obj % entry point\n<< % catalog\n/Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
        "2 0 obj\n<< /Type /Pages /Count 2 /Kids [ 4 0 R % later\n 3 0 R ] /MediaBox [0 0 612 792] /Resources << /Font << /F1 6 0 R >> >> >>\nendobj\n".to_string(),
        "3 0 obj % second\n<<\n/Type /Page /Parent 2 0 R % up\n/Contents 5 0 R\n>>\nendobj\n".to_string(),
        "4 0 obj\n% first\n<< /Type /Page /Parent 2 0 R /Contents 7 0 R >>\nendobj\n".to_string(),
        format!("5 0 obj  % content\n{}\nendobj\n", showing("Second")),
        format!("6 0 obj\n{HELVETICA}\nendobj\n"),
        format!("7 0 obj\n{}\nendobj\n", showing("First")),
    ];
    for object in &objects {
        bytes.extend_from_slice(object.as_bytes());
    }
    bytes.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    bytes
}

#[test]
fn comments_around_tokens_of_a_scanned_file_do_not_hide_its_page_tree() {
    let document = Document::from_bytes(commented_file()).unwrap();

    assert_eq!(document.page_count(), 2);
    assert_eq!(page_text(&document.page(0).unwrap()), "First");
    assert_eq!(page_text(&document.page(1).unwrap()), "Second");
}

#[test]
fn a_page_tree_that_names_no_readable_page_falls_back_to_the_page_objects() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [8 0 R 9 0 R] /Count 2 >>",
            "<< /Type /Page /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            &showing("Found"),
            HELVETICA,
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();

    assert_eq!(document.page_count(), 1);
    assert_eq!(page_text(&document.page(0).unwrap()), "Found");
}

#[test]
fn an_empty_page_tree_stays_empty_while_a_stray_page_object_exists() {
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Page /Contents 4 0 R >>",
            &showing("Stray"),
        ],
        1,
    );

    assert_eq!(Document::from_bytes(bytes).unwrap().page_count(), 0);
}

#[test]
fn direct_dictionaries_in_the_root_the_pages_and_the_kids_are_read() {
    let font = HELVETICA;
    let content = showing("Direct");
    let bytes = format!(
        "%PDF-1.4\n1 0 obj\n<< /Kids [<< /Parent 1 0 R /Contents [2 0 R] >>] /Resources << /Font << /F1 3 0 R >> >> >>\nendobj\n2 0 obj\n{content}\nendobj\n3 0 obj\n{font}\nendobj\ntrailer\n<< /Root << /Pages 1 0 R >> >>\n"
    );
    let document = Document::from_bytes(bytes.into_bytes()).unwrap();

    assert_eq!(document.page_count(), 1);
    assert_eq!(page_text(&document.page(0).unwrap()), "Direct");
}

#[test]
fn a_catalog_that_is_a_direct_dictionary_with_a_direct_page_tree_is_read() {
    let content = showing("Inline");
    let bytes = format!(
        "%PDF-1.4\n1 0 obj\n{content}\nendobj\n2 0 obj\n{HELVETICA}\nendobj\ntrailer\n<< /Root << /Pages << /Kids [<< /Contents 1 0 R /Resources << /Font << /F1 2 0 R >> >> >>] >> >> >>\n"
    );
    let document = Document::from_bytes(bytes.into_bytes()).unwrap();

    assert_eq!(page_text(&document.page(0).unwrap()), "Inline");
}

#[test]
fn a_file_with_no_catalog_and_no_page_object_is_damaged() {
    let bytes = b"%PDF-1.4\n1 0 obj\n<< /Foo /Bar >>\nendobj\ntrailer\n<< /Size 2 >>\n".to_vec();

    assert_eq!(
        Document::from_bytes(bytes).unwrap_err().kind(),
        ErrorKind::Damaged
    );
}

#[test]
fn a_file_with_page_objects_but_no_catalog_and_no_index_is_read() {
    let content = showing("Orphan");
    let bytes = format!(
        "%PDF-1.4\n3 0 obj\n<< /Type /Page /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n4 0 obj\n{content}\nendobj\n5 0 obj\n{HELVETICA}\nendobj\n"
    );
    let document = Document::from_bytes(bytes.into_bytes()).unwrap();

    assert_eq!(page_text(&document.page(0).unwrap()), "Orphan");
}

#[test]
fn a_file_with_no_header_opens_only_when_it_holds_a_page() {
    let content = showing("Orphan");
    let page = format!(
        "3 0 obj\n<< /Type /Page /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n4 0 obj\n{content}\nendobj\n5 0 obj\n{HELVETICA}\nendobj\n"
    );
    let document = Document::from_bytes(page.into_bytes()).unwrap();
    assert_eq!(page_text(&document.page(0).unwrap()), "Orphan");

    let notes = b"Notes: 1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj, and\n2 0 obj << /Type /Pages /Kids [] /Count 0 >> endobj\n".to_vec();
    assert_eq!(
        Document::from_bytes(notes).unwrap_err().kind(),
        ErrorKind::NotPdf
    );
}

fn blank_contents_file(contents: &str, length: usize) -> Document {
    let blank = " ".repeat(length);
    let stream = format!("<< /Length {length} >>\nstream\n{blank}\nendstream");
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            &format!("<< /Type /Page /Parent 2 0 R /Contents {contents} >>"),
            &stream,
        ],
        1,
    );
    Document::from_bytes(bytes).unwrap()
}

fn content_reference() -> Object {
    Object::Reference(ObjRef {
        number: 4,
        generation: 0,
    })
}

#[test]
fn a_content_stream_over_the_allowance_is_refused_before_any_of_it_is_decoded() {
    let document = blank_contents_file("4 0 R", 5_000);
    let reader = document.store.page_reader();

    let (refusal, produced) =
        crate::work::measure(|| contents(&reader, Some(&content_reference()), 4_999).unwrap_err());

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
    assert!(produced < 500, "{produced}");
}

#[test]
fn a_page_repeating_one_stream_stops_when_the_allowance_is_spent() {
    let document = blank_contents_file("[4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R]", 5_000);
    let reader = document.store.page_reader();
    let repeated = Object::Array(vec![content_reference(); 8]);

    let (refusal, produced) =
        crate::work::measure(|| contents(&reader, Some(&repeated), 9_999).unwrap_err());

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
    assert!((5_000..5_500).contains(&produced), "{produced}");
}

#[test]
fn contents_within_the_allowance_are_all_read() {
    let document = blank_contents_file("4 0 R", 5_000);
    let reader = document.store.page_reader();
    let repeated = Object::Array(vec![content_reference(); 2]);

    let chunks = contents(&reader, Some(&repeated), 10_000).unwrap();

    assert_eq!(
        chunks.iter().map(|chunk| chunk.len()).sum::<usize>(),
        10_000
    );
}

fn repeated_kid_file(extra_keys: usize, kids: usize) -> Vec<u8> {
    let extra: String = (0..extra_keys)
        .map(|index| format!("/Key{index} (value {index}) "))
        .collect();
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            &format!(
                "<< /Type /Pages /Count {kids} /MediaBox [0 0 612 792] /Kids [{}] >>",
                "3 0 R ".repeat(kids)
            ),
            &format!("<< /Type /Page /Parent 2 0 R /Resources << >> {extra} >>"),
        ],
        1,
    )
}

fn walk_work(extra_keys: usize, kids: usize) -> (usize, u64) {
    let store = Store::open(repeated_kid_file(extra_keys, kids).into_boxed_slice()).unwrap();
    let root = Object::Reference(ObjRef {
        number: 2,
        generation: 0,
    });
    let (entries, counted) = crate::work::measure(|| flatten(&store, &root));
    (entries.len(), counted)
}

#[test]
fn a_page_entry_holds_a_reference_and_not_a_dictionary() {
    assert!(std::mem::size_of::<PageEntry>() <= 32);
}

#[test]
fn each_extra_kid_costs_the_same_whatever_the_size_of_its_page() {
    let (_, small_few) = walk_work(20, 100);
    let (small_entries, small_many) = walk_work(20, 500);
    let (_, large_few) = walk_work(400, 100);
    let (large_entries, large_many) = walk_work(400, 500);

    assert_eq!(small_entries, 500);
    assert_eq!(large_entries, 500);
    assert_eq!(small_many - small_few, large_many - large_few);
}

#[test]
fn a_page_named_many_times_is_read_from_its_object_each_time() {
    let document = Document::from_bytes(repeated_kid_file(30, 40)).unwrap();

    assert_eq!(document.page_count(), 40);
    assert!(document.page(39).is_ok());
    assert!(document.page(40).is_err());
}

fn titled_page(size: u32, title: &str) -> String {
    let mut content = format!("BT /F1 {size} Tf 72 740 Td ({title}) Tj /F1 12 Tf\n");
    for _ in 0..6 {
        content.push_str("0 -30 Td (Plain running text that is long enough to be the body.) Tj\n");
    }
    content.push_str("ET");
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

fn three_titled_pages() -> Document {
    let (first, second, third) = (
        titled_page(24, "Annual Report"),
        titled_page(18, "Second Part"),
        titled_page(18, "Third Part"),
    );
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 612 792] /Resources << /Font << /F1 9 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Contents 7 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Contents 8 0 R >>",
            &first,
            &second,
            &third,
            HELVETICA,
        ],
        1,
    );
    Document::from_bytes(bytes).unwrap()
}

fn heading_lines(markdown: &str) -> Vec<&str> {
    markdown
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect()
}

#[test]
fn heading_levels_are_the_same_whatever_range_is_read() {
    let whole = three_titled_pages().markdown(..).unwrap();
    assert_eq!(
        heading_lines(&whole),
        ["# Annual Report", "## Second Part", "## Third Part"]
    );
    for range in [0..1, 1..2, 2..3, 1..3, 0..2] {
        let fresh = three_titled_pages();
        let part = fresh.markdown(range.clone()).unwrap();
        for heading in heading_lines(&part) {
            assert!(
                heading_lines(&whole).contains(&heading),
                "{range:?}: {heading}"
            );
        }
    }
}

#[test]
fn a_range_read_after_another_has_the_same_levels_as_one_read_first() {
    let document = three_titled_pages();
    let last = document.markdown(2..3).unwrap();
    let first = document.markdown(0..1).unwrap();
    assert_eq!(heading_lines(&last), ["## Third Part"]);
    assert_eq!(heading_lines(&first), ["# Annual Report"]);
}

#[test]
fn a_page_without_contents_does_not_change_the_levels_of_the_others() {
    let first = titled_page(24, "Annual Report");
    let third = titled_page(18, "Third Part");
    let bytes = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 612 792] /Resources << /Font << /F1 9 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Contents 99 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Contents 8 0 R >>",
            &first,
            "<< >>",
            &third,
            HELVETICA,
        ],
        1,
    );
    let document = Document::from_bytes(bytes).unwrap();
    let alone = document.markdown(2..3).unwrap();
    let whole = document.markdown(..).unwrap();
    assert_eq!(heading_lines(&alone), ["## Third Part"]);
    assert_eq!(heading_lines(&whole), ["# Annual Report", "## Third Part"]);
}

#[test]
fn a_document_can_be_shared_between_threads() {
    fn is_send_and_sync<T: Send + Sync>() {}
    is_send_and_sync::<Document>();
}

fn running_pages(count: usize) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> >>",
            (0..count)
                .map(|page| format!("{} 0 R", 4 + page * 2))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        HELVETICA.to_string(),
    ];
    for page in 0..count {
        let mut content = String::from(
            "BT /F1 9 Tf 72 770 Td (Running Title) Tj ET\nBT /F1 9 Tf 300 30 Td (Page) Tj ET\n",
        );
        content.push_str(&format!("BT /F1 9 Tf 300 20 Td ({}) Tj ET\n", page + 1));
        for line in 0..20 {
            content.push_str(&format!(
                "BT /F1 12 Tf 72 {} Td (Sentence {line} of page {page} sits in the body of the text.) Tj ET\n",
                700 - line * 20
            ));
        }
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
            5 + page * 2
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Document::from_bytes(file(&objects, 1)).unwrap()
}

const TEXT_FACTOR: usize = 2;
const SLIM_FACTOR: usize = 6;
const SUMMARY_BYTES_PER_PAGE: usize = 2 << 10;

fn held_by(count: usize, range: Range<usize>) -> (usize, usize) {
    let document = running_pages(count);
    let (text, held) = work::measure_held(|| document.markdown(range).unwrap());
    (text.len(), held)
}

#[test]
fn what_a_whole_read_holds_stays_within_a_multiple_of_its_text() {
    for count in [30, 240, 960] {
        let (text, held) = held_by(count, 0..count);
        assert!(
            held <= TEXT_FACTOR * text + count * SUMMARY_BYTES_PER_PAGE,
            "{held} bytes held for {text} bytes of text of {count} pages"
        );
    }
}

#[test]
fn what_a_read_of_sparse_pages_holds_stays_within_a_multiple_of_its_text() {
    for count in [60, 240, 960] {
        let document = sparse_pages(count);
        let (text, held) = work::measure_held(|| document.markdown(..).unwrap());
        assert!(
            held <= SLIM_FACTOR * text.len() + count * SUMMARY_BYTES_PER_PAGE,
            "{held} bytes held for {} bytes of text of {count} pages",
            text.len()
        );
    }
}

#[test]
fn what_a_read_of_pages_with_many_open_blocks_holds_stays_within_a_multiple_of_its_text() {
    for count in [60, 240, 960] {
        let document = crowded_pages(count);
        let (text, held) = work::measure_held(|| document.markdown(..).unwrap());
        assert!(
            held <= SLIM_FACTOR * text.len() + count * SUMMARY_BYTES_PER_PAGE,
            "{held} bytes held for {} bytes of text of {count} pages",
            text.len()
        );
    }
}

#[test]
fn a_first_partial_read_holds_about_a_summary_of_every_page() {
    let (text, held) = held_by(240, 0..1);
    assert!(
        held <= TEXT_FACTOR * text + 240 * SUMMARY_BYTES_PER_PAGE,
        "{held} bytes held for {text} bytes of text"
    );
}

#[test]
fn a_whole_read_lays_each_page_out_once() {
    for count in [1, 2, 7, 40] {
        let document = running_pages(count);
        let (_, laid) = work::measure_layouts(|| document.markdown(..).unwrap());
        assert_eq!(laid, count as u64, "{count} pages");
    }
}

#[test]
fn a_first_partial_read_lays_each_page_out_once_and_later_reads_only_theirs() {
    let document = running_pages(40);
    let (_, laid) = work::measure_layouts(|| document.markdown(0..1).unwrap());
    assert_eq!(laid, 40);
    let (_, laid) = work::measure_layouts(|| document.markdown(5..9).unwrap());
    assert_eq!(laid, 4);
    let (_, laid) = work::measure_layouts(|| document.markdown(..).unwrap());
    assert_eq!(laid, 40);
}

#[test]
fn a_read_of_a_range_in_the_middle_lays_each_page_out_once() {
    let document = running_pages(40);
    let (_, laid) = work::measure_layouts(|| document.markdown(12..15).unwrap());
    assert_eq!(laid, 40);
}

#[test]
fn a_whole_read_lays_each_page_out_once_whatever_the_pages_leave_open() {
    for count in [40, 120] {
        for document in [sparse_pages(count), crowded_pages(count)] {
            let (_, laid) = work::measure_layouts(|| document.markdown(..).unwrap());
            assert_eq!(laid, count as u64, "{count} pages");
            let (_, laid) = work::measure_layouts(|| document.markdown(3..9).unwrap());
            assert_eq!(laid, 6, "{count} pages");
        }
    }
}

#[test]
fn a_first_partial_read_lays_each_page_out_once_whatever_the_pages_leave_open() {
    for count in [40, 120] {
        for document in [sparse_pages(count), crowded_pages(count)] {
            let (_, laid) = work::measure_layouts(|| document.markdown(10..14).unwrap());
            assert_eq!(laid, count as u64, "{count} pages");
        }
    }
}

#[test]
fn pages_with_many_open_blocks_and_with_little_text_are_held_as_blocks_until_read() {
    let count = 40;
    for document in [sparse_pages(count), crowded_pages(count)] {
        let plan = Plan::scan(0..count, 0..count, None, |index| document.page(index));
        assert!(plan.pages_held() > 0);
    }
}

#[test]
fn a_partial_read_keeps_the_blocks_of_only_so_many_pages_outside_its_range() {
    let held = |count: usize| {
        let document = crowded_pages(count);
        Plan::scan(0..count, 0..1, None, |index| document.page(index)).pages_held()
    };
    assert!(held(200) > 50);
    assert!(held(3200) < 1600);
}

struct Put {
    raw: bool,
    size: f64,
    bold: bool,
    x: f64,
    y: f64,
    text: String,
}

fn put(size: f64, bold: bool, x: f64, y: f64, text: impl Into<String>) -> Put {
    Put {
        raw: false,
        size,
        bold,
        x,
        y,
        text: text.into(),
    }
}

struct Sheet {
    puts: Vec<Put>,
    links: Vec<([f64; 4], String)>,
}

fn raw(content: &str) -> Put {
    Put {
        raw: true,
        size: 0.0,
        bold: false,
        x: 0.0,
        y: 0.0,
        text: content.to_string(),
    }
}

fn sheet(puts: Vec<Put>) -> Sheet {
    Sheet {
        puts,
        links: Vec::new(),
    }
}

fn document_of(sheets: &[Sheet]) -> Document {
    let kids: Vec<String> = (0..sheets.len())
        .map(|page| format!("{} 0 R", 5 + page * 2))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> >>",
            kids.join(" "),
            sheets.len()
        ),
        HELVETICA.to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string(),
    ];
    for (page, sheet) in sheets.iter().enumerate() {
        let content: String = sheet
            .puts
            .iter()
            .map(|put| {
                if put.raw {
                    return format!("{}\n", put.text);
                }
                format!(
                    "BT /F{} {} Tf {} {} Td ({}) Tj ET\n",
                    if put.bold { 2 } else { 1 },
                    put.size,
                    put.x,
                    put.y,
                    put.text
                )
            })
            .collect();
        let annotations: String = sheet
            .links
            .iter()
            .map(|(rect, url)| {
                format!(
                    "<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /A << /S /URI /URI ({url}) >> >> ",
                    rect[0], rect[1], rect[2], rect[3]
                )
            })
            .collect();
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Annots [{annotations}] >>",
            6 + page * 2
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Document::from_bytes(file(&objects, 1)).unwrap()
}

fn lines(page: usize, count: usize, top: f64) -> Vec<Put> {
    (0..count)
        .map(|line| {
            put(
                11.0,
                false,
                72.0,
                top - line as f64 * 16.0,
                format!("Line {line} of page {page} says something plain about the weather today."),
            )
        })
        .collect()
}

fn sparse_pages(count: usize) -> Document {
    let sheets: Vec<Sheet> = (0..count)
        .map(|page| {
            let mut puts = vec![
                put(9.0, false, 72.0, 770.0, "Running Title"),
                put(9.0, false, 300.0, 30.0, (page + 1).to_string()),
            ];
            if page % 3 == 0 {
                puts.push(put(18.0, true, 72.0, 700.0, format!("Part {page}")));
                puts.push(put(11.0, false, 72.0, 660.0, "A few words only."));
            } else {
                puts.extend(lines(page, 14, 700.0));
            }
            sheet(puts)
        })
        .collect();
    document_of(&sheets)
}

fn crowded_pages(count: usize) -> Document {
    let sheets: Vec<Sheet> = (0..count)
        .map(|page| {
            let mut puts = Vec::new();
            for tag in 0..6 {
                let text = format!("Tag {tag} v{}", (page / (tag + 2)) % 3);
                let x = 20.0 + 95.0 * tag as f64;
                puts.push(put(8.0, false, x, 770.0, text.clone()));
                puts.push(put(8.0, false, x, 20.0, text));
            }
            puts.extend(lines(page, 14, 700.0));
            sheet(puts)
        })
        .collect();
    document_of(&sheets)
}

fn reference(document: &Document, range: Range<usize>) -> String {
    let pages: Vec<(usize, Page)> = (0..document.page_count())
        .filter_map(|index| Some((index, document.page(index).ok()?)))
        .collect();
    let indices: Vec<usize> = pages.iter().map(|(index, _)| *index).collect();
    let mut after_code = false;
    let candidates: Vec<_> = pages
        .iter()
        .map(|(_, page)| {
            let found = page.furniture_candidates(after_code);
            after_code = page.ends_in_code();
            found
        })
        .collect();
    let kept = |page: &Page, dropped: &HashSet<usize>| -> Vec<Block> {
        page.blocks
            .iter()
            .enumerate()
            .filter(|(at, _)| !dropped.contains(at))
            .map(|(_, block)| block.clone())
            .collect()
    };
    let mut survey = Survey::new(document.page_count());
    let mut surveyed = Vec::new();
    for ((index, page), dropped) in pages
        .iter()
        .zip(furniture::dropped_blocks(&candidates, &indices))
    {
        let blocks = kept(page, &dropped);
        let mut blocks = footnote::resolve(&blocks, page.displayed(), 1)
            .blocks
            .into_owned();
        survey.add(*index, &mut blocks);
        surveyed.push(blocks);
    }
    let model = survey.finish(|index| {
        let place = indices.binary_search(&index).ok()?;
        surveyed.get(place).cloned()
    });
    let inside: Vec<usize> = (0..pages.len())
        .filter(|place| range.contains(&indices[*place]))
        .collect();
    let range_candidates: Vec<_> = inside
        .iter()
        .map(|place| candidates[*place].clone())
        .collect();
    let range_indices: Vec<usize> = inside.iter().map(|place| indices[*place]).collect();
    let mut dropped = furniture::dropped_blocks(&range_candidates, &range_indices).into_iter();
    let mut sections = Vec::new();
    let (mut next_note, mut next_link) = (1, 1);
    for index in range {
        let mut body = String::new();
        if let Some((_, page)) = pages.iter().find(|(at, _)| *at == index) {
            let blocks = kept(page, &dropped.next().unwrap());
            let resolved = footnote::resolve(&blocks, page.displayed(), next_note);
            next_note = resolved
                .definitions
                .last()
                .map_or(next_note, |(label, _)| label + 1);
            let analysis = crate::heading::analyze(&resolved.blocks, model.body_of(index));
            let levels = model.levels(&analysis);
            let (text, next) =
                markdown::render_page(&analysis.blocks, &levels, &resolved.definitions, next_link);
            next_link = next;
            body = text;
        }
        let mut section = format!("<!-- page {} -->\n", index + 1);
        if !body.is_empty() {
            section.push('\n');
            section.push_str(&body);
        }
        sections.push(section);
    }
    sections.join("\n")
}

fn same_as_reference(sheets: &[Sheet]) {
    let count = sheets.len();
    let all = 0..count;
    let reads: Vec<Vec<Range<usize>>> = vec![
        vec![all.clone()],
        vec![0..1, all.clone()],
        (0..count.min(8))
            .map(|page| page..page + 1)
            .chain(Some(all.clone()))
            .collect(),
        (0..count.min(8))
            .rev()
            .map(|page| page..page + 1)
            .chain(Some(all.clone()))
            .collect(),
        vec![count / 3..count / 3 + 7, 0..count, 2..3],
        vec![count - 1..count, count / 2..count],
    ];
    for reads in reads {
        let document = document_of(sheets);
        for range in reads {
            assert_eq!(
                document.markdown(range.clone()).unwrap(),
                reference(&document, range.clone()),
                "pages {range:?}"
            );
        }
    }
}

fn numbered(page: usize, offset: usize) -> Put {
    put(9.0, false, 300.0, 30.0, (page + offset).to_string())
}

#[test]
fn a_running_header_and_page_numbers_read_as_they_do_with_every_page_held() {
    let sheets: Vec<Sheet> = (0..24)
        .map(|page| {
            let mut puts = vec![
                put(9.0, false, 72.0, 770.0, "Annual Report"),
                numbered(page, 1),
            ];
            if page % 5 == 0 {
                puts.push(put(
                    16.0,
                    true,
                    72.0,
                    730.0,
                    format!("Chapter {}", page / 5 + 1),
                ));
            }
            puts.extend(lines(page, 24, 700.0));
            sheet(puts)
        })
        .collect();
    same_as_reference(&sheets);
}

#[test]
fn headers_that_some_pages_lack_and_footers_that_change_read_as_they_do_with_every_page_held() {
    let sheets: Vec<Sheet> = (0..30)
        .map(|page| {
            let mut puts = vec![
                put(9.0, false, 500.0, 20.0, format!("Part {}", page / 10)),
                numbered(page, 4),
            ];
            if page % 7 != 0 {
                puts.push(put(9.0, false, 72.0, 770.0, "Alpha Beta"));
            }
            puts.extend(lines(page, 20, 700.0));
            sheet(puts)
        })
        .collect();
    same_as_reference(&sheets);
}

#[test]
fn links_in_furniture_number_the_links_after_them_as_they_do_with_every_page_held() {
    let sheets: Vec<Sheet> = (0..16)
        .map(|page| {
            let mut puts = vec![
                put(9.0, false, 72.0, 770.0, "example.test"),
                numbered(page, 1),
            ];
            puts.extend(lines(page, 18, 700.0));
            let mut sheet = sheet(puts);
            sheet.links.push((
                [72.0, 766.0, 140.0, 780.0],
                "https://example.test/home".into(),
            ));
            sheet.links.push((
                [72.0, 696.0, 560.0, 714.0],
                format!("https://example.test/page{}", page % 4),
            ));
            sheet
        })
        .collect();
    same_as_reference(&sheets);
    let text = document_of(&sheets).markdown(..).unwrap();
    assert!(text.contains("https://example.test/page3"), "{text}");
}

#[test]
fn pages_with_little_text_read_as_they_do_with_every_page_held() {
    let sheets: Vec<Sheet> = (0..14)
        .map(|page| {
            let mut puts = vec![
                put(9.0, false, 72.0, 770.0, "Running Title"),
                numbered(page, 1),
            ];
            if page % 4 == 0 {
                puts.push(put(20.0, true, 72.0, 600.0, format!("Section {page}")));
                puts.push(put(11.0, false, 72.0, 560.0, "Only a few words."));
            } else {
                puts.extend(lines(page, 20, 700.0));
            }
            sheet(puts)
        })
        .collect();
    same_as_reference(&sheets);
}

#[test]
fn footnotes_number_across_pages_as_they_do_with_every_page_held() {
    let sheets: Vec<Sheet> = (0..12)
        .map(|page| {
            let mut puts = vec![put(9.0, false, 72.0, 770.0, "Running Title"), numbered(page, 1)];
            puts.extend(lines(page, 20, 700.0));
            puts.push(raw(
                "BT /F1 11 Tf 72 360 Td (The claim is made here today) Tj /F1 7 Tf 4 Ts (1) Tj 0 Ts /F1 11 Tf ( and what follows it.) Tj ET",
            ));
            puts.push(put(8.0, false, 72.0, 120.0, format!("1 The source of the claim on page {page}.")));
            sheet(puts)
        })
        .collect();
    same_as_reference(&sheets);
    let text = document_of(&sheets).markdown(..).unwrap();
    assert!(
        text.contains("[^3]: The source of the claim on page 2."),
        "{text}"
    );
}

fn turned_up(x: f64, y: f64, text: &str) -> Put {
    raw(&format!("BT /F1 10 Tf 0 1 -1 0 {x} {y} Tm ({text}) Tj ET"))
}

fn turned_down(x: f64, y: f64, text: &str) -> Put {
    raw(&format!("BT /F1 10 Tf 0 -1 1 0 {x} {y} Tm ({text}) Tj ET"))
}

fn sheets_with(count: usize, extra: impl Fn(usize) -> Vec<Put>) -> Vec<Sheet> {
    (0..count)
        .map(|page| {
            let mut puts = extra(page);
            puts.extend(lines(page, 20, 700.0));
            sheet(puts)
        })
        .collect()
}

fn occurrences(sheets: &[Sheet], needle: &str) -> usize {
    document_of(sheets)
        .markdown(..)
        .unwrap()
        .matches(needle)
        .count()
}

#[test]
fn a_rotated_stamp_in_the_margin_of_three_pages_is_left_out_after_the_first() {
    let sheets = sheets_with(3, |_| vec![turned_up(30.0, 200.0, "Confidential draft")]);
    assert_eq!(occurrences(&sheets, "Confidential draft"), 1);
}

#[test]
fn a_running_title_down_the_outer_margin_is_left_out_on_left_and_right_pages() {
    let sheets = sheets_with(6, |page| match page % 2 {
        0 => vec![turned_up(
            30.0,
            200.0,
            &format!("Journal of Examples {page}"),
        )],
        _ => vec![turned_down(
            582.0,
            600.0,
            &format!("Journal of Examples {page}"),
        )],
    });
    assert_eq!(occurrences(&sheets, "Journal of Examples"), 1);
}

#[test]
fn a_margin_stamp_reads_the_same_whatever_range_is_read() {
    let sheets = sheets_with(12, |page| match page % 2 {
        0 => vec![turned_up(
            30.0,
            200.0,
            &format!("Journal of Examples {page}"),
        )],
        _ => vec![turned_down(
            582.0,
            600.0,
            &format!("Journal of Examples {page}"),
        )],
    });
    same_as_reference(&sheets);
}

#[test]
fn a_stamp_on_one_page_stays() {
    let sheets = sheets_with(4, |page| {
        if page == 0 {
            vec![turned_up(
                30.0,
                200.0,
                "arXiv:2401.00001v1 [cs.CL] 1 Jan 2024",
            )]
        } else {
            Vec::new()
        }
    });
    assert_eq!(occurrences(&sheets, "arXiv:2401.00001v1"), 1);
}

#[test]
fn a_marginal_note_that_differs_on_every_page_stays() {
    let sheets = sheets_with(4, |page| {
        vec![turned_up(
            30.0,
            200.0,
            &format!("Note {}", ["alpha", "beta", "gamma", "delta"][page]),
        )]
    });
    for word in ["alpha", "beta", "gamma", "delta"] {
        assert_eq!(occurrences(&sheets, &format!("Note {word}")), 1, "{word}");
    }
}

#[test]
fn a_rotated_caption_inside_the_body_stays_on_every_page() {
    let sheets = sheets_with(4, |_| {
        vec![turned_up(300.0, 300.0, "Table 1 rotated caption")]
    });
    assert_eq!(occurrences(&sheets, "Table 1 rotated caption"), 4);
}

#[test]
fn the_columns_of_a_two_column_page_stay() {
    let sheets: Vec<Sheet> = (0..4)
        .map(|_| {
            let mut puts = Vec::new();
            for line in 0..6 {
                let y = 500.0 - line as f64 * 16.0;
                puts.push(put(
                    11.0,
                    false,
                    72.0,
                    y,
                    format!("Left column line {line} is here."),
                ));
                puts.push(put(
                    11.0,
                    false,
                    330.0,
                    y,
                    format!("Right column line {line} is here."),
                ));
            }
            sheet(puts)
        })
        .collect();
    for line in 0..6 {
        assert_eq!(
            occurrences(&sheets, &format!("Left column line {line} is")),
            4
        );
        assert_eq!(
            occurrences(&sheets, &format!("Right column line {line} is")),
            4
        );
    }
}

#[test]
fn a_word_a_clip_hides_anchors_no_bullet() {
    let content = "q 15 702 3 3 re f Q BT /F1 10 Tf 30 700 Td (One) Tj ET \
        q 15 682 3 3 re f Q BT /F1 10 Tf 30 680 Td (Two) Tj ET \
        q 0 0 25 792 re W n 15 662 3 3 re f BT /F1 10 Tf 30 660 Td (Three) Tj ET Q";
    let widths = vec!["500"; 256].join(" ");
    let document = Document::from_bytes(file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> >>",
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            &format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 0 /LastChar 255 /Widths [{widths}] >>"
            ),
        ],
        1,
    ))
    .unwrap();
    let text = page_text(&document.page(0).unwrap());
    assert_eq!(text.lines().count(), 2, "{text:?}");
    assert!(text.ends_with("Two"), "{text:?}");
}

fn read_figure_in(content: &str, figures: &[&str]) -> String {
    let figures: Vec<String> = figures.iter().map(ToString::to_string).collect();
    let document = Document::from_bytes(crate::hostile::figure_pdf(content, &figures)).unwrap();
    let text = document.markdown(..).unwrap();
    text.strip_prefix("<!-- page 1 -->\n\n")
        .unwrap_or(&text)
        .to_string()
}

fn read_figure(figures: &[&str]) -> String {
    read_figure_in(crate::hostile::FIGURE_CONTENT, figures)
}

const AROUND: &str = "Above the figure\n\n{}\n\nBelow the figure\n";

fn around(image: &str) -> String {
    AROUND.replace("{}", image)
}

#[test]
fn a_figure_with_alternative_text_reads_between_the_paragraphs_around_it() {
    assert_eq!(
        read_figure(&["/Alt (A chart of sales) /K 0"]),
        around("![A chart of sales]()")
    );
}

#[test]
fn actual_text_stands_in_for_a_missing_alt() {
    assert_eq!(
        read_figure(&["/ActualText (Logo) /K 0"]),
        around("![Logo]()")
    );
    assert_eq!(
        read_figure(&["/Alt (Chart) /ActualText (Logo) /K 0"]),
        around("![Chart]()")
    );
    assert_eq!(
        read_figure(&["/Alt () /ActualText (Logo) /K 0"]),
        around("![Logo]()")
    );
}

#[test]
fn alternative_text_in_utf_16_is_decoded() {
    assert_eq!(
        read_figure(&["/Alt <FEFF004800694E2D> /K 0"]),
        around("![Hi\u{4E2D}]()")
    );
}

#[test]
fn alternative_text_is_one_line() {
    assert_eq!(
        read_figure(&["/Alt (see\\n\\r\\n  line\\t two) /K 0"]),
        around("![see line two]()")
    );
}

#[test]
fn alternative_text_is_escaped_so_it_cannot_end_the_image_early() {
    assert_eq!(
        read_figure(&["/Alt (a] b[ c\\\\) /K 0"]),
        around("![a\\] b\\[ c\\\\]()")
    );
    assert_eq!(
        read_figure(&["/Alt (x](http://a.b) y) /K 0"]),
        around("![x\\](http://a.b) y]()")
    );
}

#[test]
fn a_figure_with_no_usable_alternative_text_reads_as_nothing() {
    let plain = "Above the figure\n\nBelow the figure\n";
    assert_eq!(read_figure(&["/K 0"]), plain);
    assert_eq!(read_figure(&["/Alt () /K 0"]), plain);
    assert_eq!(read_figure(&["/Alt (  \\n ) /K 0"]), plain);
}

#[test]
fn a_figure_whose_marked_content_paints_nothing_is_placed_by_its_box() {
    let content = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\n/Figure << /MCID 0 >> BDC EMC\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";
    assert_eq!(
        read_figure_in(
            content,
            &["/Alt (Placed) /A << /O /Layout /BBox [72 500 272 600] >> /K 0"]
        ),
        around("![Placed]()")
    );
    assert_eq!(
        read_figure_in(
            content,
            &[
                "/Alt (Placed) /A [<< /O /Layout /Placement /Block >> << /BBox [72 600 272 500] >>] /K 0"
            ]
        ),
        around("![Placed]()")
    );
}

#[test]
fn a_figure_with_no_geometry_is_dropped() {
    let content = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\n/Figure << /MCID 0 >> BDC EMC\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";
    let plain = "Above the figure\n\nBelow the figure\n";
    assert_eq!(read_figure_in(content, &["/Alt (Lost) /K 0"]), plain);
    assert_eq!(
        read_figure_in(content, &["/Alt (Lost) /A << /BBox [0 0 0 10] >> /K 0"]),
        plain
    );
}

const LABELLED: &str = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\n/Figure << /MCID 0 >> BDC BT /F1 12 Tf 72 500 Td (Label) Tj ET q 200 0 0 100 72 500 cm /Im1 Do Q EMC\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";

#[test]
fn the_text_a_figure_paints_is_replaced_by_its_image() {
    assert_eq!(
        read_figure_in(LABELLED, &["/Alt (Chart) /K 0"]),
        around("![Chart]()")
    );
}

#[test]
fn the_text_of_a_figure_with_no_other_geometry_places_its_image() {
    let content = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\n/Figure << /MCID 0 >> BDC BT /F1 12 Tf 72 500 Td (Label) Tj ET EMC\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";
    assert_eq!(
        read_figure_in(content, &["/Alt (Chart) /K 0"]),
        around("![Chart]()")
    );
}

#[test]
fn the_text_of_a_figure_that_is_left_out_is_still_read() {
    for figure in ["/K 0", "/Alt () /K 0", "/Alt (  ) /ActualText () /K 0"] {
        let text = read_figure_in(LABELLED, &[figure]);
        assert!(!text.contains("!["), "{text}");
        assert!(text.contains("Label"), "{text}");
    }
}

fn read_stamps_as(
    kind: &str,
    appearance: Option<&str>,
    annotations: &[&str],
    figures: &[&str],
) -> String {
    let annotations: Vec<String> = annotations.iter().map(ToString::to_string).collect();
    let figures: Vec<String> = figures.iter().map(ToString::to_string).collect();
    let file = crate::hostile::stamp_pdf(kind, appearance, &annotations, &figures);
    let text = Document::from_bytes(file).unwrap().markdown(..).unwrap();
    text.strip_prefix("<!-- page 1 -->\n\n")
        .unwrap_or(&text)
        .to_string()
}

fn read_stamps(annotations: &[&str], figures: &[&str]) -> String {
    read_stamps_as("Figure", None, annotations, figures)
}

const STAMPED: &str = "/Alt (An elephant) /K << /Type /OBJR /Pg 3 0 R /Obj 7 0 R >>";

#[test]
fn a_figure_reaching_an_annotation_is_placed_at_its_rect() {
    assert_eq!(
        read_stamps(&["/Rect [72 500 272 600]"], &[STAMPED]),
        around("![An elephant]()")
    );
}

#[test]
fn a_figure_reaching_an_annotation_from_inside_an_array_is_placed() {
    assert_eq!(
        read_stamps(
            &["/Rect [72 500 272 600]"],
            &["/Alt (An elephant) /K [<< /Type /OBJR /Obj 7 0 R >>]"]
        ),
        around("![An elephant]()")
    );
}

#[test]
fn a_hidden_annotation_gives_a_figure_no_box() {
    let plain = "Above the figure\n\nBelow the figure\n";
    for flags in ["2", "32", "34"] {
        let rect = format!("/F {flags} /Rect [72 500 272 600]");
        assert_eq!(read_stamps(&[&rect], &[STAMPED]), plain);
    }
}

#[test]
fn an_object_reference_to_something_else_than_an_annotation_is_ignored() {
    let plain = "Above the figure\n\nBelow the figure\n";
    assert_eq!(
        read_stamps(
            &["/Rect [72 500 272 600]"],
            &["/Alt (Lost) /K << /Type /OBJR /Obj 4 0 R >>"]
        ),
        plain
    );
    assert_eq!(
        read_stamps(
            &["/Rect [72 500 272 600]"],
            &["/Alt (Lost) /K << /Type /OBJR /Obj 99 0 R >>"]
        ),
        plain
    );
    assert_eq!(
        read_stamps(
            &["/Rect [72 500 272 600]"],
            &["/Alt (Lost) /K << /Type /OBJR /Obj 6 0 R >>"]
        ),
        plain
    );
}

#[test]
fn an_annotation_reached_from_an_element_that_is_no_figure_changes_nothing() {
    let text = read_stamps_as("Div", None, &["/Rect [72 500 272 600]"], &[STAMPED]);
    assert_eq!(text, "Above the figure\n\nBelow the figure\n");
}

#[test]
fn a_degenerate_annotation_rect_gives_a_figure_no_box() {
    let plain = "Above the figure\n\nBelow the figure\n";
    for rect in ["/Rect [72 500 72 600]", "/Rect [1 2 3]", "/Rect (x)"] {
        assert_eq!(read_stamps(&[rect], &[STAMPED]), plain);
    }
}

fn two_columns() -> String {
    let mut content = String::new();
    for (side, x) in [("left", 72), ("right", 330)] {
        for row in 0..8 {
            let y = 700 - 14 * row;
            content.push_str(&format!(
                "BT /F1 12 Tf {x} {y} Td (The {side} column line {row} runs on) Tj ET\n"
            ));
        }
    }
    content
}

fn read_columns(figures: &[&str], annotations: &[&str]) -> String {
    let annotations: Vec<String> = annotations.iter().map(ToString::to_string).collect();
    let figures: Vec<String> = figures.iter().map(ToString::to_string).collect();
    let file = crate::hostile::stamp_pdf_on(&two_columns(), "Figure", None, &annotations, &figures);
    Document::from_bytes(file).unwrap().markdown(..).unwrap()
}

#[test]
fn a_figure_over_both_columns_does_not_change_the_order_of_their_text() {
    let plain = read_columns(&[], &[]);
    for rect in [
        "/Rect [72 595 540 640]",
        "/Rect [72 500 540 560]",
        "/Rect [72 20 540 60]",
    ] {
        let with = read_columns(&[STAMPED], &[rect]);
        assert!(with.contains("![An elephant]()"), "{with}");
        let without: String = with
            .lines()
            .filter(|line| *line != "![An elephant]()")
            .collect::<Vec<_>>()
            .join("\n");
        let squeezed = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(squeezed(&without), squeezed(&plain), "{with}");
    }
}

#[test]
fn the_appearance_text_of_an_annotation_a_figure_reaches_is_replaced_by_its_image() {
    let stamp = "BT /F1 20 Tf 10 40 Td (APPROVED) Tj ET";
    let rect = ["/Rect [72 500 272 600]"];
    assert_eq!(
        read_stamps_as("Figure", Some(stamp), &rect, &[STAMPED]),
        around("![An elephant]()")
    );
    let text = read_stamps_as("Div", Some(stamp), &rect, &[STAMPED]);
    assert!(text.contains("APPROVED"), "{text}");
    assert!(!text.contains("!["), "{text}");
}

#[test]
fn an_untagged_figure_reads_as_before() {
    let document =
        Document::from_bytes(crate::hostile::with_content(crate::hostile::FIGURE_CONTENT)).unwrap();
    let text = document.markdown(..).unwrap();
    assert!(!text.contains("!["), "{text}");
}

fn read_text(bytes: Vec<u8>) -> String {
    Document::from_bytes(bytes).unwrap().markdown(..).unwrap()
}

#[test]
fn type3_words_read_whole_from_the_boxes_the_glyphs_declare_whatever_the_font_box_says() {
    for bbox in ["[0 0 0 0]", "[-32768 -32768 32767 32767]", "[0 -14 64 58]"] {
        let text = read_text(crate::hostile::type3_words(16, bbox));
        assert_eq!(text.matches("ab").count(), 16, "{bbox}: {text}");
        assert!(!text.contains("a b"), "{bbox}: {text}");
    }
}

#[test]
fn damaged_type3_procedures_leave_the_other_glyphs_readable() {
    let text = read_text(crate::hostile::type3_damaged(100_000));
    assert!(text.contains('a'), "{text}");
}

fn rows_from(range: Range<usize>) -> Vec<String> {
    range.map(crate::hostile::full_row).collect()
}

fn joined_rows(range: Range<usize>) -> String {
    rows_from(range).join(" ")
}

fn page_of(rows: &[String], noted: Option<usize>) -> String {
    crate::hostile::rows_at(72, 700, rows, noted)
}

fn next_paragraph() -> String {
    crate::hostile::rows_at(72, 600, &["Next paragraph starts here.".to_string()], None)
}

fn carried(contents: &[String]) -> Document {
    Document::from_bytes(crate::hostile::paged(contents)).unwrap()
}

fn end_of_paragraph(rows: &mut Vec<String>) -> String {
    rows.push("tail end.".to_string());
    page_of(rows, None) + &next_paragraph()
}

#[test]
fn a_paragraph_that_runs_from_one_page_onto_the_next_is_one_paragraph() {
    let mut second = rows_from(5..7);
    let document = carried(&[
        page_of(&rows_from(0..5), None),
        end_of_paragraph(&mut second),
    ]);
    assert_eq!(
        document.markdown(..).unwrap(),
        format!(
            "<!-- page 1 -->\n\n{} tail end.\n\n<!-- page 2 -->\n\nNext paragraph starts here.\n",
            joined_rows(0..7)
        )
    );
}

#[test]
fn a_word_hyphenated_across_a_page_break_is_joined_without_the_hyphen() {
    let mut first = rows_from(0..4);
    first.push("alpha bravo charlie delta echo foxtrot gol-".to_string());
    let mut second = vec!["f bravo charlie delta echo foxtrot alpha".to_string()];
    second.push(crate::hostile::full_row(6));
    let document = carried(&[page_of(&first, None), end_of_paragraph(&mut second)]);
    let markdown = document.markdown(..).unwrap();
    assert!(
        markdown.contains("echo foxtrot golf bravo charlie delta echo foxtrot alpha "),
        "{markdown}"
    );
    assert!(!markdown.contains("gol-"), "{markdown}");
    assert_eq!(markdown.matches("<!-- page").count(), 2);
    assert!(markdown.find("tail end.").unwrap() < markdown.find("<!-- page 2").unwrap());
}

#[test]
fn a_page_that_opens_with_an_indented_line_starts_a_new_paragraph() {
    let mut second = rows_from(5..7);
    let mut content = crate::hostile::rows_at(90, 700, &second[..1], None);
    content.push_str(&crate::hostile::rows_at(72, 686, &second[1..], None));
    second.clear();
    let document = carried(&[page_of(&rows_from(0..5), None), content]);
    assert_eq!(
        document.markdown(..).unwrap(),
        format!(
            "<!-- page 1 -->\n\n{}\n\n<!-- page 2 -->\n\n{}\n",
            joined_rows(0..5),
            joined_rows(5..7)
        )
    );
}

#[test]
fn a_page_that_ends_a_sentence_leaves_the_next_page_apart() {
    let mut first = rows_from(0..4);
    first.push(format!("{}.", crate::hostile::full_row(4)));
    let mut second = rows_from(5..7);
    let document = carried(&[page_of(&first, None), end_of_paragraph(&mut second)]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    assert!(before.trim_end().ends_with("delta."), "{markdown}");
    assert!(!before.contains("tail end."), "{markdown}");
    assert!(after.contains("tail end."), "{markdown}");
}

fn item_rows(top: u32, number: usize, rows: &[String], noted: Option<usize>) -> String {
    let y = top;
    let mut content = format!(
        "BT /F1 12 Tf 72 {y} Td ({number}.) Tj 18 0 Td ({}) Tj ET\n",
        rows[0]
    );
    content.push_str(&crate::hostile::rows_at(90, top - 14, &rows[1..], noted));
    content
}

fn list_ending_in_full_row(noted: Option<usize>) -> String {
    let mut content = item_rows(700, 5, &rows_from(0..2), noted);
    content.push_str(&item_rows(658, 6, &rows_from(2..4), None));
    content.push_str(&item_rows(616, 7, &rows_from(4..7), None));
    content
}

fn item_tail_page(left: u32) -> String {
    let mut rows = rows_from(7..8);
    rows.push("tail end.".to_string());
    let mut content = crate::hostile::rows_at(left, 700, &rows, None);
    content.push_str(&item_rows(660, 8, &rows_from(8..10), None));
    content
}

#[test]
fn a_list_item_that_runs_from_one_page_onto_the_next_is_one_item() {
    let document = carried(&[list_ending_in_full_row(None), item_tail_page(90)]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    let item = format!("7. {} {} tail end.", joined_rows(4..7), joined_rows(7..8));
    assert!(before.trim_end().ends_with(&item), "{markdown}");
    assert!(after.trim_start().starts_with("8. "), "{markdown}");
    assert!(!after.contains("tail end."), "{markdown}");
}

fn short_rows(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_string()).collect()
}

fn item_tail_then(tail: &[String], rest: impl Fn(u32) -> String) -> String {
    let mut content = crate::hostile::rows_at(90, 700, tail, None);
    let below = 700 - 14 * tail.len() as u32 - 12;
    content.push_str(&rest(below));
    content
}

fn sibling_items(top: u32) -> String {
    let mut content = item_rows(top, 8, &rows_from(8..10), None);
    content.push_str(&item_rows(top - 42, 9, &rows_from(10..12), None));
    content
}

fn bullet_items(top: u32) -> String {
    format!(
        "BT /F1 12 Tf 72 {top} Td (-) Tj 18 0 Td ({}) Tj ET\n",
        rows_from(8..9)[0]
    )
}

fn paragraph_below(top: u32) -> String {
    crate::hostile::rows_at(72, top, &rows_from(8..10), None)
}

fn page_break_of(second: String) -> (String, String) {
    let document = carried(&[list_ending_in_full_row(None), second]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    (before.to_string(), after.to_string())
}

#[test]
fn one_short_line_of_an_item_before_its_siblings_goes_on_the_item() {
    let tail = short_rows(&["tail end."]);
    let (before, after) = page_break_of(item_tail_then(&tail, sibling_items));
    assert!(before.trim_end().ends_with("tail end."), "{before}");
    assert!(!after.contains("tail end."), "{after}");
    assert!(after.trim_start().starts_with("8. "), "{after}");
}

#[test]
fn two_short_lines_of_an_item_before_its_siblings_go_on_the_item() {
    let tail = short_rows(&["a short tail", "tail end."]);
    let (before, after) = page_break_of(item_tail_then(&tail, sibling_items));
    assert!(
        before.trim_end().ends_with("a short tail tail end."),
        "{before}"
    );
    assert!(after.trim_start().starts_with("8. "), "{after}");
}

#[test]
fn a_short_caption_before_a_paragraph_stays_apart_from_the_item() {
    let tail = short_rows(&["Figure 3: tools by office", "drawn from the 2026 survey"]);
    let (before, after) = page_break_of(item_tail_then(&tail, paragraph_below));
    assert!(before.trim_end().ends_with(&joined_rows(4..7)), "{before}");
    assert!(after.contains("Figure 3: tools by office"), "{after}");
}

#[test]
fn one_short_line_before_a_paragraph_stays_apart_from_the_item() {
    let tail = short_rows(&["Figure 3: tools by office"]);
    let (before, after) = page_break_of(item_tail_then(&tail, paragraph_below));
    assert!(before.trim_end().ends_with(&joined_rows(4..7)), "{before}");
    assert!(after.contains("Figure 3: tools by office"), "{after}");
}

#[test]
fn a_short_tail_before_a_sibling_of_another_kind_stays_apart_from_the_item() {
    let tail = short_rows(&["tail end."]);
    let (before, after) = page_break_of(item_tail_then(&tail, bullet_items));
    assert!(before.trim_end().ends_with(&joined_rows(4..7)), "{before}");
    assert!(after.contains("tail end."), "{after}");
}

#[test]
fn the_last_item_of_a_list_goes_on_in_a_full_line_without_a_sibling_after_it() {
    let mut tail = rows_from(7..8);
    tail.push("tail end.".to_string());
    let (before, after) = page_break_of(item_tail_then(&tail, paragraph_below));
    assert!(before.trim_end().ends_with("tail end."), "{before}");
    assert!(!after.contains("tail end."), "{after}");
}

#[test]
fn a_paragraph_flush_with_the_list_after_a_page_break_stays_apart() {
    let document = carried(&[list_ending_in_full_row(None), item_tail_page(72)]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    assert!(
        before.trim_end().ends_with(&joined_rows(4..7)),
        "{markdown}"
    );
    assert!(after.contains("tail end."), "{markdown}");
}

#[test]
fn the_notes_of_a_page_stay_before_its_marker_when_a_list_item_goes_on() {
    let mut first = list_ending_in_full_row(Some(0));
    first.push_str("BT /F1 8 Tf 72 50 Td (1 Note one.) Tj ET\n");
    let document = carried(&[first, item_tail_page(90)]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    assert!(before.contains("tail end."), "{markdown}");
    assert!(before.contains("[^1]"), "{markdown}");
    assert!(before.trim_end().ends_with("[^1]: Note one."), "{markdown}");
    assert!(!after.contains("tail end."), "{markdown}");
}

#[test]
fn a_page_of_an_item_tail_read_alone_is_unchanged() {
    let document = carried(&[list_ending_in_full_row(None), item_tail_page(90)]);
    let alone = document.markdown(1..2).unwrap();
    let tail = format!("<!-- page 2 -->\n\n{} tail end.\n\n8. ", joined_rows(7..8));
    assert!(alone.starts_with(&tail), "{alone}");
    assert_eq!(alone.matches("<!-- page").count(), 1, "{alone}");
}

#[test]
fn the_notes_of_a_page_stay_before_its_marker_when_the_paragraph_goes_on() {
    let mut second = rows_from(5..7);
    let mut first = crate::hostile::rows_at(72, 700, &rows_from(0..5), Some(1));
    first.push_str("BT /F1 8 Tf 72 50 Td (1 Note one.) Tj ET\n");
    let document = carried(&[first, end_of_paragraph(&mut second)]);
    let markdown = document.markdown(..).unwrap();
    let parts: Vec<&str> = markdown.split("\n\n").collect();
    assert_eq!(parts.len(), 5, "{markdown}");
    assert_eq!(parts[0], "<!-- page 1 -->");
    assert!(parts[1].ends_with(" tail end."), "{markdown}");
    assert!(parts[1].contains("[^1]"), "{markdown}");
    assert_eq!(parts[2], "[^1]: Note one.");
    assert_eq!(parts[3], "<!-- page 2 -->");
    assert_eq!(parts[4], "Next paragraph starts here.\n");
}

#[test]
fn a_paragraph_that_fills_a_page_goes_on_to_the_third_page() {
    let mut third = rows_from(12..14);
    let document = carried(&[
        page_of(&rows_from(0..5), None),
        page_of(&rows_from(5..12), None),
        end_of_paragraph(&mut third),
    ]);
    assert_eq!(
        document.markdown(..).unwrap(),
        format!(
            "<!-- page 1 -->\n\n{} tail end.\n\n<!-- page 2 -->\n\n<!-- page 3 -->\n\nNext paragraph starts here.\n",
            joined_rows(0..14)
        )
    );
}

#[test]
fn a_page_read_alone_starts_with_the_fragment_that_ran_on_to_it() {
    let mut second = rows_from(5..7);
    let document = carried(&[
        page_of(&rows_from(0..5), None),
        end_of_paragraph(&mut second),
    ]);
    assert_eq!(
        document.markdown(1..2).unwrap(),
        format!(
            "<!-- page 2 -->\n\n{} tail end.\n\nNext paragraph starts here.\n",
            joined_rows(5..7)
        )
    );
    assert_eq!(
        document.markdown(0..1).unwrap(),
        format!("<!-- page 1 -->\n\n{}\n", joined_rows(0..5))
    );
}

#[test]
fn running_furniture_does_not_keep_a_paragraph_from_going_on() {
    let furnish = |content: String, page: usize| {
        format!(
            "BT /F1 9 Tf 72 770 Td (Running Title) Tj ET\nBT /F1 9 Tf 300 30 Td (Page) Tj ET\nBT /F1 9 Tf 300 20 Td ({}) Tj ET\n{content}",
            page + 1
        )
    };
    let mut third = rows_from(12..14);
    let document = carried(&[
        furnish(page_of(&rows_from(0..5), None), 0),
        furnish(page_of(&rows_from(5..12), None), 1),
        furnish(end_of_paragraph(&mut third), 2),
    ]);
    assert_eq!(
        document.markdown(..).unwrap(),
        format!(
            "<!-- page 1 -->\n\nRunning Title\n\n{} tail end.\n\n<!-- page 2 -->\n\n<!-- page 3 -->\n\nNext paragraph starts here.\n",
            joined_rows(0..14)
        )
    );
}

#[test]
fn short_lines_at_the_top_of_the_next_page_do_not_go_on_with_a_paragraph() {
    let short = ["Prepared by".to_string(), "Kim Minsu".to_string()];
    let second = page_of(&short, None) + &next_paragraph();
    let document = carried(&[page_of(&rows_from(0..5), None), second]);
    let markdown = document.markdown(..).unwrap();
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    assert!(!before.contains("Prepared by"), "{markdown}");
    assert!(after.contains("Prepared by"), "{markdown}");
}

fn table_page(top: u32, widths: &[u32], rows: &[Vec<String>]) -> String {
    crate::hostile::ruled_rows(72, top, widths, rows)
}

fn with_header(rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut all = vec![crate::hostile::header_row()];
    all.extend(rows);
    all
}

fn separators(markdown: &str) -> usize {
    markdown
        .lines()
        .filter(|line| line.starts_with("| ---"))
        .count()
}

const THREE: [u32; 3] = [120, 120, 120];

fn stores(range: Range<usize>) -> Vec<Vec<String>> {
    crate::hostile::store_rows(range)
}

#[test]
fn a_table_that_runs_onto_the_next_page_is_one_table_without_the_repeated_header() {
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &THREE, &with_header(stores(2..4))),
    ]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(
        markdown.matches("| Store | City | Revenue |").count(),
        1,
        "{markdown}"
    );
    assert_eq!(separators(&markdown), 1, "{markdown}");
    assert!(
        markdown.contains("| Store 1 | City 1 | 101 |\n| Store 2 | City 2 | 102 |"),
        "{markdown}"
    );
    assert!(
        markdown.ends_with("| Store 3 | City 3 | 103 |\n\n<!-- page 2 -->\n"),
        "{markdown}"
    );
}

#[test]
fn a_table_whose_header_the_next_page_does_not_repeat_keeps_that_row_as_a_body_row() {
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &THREE, &stores(2..4)),
    ]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 1, "{markdown}");
    assert!(
        markdown.contains("| Store 1 | City 1 | 101 |\n| Store 2 | City 2 | 102 |"),
        "{markdown}"
    );
    assert!(
        markdown.ends_with("| Store 3 | City 3 | 103 |\n\n<!-- page 2 -->\n"),
        "{markdown}"
    );
}

#[test]
fn tables_with_different_column_counts_stay_two_tables() {
    let narrow = vec![
        vec!["Store".to_string(), "City".to_string()],
        vec!["Store 2".to_string(), "City 2".to_string()],
    ];
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &[180, 180], &narrow),
    ]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 2, "{markdown}");
    assert!(
        markdown.contains("\n\n<!-- page 2 -->\n\n| Store | City |"),
        "{markdown}"
    );
}

#[test]
fn a_table_split_into_other_columns_stays_two_tables() {
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &[60, 180, 120], &with_header(stores(2..4))),
    ]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 2, "{markdown}");
}

#[test]
fn a_paragraph_under_the_table_keeps_the_next_table_apart() {
    let mut first = table_page(740, &THREE, &with_header(stores(0..2)));
    first.push_str(&crate::hostile::rows_at(
        72,
        600,
        &["Summary below.".to_string()],
        None,
    ));
    let document = carried(&[first, table_page(740, &THREE, &with_header(stores(2..4)))]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 2, "{markdown}");
}

#[test]
fn a_table_that_runs_through_three_pages_is_one_table() {
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &THREE, &with_header(stores(2..4))),
        table_page(740, &THREE, &with_header(stores(4..6))),
    ]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 1, "{markdown}");
    assert_eq!(
        markdown.matches("| Store | City | Revenue |").count(),
        1,
        "{markdown}"
    );
    assert!(
        markdown.ends_with("| Store 5 | City 5 | 105 |\n\n<!-- page 2 -->\n\n<!-- page 3 -->\n"),
        "{markdown}"
    );
}

#[test]
fn the_second_page_of_a_table_read_alone_is_unchanged() {
    let document = carried(&[
        table_page(740, &THREE, &with_header(stores(0..2))),
        table_page(740, &THREE, &with_header(stores(2..4))),
    ]);
    let markdown = document.markdown(1..2).unwrap();
    assert_eq!(
        markdown.matches("| Store | City | Revenue |").count(),
        1,
        "{markdown}"
    );
    assert!(
        markdown.starts_with("<!-- page 2 -->\n\n| Store | City | Revenue |"),
        "{markdown}"
    );
}

#[test]
fn a_footnote_of_the_first_page_stays_before_the_marker_of_the_table_that_goes_on() {
    let mut first = page_of(&["Revenue by store".to_string()], Some(0))
        + &table_page(700, &THREE, &with_header(stores(0..30)));
    first.push_str("BT /F1 8 Tf 72 50 Td (1 Note on page one.) Tj ET\n");
    let document = carried(&[first, table_page(720, &THREE, &with_header(stores(30..32)))]);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(separators(&markdown), 1, "{markdown}");
    let (before, after) = markdown.split_once("<!-- page 2 -->").unwrap();
    assert!(
        before.contains("| Store 31 | City 31 | 131 |"),
        "{markdown}"
    );
    assert!(before.contains("Note on page one."), "{markdown}");
    assert!(!after.contains('|'), "{markdown}");
}

#[test]
fn a_table_that_ends_above_the_foot_of_the_text_area_does_not_go_on_to_the_next_page() {
    let document = carried(&[
        table_page(400, &THREE, &with_header(stores(0..2))),
        table_page(740, &THREE, &with_header(stores(2..4))),
        table_page(740, &THREE, &with_header(stores(4..34))),
    ]);
    assert_eq!(separators(&document.markdown(..).unwrap()), 3);
}
