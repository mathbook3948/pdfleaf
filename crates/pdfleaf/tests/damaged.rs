use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pdfleaf::Document;
use pdfleaf::ErrorKind;

#[path = "../src/hostile.test.rs"]
mod hostile;

use hostile::CONTENT;
use hostile::GREETING;
use hostile::Nesting;
use hostile::blank_stream_object;
use hostile::stream_object;
use hostile::valid_pdf;
use hostile::with_objects;

fn replace(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains(from), "{from} not in the file");
    text.replacen(from, to, 1).into_bytes()
}

#[derive(Debug)]
enum Outcome {
    Refused(ErrorKind),
    Read(String),
}

const HANG_GUARD: Duration = Duration::from_secs(600);

fn guarded<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    let worker = thread::spawn(move || {
        let _ = sender.send(work());
    });
    match receiver.recv_timeout(HANG_GUARD) {
        Ok(value) => {
            worker.join().unwrap();
            value
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            panic!("no answer within {HANG_GUARD:?}, so reading it hangs")
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => match worker.join() {
            Err(panic) => std::panic::resume_unwind(panic),
            Ok(()) => unreachable!("the worker ended without an answer"),
        },
    }
}

fn survives(bytes: Vec<u8>) -> Outcome {
    guarded(move || match Document::from_bytes(bytes) {
        Err(error) => Outcome::Refused(error.kind()),
        Ok(document) => {
            let mut text = String::new();
            for index in 0..document.page_count().min(8) {
                if let Ok(page) = document.markdown(index..=index) {
                    text.push_str(&page);
                }
            }
            if let Ok(markdown) = document.markdown(..) {
                text.push_str(&markdown);
            }
            Outcome::Read(text)
        }
    })
}

fn first_page_refusal(bytes: Vec<u8>) -> Option<ErrorKind> {
    guarded(move || {
        Document::from_bytes(bytes)
            .and_then(|document| document.markdown(0..1))
            .err()
            .map(|error| error.kind())
    })
}

