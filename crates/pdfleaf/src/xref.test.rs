use super::*;
use crate::error::ErrorKind;

struct Builder {
    buf: Vec<u8>,
    offsets: Vec<(u32, usize)>,
    skew: usize,
}

impl Builder {
    fn new() -> Self {
        Self {
            buf: b"%PDF-1.7\n".to_vec(),
            offsets: Vec::new(),
            skew: 0,
        }
    }

    fn object(&mut self, number: u32, body: &str) {
        self.offsets.push((number, self.buf.len()));
        self.buf
            .extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    fn stream(&mut self, number: u32, extra: &str, data: &[u8]) {
        self.offsets.push((number, self.buf.len()));
        let head = format!(
            "{number} 0 obj\n<< {extra} /Length {} >>\nstream\n",
            data.len()
        );
        self.buf.extend_from_slice(head.as_bytes());
        self.buf.extend_from_slice(data);
        self.buf.extend_from_slice(b"\nendstream\nendobj\n");
    }

    fn table(&mut self, numbers: &[u32], size: u32, trailer: &str) -> usize {
        let start = self.buf.len();
        self.buf.extend_from_slice(b"xref\n");
        for number in numbers {
            let found = self.offsets.iter().rev().find(|(n, _)| n == number);
            let line = match found {
                Some((_, offset)) => format!("{:010} 00000 n \n", offset + self.skew),
                None => "0000000000 65535 f \n".to_string(),
            };
            self.buf
                .extend_from_slice(format!("{number} 1\n{line}").as_bytes());
        }
        self.buf
            .extend_from_slice(format!("trailer\n<< /Size {size} {trailer} >>\n").as_bytes());
        start
    }

    fn finish(mut self, start: usize) -> Vec<u8> {
        self.buf
            .extend_from_slice(format!("startxref\n{start}\n%%EOF\n").as_bytes());
        self.buf
    }
}

fn flate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn object_stream_data(members: &[(u32, &str)]) -> (Vec<u8>, usize) {
    let mut header = String::new();
    let mut body = String::new();
    for (number, text) in members {
        header.push_str(&format!("{number} {} ", body.len()));
        body.push_str(text);
        body.push(' ');
    }
    let first = header.len();
    header.push_str(&body);
    (header.into_bytes(), first)
}

fn row(kind: u8, second: u32, third: u16) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend_from_slice(&second.to_be_bytes());
    bytes.extend_from_slice(&third.to_be_bytes());
    bytes
}

const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const PAGES: &str = "<< /Type /Pages /Kids [] /Count 0 >>";

fn classic() -> Vec<u8> {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, PAGES);
    let start = builder.table(&[0, 1, 2], 3, "/Root 1 0 R");
    builder.finish(start)
}

fn root(xref: &Xref) -> Option<u32> {
    xref.trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|reference| reference.number)
}

fn in_file(entry: Option<Entry>) -> usize {
    match entry {
        Some(Entry::InFile { offset, .. }) => offset,
        other => panic!("not an in-file entry: {other:?}"),
    }
}

fn compressed_file() -> Vec<u8> {
    let mut builder = Builder::new();
    let (data, first) = object_stream_data(&[(1, CATALOG), (2, PAGES)]);
    builder.stream(
        3,
        &format!("/Type /ObjStm /N 2 /First {first} /Filter /FlateDecode"),
        &flate(&data),
    );
    let own = builder.buf.len();
    let mut rows = row(0, 0, 65535);
    rows.extend(row(2, 3, 0));
    rows.extend(row(2, 3, 1));
    rows.extend(row(1, 9, 0));
    rows.extend(row(1, own as u32, 0));
    builder.stream(
        4,
        "/Type /XRef /Size 5 /W [1 4 2] /Root 1 0 R /Filter /FlateDecode",
        &flate(&rows),
    );
    builder.finish(own)
}

