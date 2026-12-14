use super::*;
use crate::error::ErrorKind;
use crate::syntax::object::Name;

fn parse(source: &str) -> Result<Object> {
    parse_object(&mut Lexer::new(source.as_bytes(), 0))
}

fn name(text: &str) -> Name {
    Name(text.as_bytes().to_vec())
}

fn no_length(_: ObjRef) -> Option<usize> {
    None
}

fn indirect(source: &[u8]) -> Result<(ObjRef, Object)> {
    parse_indirect_object(source, 0, &mut no_length)
}

fn stream_data(source: &[u8]) -> Vec<u8> {
    match indirect(source).unwrap().1 {
        Object::Stream(stream) => stream.raw.to_vec(),
        other => panic!("not a stream: {other:?}"),
    }
}

#[test]
fn parses_scalars() {
    assert_eq!(parse("42").unwrap(), Object::Integer(42));
    assert_eq!(parse("-1.5").unwrap(), Object::Real(-1.5));
    assert_eq!(parse("(hi)").unwrap(), Object::String(b"hi".to_vec()));
    assert_eq!(parse("<4142>").unwrap(), Object::String(b"AB".to_vec()));
    assert_eq!(parse("/Type").unwrap(), Object::Name(name("Type")));
    assert_eq!(parse("true").unwrap(), Object::Boolean(true));
    assert_eq!(parse("false").unwrap(), Object::Boolean(false));
    assert_eq!(parse("null").unwrap(), Object::Null);
}

#[test]
fn parses_a_reference() {
    assert_eq!(
        parse("12 3 R").unwrap(),
        Object::Reference(ObjRef {
            number: 12,
            generation: 3
        })
    );
}

#[test]
fn two_plain_integers_are_not_a_reference() {
    assert_eq!(
        parse("[1 2 3]").unwrap(),
        Object::Array(vec![
            Object::Integer(1),
            Object::Integer(2),
            Object::Integer(3)
        ])
    );
    assert_eq!(
        parse("[1 2 /R 3 0 R]").unwrap(),
        Object::Array(vec![
            Object::Integer(1),
            Object::Integer(2),
            Object::Name(name("R")),
            Object::Reference(ObjRef {
                number: 3,
                generation: 0
            })
        ])
    );
}

#[test]
fn does_not_read_a_reference_that_does_not_fit() {
    assert_eq!(parse("-1 0 R").unwrap(), Object::Integer(-1));
    assert_eq!(
        parse("4294967296 0 R").unwrap(),
        Object::Integer(4294967296)
    );
    assert_eq!(parse("5 70000 R").unwrap(), Object::Integer(5));
    assert_eq!(
        parse("[5 70000 R]").unwrap(),
        Object::Array(vec![Object::Integer(5), Object::Integer(70000)])
    );
}

#[test]
fn parses_nested_arrays_and_dictionaries() {
    let object = parse("<< /Kids [1 0 R << /A (x) >>] /N 2 >>").unwrap();
    let dict = object.as_dictionary().unwrap();
    assert_eq!(dict.get("N"), Some(&Object::Integer(2)));
    let kids = dict.get("Kids").unwrap().as_array().unwrap();
    assert_eq!(kids.len(), 2);
    assert_eq!(
        kids[0],
        Object::Reference(ObjRef {
            number: 1,
            generation: 0
        })
    );
    assert_eq!(
        kids[1].as_dictionary().unwrap().get("A"),
        Some(&Object::String(b"x".to_vec()))
    );
}

#[test]
fn dictionary_skips_non_name_keys_and_null_values() {
    let object = parse("<< 7 /Skipped /A 1 /B null /C >>").unwrap();
    let dict = object.as_dictionary().unwrap();
    assert_eq!(dict.len(), 1);
    assert_eq!(dict.get("A"), Some(&Object::Integer(1)));
}

#[test]
fn dictionary_key_without_value_is_dropped() {
    let object = parse("<< /A 1 /B >>").unwrap();
    assert_eq!(object.as_dictionary().unwrap().len(), 1);
}

#[test]
fn an_array_skips_a_keyword_among_its_items() {
    let object = parse("[(a) 0.0 Tc -250 (b) foo]").unwrap();
    assert_eq!(
        object,
        Object::Array(vec![
            Object::String(b"a".to_vec()),
            Object::Real(0.0),
            Object::Integer(-250),
            Object::String(b"b".to_vec()),
        ])
    );
}