fn recovers(bytes: Vec<u8>) {
    match survives(bytes) {
        Outcome::Read(text) => assert!(text.contains(GREETING), "{text}"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}

#[test]
fn empty_input_is_not_a_pdf() {
    match survives(Vec::new()) {
        Outcome::Refused(kind) => assert_eq!(kind, ErrorKind::NotPdf),
        Outcome::Read(text) => panic!("read {text:?} from nothing"),
    }
}

#[test]
fn garbage_is_not_a_pdf() {
    for bytes in [
        &b"\x00\x01\x02\xff"[..],
        b"hello",
        b"PK\x03\x04 not a pdf",
        b"%PD",
    ] {
        match survives(bytes.to_vec()) {
            Outcome::Refused(kind) => assert_eq!(kind, ErrorKind::NotPdf, "{bytes:?}"),
            Outcome::Read(text) => panic!("read {text:?} from {bytes:?}"),
        }
    }
}

#[test]
fn a_header_alone_gives_no_document() {
    for bytes in [&b"%PDF-1.7"[..], b"%PDF-1.7\n", b"%PDF-1.7\n%%EOF\n"] {
        match survives(bytes.to_vec()) {
            Outcome::Refused(_) => {}
            Outcome::Read(text) => {
                assert!(text.trim().is_empty() || text.contains("<!--"), "{text}")
            }
        }
    }
}

#[test]
fn a_file_with_no_header_is_read_when_it_holds_a_catalog() {
    let valid = valid_pdf();
    let body = &valid[b"%PDF-1.7\n".len()..];
    recovers(body.to_vec());
    let mut spliced = b"%\xe2\xe3\xcf\xd3\n".to_vec();
    spliced.extend_from_slice(body);
    recovers(spliced);
    let mut without_table = body.to_vec();
    let at = String::from_utf8_lossy(&without_table)
        .rfind("\nxref\n")
        .unwrap();
    without_table.truncate(at);
    recovers(without_table);
}

#[test]
fn a_file_with_no_header_and_no_catalog_or_page_is_not_a_pdf() {
    for bytes in [
        &b"1 0 obj\n<< /A 1 >>\nendobj\n"[..],
        b"1 0 obj\n(text)\nendobj\ntrailer\n<< /Size 2 >>\n",
    ] {
        match survives(bytes.to_vec()) {
            Outcome::Refused(kind) => assert_eq!(kind, ErrorKind::NotPdf, "{bytes:?}"),
            Outcome::Read(text) => panic!("read {text:?} from {bytes:?}"),
        }
    }
}

#[test]
fn a_type0_font_with_no_descendant_shows_its_text_as_a_simple_font() {
    let bytes = with_objects(|objects| {
        objects[4] = b"<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica >>".to_vec();
    });
    recovers(bytes);
}

#[test]
fn a_keyword_in_the_dictionary_of_a_font_does_not_lose_the_font() {
    let bytes = with_objects(|objects| {
        objects[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica MS >>".to_vec();
    });
    recovers(bytes);
}

#[test]
fn the_control_file_parses_and_gives_its_text() {
    match survives(valid_pdf()) {
        Outcome::Read(text) => assert!(text.contains(GREETING), "{text}"),
        Outcome::Refused(kind) => panic!("the control file was refused: {kind:?}"),
    }
    let document = Document::from_bytes(valid_pdf()).unwrap();
    assert_eq!(document.page_count(), 1);
    assert!(document.markdown(0..1).unwrap().contains(GREETING));
    assert_eq!(
        document.markdown(1..2).unwrap_err().kind(),
        ErrorKind::PageOutOfRange
    );
}

#[test]
fn a_corrupted_startxref_is_survived() {
    let valid = valid_pdf();
    let text = String::from_utf8(valid.clone()).unwrap();
    let at = text.rfind("startxref\n").unwrap() + "startxref\n".len();
    for number in [
        "0",
        "7",
        "999999999",
        "99999999999999999999999",
        "-5",
        "abc",
    ] {
        let mut bytes = valid[..at].to_vec();
        bytes.extend_from_slice(number.as_bytes());
        bytes.extend_from_slice(b"\n%%EOF\n");
        recovers(bytes);
    }
}

#[test]
fn a_garbage_xref_table_is_survived() {
    let valid = valid_pdf();
    let text = String::from_utf8(valid.clone()).unwrap();
    let start = text.rfind("\nxref\n").unwrap() + 1;
    let end = text.rfind("trailer").unwrap();
    let mut bytes = valid[..start].to_vec();
    bytes.extend_from_slice(b"xref\n0 6\nthis is not an xref table at all\n\xff\xfe\n");
    bytes.extend_from_slice(&valid[end..]);
    recovers(bytes);
    let mut bytes = valid[..start].to_vec();
    bytes.extend_from_slice(&[0xa5; 300]);
    recovers(bytes);
}

#[test]
fn a_stream_length_far_too_large_is_survived() {
    recovers(hostile::huge_declared_length(100_000_000));
}

#[test]
fn a_stream_length_far_too_small_is_survived() {
    for length in [0, 1, 5] {
        recovers(hostile::huge_declared_length(length));
    }
}

#[test]
fn a_two_gigabyte_length_claim_is_survived() {
    for length in [2_147_483_647_usize, 4_294_967_296, usize::MAX] {
        recovers(hostile::huge_declared_length(length));
    }
}

#[test]
fn kids_that_point_at_their_own_node_are_survived() {
    let bytes = with_objects(|objects| {
        objects[1] = b"<< /Type /Pages /Kids [2 0 R] /Count 1 >>".to_vec();
    });
    survives(bytes);
}

#[test]
fn a_page_that_points_back_at_the_tree_is_survived() {
    let bytes = with_objects(|objects| {
        objects[1] = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec();
        objects[2] = b"<< /Type /Pages /Kids [2 0 R] /Count 1 /Parent 2 0 R >>".to_vec();
    });
    survives(bytes);
    let bytes = with_objects(|objects| {
        objects[1] = b"<< /Type /Pages /Kids [3 0 R 3 0 R 3 0 R] /Count 3 >>".to_vec();
    });
    survives(bytes);
}

#[test]
fn the_root_pages_entry_pointing_at_a_page_is_survived() {
    let bytes = with_objects(|objects| {
        objects[0] = b"<< /Type /Catalog /Pages 3 0 R >>".to_vec();
    });
    survives(bytes);
}

#[test]
fn a_content_stream_cut_in_the_middle_of_a_text_block_is_survived() {
    for cut in 0..CONTENT.len() {
        let bytes = with_objects(|objects| {
            objects[3] = stream_object("", &CONTENT[..cut]);
        });
        survives(bytes);
    }
}

#[test]
fn a_file_cut_in_the_middle_is_survived() {
    let valid = valid_pdf();
    for cut in (0..valid.len()).step_by(7) {
        survives(valid[..cut].to_vec());
    }
}

#[test]
fn contents_that_is_not_a_stream_is_survived() {
    for contents in [
        "42",
        "(a string)",
        "null",
        "<< /Length 3 >>",
        "[1 2 3]",
        "[4 0 R 4 0 R]",
    ] {
        let bytes = with_objects(|objects| {
            objects[2] = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {contents} >>"
            )
            .into_bytes();
        });
        survives(bytes);
    }
}

#[test]
fn a_page_without_contents_is_survived() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec();
    });
    match survives(bytes) {
        Outcome::Read(text) => assert!(!text.contains(GREETING), "{text}"),
        Outcome::Refused(_) => {}
    }
}