#[test]
fn reads_a_classic_table() {
    let bytes = classic();
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(root(&xref), Some(1));
    assert_eq!(xref.entry(0), Some(Entry::Free));
    assert_eq!(
        xref.entry(1),
        Some(Entry::InFile {
            offset: 9,
            generation: 0
        })
    );
    assert_eq!(xref.entry(7), None);
}

#[test]
fn reads_a_stream_with_a_compressed_object_stream() {
    let bytes = compressed_file();
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(xref.entry(0), Some(Entry::Free));
    assert_eq!(
        xref.entry(1),
        Some(Entry::InStream {
            stream: 3,
            index: 0
        })
    );
    assert_eq!(
        xref.entry(2),
        Some(Entry::InStream {
            stream: 3,
            index: 1
        })
    );
    assert_eq!(in_file(xref.entry(3)), 9);
    assert!(xref.trailer().get("W").is_none());
}

#[test]
fn newer_section_wins_and_trailer_merges() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, "(old)");
    let first = builder.table(&[0, 1, 2], 3, "/Root 1 0 R /Info 2 0 R");
    builder.buf.extend_from_slice(b"startxref\n0\n%%EOF\n");
    builder.object(2, "(new)");
    let newest = builder.offsets.last().unwrap().1;
    let second = builder.table(&[2], 3, &format!("/Prev {first}"));
    let bytes = builder.finish(second);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(2)), newest);
    assert_eq!(in_file(xref.entry(1)), 9);
    assert!(xref.trailer().get("Info").is_some());
    assert!(xref.trailer().get("Prev").is_none());
}

#[test]
fn hybrid_file_takes_compressed_entries_from_the_stream() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    let (data, first) = object_stream_data(&[(2, PAGES)]);
    builder.stream(3, &format!("/Type /ObjStm /N 1 /First {first}"), &data);
    let stream_start = builder.buf.len();
    let rows = row(2, 3, 0);
    builder.stream(4, "/Type /XRef /Size 5 /Index [2 1] /W [1 4 2]", &rows);
    let start = builder.table(
        &[0, 1, 2, 3, 4],
        5,
        &format!("/Root 1 0 R /XRefStm {stream_start}"),
    );
    let bytes = builder.finish(start);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(
        xref.entry(2),
        Some(Entry::InStream {
            stream: 3,
            index: 0
        })
    );
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn a_prev_loop_ends() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    let here = builder.buf.len();
    let start = builder.table(&[0, 1], 2, &format!("/Root 1 0 R /Prev {here}"));
    let bytes = builder.finish(start);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn a_two_section_prev_cycle_ends() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    let first = builder.buf.len();
    let head = "xref\n0 1\n0000000000 65535 f \n";
    let first_trailer =
        |prev: usize| format!("trailer\n<< /Size 2 /Root 1 0 R /Prev {prev:08} >>\n");
    let second = first + head.len() + first_trailer(0).len();
    builder.buf.extend_from_slice(head.as_bytes());
    builder
        .buf
        .extend_from_slice(first_trailer(second).as_bytes());
    let text = format!(
        "xref\n1 1\n{:010} 00000 n \ntrailer\n<< /Prev {first} >>\n",
        9
    );
    builder.buf.extend_from_slice(text.as_bytes());
    let bytes = builder.finish(first);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn tolerates_short_lines_and_a_wrong_subsection_start() {
    let mut text = b"%PDF-1.4\n".to_vec();
    let one = text.len();
    text.extend_from_slice(format!("1 0 obj\n{CATALOG}\nendobj\n").as_bytes());
    let start = text.len();
    text.extend_from_slice(b"xref\n1 2\n0000000000 65535 f\n");
    text.extend_from_slice(format!("{one:010} 00000 n\n").as_bytes());
    text.extend_from_slice(b"trailer\n<< /Size 2 /Root 1 0 R >>\n");
    text.extend_from_slice(format!("startxref\n{start}\n%%EOF").as_bytes());
    let xref = Xref::read(&text).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(xref.entry(0), Some(Entry::Free));
    assert_eq!(in_file(xref.entry(1)), one);
}

