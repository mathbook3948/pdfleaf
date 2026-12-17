const NUMERALS: [(&str, usize); 13] = [
    ("M", 1000),
    ("CM", 900),
    ("D", 500),
    ("CD", 400),
    ("C", 100),
    ("XC", 90),
    ("L", 50),
    ("XL", 40),
    ("X", 10),
    ("IX", 9),
    ("V", 5),
    ("IV", 4),
    ("I", 1),
];

/// The value of `text` as a roman numeral in its standard shortest form, written all in
/// capitals or all in small letters.
pub(crate) fn value(text: &str) -> Option<usize> {
    let upper = text.to_ascii_uppercase();
    if text.is_empty() || (text != upper && text != text.to_ascii_lowercase()) {
        return None;
    }
    let mut value = 0;
    let mut rest = upper.as_str();
    for (letters, worth) in NUMERALS {
        while let Some(after) = rest.strip_prefix(letters) {
            rest = after;
            value += worth;
        }
    }
    (rest.is_empty() && written(value) == upper).then_some(value)
}

fn written(mut value: usize) -> String {
    let mut out = String::new();
    for (letters, worth) in NUMERALS {
        while value >= worth {
            out.push_str(letters);
            value -= worth;
        }
    }
    out
}

#[cfg(test)]
#[path = "roman.test.rs"]
mod tests;
