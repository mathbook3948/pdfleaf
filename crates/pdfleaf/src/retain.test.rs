use super::*;

#[test]
fn only_flagged_items_go() {
    let mut items = vec!['a', 'b', 'c', 'd'];
    retain_kept(&mut items, &[true, false, true, false]);
    assert_eq!(items, ['a', 'c']);
}

#[test]
fn items_past_the_flags_stay() {
    let mut items = vec![1, 2, 3, 4];
    retain_kept(&mut items, &[false]);
    assert_eq!(items, [2, 3, 4]);
}
