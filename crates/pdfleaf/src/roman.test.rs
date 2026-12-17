use super::*;

#[test]
fn every_standard_numeral_reads_in_either_case() {
    for number in 1..=3999 {
        let upper = written(number);
        assert_eq!(value(&upper), Some(number), "{upper}");
        assert_eq!(value(&upper.to_ascii_lowercase()), Some(number), "{upper}");
    }
}

#[test]
fn large_numerals_repeat_the_thousands() {
    assert_eq!(value("MMMM"), Some(4000));
    assert_eq!(value("mmmmmcd"), Some(5400));
}

#[test]
fn non_standard_or_mixed_case_numerals_are_not_numerals() {
    for text in [
        "", "IIII", "VX", "IC", "XM", "VV", "LXL", "Iv", "xI", "I1", "IVX", "\u{2173}", "\u{2163}",
    ] {
        assert_eq!(value(text), None, "{text}");
    }
}
