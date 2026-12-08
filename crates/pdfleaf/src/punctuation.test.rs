use super::*;

#[test]
fn ascii_punctuation_and_symbols_count() {
    for char in "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars() {
        assert!(is_punctuation(char), "{char}");
    }
    for char in "az09 \u{a0}".chars() {
        assert!(!is_punctuation(char), "{char}");
    }
}

#[test]
fn unicode_punctuation_and_symbols_count() {
    for char in "\u{300c}\u{300d}\u{3001}\u{3002}\u{201c}\u{2019}\u{ab}\u{a9}\u{20ac}\u{2192}\u{ff01}\u{24b6}".chars() {
        assert!(is_punctuation(char), "{char}");
    }
    for char in "\u{e9}\u{4e2d}\u{b2}\u{301}\u{200b}\u{3000}".chars() {
        assert!(!is_punctuation(char), "{char}");
    }
}

#[test]
fn the_ranges_are_sorted_and_apart() {
    for table in [&RANGES[..], &SPACE_RANGES[..]] {
        for pair in table.windows(2) {
            assert!(pair[0].0 <= pair[0].1);
            assert!(pair[0].1 + 1 < pair[1].0);
        }
    }
}

#[test]
fn unicode_white_space_is_the_zs_category_and_four_controls() {
    for char in "\t\n\u{c}\r \u{a0}\u{1680}\u{2003}\u{202f}\u{205f}\u{3000}".chars() {
        assert!(is_space(char), "{char:?}");
    }
    for char in "\u{b}\u{85}\u{2028}\u{200b}a".chars() {
        assert!(!is_space(char), "{char:?}");
    }
}
