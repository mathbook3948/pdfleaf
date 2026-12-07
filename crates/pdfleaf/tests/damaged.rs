use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use pdfleaf::Document;
use pdfleaf::ErrorKind;

const CONTENT: &str = "BT /F1 12 Tf 72 700 Td (Hello damaged world) Tj ET";
const GREETING: &str = "Hello damaged world";

fn stream_object(extra: &str, data: &str) -> Vec<u8> {
    stream_with_length(extra, data, data.len())
}

fn stream_with_length(extra: &str, data: &str, length: usize) -> Vec<u8> {
    format!("<< {extra} /Length {length} >>\nstream\n{data}\nendstream").into_bytes()
}

fn base_objects() -> Vec<Vec<u8>> {
    vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
        stream_object("", CONTENT),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ]
}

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

fn valid_pdf() -> Vec<u8> {
    assemble(&base_objects())
}

fn with_objects(change: impl FnOnce(&mut Vec<Vec<u8>>)) -> Vec<u8> {
    let mut objects = base_objects();
    change(&mut objects);
    assemble(&objects)
}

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

fn run(bytes: Vec<u8>, limit: Duration) -> Outcome {
    let (sender, receiver) = mpsc::channel();
    let worker = thread::spawn(move || {
        let outcome = match Document::from_bytes(bytes) {
            Err(error) => Outcome::Refused(error.kind()),
            Ok(document) => {
                let mut text = String::new();
                for index in 0..document.page_count().min(8) {
                    if let Ok(page) = document.page(index) {
                        text.push_str(&page.text());
                        text.push_str(&page.markdown());
                    }
                }
                if let Ok(markdown) = document.markdown(..) {
                    text.push_str(&markdown);
                }
                Outcome::Read(text)
            }
        };
        let _ = sender.send(outcome);
    });
    match receiver.recv_timeout(limit) {
        Ok(outcome) => {
            worker.join().unwrap();
            outcome
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("no answer within {limit:?}"),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            worker.join().unwrap();
            unreachable!("the worker ended without an outcome")
        }
    }
}

fn survives(bytes: Vec<u8>) -> Outcome {
    let started = Instant::now();
    let outcome = run(bytes, Duration::from_secs(5));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "took {:?}",
        started.elapsed()
    );
    outcome
}

fn first_page_refusal(bytes: Vec<u8>) -> Option<ErrorKind> {
    let started = Instant::now();
    let refusal = Document::from_bytes(bytes)
        .and_then(|document| document.page(0))
        .err()
        .map(|error| error.kind());
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "took {:?}",
        started.elapsed()
    );
    refusal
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
fn the_control_file_parses_and_gives_its_text() {
    match survives(valid_pdf()) {
        Outcome::Read(text) => assert!(text.contains(GREETING), "{text}"),
        Outcome::Refused(kind) => panic!("the control file was refused: {kind:?}"),
    }
    let document = Document::from_bytes(valid_pdf()).unwrap();
    assert_eq!(document.page_count(), 1);
    assert!(document.page(0).unwrap().text().contains(GREETING));
    assert_eq!(
        document.page(1).unwrap_err().kind(),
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
    let bytes = with_objects(|objects| {
        objects[3] = stream_with_length("", CONTENT, 100_000_000);
    });
    recovers(bytes);
}

#[test]
fn a_stream_length_far_too_small_is_survived() {
    for length in [0, 1, 5] {
        let bytes = with_objects(|objects| {
            objects[3] = stream_with_length("", CONTENT, length);
        });
        recovers(bytes);
    }
}

#[test]
fn a_two_gigabyte_length_claim_is_survived() {
    for length in [2_147_483_647_usize, 4_294_967_296, usize::MAX] {
        let bytes = with_objects(|objects| {
            objects[3] = stream_with_length("", CONTENT, length);
        });
        recovers(bytes);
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
    let array = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let dictionary = format!("{}1{}", "<< /A ".repeat(depth), " >>".repeat(depth));
    let unclosed = "[".repeat(depth * 50);
    for nested in [array, dictionary, unclosed] {
        let as_object = with_objects(|objects| objects.push(nested.clone().into_bytes()));
        survives(as_object);
        let in_page = with_objects(|objects| {
            objects[2] = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Extra {nested} >>"
            )
            .into_bytes();
        });
        survives(in_page);
        let in_content = with_objects(|objects| {
            objects[3] = stream_object("", &format!("{CONTENT}\n{nested} TJ"));
        });
        survives(in_content);
    }
}

#[test]
fn deeply_nested_form_xobjects_are_survived() {
    let depth = 1000;
    let first_form = 6;
    let bytes = with_objects(|objects| {
        objects[2] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X {first_form} 0 R >> >> >>"
        )
        .into_bytes();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        for level in 0..depth {
            let next = first_form + level + 1;
            let data = if level + 1 == depth {
                "BT /F1 12 Tf 72 600 Td (deepest) Tj ET".to_string()
            } else {
                "BT /F1 12 Tf 72 650 Td (level) Tj ET /X Do".to_string()
            };
            objects.push(stream_object(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X {next} 0 R >> >>"
                ),
                &data,
            ));
        }
    });
    survives(bytes);
}