#[test]
fn a_strange_media_box_is_survived() {
    for media_box in [
        "[0 0 0 0]",
        "[(a) (b) (c) (d)]",
        "[0 0 612]",
        "[0 0 1e400 792]",
        "[0 0 -612 -792]",
        "[0 0 612 792 5 5]",
        "[1000000000 1000000000 1000000001 1000000001]",
        "[0 0 0.000001 0.000001]",
        "(not an array)",
        "[0 0 612 792 ]",
    ] {
        let bytes = with_objects(|objects| {
            objects[2] = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox {media_box} /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            )
            .into_bytes();
        });
        survives(bytes);
    }
}

#[test]
fn a_zero_media_box_still_gives_the_text() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 0 0] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec();
    });
    match survives(bytes) {
        Outcome::Read(text) => assert!(text.contains(GREETING), "{text}"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}

#[test]
fn deeply_nested_arrays_and_dictionaries_are_survived() {
    let depth = 1000;
    for nesting in Nesting::ALL {
        survives(hostile::nested_as_object(depth, nesting));
        survives(hostile::nested_in_page(depth, nesting));
        survives(hostile::nested_in_content(depth, nesting));
    }
}

#[test]
fn deeply_nested_form_xobjects_are_survived() {
    survives(hostile::deep_forms(1000));
}

#[test]
fn a_form_xobject_that_draws_itself_is_survived() {
    survives(hostile::self_drawing_form(3));
}

#[test]
fn exponential_form_fan_out_is_survived() {
    survives(hostile::fanned_forms(40));
}

#[test]
fn object_numbers_far_beyond_the_file_are_survived() {
    for number in [
        "4294967295",
        "4294967296",
        "2147483648",
        "99999999999999999999",
    ] {
        let in_contents = with_objects(|objects| {
            objects[2] = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {number} 0 R >>"
            )
            .into_bytes();
        });
        survives(in_contents);
        let in_kids = with_objects(|objects| {
            objects[1] = format!("<< /Type /Pages /Kids [{number} 0 R] /Count 1 >>").into_bytes();
        });
        survives(in_kids);
        let valid = valid_pdf();
        survives(replace(
            &valid,
            "/Root 1 0 R",
            &format!("/Root {number} 0 R"),
        ));
        survives(replace(&valid, "/Size 6", &format!("/Size {number}")));
    }
}

