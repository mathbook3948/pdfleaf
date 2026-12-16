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

    fn stream(&mut self, number: u32, extra: &str, length: &str, data: &[u8]) {
        self.offsets.push((number, self.buf.len()));
        let head = format!("{number} 0 obj\n<< {extra} /Length {length} >>\nstream\n");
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

fn row(kind: u8, second: u32, third: u16) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend_from_slice(&second.to_be_bytes());
    bytes.extend_from_slice(&third.to_be_bytes());
    bytes
}

const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const PAGES: &str = "<< /Type /Pages /Kids [] /Count 0 >>";

fn reference(number: u32) -> ObjRef {
    ObjRef {
        number,
        generation: 0,
    }
}

fn open(bytes: Vec<u8>) -> Result<Store> {
    Store::open(bytes.into_boxed_slice())
}

fn simple(extra: &[(u32, &str)]) -> Store {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, PAGES);
    let mut numbers = vec![0, 1, 2];
    for (number, body) in extra {
        builder.object(*number, body);
        numbers.push(*number);
    }
    let start = builder.table(&numbers, 20, "/Root 1 0 R");
    open(builder.finish(start)).unwrap()
}

#[test]
fn loads_objects_from_a_classic_file() {
    let store = simple(&[(3, "(three)")]);
    assert_eq!(
        store.object(reference(3)).unwrap(),
        Object::String(b"three".to_vec())
    );
    let catalog = store.object(reference(1)).unwrap();
    assert_eq!(
        catalog
            .as_dictionary()
            .and_then(|dict| dict.get("Pages"))
            .and_then(Object::as_reference),
        Some(reference(2))
    );
    assert!(store.trailer().get("Root").is_some());
}

#[test]
fn loads_objects_from_a_compressed_object_stream() {
    let mut builder = Builder::new();
    let objects = format!("1 0 2 {} {CATALOG} (two)", CATALOG.len() + 1);
    let header_len = objects.find('<').unwrap();
    builder.stream(
        3,
        &format!("/Type /ObjStm /N 2 /First {header_len} /Filter /FlateDecode"),
        "0",
        &flate(objects.as_bytes()),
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
        &flate(&rows).len().to_string(),
        &flate(&rows),
    );
    let store = open(builder.finish(own)).unwrap();
    assert!(
        store
            .object(reference(1))
            .unwrap()
            .as_dictionary()
            .is_some()
    );
    assert_eq!(
        store.object(reference(2)).unwrap(),
        Object::String(b"two".to_vec())
    );
}

#[test]
fn a_newer_section_overrides_an_older_object() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, "(old)");
    let first = builder.table(&[0, 1, 2], 3, "/Root 1 0 R");
    builder.object(2, "(new)");
    let second = builder.table(&[2], 3, &format!("/Prev {first}"));
    let store = open(builder.finish(second)).unwrap();
    assert_eq!(
        store.object(reference(2)).unwrap(),
        Object::String(b"new".to_vec())
    );
}

#[test]
fn offsets_off_by_a_few_bytes_fall_back_to_a_scan() {
    let mut builder = Builder::new();
    builder.skew = 3;
    builder.object(1, CATALOG);
    builder.object(2, "(two)");
    let start = builder.table(&[0, 1, 2], 3, "/Root 1 0 R");
    let store = open(builder.finish(start)).unwrap();
    assert_eq!(
        store.object(reference(2)).unwrap(),
        Object::String(b"two".to_vec())
    );
    assert!(
        store
            .object(reference(1))
            .unwrap()
            .as_dictionary()
            .is_some()
    );
}

#[test]
fn an_indirect_length_is_followed() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.stream(2, "", "5 0 R", b"ab\nendstream\ncd");
    builder.object(5, "15");
    let start = builder.table(&[0, 1, 2, 5], 6, "/Root 1 0 R");
    let store = open(builder.finish(start)).unwrap();
    let Object::Stream(stream) = store.object(reference(2)).unwrap() else {
        panic!("not a stream");
    };
    assert_eq!(&*stream.raw, b"ab\nendstream\ncd");
    assert_eq!(store.decode(&stream).unwrap(), b"ab\nendstream\ncd");
}

#[test]
fn decode_resolves_an_indirect_filter() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(5, "/FlateDecode");
    let data = flate(b"hello");
    builder.stream(2, "/Filter 5 0 R", &data.len().to_string(), &data);
    let start = builder.table(&[0, 1, 2, 5], 6, "/Root 1 0 R");
    let store = open(builder.finish(start)).unwrap();
    let Object::Stream(stream) = store.object(reference(2)).unwrap() else {
        panic!("not a stream");
    };
    assert_eq!(store.decode(&stream).unwrap(), b"hello");
}

#[test]
fn resolves_a_reference_chain() {
    let store = simple(&[(3, "4 0 R"), (4, "5 0 R"), (5, "(end)")]);
    assert_eq!(
        store.resolve(&Object::Reference(reference(3))).unwrap(),
        Object::String(b"end".to_vec())
    );
    assert_eq!(
        store.resolve(&Object::Integer(7)).unwrap(),
        Object::Integer(7)
    );
}