#[test]
fn a_dictionary_skips_a_keyword_where_a_key_or_a_value_belongs() {
    let object = parse("<< /BaseFont /Foo MS /Next 1 /Lost bar /Last 2 >>").unwrap();
    let dict = object.as_dictionary().unwrap();
    assert_eq!(dict.len(), 3);
    assert_eq!(dict.get("BaseFont"), Some(&Object::Name(name("Foo"))));
    assert_eq!(dict.get("Next"), Some(&Object::Integer(1)));
    assert_eq!(dict.get("Last"), Some(&Object::Integer(2)));
}

#[test]
fn a_keyword_of_the_file_still_ends_an_unclosed_container() {
    for source in [
        "[1 2 endobj",
        "<< /A 1 endobj",
        "<< /A endobj",
        "[1 stream",
        "<< /A 1 trailer << /Root 1 0 R >>",
    ] {
        assert_eq!(
            parse(source).unwrap_err().kind(),
            ErrorKind::Damaged,
            "{source}"
        );
    }
}

#[test]
fn a_container_that_never_closes_ends_at_its_first_keyword() {
    for (source, next) in [
        ("[1 foo 2", Token::Integer(2)),
        ("<< /A 1 foo /B 2", Token::Name(name("B"))),
    ] {
        let mut lexer = Lexer::new(source.as_bytes(), 0);
        assert!(parse_object(&mut lexer).is_err(), "{source}");
        assert_eq!(lexer.next_token(), Some(next), "{source}");
    }
}

#[test]
fn skipped_keywords_cost_in_step_with_their_number() {
    let cost = |count: usize| {
        let source = format!("[{}]", "foo ".repeat(count));
        work::measure(|| parse(&source).unwrap()).1
    };
    assert!(cost(4_000) <= 5 * cost(1_000) + 100);
}

#[test]
fn allows_nesting_up_to_the_limit() {
    let source = format!("{}{}", "[".repeat(MAX_NESTING), "]".repeat(MAX_NESTING));
    assert!(parse(&source).is_ok());
}

#[test]
fn rejects_nesting_beyond_the_limit() {
    let source = format!(
        "{}{}",
        "[".repeat(MAX_NESTING + 1),
        "]".repeat(MAX_NESTING + 1)
    );
    assert_eq!(parse(&source).unwrap_err().kind(), ErrorKind::LimitExceeded);
    let dicts = "<</A ".repeat(MAX_NESTING + 1);
    assert_eq!(parse(&dicts).unwrap_err().kind(), ErrorKind::LimitExceeded);
}

#[test]
fn damaged_input_is_an_error() {
    for source in [
        "",
        "[1 2",
        "<< /A 1",
        "endobj",
        "]",
        ">>",
        "[>>]",
        "<< /A ] >>",
        "}",
    ] {
        assert_eq!(
            parse(source).unwrap_err().kind(),
            ErrorKind::Damaged,
            "{source}"
        );
    }
}

#[test]
fn parses_an_indirect_object() {
    let (reference, object) = indirect(b"  % c\n7 2 obj\n<< /A 1 >>\nendobj").unwrap();
    assert_eq!(
        reference,
        ObjRef {
            number: 7,
            generation: 2
        }
    );
    assert_eq!(object.as_dictionary().unwrap().len(), 1);
}

#[test]
fn parses_an_indirect_object_without_endobj() {
    let (_, object) = indirect(b"3 0 obj 99").unwrap();
    assert_eq!(object, Object::Integer(99));
}

#[test]
fn rejects_a_bad_indirect_header() {
    assert!(indirect(b"3 obj 1").is_err());
    assert!(indirect(b"3 0 1").is_err());
    assert!(indirect(b"-3 0 obj 1").is_err());
    assert!(indirect(b"3 70000 obj 1").is_err());
    assert!(indirect(b"").is_err());
}

#[test]
fn indirect_object_starts_at_the_offset() {
    let bytes = b"garbage 4 0 obj (x) endobj";
    let (reference, object) = parse_indirect_object(bytes, 8, &mut no_length).unwrap();
    assert_eq!(reference.number, 4);
    assert_eq!(object, Object::String(b"x".to_vec()));
}

#[test]
fn stream_with_a_good_direct_length() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 5 >> stream\nab\nde\nendstream endobj"),
        b"ab\nde"
    );
}

