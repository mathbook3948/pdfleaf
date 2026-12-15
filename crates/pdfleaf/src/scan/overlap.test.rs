use super::*;

fn row(count: usize) -> Vec<PixelBox> {
    (0..count)
        .map(|at| {
            let x = at as f64 * 6.0;
            [x, 0.0, x + 5.0, 10.0]
        })
        .collect()
}

#[test]
fn a_word_over_a_glyph_is_covered_and_a_word_apart_is_not() {
    let cover = Cover::new(row(10));
    assert!(cover.covers([12.0, 0.0, 30.0, 10.0]));
    assert!(!cover.covers([100.0, 0.0, 120.0, 10.0]));
    assert!(!cover.covers([0.0, 40.0, 30.0, 50.0]));
}

#[test]
fn a_word_that_only_grazes_a_glyph_is_not_covered() {
    let cover = Cover::new(vec![[0.0, 0.0, 10.0, 10.0]]);
    assert!(!cover.covers([9.0, 9.0, 30.0, 30.0]));
    assert!(cover.covers([5.0, 0.0, 30.0, 10.0]));
}

#[test]
fn a_glyph_much_larger_than_a_line_still_covers() {
    let mut boxes = row(10);
    boxes.push([0.0, 0.0, 5000.0, 5000.0]);
    let cover = Cover::new(boxes);
    assert!(cover.covers([2000.0, 2000.0, 2010.0, 2010.0]));
}

#[test]
fn an_empty_cover_covers_nothing() {
    assert!(!Cover::new(Vec::new()).covers([0.0, 0.0, 10.0, 10.0]));
}

fn work_to_cover(glyphs: usize, words: usize) -> u64 {
    work::measure(|| {
        let cover = Cover::new(row(glyphs));
        for at in 0..words {
            let x = (at % 5) as f64 * 6.0;
            let y = 20.0 + (at / 5) as f64 * 12.0;
            cover.covers([x, y, x + 5.0, y + 10.0]);
        }
    })
    .1
}

#[test]
fn the_work_to_find_covered_words_grows_in_step_with_glyphs_and_words() {
    let small = work_to_cover(500, 500);
    let large = work_to_cover(2_000, 2_000);
    assert!(large <= 5 * small + 1_000, "{small} then {large}");
}

#[test]
fn glyphs_piled_in_one_place_cost_a_bounded_look_for_each_word() {
    let pile = vec![[0.0, 0.0, 1.0, 1.0]; 10_000];
    let counted = work::measure(|| {
        let cover = Cover::new(pile);
        for _ in 0..1_000 {
            assert!(!cover.covers([0.95, 0.95, 3.0, 3.0]));
        }
    })
    .1;
    assert!(counted < 200_000, "{counted}");
}
