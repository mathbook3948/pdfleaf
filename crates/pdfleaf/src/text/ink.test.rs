use super::*;
use crate::syntax::object::Name;

fn set(operator: &str, numbers: &[f64]) -> Option<Ink> {
    let operands: Vec<Object> = numbers.iter().map(|value| Object::Real(*value)).collect();
    Ink::from_operator(operator.as_bytes(), &operands, numbers)
}

#[test]
fn gray_rgb_and_cmyk_name_the_same_black() {
    let black = Ink::BLACK;
    assert!(set("g", &[0.0]).unwrap().matches(black));
    assert!(set("rg", &[0.0, 0.0, 0.0]).unwrap().matches(black));
    assert!(set("k", &[0.0, 0.0, 0.0, 1.0]).unwrap().matches(black));
    assert!(set("sc", &[0.0, 0.0, 0.0]).unwrap().matches(black));
}

#[test]
fn the_stroking_operators_name_colors_too() {
    assert!(set("G", &[0.5]).unwrap().matches(set("g", &[0.5]).unwrap()));
    assert!(
        set("RG", &[1.0, 0.0, 0.0])
            .unwrap()
            .matches(set("rg", &[1.0, 0.0, 0.0]).unwrap())
    );
}

#[test]
fn a_shade_apart_still_matches_and_a_different_color_does_not() {
    let gray = set("g", &[0.2]).unwrap();
    assert!(gray.matches(set("g", &[0.23]).unwrap()));
    assert!(!gray.matches(set("g", &[0.6]).unwrap()));
    assert!(!gray.matches(set("rg", &[0.2, 0.2, 0.9]).unwrap()));
}

#[test]
fn a_color_space_selection_resets_to_black() {
    assert!(set("cs", &[]).unwrap().matches(Ink::BLACK));
}

#[test]
fn a_pattern_or_an_odd_number_of_components_matches_nothing() {
    let pattern = Ink::from_operator(b"scn", &[Object::Name(Name(b"P1".to_vec()))], &[]).unwrap();
    assert!(!pattern.matches(pattern));
    assert!(!pattern.matches(Ink::BLACK));
    let odd = set("sc", &[0.1, 0.2]).unwrap();
    assert!(!odd.matches(odd));
}

#[test]
fn other_operators_set_no_color() {
    assert_eq!(set("Tf", &[1.0]), None);
    assert_eq!(set("re", &[0.0, 0.0, 1.0, 1.0]), None);
}

#[test]
fn components_outside_the_unit_range_are_clamped() {
    assert!(set("g", &[3.0]).unwrap().matches(set("g", &[1.0]).unwrap()));
}

#[test]
fn paper_is_white_up_to_rounding_and_a_light_gray_is_not() {
    assert!(set("g", &[1.0]).unwrap().is_paper());
    assert!(set("rg", &[1.0, 0.999, 1.0]).unwrap().is_paper());
    assert!(set("k", &[0.0, 0.0, 0.0, 0.0]).unwrap().is_paper());
    assert!(!set("g", &[0.95]).unwrap().is_paper());
    assert!(set("g", &[0.95]).unwrap().is_white());
    assert!(!Ink::UNKNOWN.is_paper());
}