#[test]
fn offsets_a_few_bytes_off_are_kept_as_listed() {
    let mut builder = Builder::new();
    builder.skew = 3;
    builder.object(1, CATALOG);
    let start = builder.table(&[0, 1], 2, "/Root 1 0 R");
    let bytes = builder.finish(start);
    let xref = Xref::read(&bytes).unwrap();
    assert_eq!(in_file(xref.entry(1)), 12);
}

#[test]
fn a_missing_startxref_rebuilds_from_the_trailer() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, PAGES);
    builder.table(&[0, 1, 2], 3, "/Root 1 0 R");
    let xref = Xref::read(&builder.buf).unwrap();
    assert!(xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
    assert_eq!(root(&xref), Some(1));
}

#[test]
fn a_bad_startxref_offset_rebuilds() {
    let text = String::from_utf8(classic())
        .unwrap()
        .replace("startxref\n", "startxref\n1");
    let xref = Xref::read(text.as_bytes()).unwrap();
    assert!(xref.is_scanned());
    assert!(xref.entry(2).is_some());
}

#[test]
fn garbage_after_eof_is_ignored() {
    let mut bytes = classic();
    bytes.extend(std::iter::repeat_n(b'x', 5000));
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn a_file_with_no_xref_rebuilds_by_finding_the_catalog() {
    let mut builder = Builder::new();
    builder.object(4, "<< /Type /Pages >>");
    builder.object(7, "<< /Type /Catalog >>");
    builder.object(7, "<< /Type /Catalog /Pages 4 0 R >>");
    let xref = Xref::read(&builder.buf).unwrap();
    assert!(xref.is_scanned());
    assert_eq!(root(&xref), Some(7));
    let last = builder.offsets.last().unwrap().1;
    assert_eq!(in_file(xref.entry(7)), last);
}

#[test]
fn comments_after_obj_and_inside_a_dictionary_do_not_hide_the_catalog() {
    let bytes = b"%PDF-1.7\n1 0 obj  % entry point\n<< % open\n/Type % kind\n/Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
    let xref = Xref::read(bytes).unwrap();
    assert!(xref.is_scanned());
    assert_eq!(root(&xref), Some(1));
}

#[test]
fn rebuild_prefers_the_newest_trailer_root_that_is_a_catalog() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder
        .buf
        .extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n");
    builder.object(2, "<< /Type /Catalog >>");
    builder
        .buf
        .extend_from_slice(b"trailer\n<< /Root 9 0 R >>\n");
    let xref = Xref::rebuild(&builder.buf).unwrap();
    assert_eq!(root(&xref), Some(1));
}

#[test]
fn rebuild_indexes_object_streams_and_finds_a_catalog_inside() {
    let mut builder = Builder::new();
    let (data, first) = object_stream_data(&[(5, "<< /Type /Catalog >>"), (6, "(six)")]);
    builder.stream(
        9,
        &format!("/Type /ObjStm /N 2 /First {first} /Filter /FlateDecode"),
        &flate(&data),
    );
    let xref = Xref::rebuild(&builder.buf).unwrap();
    assert_eq!(
        xref.entry(6),
        Some(Entry::InStream {
            stream: 9,
            index: 1
        })
    );
    assert_eq!(root(&xref), Some(5));
}

#[test]
fn rebuild_reads_xref_stream_dictionaries_as_trailers() {
    let mut bytes = compressed_file();
    let at = bytes
        .windows(9)
        .rposition(|window| window == b"startxref")
        .unwrap();
    bytes[at + 8] = b'x';
    let xref = Xref::read(&bytes).unwrap();
    assert!(xref.is_scanned());
    assert_eq!(root(&xref), Some(1));
}