#[test]
fn an_xref_entry_for_a_huge_object_number_is_survived() {
    survives(hostile::xref_claiming(6));
    survives(hostile::xref_claiming(4_294_967_295));
    let valid = valid_pdf();
    let text = String::from_utf8(valid.clone()).unwrap();
    let start = text.rfind("\nxref\n").unwrap() + 1;
    let end = text.rfind("trailer").unwrap();
    let mut bytes = valid[..start].to_vec();
    bytes.extend_from_slice(b"xref\n0 4294967295\n0000000000 65535 f \n");
    bytes.extend_from_slice(&valid[end..]);
    survives(bytes);
}

struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn mutate_many(rounds: usize) {
    let valid = valid_pdf();
    let (sender, receiver) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut random = Xorshift(0x9e37_79b9_7f4a_7c15);
        for round in 0..rounds {
            let mut bytes = valid.clone();
            let at = (random.next() % bytes.len() as u64) as usize;
            bytes[at] = random.next() as u8;
            if random.next().is_multiple_of(4) {
                let second = (random.next() % bytes.len() as u64) as usize;
                bytes[second] = random.next() as u8;
            }
            if let Ok(document) = Document::from_bytes(bytes) {
                let _ = document.markdown(0..1);
                let _ = document.markdown(..);
            }
            let _ = sender.send(round);
        }
    });
    let mut done = 0;
    while done < rounds {
        match receiver.recv_timeout(HANG_GUARD) {
            Ok(round) => done = round + 1,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                panic!("mutation {done} did not finish within {HANG_GUARD:?}")
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Err(panic) = worker.join() {
                    std::panic::resume_unwind(panic);
                }
                break;
            }
        }
    }
}

#[test]
fn two_thousand_single_byte_mutations_never_panic_or_hang() {
    mutate_many(2000);
}

#[test]
#[ignore = "deeper run: two hundred thousand mutations"]
fn two_hundred_thousand_mutations_never_panic_or_hang() {
    mutate_many(200_000);
}

#[test]
fn a_file_of_nested_strings_without_an_xref_is_scanned_quickly() {
    assert!(matches!(
        survives(hostile::nested_strings_without_an_index(200_000)),
        Outcome::Refused(_)
    ));
}

#[test]
fn one_form_drawn_many_times_is_read() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /F 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &"/F Do\n".repeat(40));
        objects[4] = blank_stream_object("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", 1 << 20);
    });

    assert_eq!(first_page_refusal(bytes), None);
    assert_eq!(
        first_page_refusal(hostile::one_form_drawn_many_times(5000)),
        None
    );
}

#[test]
fn one_form_drawn_until_the_page_runs_too_much_content_is_refused() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /F 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &"/F Do\n".repeat(40));
        objects[4] = blank_stream_object("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", 20 << 20);
    });

    assert_eq!(first_page_refusal(bytes), Some(ErrorKind::LimitExceeded));
}

#[test]
fn a_page_with_more_content_than_pdfleaf_runs_is_refused_rather_than_blank() {
    let bytes = with_objects(|objects| {
        objects[2] =
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_vec();
        objects[3] = blank_stream_object("", 100 << 20);
    });

    assert_eq!(first_page_refusal(bytes), Some(ErrorKind::LimitExceeded));
}

#[test]
fn a_page_whose_contents_repeat_one_huge_stream_is_bounded() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents [4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R 4 0 R] >>".to_vec();
        objects[3] = blank_stream_object("", 100 << 20);
    });

    assert_eq!(first_page_refusal(bytes), Some(ErrorKind::LimitExceeded));
}

