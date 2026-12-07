/// The letters a Latin presentation-form ligature (U+FB00 to U+FB06) stands for.
pub(crate) fn expand_ligature(c: char) -> Option<&'static str> {
    match c {
        '\u{FB00}' => Some("ff"),
        '\u{FB01}' => Some("fi"),
        '\u{FB02}' => Some("fl"),
        '\u{FB03}' => Some("ffi"),
        '\u{FB04}' => Some("ffl"),
        '\u{FB05}' | '\u{FB06}' => Some("st"),
        _ => None,
    }
}

#[cfg(test)]
#[path = "unicode.test.rs"]
mod tests;
