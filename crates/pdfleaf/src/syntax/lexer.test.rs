use super::*;

fn tokens(source: &str) -> Vec<Token> {
    let mut lexer = Lexer::new(source.as_bytes(), 0);
    std::iter::from_fn(|| lexer.next_token()).collect()
}

#[test]
fn reads_numbers_in_every_spelling() {
    assert_eq!(
        tokens("12 -7 +3 4. -.5 0.25 --2"),
        vec![
            Token::Integer(12),
            Token::Integer(-7),
            Token::Integer(3),
            Token::Real(4.0),
            Token::Real(-0.5),
            Token::Real(0.25),
            Token::Integer(2),
        ]
    );
}

#[test]
fn reads_an_integer_too_large_for_i64_as_a_real() {
    assert_eq!(
        tokens("99999999999999999999"),
        vec![Token::Real(99999999999999999999.0)]
    );
}

#[test]
fn reads_literal_strings_with_escapes_and_nested_parentheses() {
    assert_eq!(
        tokens(
            r"(a\(b\) (c) \101\n\
d)"
        ),
        vec![Token::String(b"a(b) (c) A\nd".to_vec())]
    );
}

#[test]
fn reads_hex_strings_and_pads_an_odd_digit() {
    assert_eq!(
        tokens("<48 65 6c6C 6f7>"),
        vec![Token::String(b"Hello\x70".to_vec())]
    );
}

#[test]
fn reads_names_with_hex_escapes() {
    assert_eq!(
        tokens("/A#20B /#41"),
        vec![
            Token::Name(Name(b"A B".to_vec())),
            Token::Name(Name(b"A".to_vec()))
        ]
    );
}

#[test]
fn reads_delimiters_keywords_and_skips_comments() {
    assert_eq!(
        tokens("<</K [true]>> % note\nobj{}"),
        vec![
            Token::DictStart,
            Token::Name(Name(b"K".to_vec())),
            Token::ArrayStart,
            Token::Keyword(b"true".to_vec()),
            Token::ArrayEnd,
            Token::DictEnd,
            Token::Keyword(b"obj".to_vec()),
            Token::ProcStart,
            Token::ProcEnd,
        ]
    );
}

#[test]
fn ends_an_unterminated_string_at_the_end_of_input() {
    assert_eq!(tokens("(abc"), vec![Token::String(b"abc".to_vec())]);
}

#[test]
fn makes_progress_on_a_stray_closing_bracket() {
    assert_eq!(tokens(")"), vec![Token::Keyword(b")".to_vec())]);
}

#[test]
fn reads_the_extreme_integers_and_reals_that_follow_a_sign() {
    assert_eq!(
        tokens("9223372036854775807 -9223372036854775808 9223372036854775808 -0 -0.0 007 -.0"),
        vec![
            Token::Integer(i64::MAX),
            Token::Integer(i64::MIN),
            Token::Real(9223372036854775808.0),
            Token::Integer(0),
            Token::Real(-0.0),
            Token::Integer(7),
            Token::Real(-0.0),
        ]
    );
}

#[test]
fn reads_a_number_cut_short_by_a_second_point_or_a_letter() {
    assert_eq!(
        tokens("1.2.3 5x - ."),
        vec![
            Token::Real(1.2),
            Token::Integer(5),
            Token::Integer(0),
            Token::Integer(0),
        ]
    );
}

#[test]
fn hands_an_operator_back_borrowed_from_the_bytes() {
    let mut lexer = Lexer::new(b"12 Tj", 0);
    assert!(matches!(
        lexer.next_lexeme(),
        Some(Lexeme::Token(Token::Integer(12)))
    ));
    assert!(matches!(lexer.next_lexeme(), Some(Lexeme::Operator(b"Tj"))));
    assert!(lexer.next_lexeme().is_none());
}

#[test]
fn reads_a_real_as_the_text_parses_at_every_length() {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    for _ in 0..20_000 {
        let before = next(19) as usize;
        let after = next(19) as usize;
        let mut text = String::new();
        for _ in 0..before {
            text.push(char::from(b'0' + next(10) as u8));
        }
        text.push('.');
        for _ in 0..after {
            text.push(char::from(b'0' + next(10) as u8));
        }
        if before + after == 0 {
            continue;
        }
        let expected: f64 = text.trim_end_matches('.').parse().unwrap();
        let [Token::Real(read)] = tokens(&text)[..] else {
            panic!("{text} does not read as one real");
        };
        assert_eq!(read.to_bits(), expected.to_bits(), "{text}");
    }
}