#[test]
fn stream_with_an_indirect_length() {
    let mut resolved = Vec::new();
    let mut resolve = |reference: ObjRef| {
        resolved.push(reference.number);
        Some(2)
    };
    let (_, object) = parse_indirect_object(
        b"1 0 obj << /Length 9 0 R >> stream\nabendstream",
        0,
        &mut resolve,
    )
    .unwrap();
    assert_eq!(resolved, vec![9]);
    match object {
        Object::Stream(stream) => assert_eq!(&*stream.raw, b"ab"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn stream_with_an_unresolvable_length_scans_for_endstream() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 9 0 R >> stream\nabc\nendstream"),
        b"abc"
    );
}

#[test]
fn stream_with_a_wrong_length_scans_for_endstream() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 2 >> stream\nabcdef\r\nendstream"),
        b"abcdef"
    );
    assert_eq!(
        stream_data(b"1 0 obj << /Length 500 >> stream\nabcdef\nendstream"),
        b"abcdef"
    );
    assert_eq!(
        stream_data(b"1 0 obj << /Length -4 >> stream\nabcdef\rendstream"),
        b"abcdef"
    );
    assert_eq!(
        stream_data(b"1 0 obj << >> stream\nabcdefendstream"),
        b"abcdef"
    );
}

#[test]
fn stream_length_may_be_followed_by_whitespace_before_endstream() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 3 >> stream\nabc \r\n endstream"),
        b"abc"
    );
}

#[test]
fn stream_without_endstream_is_damaged() {
    let error = indirect(b"1 0 obj << /Length 3 >> stream\nabc").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
}

#[test]
fn stream_data_starts_after_each_kind_of_line_break() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 3 >> stream\r\nabc\nendstream"),
        b"abc"
    );
    assert_eq!(
        stream_data(b"1 0 obj << /Length 3 >> stream\rabc\nendstream"),
        b"abc"
    );
    assert_eq!(
        stream_data(b"1 0 obj << /Length 3 >> stream\nabc\nendstream"),
        b"abc"
    );
}

#[test]
fn stream_data_keeps_binary_bytes() {
    assert_eq!(
        stream_data(b"1 0 obj << /Length 4 >> stream\n\x00\xFF\r\n\nendstream"),
        b"\x00\xFF\r\n"
    );
}

#[test]
fn stream_keeps_its_dictionary() {
    let (_, object) =
        indirect(b"1 0 obj << /Length 1 /Filter /FlateDecode >> stream\nx\nendstream").unwrap();
    assert_eq!(
        object.as_dictionary().unwrap().get("Filter"),
        Some(&Object::Name(name("FlateDecode")))
    );
}

#[test]
fn reads_object_stream_offsets() {
    let decoded = b"10 0 11 5 12 9 rest of the data";
    assert_eq!(
        object_stream_offsets(decoded, 3, 14).unwrap(),
        vec![(10, 14), (11, 19), (12, 23)]
    );
}

#[test]
fn object_stream_offsets_reject_bad_input() {
    assert!(object_stream_offsets(b"10 0 11 500", 2, 12).is_err());
    assert!(object_stream_offsets(b"10 0", 2, 0).is_err());
    assert!(object_stream_offsets(b"10 x", 1, 0).is_err());
    assert!(object_stream_offsets(b"-1 0 abc", 1, 0).is_err());
    assert!(object_stream_offsets(b"4294967296 0 abc", 1, 0).is_err());
    assert!(object_stream_offsets(b"1 0", 1_000_000, 0).is_err());
    assert!(object_stream_offsets(b"1 5 abc", 1, usize::MAX).is_err());
}

#[test]
fn object_stream_with_no_objects_is_empty() {
    assert_eq!(object_stream_offsets(b"", 0, 0).unwrap(), Vec::new());
}

const RESERVED_PER_INPUT_BYTE: usize = 20;

fn assert_reserved_in_step_with_input(source: &str) {
    let object = parse(source).unwrap();
    let reserved = object.reserved();
    assert!(
        reserved <= RESERVED_PER_INPUT_BYTE * source.len(),
        "{reserved} bytes reserved for {} bytes of input",
        source.len()
    );
}

#[test]
fn an_array_of_one_element_arrays_reserves_memory_in_step_with_its_input() {
    assert_reserved_in_step_with_input(&format!("[{}]", "[1] ".repeat(10_000)));
    assert_reserved_in_step_with_input(&format!("[{}]", "[1234567 0 R] ".repeat(10_000)));
}

#[test]
fn an_array_of_short_dictionaries_reserves_memory_in_step_with_its_input() {
    assert_reserved_in_step_with_input(&format!("[{}]", "<< /A 1 >> ".repeat(10_000)));
}

#[test]
fn an_array_of_empty_containers_reserves_memory_in_step_with_its_input() {
    assert_reserved_in_step_with_input(&format!("[{}]", "[] << >> ".repeat(10_000)));
}

#[test]
fn a_parsed_array_holds_no_spare_room() {
    let Object::Array(items) = parse("[1 2 3 4 5]").unwrap() else {
        panic!("not an array");
    };
    assert_eq!(items.capacity(), items.len());
}
