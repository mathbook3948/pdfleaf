use super::*;

#[test]
fn a_latin_or_ideographic_stop_ends_a_sentence() {
    for text in [
        "It ends.",
        "Really?",
        "Note:",
        "Wait;",
        "And so on\u{2026}",
        "连带的法律责任\u{3002}",
        "本当ですか\u{ff1f}",
        "注意\u{ff1a}",
        "He said \"stop.\"",
        "彼は\u{300c}行く\u{3002}\u{300d}",
    ] {
        assert!(ends_sentence(text), "{text}");
    }
}

#[test]
fn text_without_a_stop_does_not_end_a_sentence() {
    for text in [
        "Introduction",
        "连带的法律责任",
        "2.1 Methods",
        "",
        "\"quoted\"",
    ] {
        assert!(!ends_sentence(text), "{text}");
    }
}

#[test]
fn a_title_may_end_in_a_question_mark_or_a_colon_but_not_in_a_statement_stop() {
    assert!(!ends_statement("Why traces?"));
    assert!(!ends_statement("Methods:"));
    for text in [
        "It ends.",
        "first,",
        "next;",
        "连带的法律责任\u{3002}",
        "甲\u{ff0c}",
        "甲\u{3001}",
        "(see below.)",
    ] {
        assert!(ends_statement(text), "{text}");
    }
}

#[test]
fn an_unspaced_stop_before_the_end_marks_a_second_sentence() {
    assert!(stops_inside_unspaced("一\u{3002}二\u{3002}"));
    assert!(!stops_inside_unspaced("一二\u{3002}"));
}