#[test]
fn a_form_xobject_that_draws_itself_is_survived() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        objects.push(stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >>",
            "BT /F1 12 Tf 72 650 Td (again) Tj ET /X Do /X Do /X Do",
        ));
    });
    survives(bytes);
}

#[test]
fn exponential_form_fan_out_is_survived() {
    let depth = 40;
    let first_form = 6;
    let bytes = with_objects(|objects| {
        objects[2] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X {first_form} 0 R >> >> >>"
        )
        .into_bytes();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        for level in 0..depth {
            let next = first_form + level + 1;
            objects.push(stream_object(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X {next} 0 R >> >>"
                ),
                "BT /F1 12 Tf 72 650 Td (x) Tj ET /X Do /X Do",
            ));
        }
    });
    survives(bytes);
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
    let valid = valid_pdf();
    let text = String::from_utf8(valid.clone()).unwrap();
    let start = text.rfind("\nxref\n").unwrap() + 1;
    let end = text.rfind("trailer").unwrap();
    let mut bytes = valid[..start].to_vec();
    bytes.extend_from_slice(
        b"xref\n4294967290 6\n0000000009 00000 n \n0000000009 00000 n \n0000000009 00000 n \n0000000009 00000 n \n0000000009 00000 n \n0000000009 00000 n \n",
    );
    bytes.extend_from_slice(&valid[end..]);
    survives(bytes);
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

fn mutate_many(rounds: usize, limit: Duration) {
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
                let _ = document.page(0);
                let _ = document.markdown(..);
            }
            let _ = sender.send(round);
        }
    });
    let mut done = 0;
    while done < rounds {
        match receiver.recv_timeout(limit) {
            Ok(round) => done = round + 1,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                panic!("mutation {done} did not finish within {limit:?}")
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                worker.join().unwrap();
                break;
            }
        }
    }
}

#[test]
fn two_thousand_single_byte_mutations_never_panic_or_hang() {
    mutate_many(2000, Duration::from_secs(5));
}

#[test]
#[ignore = "deeper run: two hundred thousand mutations"]
fn two_hundred_thousand_mutations_never_panic_or_hang() {
    mutate_many(200_000, Duration::from_secs(5));
}

fn blank_stream_object(extra: &str, length: usize) -> Vec<u8> {
    let mut object = format!("<< {extra} /Length {length} >>\nstream\n").into_bytes();
    object.extend(std::iter::repeat_n(b' ', length));
    object.extend_from_slice(b"\nendstream");
    object
}

#[test]
fn a_file_of_nested_strings_without_an_xref_is_scanned_quickly() {
    let depth = 200_000;
    let mut bytes = b"%PDF-1.7\n".to_vec();
    for _ in 0..depth {
        bytes.extend_from_slice(b"1 0 obj (");
    }
    bytes.extend(std::iter::repeat_n(b')', depth));

    assert!(matches!(survives(bytes), Outcome::Refused(_)));
}

#[test]
fn one_form_drawn_many_times_is_read() {
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /F 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &"/F Do\n".repeat(40));
        objects[4] = blank_stream_object("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", 1 << 20);
    });

    assert_eq!(first_page_refusal(bytes), None);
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
    let mut drawing = String::from("BT /F1 12 Tf 72 700 Td (Hello damaged world) Tj ET\n");
    for index in 0..100_000 {
        drawing.push_str(&format!("{} 10 1 1 re f\n", index % 500));
    }
    let bytes = with_objects(|objects| objects[3] = stream_object("", &drawing));
    recovers(bytes);
}

#[test]
fn many_empty_ruled_grids_over_much_text_are_survived() {
    let mut content = String::new();
    for grid in 0..300 {
        let y = 400.0 + 12.0 * f64::from(grid);
        for step in 0..3 {
            content.push_str(&format!("10 {} 590 0.5 re f\n", y + 3.0 * f64::from(step)));
        }
        for x in [10, 300, 590] {
            content.push_str(&format!("{x} {y} 0.5 6.5 re f\n"));
        }
    }
    let line = "a".repeat(300);
    content.push_str("BT /F1 2 Tf\n");
    for index in 0..200 {
        content.push_str(&format!("1 0 0 1 12 {} Tm ({line}) Tj\n", 20 + index * 2));
    }
    content.push_str("ET\n");
    let bytes = with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 4200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &content);
    });
    match survives(bytes) {
        Outcome::Read(text) => assert!(text.contains(&line), "text lost"),
        Outcome::Refused(kind) => panic!("refused: {kind:?}"),
    }
}
