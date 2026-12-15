use super::*;
use crate::syntax::object::Name;

fn operations(source: &[u8]) -> Vec<Operation<'_>> {
    ContentParser::resuming(source, Vec::new()).collect()
}

fn operator_names(source: &[u8]) -> Vec<String> {
    operations(source)
        .into_iter()
        .map(|operation| String::from_utf8_lossy(operation.operator).into_owned())
        .collect()
}

#[test]
fn reads_operators_with_every_kind_of_operand() {
    let found = operations(b"1 -2.5 (str) <4142> /Name true false null [1 (a)] Op");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].operator, b"Op");
    assert_eq!(
        found[0].operands,
        vec![
            Object::Integer(1),
            Object::Real(-2.5),
            Object::String(b"str".to_vec()),
            Object::String(b"AB".to_vec()),
            Object::Name(Name(b"Name".to_vec())),
            Object::Boolean(true),
            Object::Boolean(false),
            Object::Null,
            Object::Array(vec![Object::Integer(1), Object::String(b"a".to_vec())]),
        ]
    );
}

#[test]
fn reads_a_dictionary_operand() {
    let found = operations(b"/Span << /MCID 3 /Lang (en) >> BDC");
    assert_eq!(found[0].operator, b"BDC");
    assert_eq!(found[0].operands.len(), 2);
    let dict = found[0].operands[1].as_dictionary().unwrap();
    assert_eq!(dict.get("MCID"), Some(&Object::Integer(3)));
}

#[test]
fn operands_reset_after_each_operator() {
    let found = operations(b"1 2 m 3 l S");
    assert_eq!(found.len(), 3);
    assert_eq!(found[1].operands, vec![Object::Integer(3)]);
    assert!(found[2].operands.is_empty());
}

#[test]
fn does_not_read_references() {
    let found = operations(b"1 0 R");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].operator, b"R");
    assert_eq!(
        found[0].operands,
        vec![Object::Integer(1), Object::Integer(0)]
    );
}

#[test]
fn reads_quote_and_star_operators() {
    assert_eq!(
        operator_names(b"(a) ' 1 2 (b) \" T* ET"),
        vec!["'", "\"", "T*", "ET"]
    );
}

#[test]
fn an_operator_inside_a_show_array_is_skipped_and_the_array_still_shows() {
    let found = operations(b"[(Grandes) 0.0 Tc -250.0 (Client) 0.0 Tc (les)] TJ 5 Tz");
    assert_eq!(operator_names(b"[(a) 0.0 Tc (b)] TJ 5 Tz"), ["TJ", "Tz"]);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].operator, b"TJ");
    let Some(Object::Array(items)) = found[0].operands.first() else {
        panic!("no array operand");
    };
    let strings: Vec<&[u8]> = items.iter().filter_map(Object::as_string).collect();
    assert_eq!(strings, [&b"Grandes"[..], b"Client", b"les"]);
}

#[test]
fn another_operator_inside_an_array_ends_it_and_the_rest_is_read() {
    let found =
        operations(b"[(Hello) TJ 0 -20 Td (Lost line) Tj 0 -20 Td [(x)] TJ ET ] BT (Tail) Tj ET");
    let names: Vec<&[u8]> = found.iter().map(|operation| operation.operator).collect();
    assert_eq!(
        names,
        [&b"Td"[..], b"Tj", b"Td", b"TJ", b"ET", b"BT", b"Tj", b"ET"]
    );
}

#[test]
fn only_the_one_number_text_state_operators_are_skipped_inside_an_array() {
    for operator in ["Tc", "Tw", "Tz", "TL", "Ts"] {
        let source = format!("[(a) 1 {operator} (b)] TJ");
        let found = operations(source.as_bytes());
        assert_eq!(found.len(), 1, "{operator}");
        assert_eq!(found[0].operator, b"TJ", "{operator}");
    }
    let found = operations(b"[(a) 1 Td (b)] TJ");
    assert_eq!(found[0].operands, [Object::String(b"b".to_vec())]);
}

#[test]
fn skips_stray_closers_and_procedures() {
    let found = operations(b"1 ] 2 >> 3 } 4 { Tj");
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].operands,
        vec![
            Object::Integer(1),
            Object::Integer(2),
            Object::Integer(3),
            Object::Integer(4)
        ]
    );
}

#[test]
fn skips_a_malformed_array_operand() {
    let found = operations(b"1 [2 Tj 3 Tm");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].operator, b"Tm");
    assert_eq!(
        found[0].operands,
        vec![Object::Integer(1), Object::Integer(3)]
    );
}

