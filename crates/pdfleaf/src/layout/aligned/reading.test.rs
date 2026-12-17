use super::*;

#[test]
fn a_page_number_takes_n_and_f_only_as_its_last_letters() {
    for token in ["12", "12n", "12f", "12ff", "45-47,", "7\u{2013}9"] {
        assert!(is_reference(token), "{token}");
    }
    for token in ["1n2f", "12nf", "n", "f12", "12fn", "ff"] {
        assert!(!is_reference(token), "{token}");
    }
}