#[test]
fn a_reference_loop_is_damaged() {
    let store = simple(&[(3, "4 0 R"), (4, "3 0 R")]);
    let error = store.resolve(&Object::Reference(reference(3))).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn a_free_or_missing_object_is_null() {
    let store = simple(&[]);
    assert_eq!(store.object(reference(0)).unwrap(), Object::Null);
    assert_eq!(store.object(reference(15)).unwrap(), Object::Null);
    assert_eq!(
        store.resolve(&Object::Reference(reference(900))).unwrap(),
        Object::Null
    );
}

#[test]
fn an_encrypt_dictionary_with_no_known_handler_is_refused() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, "<< /Filter /Standard >>");
    let start = builder.table(&[0, 1, 2], 3, "/Root 1 0 R /Encrypt 2 0 R");
    let error = open(builder.finish(start)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Encrypted);
}

#[test]
fn a_non_pdf_is_refused() {
    let error = open(b"hello, this is not a pdf".to_vec()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotPdf);
    assert_eq!(open(Vec::new()).unwrap_err().kind(), ErrorKind::NotPdf);
}

#[test]
fn a_file_with_no_xref_still_opens() {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, "(two)");
    let store = open(builder.buf).unwrap();
    assert_eq!(
        store.object(reference(2)).unwrap(),
        Object::String(b"two".to_vec())
    );
    assert_eq!(
        store.trailer().get("Root"),
        Some(&Object::Reference(reference(1)))
    );
}

#[test]
fn the_store_is_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Store>();
}

fn with_blank_stream(length: usize) -> Store {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, PAGES);
    let blank = vec![b' '; length];
    builder.stream(3, "", &length.to_string(), &blank);
    let start = builder.table(&[0, 1, 2, 3], 20, "/Root 1 0 R");
    open(builder.finish(start)).unwrap()
}

fn blank_stream(store: &Store) -> Stream {
    let Object::Stream(stream) = store.object(reference(3)).unwrap() else {
        panic!("object 3 is not a stream");
    };
    stream
}

#[test]
fn a_stream_decoded_through_its_reference_is_kept_for_the_next_reader() {
    let store = with_blank_stream(8);
    let object = Object::Reference(reference(3));

    let first = store.page_reader().decode_shared(&object).unwrap();
    let again = store.page_reader().decode_shared(&object).unwrap();

    assert_eq!(first.len(), 8);
    assert!(Arc::ptr_eq(&first, &again));
}

#[test]
fn a_cached_stream_costs_the_page_nothing() {
    let store = with_blank_stream(8);
    let object = Object::Reference(reference(3));
    let reader = store.reader_with_budget(8);

    reader.decode_shared(&object).unwrap();

    assert_eq!(reader.decode_shared(&object).unwrap().len(), 8);
}