#[test]
fn keeps_at_most_sixty_four_operands() {
    let mut source = "1 ".repeat(100);
    source.push_str("Op");
    let found = operations(source.as_bytes());
    assert_eq!(found[0].operands.len(), MAX_OPERANDS);
}

#[test]
fn drops_operands_pending_at_the_end() {
    assert!(operations(b"1 2 3").is_empty());
    assert!(operations(b"").is_empty());
    assert_eq!(operator_names(b"q 1 2"), vec!["q"]);
}

#[test]
fn skips_comments() {
    assert_eq!(operator_names(b"q % comment Tj\nQ"), vec!["q", "Q"]);
}

#[test]
fn never_panics_on_arbitrary_bytes() {
    let mut bytes = Vec::new();
    for value in 0..=255u8 {
        bytes.push(value);
        bytes.push(b' ');
    }
    let _ = operations(&bytes);
    let _ = operations(b"BI /W");
    let _ = operations(b"BI ID");
    let _ = operations(b"((((");
    let _ = operations(b"[[[[[[ <<");
}

#[test]
fn reads_an_inline_image_and_continues() {
    let found = operations(b"q BI /W 2 /H 2 /BPC 8 /CS /G ID \x01\x02\x03\x04\nEI Q");
    assert_eq!(found.len(), 3);
    assert_eq!(found[1].operator, b"BI");
    let dict = found[1].operands[0].as_dictionary().unwrap();
    assert_eq!(dict.get("W"), Some(&Object::Integer(2)));
    assert_eq!(found[2].operator, b"Q");
}

#[test]
fn an_inline_image_carries_its_data_and_other_operators_carry_none() {
    let found = operations(b"q BI /W 2 /H 2 /BPC 8 /CS /G ID \x01\x02\x03\x04\nEI Q");
    assert_eq!(found[1].data, b"\x01\x02\x03\x04\n");
    assert!(found[0].data.is_empty() && found[2].data.is_empty());
}

#[test]
fn inline_image_data_may_contain_ei_like_bytes() {
    let source = b"BI /W 1 /H 1 ID \x00 EI \xFF\xFE\x00\nEI\x80 \nEI\nQ";
    let found = operations(source);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].operator, b"Q");
}

#[test]
fn inline_image_ei_inside_a_word_is_not_the_end() {
    let found = operations(b"BI /W 1 ID data\nREI more EI\nQ");
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].operator, b"Q");
}

#[test]
fn inline_image_length_decides_the_end() {
    let source = b"BI /L 8 /W 1 ID \xFF\nEI\nEI\xFF EI\nQ";
    let found = operations(source);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].operator, b"Q");
}

#[test]
fn inline_image_with_a_wrong_length_falls_back_to_scanning() {
    let found = operations(b"BI /Length 2 /W 1 ID abcdef\nEI\nQ");
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].operator, b"Q");
}

#[test]
fn inline_image_may_end_the_stream() {
    let found = operations(b"BI /W 1 ID abc\nEI");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].operator, b"BI");
}

#[test]
fn inline_image_without_an_end_ends_the_iterator() {
    assert!(operations(b"BI /W 1 ID abc").is_empty());
    assert!(operations(b"BI /W 1").is_empty());
}

#[test]
fn inline_image_operands_before_bi_are_dropped() {
    let found = operations(b"1 2 BI ID \nEI\n");
    assert_eq!(found[0].operands.len(), 2);
    assert!(found[0].operands[0].as_dictionary().is_some());
}

#[test]
fn an_inline_image_is_named_by_its_dictionary_and_its_data() {
    let hash = |source: &[u8]| operations(source)[0].operands[1].as_integer().unwrap();
    let one = hash(b"BI /W 2 /H 2 ID abcd\nEI");
    assert_eq!(one, hash(b"BI /W 2 /H 2 ID abcd\nEI Q"));
    assert_ne!(one, hash(b"BI /W 2 /H 2 ID abce\nEI"));
    assert_ne!(one, hash(b"BI /W 2 /H 3 ID abcd\nEI"));
}

#[test]
fn a_recycled_operation_hands_its_buffer_to_the_next_one() {
    let mut parser = ContentParser::resuming(b"1 2 Td 3 4 Td", Vec::new());
    let first = parser.next().unwrap();
    assert_eq!(first.operands, vec![Object::Integer(1), Object::Integer(2)]);
    parser.recycle(first);
    let second = parser.next().unwrap();
    assert_eq!(
        second.operands,
        vec![Object::Integer(3), Object::Integer(4)]
    );
}
