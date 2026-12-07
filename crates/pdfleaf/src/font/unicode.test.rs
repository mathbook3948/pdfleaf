use super::*;

#[test]
fn expands_each_latin_ligature() {
    let expected = [
        ('\u{FB00}', "ff"),
        ('\u{FB01}', "fi"),
        ('\u{FB02}', "fl"),
        ('\u{FB03}', "ffi"),
        ('\u{FB04}', "ffl"),
        ('\u{FB05}', "st"),
        ('\u{FB06}', "st"),
    ];
    for (ligature, letters) in expected {
        assert_eq!(expand_ligature(ligature), Some(letters));
    }
}

#[test]
fn leaves_everything_outside_the_range_alone() {
    assert_eq!(expand_ligature('\u{FAFF}'), None);
    assert_eq!(expand_ligature('\u{FB07}'), None);
    assert_eq!(expand_ligature('f'), None);
    assert_eq!(expand_ligature('\u{FB13}'), None);
}
