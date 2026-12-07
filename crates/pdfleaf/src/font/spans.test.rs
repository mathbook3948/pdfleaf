use super::*;

#[test]
fn finds_the_value_and_the_step_into_its_definition() {
    let mut spans = Spans::default();
    spans.insert(10, 20, 'a');
    assert_eq!(spans.get(9), None);
    assert_eq!(spans.get(10), Some((&'a', 0)));
    assert_eq!(spans.get(20), Some((&'a', 10)));
    assert_eq!(spans.get(21), None);
}

#[test]
fn a_later_insert_splits_an_earlier_range_and_keeps_its_steps() {
    let mut spans = Spans::default();
    spans.insert(0, 100, 'a');
    spans.insert(40, 50, 'b');
    assert_eq!(spans.get(39), Some((&'a', 39)));
    assert_eq!(spans.get(45), Some((&'b', 5)));
    assert_eq!(spans.get(51), Some((&'a', 51)));
    assert_eq!(spans.len(), 3);
}

#[test]
fn a_later_insert_replaces_every_range_it_covers() {
    let mut spans = Spans::default();
    spans.insert(0, 9, 'a');
    spans.insert(10, 19, 'b');
    spans.insert(20, 29, 'c');
    spans.insert(5, 25, 'd');
    assert_eq!(spans.get(4), Some((&'a', 4)));
    assert_eq!(spans.get(15), Some((&'d', 10)));
    assert_eq!(spans.get(26), Some((&'c', 6)));
    assert_eq!(spans.len(), 3);
}

#[test]
fn ranges_reach_the_ends_of_the_code_space() {
    let mut spans = Spans::default();
    spans.insert(0, u32::MAX, 'a');
    spans.insert(0, 0, 'b');
    spans.insert(u32::MAX, u32::MAX, 'c');
    assert_eq!(spans.get(0), Some((&'b', 0)));
    assert_eq!(spans.get(1), Some((&'a', 1)));
    assert_eq!(spans.get(u32::MAX), Some((&'c', 0)));
}

#[test]
fn an_overlay_wins_where_it_has_values() {
    let mut parent = Spans::default();
    parent.insert(0, 9, 'p');
    let mut child = Spans::default();
    child.insert(5, 6, 'c');
    parent.overlay(&child);
    assert_eq!(parent.get(4), Some((&'p', 4)));
    assert_eq!(parent.get(6), Some((&'c', 1)));
    assert_eq!(parent.get(7), Some((&'p', 7)));
}