#[test]
fn decoding_more_than_a_page_may_is_refused() {
    let store = with_blank_stream(8);
    let stream = blank_stream(&store);
    let reader = store.reader_with_budget(20);

    reader.decode(&stream).unwrap();
    reader.decode(&stream).unwrap();
    let refusal = reader.decode(&stream).unwrap_err();

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_stream_longer_than_the_allowance_is_refused_before_any_of_it_is_decoded() {
    let store = with_blank_stream(4096);
    let object = Object::Reference(reference(3));
    let reader = store.reader_with_budget(10_000);

    let (refusal, produced) =
        crate::work::measure(|| reader.decode_shared_within(&object, 4095).unwrap_err());

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
    assert!(produced < 512, "{produced}");
    assert_eq!(reader.spent(10_000), 0);
}

#[test]
fn a_stream_cached_by_an_earlier_read_is_refused_when_it_exceeds_the_allowance() {
    let store = with_blank_stream(4096);
    let object = Object::Reference(reference(3));
    store.page_reader().decode_shared(&object).unwrap();
    let reader = store.reader_with_budget(10_000);

    let (refusal, produced) =
        crate::work::measure(|| reader.decode_shared_within(&object, 4095).unwrap_err());

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
    assert!(produced < 512, "{produced}");
    assert_eq!(reader.spent(10_000), 0);
}

#[test]
fn a_stream_is_decoded_no_further_than_what_is_left_of_the_page_budget() {
    let store = with_blank_stream(4096);
    let stream = blank_stream(&store);
    let reader = store.reader_with_budget(2560);

    let (refusal, produced) = crate::work::measure(|| reader.decode(&stream).unwrap_err());

    assert_eq!(refusal.kind(), ErrorKind::LimitExceeded);
    assert!(produced < 512, "{produced}");
    assert_eq!(reader.spent(2560), 0);
}

#[test]
fn a_page_read_in_between_neither_refills_nor_spends_another_pages_budget() {
    let store = with_blank_stream(8);
    let stream = blank_stream(&store);
    let first = store.reader_with_budget(12);
    first.decode(&stream).unwrap();

    let second = store.reader_with_budget(12);
    second.decode(&stream).unwrap();

    assert_eq!(
        first.decode(&stream).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(
        second.decode(&stream).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(
        store.reader_with_budget(12).decode(&stream).unwrap().len(),
        8
    );
}

#[test]
fn a_stream_names_its_own_crypt_filter_from_its_decode_parameters() {
    let parse = |text: &str| match parse_object(&mut Lexer::new(text.as_bytes(), 0)).unwrap() {
        Object::Dictionary(dict) => dict,
        other => panic!("{other:?}"),
    };
    assert_eq!(own_crypt_filter(&parse("<< /Filter /FlateDecode >>")), None);
    assert_eq!(
        own_crypt_filter(&parse("<< /Filter /Crypt >>")),
        Some(b"Identity".to_vec())
    );
    assert_eq!(
        own_crypt_filter(&parse(
            "<< /Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /Mine >> null] >>"
        )),
        Some(b"Mine".to_vec())
    );
}

#[test]
fn peeking_follows_references_and_keeps_nothing() {
    let store = simple(&[(3, "4 0 R"), (4, "<< /Kind 7 >>")]);

    let peeked = store.peek(reference(3)).unwrap();

    assert_eq!(
        peeked.as_dictionary().and_then(|dict| dict.get("Kind")),
        Some(&Object::Integer(7))
    );
    assert!(store.cache.lock().unwrap().is_empty());
}

#[test]
fn an_object_that_fails_to_load_fails_the_same_way_without_a_second_parse() {
    let store = simple(&[(3, "<< /Bad (unterminated"), (4, "3 0 R")]);

    let (first, parsed) = work::measure(|| store.shared(reference(3)));
    let (second, again) = work::measure(|| store.shared(reference(3)));
    let (peeked, peeking) = work::measure(|| store.peek(reference(3)));
    let (chained, chaining) = work::measure(|| store.shared(reference(4)));

    let error = first.unwrap_err();
    assert!(parsed > 0);
    assert_eq!(second.unwrap_err(), error);
    assert_eq!(peeked.unwrap_err(), error);
    assert_eq!(chained.unwrap_err(), error);
    assert_eq!((again, peeking), (0, 0));
    assert!(chaining < parsed);
    assert!(store.object(reference(3)).is_err());
}

const BROKEN_DECODED: usize = 1 << 20;

fn members_of_a_broken_container(members: u32) -> Vec<u8> {
    let mut builder = Builder::new();
    builder.object(1, CATALOG);
    builder.object(2, PAGES);
    let data = flate(&vec![b'0'; BROKEN_DECODED]);
    builder.stream(
        3,
        "/Type /ObjStm /N 100000000 /First 10 /Filter /FlateDecode",
        &data.len().to_string(),
        &data,
    );
    let own = builder.buf.len();
    let size = 5 + members;
    let mut rows = row(0, 0, 65535);
    for (_, offset) in builder.offsets.clone() {
        rows.extend(row(1, offset as u32, 0));
    }
    rows.extend(row(1, own as u32, 0));
    for index in 0..members {
        rows.extend(row(2, 3, index as u16));
    }
    builder.stream(
        4,
        &format!("/Type /XRef /Size {size} /W [1 4 2] /Root 1 0 R"),
        &rows.len().to_string(),
        &rows,
    );
    builder.finish(own)
}

fn work_to_fail_each_member(members: u32) -> u64 {
    let store = open(members_of_a_broken_container(members)).unwrap();
    work::measure(|| {
        for member in 0..members {
            let _ = store.object(reference(5 + member));
        }
    })
    .1
}

#[test]
fn members_of_a_container_that_fails_to_open_decode_it_once() {
    let small = work_to_fail_each_member(8);
    let large = work_to_fail_each_member(32);
    assert!(small >= BROKEN_DECODED as u64, "{small}");
    assert!(
        large - small < BROKEN_DECODED as u64,
        "{small} then {large}"
    );
}

#[test]
fn a_remembered_failure_outlasts_the_raw_streams_dropped_for_room() {
    let mut objects = Objects::default();
    objects.insert_failure(1, Error::damaged("failed"));
    for number in 2..5 {
        let stream = Stream {
            dict: Dictionary::default(),
            raw: vec![0; MAX_CACHED_RAW / 2].into(),
        };
        objects.insert(number, Arc::new(Object::Stream(stream)));
    }
    assert_eq!(objects.failure(1), Some(Error::damaged("failed")));
}

#[test]
fn a_container_that_failed_to_open_outlasts_the_containers_dropped_for_room() {
    let mut containers = Containers::default();
    containers.insert((1, 0), Err(Error::damaged("failed")));
    for number in 2..5 {
        let container = ObjectStream {
            data: vec![0; MAX_CACHED_CONTAINERS / 2],
            offsets: Vec::new(),
        };
        containers.insert((number, 0), Ok(Arc::new(container)));
    }
    assert!(containers.get((1, 0)).is_some_and(|found| found.is_err()));
}