#[test]
fn a_file_without_a_catalog_is_damaged() {
    let mut builder = Builder::new();
    builder.object(1, "(text)");
    let error = Xref::read(&builder.buf).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_huge_declared_size_does_not_allocate() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    let own = builder.buf.len();
    let mut rows = row(0, 0, 65535);
    rows.extend(row(1, 9, 0));
    builder.stream(
        2,
        "/Type /XRef /Size 4000000000 /W [1 4 2] /Root 1 0 R",
        &rows,
    );
    let bytes = builder.finish(own);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn a_zero_width_type_field_means_in_use() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    let own = builder.buf.len();
    let mut rows = Vec::new();
    rows.extend_from_slice(&0u32.to_be_bytes());
    rows.extend_from_slice(&9u32.to_be_bytes());
    builder.stream(
        2,
        "/Type /XRef /Size 2 /Index [0 1 1 1] /W [0 4 0] /Root 1 0 R",
        &rows,
    );
    let bytes = builder.finish(own);
    let xref = Xref::read(&bytes).unwrap();
    assert!(!xref.is_scanned());
    assert_eq!(in_file(xref.entry(1)), 9);
}

#[test]
fn many_obj_words_scan_quickly() {
    let mut bytes = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
    for _ in 0..50000 {
        bytes.extend_from_slice(b"obj obj 1 obj 2 0 obj <<\n");
    }
    let xref = Xref::rebuild(&bytes).unwrap();
    assert_eq!(root(&xref), Some(1));
}

#[test]
fn a_file_of_nested_strings_is_scanned_without_parsing_their_bodies() {
    let depth = 200_000;
    let mut bytes = b"%PDF-1.7\n".to_vec();
    for _ in 0..depth {
        bytes.extend_from_slice(b"1 0 obj (");
    }
    bytes.extend(std::iter::repeat_n(b')', depth));

    let (scanned, counted) = crate::work::measure(|| Xref::rebuild(&bytes));

    assert_eq!(
        scanned.unwrap_err().kind(),
        crate::error::ErrorKind::Damaged
    );
    assert!(
        counted <= 2 * bytes.len() as u64,
        "{counted} of {}",
        bytes.len()
    );
}

#[test]
fn a_scan_reads_a_dictionary_however_long_it_is() {
    let filler = "/K ".repeat(40_000);
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.extend_from_slice(format!("1 0 obj\n<< {filler} /Type /Catalog >>\nendobj\n").as_bytes());

    let scanned = Xref::rebuild(&bytes).unwrap();

    assert_eq!(root(&scanned), Some(1));
}

#[test]
fn trailer_words_inside_an_unclosed_string_scan_quickly() {
    let mut bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
    for _ in 0..50_000 {
        bytes.extend_from_slice(b"trailer << (");
    }

    let (scanned, counted) = crate::work::measure(|| Xref::rebuild(&bytes).unwrap());

    assert_eq!(root(&scanned), Some(1));
    assert!(
        counted <= 2 * bytes.len() as u64,
        "{counted} of {}",
        bytes.len()
    );
}

fn many_objects_then(last: impl FnOnce(&mut Builder, u32)) -> Vec<u8> {
    let count = 5_000;
    let mut builder = Builder::new();
    for number in 1..count {
        builder.object(number, "<< /Type /Annot /Subtype /Text /Contents (note) >>");
    }
    last(&mut builder, count);
    builder.buf
}

#[test]
fn a_scan_finds_a_catalog_numbered_after_thousands_of_objects() {
    let bytes = many_objects_then(|builder, number| builder.object(number, CATALOG));

    let scanned = Xref::rebuild(&bytes).unwrap();

    assert_eq!(root(&scanned), Some(5_000));
}

#[test]
fn a_scan_finds_an_object_stream_numbered_after_thousands_of_objects() {
    let bytes = many_objects_then(|builder, number| {
        let (data, first) = object_stream_data(&[(9_000, "<< /Type /Catalog >>")]);
        builder.stream(
            number,
            &format!("/Type /ObjStm /N 1 /First {first} /Filter /FlateDecode"),
            &flate(&data),
        );
    });

    let scanned = Xref::rebuild(&bytes).unwrap();

    assert_eq!(root(&scanned), Some(9_000));
}
