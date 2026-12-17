use super::*;

#[test]
fn each_set_is_named_by_its_smallest_item() {
    let mut sets = Sets::new(6);
    sets.union(5, 3);
    sets.union(4, 5);
    sets.union(1, 2);
    let roots: Vec<usize> = (0..6).map(|item| sets.find(item)).collect();
    assert_eq!(roots, [0, 1, 1, 3, 3, 3]);
}

#[test]
fn joining_two_sets_names_them_by_the_smaller_root() {
    let mut sets = Sets::new(4);
    sets.union(3, 2);
    sets.union(1, 0);
    sets.union(2, 1);
    assert!((0..4).all(|item| sets.find(item) == 0));
}
