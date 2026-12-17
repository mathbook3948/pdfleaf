use super::*;
use crate::layout::Block;
use crate::layout::TextBlock;
use crate::markdown::Joins;
use crate::markdown::Links;
use crate::markdown::render_marked;
use crate::markdown::tests::block_of;
use crate::markdown::tests::code_block;
use crate::markdown::tests::styled;

fn render_after(blocks: &[Block], open: Option<&Open>) -> String {
    let levels = vec![None; blocks.len()];
    let (rendered, _, _) = render_marked(blocks, &levels, &[]);
    let mut out = String::new();
    rendered.write_after(
        &[],
        &mut out,
        1,
        &mut Links::new(1),
        &[],
        Joins {
            open,
            ends: (None, None),
        },
    );
    out
}

fn open_after(rows: &[(&str, f64, f64)], size: f64) -> (String, Open) {
    let blocks = [code_block(rows, size)];
    let out = render_after(&blocks, None);
    let tail = seams(&blocks, &[None]).tail.unwrap();
    let open = Open::at_end(&out, (tail.face, tail.left)).unwrap();
    (out, open)
}

fn untyped(block: Block) -> Block {
    let Block::Text(block) = block else {
        unreachable!()
    };
    Block::Text(TextBlock {
        code: false,
        ..block
    })
}

#[test]
fn a_page_that_ends_in_a_code_block_leaves_its_fence_to_be_taken_back() {
    let (mut out, open) = open_after(&[("a();", 50.0, 100.0), ("b();", 50.0, 88.0)], 10.0);
    assert_eq!(out, "```\na();\nb();\n```\n");
    open.reopen(&mut out);
    assert_eq!(out, "```\na();\nb();\n");
}

#[test]
fn a_page_that_ends_in_text_after_its_code_block_leaves_no_fence_to_take_back() {
    let blocks = [
        code_block(&[("a();", 50.0, 100.0)], 10.0),
        untyped(code_block(&[("b", 50.0, 60.0)], 10.0)),
    ];
    let out = render_after(&blocks, None);
    assert_eq!(seams(&blocks, &[None, None]).tail, None);
    assert_eq!(out, "```\na();\n```\n\nb\n");
}

#[test]
fn typed_lines_at_the_top_of_a_page_go_on_with_the_open_listing_whether_or_not_they_were_code() {
    let (_, open) = open_after(&[("a();", 50.0, 100.0)], 10.0);
    for block in [
        code_block(&[("b();", 50.0, 700.0), ("c();", 50.0, 688.0)], 10.0),
        untyped(code_block(
            &[("b();", 50.0, 700.0), ("c();", 50.0, 688.0)],
            10.0,
        )),
    ] {
        let blocks = [block];
        assert!(seams(&blocks, &[None]).goes_on(&open));
        assert_eq!(render_after(&blocks, Some(&open)), "b();\nc();\n```\n");
    }
}

#[test]
fn the_continuation_is_indented_from_the_left_edge_of_the_listing_when_it_lies_on_its_grid() {
    let (_, open) = open_after(&[("fn a() {", 50.0, 100.0)], 10.0);
    let on_grid = [code_block(
        &[("b();", 74.0, 700.0), ("c();", 74.0, 688.0)],
        10.0,
    )];
    assert_eq!(
        render_after(&on_grid, Some(&open)),
        "    b();\n    c();\n```\n"
    );
    let off_grid = [code_block(
        &[("b();", 77.0, 700.0), ("c();", 77.0, 688.0)],
        10.0,
    )];
    assert_eq!(render_after(&off_grid, Some(&open)), "b();\nc();\n```\n");
}

#[test]
fn a_block_that_is_not_typed_lines_of_the_same_size_does_not_go_on() {
    let (_, open) = open_after(&[("a();", 50.0, 100.0)], 10.0);
    let smaller = [code_block(&[("b();", 50.0, 700.0)], 9.0)];
    assert!(!seams(&smaller, &[None]).goes_on(&open));
    let ticked = [code_block(&[("echo ```x```", 50.0, 700.0)], 10.0)];
    assert!(!seams(&ticked, &[None]).goes_on(&open));
    let prose = [styled_block("Some words.")];
    assert_eq!(seams(&prose, &[None]).head, None);
}

fn styled_block(text: &str) -> Block {
    block_of(vec![styled(text, 10.0, false)])
}

#[test]
fn a_continuation_that_is_a_whole_page_leaves_its_fence_to_be_taken_back_again() {
    let (_, open) = open_after(&[("a();", 50.0, 100.0)], 10.0);
    let blocks = [code_block(&[("b();", 50.0, 700.0)], 10.0)];
    let seams = seams(&blocks, &[None]);
    let out = render_after(&blocks, Some(&open));
    let next = Open::at_end(&out, seams.end(Some(&open)).unwrap()).unwrap();
    assert_eq!(next, open);
}

fn boxed(x0: f64, y0: f64, x1: f64, y1: f64) -> Block {
    let Block::Text(mut text) = block_of(Vec::new()) else {
        unreachable!()
    };
    text.rect = crate::layout::Rect { x0, y0, x1, y1 };
    Block::Text(text)
}

#[test]
fn the_foot_of_the_last_column_closes_the_page_and_the_foot_of_an_earlier_one_does_not() {
    let left = boxed(40.0, 100.0, 200.0, 700.0);
    let right = boxed(220.0, 300.0, 380.0, 700.0);
    assert!(closes_page(&[left.clone(), right.clone()], 1, false));
    assert!(!closes_page(&[right, left], 1, false));
}

#[test]
fn a_block_with_another_under_it_in_its_column_does_not_close_the_page() {
    let upper = boxed(40.0, 300.0, 200.0, 700.0);
    let lower = boxed(40.0, 100.0, 200.0, 280.0);
    assert!(!closes_page(&[lower, upper], 1, false));
}

#[test]
fn only_the_top_of_the_first_column_opens_the_page() {
    let left = boxed(40.0, 100.0, 200.0, 700.0);
    let right = boxed(220.0, 300.0, 380.0, 700.0);
    let over = boxed(40.0, 710.0, 200.0, 740.0);
    assert!(closes_page(&[left.clone(), right.clone()], 0, true));
    assert!(!closes_page(&[right, left.clone()], 0, true));
    assert!(!closes_page(&[left, over], 0, true));
}
