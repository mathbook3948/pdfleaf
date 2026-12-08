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
    let store = Store::open(Arc::from(repeated_kid_file(extra_keys, kids))).unwrap();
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

const TABLE_PAGES: usize = 12;

fn table_page(number: usize) -> String {
    let mut content =
        format!("BT /F1 18 Tf 72 740 Td (Section {number}) Tj ET\nBT /F1 12 Tf 72 700 Td\n");
    for _ in 0..8 {
        content.push_str(
            "(Plain running text that is long enough to be the body of the page.) Tj 0 -16 Td\n",
        );
    }
    content.push_str("ET\n");
    for row in 0..4 {
        content.push_str(&format!("72 {} 300 0.5 re f\n", 400 - 30 * row));
    }
    for column in 0..4 {
        content.push_str(&format!("{} 310 0.5 90 re f\n", 72 + 100 * column));
    }
    for row in 0..3 {
        for column in 0..3 {
            content.push_str(&format!(
                "BT /F1 10 Tf 1 0 0 1 {} {} Tm (cell {row} {column}) Tj ET\n",
                80 + 100 * column,
                370 - 30 * row
            ));
        }
    }
    for step in 0..200 {
        content.push_str(&format!(
            "{} 100 m {} 140 l S\n",
            20 + 2 * step,
            20 + 2 * step
        ));
    }
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

fn table_pages_document() -> Document {
    let streams: Vec<String> = (0..TABLE_PAGES).map(table_page).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {TABLE_PAGES} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> >>",
            (0..TABLE_PAGES)
                .map(|page| format!("{} 0 R", 4 + page))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        HELVETICA.to_string(),
    ];
    for page in 0..TABLE_PAGES {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
            4 + TABLE_PAGES + page
        ));
    }
    objects.extend(streams);
    let refs: Vec<&str> = objects.iter().map(String::as_str).collect();
    Document::from_bytes(file(&refs, 1)).unwrap()
}

fn work_to(run: impl FnOnce(&Document)) -> u64 {
    crate::work::measure(|| run(&table_pages_document())).1
}

#[test]
fn the_survey_costs_one_read_of_every_page_and_not_two() {
    let read = work_to(|document| {
        (0..TABLE_PAGES).for_each(|index| {
            document.page(index).unwrap();
        })
    });
    let surveyed = work_to(|document| {
        document.survey_document(SURVEY_HELD_WEIGHT);
    });
    assert!(surveyed <= read + read / 10, "{surveyed} against {read}");
}

#[test]
fn a_survey_that_keeps_no_page_reads_every_page_again_and_ranks_the_same() {
    let read = work_to(|document| {
        (0..TABLE_PAGES).for_each(|index| {
            document.page(index).unwrap();
        })
    });
    let rereading = work_to(|document| {
        document.survey_document(0);
    });
    assert!(rereading >= read + read / 2, "{rereading} against {read}");
    for document in [table_pages_document(), three_titled_pages()] {
        assert_eq!(
            format!("{:?}", document.survey_document(0)),
            format!("{:?}", document.survey_document(SURVEY_HELD_WEIGHT))
        );
    }
}

#[test]
fn a_survey_that_keeps_some_pages_ranks_the_same() {
    let document = table_pages_document();
    let held = document.page(0).unwrap().slimmed().weight();
    assert_eq!(
        format!("{:?}", document.survey_document(held * 5 + held / 2)),
        format!("{:?}", document.survey_document(SURVEY_HELD_WEIGHT))
    );
}

#[test]
fn a_read_after_the_first_costs_its_own_range_only() {
    let document = table_pages_document();
    document.markdown(0..1).unwrap();
    let (_, later) = crate::work::measure(|| document.markdown(5..6).unwrap());
    let read = work_to(|document| {
        (0..TABLE_PAGES).for_each(|index| {
            document.page(index).unwrap();
        })
    });
    assert!(
        later <= 2 * read / TABLE_PAGES as u64,
        "{later} against {read}"
    );
}