#[test]
fn a_page_drawing_a_hundred_thousand_tiny_rectangles_keeps_its_text() {
    recovers(hostile::tiny_rectangles(100_000));
}

#[test]
fn a_page_of_many_boxes_drawn_apart_keeps_its_text() {
    recovers(hostile::spaced_boxes(20_000));
}

#[test]
fn a_page_of_many_shaded_cells_keeps_its_text() {
    recovers(hostile::shaded_cells(20_000));
}

#[test]
fn a_page_of_many_grids_of_shaded_panels_keeps_its_text() {
    recovers(hostile::shaded_panels(400));
}

#[test]
fn a_page_of_many_shaded_rows_keeps_its_text() {
    recovers(hostile::shaded_rows(20_000));
}

#[test]
fn a_page_of_shaded_rectangles_piled_on_shared_edges_keeps_its_text() {
    recovers(hostile::shaded_clutter(20_000));
}

#[test]
fn many_empty_ruled_grids_over_much_text_are_survived() {
    match survives(hostile::empty_grids(300)) {
        Outcome::Read(text) => assert!(text.contains(&hostile::grid_text_line()), "text lost"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}

#[test]
fn text_struck_out_under_a_hatch_of_lines_keeps_its_text() {
    match survives(hostile::struck_hatched_and_highlighted_text(20_000)) {
        Outcome::Read(text) => assert!(text.contains("aaaa"), "text lost"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}

#[test]
fn a_crowd_of_glyphs_under_nested_ruled_grids_keeps_its_text() {
    match survives(hostile::crowd_under_nested_grids(5_000)) {
        Outcome::Read(text) => assert!(text.contains('a'), "text lost"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}

#[test]
fn many_references_to_huge_object_numbers_are_survived() {
    survives(hostile::huge_object_references(20_000));
}

#[test]
fn a_catalog_holding_a_million_inline_arrays_keeps_its_text() {
    recovers(hostile::inline_array_catalog(1_000_000));
}

#[test]
fn page_trees_of_every_hostile_shape_are_survived() {
    for bytes in [
        hostile::flat_page_tree(3000),
        hostile::page_tree(3000, 8),
        hostile::deep_page_tree(1000),
        hostile::shared_node_page_tree(1000),
        hostile::repeated_kids(3000),
        hostile::repeated_large_page(3000, 2000),
    ] {
        survives(bytes);
    }
}

#[test]
fn one_font_shared_by_many_pages_is_survived() {
    survives(hostile::shared_font_pages(500));
}

#[test]
fn one_font_program_shared_by_many_pages_is_survived() {
    survives(hostile::shared_font_program_pages(500));
}

#[test]
fn a_paragraph_that_runs_through_many_pages_with_notes_is_survived() {
    survives(hostile::carried_pages(300));
}

#[test]
fn a_list_item_that_runs_through_many_pages_is_survived() {
    survives(hostile::carried_items(300));
}

#[test]
fn a_table_that_runs_through_many_pages_is_survived() {
    survives(hostile::table_pages(300));
}

#[test]
fn many_heading_candidates_are_survived() {
    survives(hostile::many_headings(20_000));
}

#[test]
fn outlines_with_many_items_and_a_wide_name_tree_are_survived() {
    survives(hostile::crowded_outline_pdf(5000));
    survives(hostile::same_title_outline_pdf(5000));
    survives(hostile::name_tree_outline_pdf(5000));
    survives(hostile::catalog_dests_outline_pdf(5000));
}

#[test]
fn an_outline_that_loops_through_next_and_first_is_survived() {
    let objects = [
        "<< /Type /Outlines /First 7 0 R >>".to_string(),
        hostile::outline_item("Loop", "/Dest [3 0 R /Fit] /Next 8 0 R /First 8 0 R"),
        hostile::outline_item("Back", "/Dest [3 0 R /Fit] /Next 7 0 R /First 7 0 R"),
    ];
    survives(hostile::outline_pdf(
        &[hostile::CONTENT],
        792,
        "/Outlines 6 0 R",
        &objects,
    ));
}

#[test]
fn many_vertical_columns_are_survived() {
    survives(hostile::many_vertical_columns(5000));
}

#[test]
fn many_stacked_columns_are_survived() {
    survives(hostile::many_stacked_columns(3000));
}

#[test]
fn many_overprinted_runs_are_survived() {
    survives(hostile::many_overprinted_runs(20000));
}

#[test]
fn huge_and_repeated_content_streams_are_survived() {
    survives(hostile::repeated_contents(2000));
    recovers(hostile::huge_content(200_000));
}

#[test]
fn a_file_with_no_index_and_much_junk_is_survived() {
    recovers(hostile::objects_without_an_index(20_000));
    survives(hostile::obj_words_without_an_index(50_000));
    survives(hostile::unclosed_trailers_without_an_index(50_000));
}

#[test]
fn a_page_of_very_many_glyphs_is_survived() {
    survives(hostile::many_glyphs(200_000));
    survives(hostile::one_long_line(400_000));
}

#[test]
fn glyphs_drawn_one_by_one_right_to_left_or_on_many_baselines_are_survived() {
    survives(hostile::glyphs_drawn_right_to_left(60_000));
    survives(hostile::glyphs_on_many_baselines(60_000));
    survives(hostile::two_big_pieces_then_many_small(20_000));
}

#[test]
fn many_tilted_lines_and_angles_and_scattered_glyphs_are_survived() {
    survives(hostile::many_tilted_lines(20_000));
    survives(hostile::many_tilted_angles(20_000));
    survives(hostile::many_scattered_tilted_glyphs(60_000));
}

#[test]
fn many_links_and_many_emphasis_runs_are_survived() {
    survives(hostile::many_links(20_000));
    survives(hostile::alternating_emphasis(100_000));
    survives(hostile::many_marked_lines(20_000));
}

#[test]
fn very_long_columns_of_prose_are_survived() {
    survives(hostile::prose_columns(20_000));
    survives(hostile::numbered_prose(20_000));
}

#[test]
fn a_long_list_of_20_000_is_survived() {
    survives(hostile::long_list(20_000));
}

#[test]
fn a_long_numbered_list_of_20_000_is_survived() {
    survives(hostile::long_numbered_list(20_000));
}

#[test]
fn a_long_lettered_list_of_20_000_is_survived() {
    survives(hostile::long_lettered_list(20_000));
}

#[test]
fn a_deepening_list_of_20_000_is_survived() {
    survives(hostile::deepening_list(20_000));
}

#[test]
fn a_sawtooth_list_of_20_000_is_survived() {
    survives(hostile::sawtooth_list(20_000));
}

#[test]
fn a_vector_bullet_list_of_20_000_is_survived() {
    survives(hostile::vector_bullet_list(20_000));
}

#[test]
fn an_image_bullet_list_of_20_000_is_survived() {
    survives(hostile::image_bullet_list(20_000));
}

#[test]
fn an_inline_image_bullet_list_of_20_000_is_survived() {
    survives(hostile::inline_image_bullet_list(20_000));
}

#[test]
fn a_checked_box_list_of_20_000_is_survived() {
    survives(hostile::checked_box_list(20_000));
}

#[test]
fn a_marker_set_apart_list_of_20_000_is_survived() {
    survives(hostile::marker_set_apart_list(20_000));
}

#[test]
fn a_far_marker_list_of_20_000_is_survived() {
    survives(hostile::far_marker_list(20_000));
}

#[test]
fn alike_far_markers_of_20_000_are_survived() {
    survives(hostile::alike_far_markers(20_000));
}

#[test]
fn misaligned_far_markers_of_20_000_are_survived() {
    survives(hostile::misaligned_far_markers(20_000));
}

#[test]
fn a_numbered_table_of_20_000_is_survived() {
    survives(hostile::numbered_table(20_000));
}

#[test]
fn a_numbered_table_with_inner_gap_of_20_000_is_survived() {
    survives(hostile::numbered_table_with_inner_gap(20_000));
}

#[test]
fn a_list_in_two_columns_of_20_000_is_survived() {
    survives(hostile::list_in_two_columns(20_000));
}

#[test]
fn charts_of_20_000_are_survived() {
    survives(hostile::many_charts(20_000));
}

#[test]
fn one_chart_of_20_000_bars_is_survived() {
    survives(hostile::one_chart_of_many_bars(20_000));
}

#[test]
fn very_many_footnote_marks_are_survived() {
    survives(hostile::many_footnote_marks(20_000));
    survives(hostile::many_separate_footnotes(20_000));
    survives(hostile::many_footnotes_with_one_mark(20_000));
}

#[test]
fn many_fonts_and_many_keys_are_survived() {
    survives(hostile::many_fonts_on_one_line(5000));
    recovers(hostile::huge_dictionary(100_000));
}

#[test]
fn hostile_optional_content_is_survived() {
    survives(hostile::nested_hidden_marks(100_000));
    survives(hostile::many_memberships(5000));
    survives(hostile::one_membership_drawn_many_times(20_000));
    survives(hostile::huge_off_array(100_000));
    survives(hostile::cyclic_expressions(20_000));
}

#[test]
fn hostile_structure_trees_are_survived() {
    survives(hostile::wide_structure(100_000));
    survives(hostile::deep_structure(100_000));
    survives(hostile::cyclic_structure(100_000));
    survives(hostile::nested_direct_structure(100_000));
    survives(hostile::repeated_kid(100_000));
    survives(hostile::many_tagged_marks(100_000));
    survives(hostile::nested_tagged_marks(100_000));
    survives(hostile::many_figures(20_000));
    survives(hostile::many_stamps(20_000));
    survives(hostile::one_long_alt(1_000_000));
}

#[test]
fn hostile_tagged_tables_are_survived() {
    survives(hostile::many_tagged_tables(10_000));
    survives(hostile::one_huge_row_over_many_tiny_ones(10_000));
    survives(hostile::huge_spans(10_000));
}

#[test]
fn a_line_fused_from_very_many_cells_is_survived() {
    survives(hostile::fused_cells(16_000));
    survives(hostile::fused_cells(32_000));
}

#[test]
fn a_long_sheet_of_figures_with_text_rows_is_survived() {
    survives(hostile::figure_sheet(6_000));
}

#[test]
fn a_widget_whose_appearance_runs_past_the_content_cap_leaves_the_page_read() {
    assert_eq!(
        first_page_refusal(hostile::widgets_sharing_appearance_of(1, 100 << 20)),
        None
    );
}

#[test]
fn widgets_sharing_one_large_appearance_leave_the_page_read() {
    assert_eq!(
        first_page_refusal(hostile::widgets_sharing_appearance_of(4, 33 << 20)),
        None
    );
}

#[test]
fn widgets_under_a_fat_parent_are_read() {
    assert_eq!(
        first_page_refusal(hostile::widgets_under_parent(2_000, 40_000)),
        None
    );
}

#[test]
fn many_widgets_sharing_one_appearance_are_read() {
    assert_eq!(
        first_page_refusal(hostile::widgets_sharing_appearance(20_000)),
        None
    );
}

#[test]
fn a_widget_under_a_deep_chain_of_parents_is_read() {
    assert_eq!(
        first_page_refusal(hostile::widget_nested_under_parents(100_000)),
        None
    );
}

#[test]
fn many_type3_words_and_damaged_type3_procedures_are_survived() {
    survives(hostile::type3_words(20_000, "[0 0 0 0]"));
    survives(hostile::type3_damaged(5_000_000));
    survives(hostile::type3_shared_stream(1 << 24));
}
