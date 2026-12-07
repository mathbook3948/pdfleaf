use super::*;
use crate::layout::Line;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::text::FontStyle;
use std::sync::Arc;

const PAGE: Rect = Rect {
    x0: 0.0,
    y0: 0.0,
    x1: 612.0,
    y1: 792.0,
};

fn rect(y0: f64, y1: f64) -> Rect {
    Rect {
        x0: 72.0,
        y0,
        x1: 300.0,
        y1,
    }
}

fn block_at(text: &str, y0: f64, y1: f64) -> Block {
    let rect = rect(y0, y1);
    let line = Line {
        text: text.to_string(),
        rect,
        baseline: y0,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
    };
    Block::Text(TextBlock {
        lines: vec![line],
        rect,
    })
}

fn footer(text: &str, y: f64) -> Block {
    block_at(text, y, y + 10.0)
}

fn body() -> Block {
    block_at("Body text", 300.0, 500.0)
}

fn candidates_of(blocks: &[Block]) -> Vec<Candidate> {
    candidates(blocks, PAGE)
}

fn page_of(blocks: Vec<Block>) -> Vec<Candidate> {
    candidates_of(&blocks)
}

#[test]
fn plain_numbers_and_romans_are_page_numbers() {
    for text in [
        "7", "12", " 12 ", "iv", "i", "XIV", "xiv", "ix", "MCMXC", "mix",
    ] {
        assert!(is_page_number(text), "{text}");
    }
}

#[test]
fn page_words_slashes_and_totals_are_page_numbers() {
    for text in [
        "Page 3",
        "page 3",
        "PAGE 3",
        "Page 3 of 12",
        "3 of 12",
        "3 / 12",
        "12/40",
        "Page  3  /  12",
        "Page iv",
        "iv of xii",
    ] {
        assert!(is_page_number(text), "{text}");
    }
}

#[test]
fn dashes_and_brackets_around_a_page_number_are_kept_out() {
    for text in [
        "- 7 -",
        "-7-",
        "[7]",
        "(7)",
        "[ 7 ]",
        "- Page 3 -",
        "(3 of 12)",
    ] {
        assert!(is_page_number(text), "{text}");
    }
}

#[test]
fn anything_else_is_not_a_page_number() {
    for text in [
        "",
        "-",
        "--",
        "2024 results",
        "Chapter 3",
        "Page",
        "page of 3",
        "3 of",
        "1 2",
        "1 / 2 / 3",
        "IIII",
        "iiii",
        "VX",
        "IC",
        "Iv",
        "hello",
        "3.5",
        "123456",
        "(7",
        "7]",
        "Page 3 of 12 pages",
        "- 7",
    ] {
        assert!(!is_page_number(text), "{text}");
    }
}

#[test]
fn digit_runs_become_one_placeholder() {
    assert_eq!(
        digits_as_placeholder("Page 12 of 340, 2024"),
        "Page # of #, #"
    );
}

#[test]
fn a_block_in_the_top_tenth_is_a_candidate() {
    let found = candidates_of(&[footer("Title", 740.0), body()]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 0);
    assert_eq!(found[0].edge, Edge::Top);
}

#[test]
fn a_block_in_the_bottom_tenth_is_a_candidate() {
    let found = candidates_of(&[body(), footer("Page 3", 40.0)]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 1);
    assert_eq!(found[0].edge, Edge::Bottom);
    assert!(found[0].page_number);
    assert_eq!(found[0].key, "Page #");
}

#[test]
fn a_block_with_another_block_above_it_is_not_a_candidate() {
    let found = candidates_of(&[
        footer("Running title", 770.0),
        footer("Subtitle", 740.0),
        body(),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 0);
}

#[test]
fn the_between_check_looks_at_every_block_not_the_first_in_reading_order() {
    let found = candidates_of(&[body(), footer("Subtitle", 740.0), footer("Title", 770.0)]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 2);
}

#[test]
fn a_block_beside_another_at_the_same_height_is_still_a_candidate() {
    let left = footer("Left", 40.0);
    let right = footer("Right", 40.0);
    assert_eq!(candidates_of(&[body(), left, right]).len(), 2);
}

#[test]
fn a_table_is_never_a_candidate() {
    let table = Block::Table(Table {
        rect: rect(740.0, 760.0),
        rows: 1,
        cols: 1,
        cells: Vec::new(),
    });
    assert!(candidates_of(&[table, body()]).is_empty());
}

#[test]
fn a_block_straddling_the_tenth_line_is_not_a_candidate() {
    let found = candidates_of(&[block_at("Straddles", 700.0, 730.0), body()]);
    assert!(found.is_empty());
    let found = candidates_of(&[block_at("Straddles", 60.0, 90.0), body()]);
    assert!(found.is_empty());
}

#[test]
fn a_block_in_the_middle_is_not_a_candidate() {
    assert!(candidates_of(&[body()]).is_empty());
}

#[test]
fn a_block_off_the_page_is_not_a_candidate() {
    assert!(candidates_of(&[block_at("Off", 785.0, 800.0), body()]).is_empty());
}

#[test]
fn page_numbers_are_the_candidates_that_read_as_one() {
    let found = candidates_of(&[footer("Title", 740.0), body(), footer("- 4 -", 40.0)]);
    assert_eq!(page_numbers(&found), HashSet::from([2]));
}

#[test]
fn the_displayed_box_turns_with_the_rotation() {
    let crop = [10.0, 20.0, 110.0, 320.0];
    let upright = displayed_box(crop, 0);
    assert_eq!((upright.x1, upright.y1), (100.0, 300.0));
    let turned = displayed_box(crop, 90);
    assert_eq!((turned.x1, turned.y1), (300.0, 100.0));
    assert_eq!(displayed_box(crop, -90), turned);
    assert_eq!(displayed_box(crop, 180), upright);
}

fn pages_with_footer(texts: &[Option<&str>]) -> Vec<Vec<Candidate>> {
    texts
        .iter()
        .map(|text| match text {
            Some(text) => page_of(vec![body(), footer(text, 40.0)]),
            None => page_of(vec![body()]),
        })
        .collect()
}

#[test]
fn a_footer_whose_number_changes_is_running_on_most_pages() {
    let pages = pages_with_footer(&[
        Some("Annual Report 1"),
        Some("Annual Report 2"),
        Some("Annual Report 3"),
        Some("Annual Report 10"),
        None,
    ]);
    let dropped = running(&pages);
    assert_eq!(dropped[0], HashSet::from([1]));
    assert_eq!(dropped[3], HashSet::from([1]));
    assert!(dropped[4].is_empty());
}

#[test]
fn a_footer_on_fewer_than_half_the_pages_is_kept() {
    let pages = pages_with_footer(&[
        Some("Annual Report"),
        Some("Annual Report"),
        None,
        None,
        None,
    ]);
    assert!(running(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_footer_on_both_of_two_pages_is_kept() {
    let pages = pages_with_footer(&[Some("Annual Report"), Some("Annual Report")]);
    assert!(running(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_footer_on_exactly_three_of_five_pages_is_dropped() {
    let pages = pages_with_footer(&[
        Some("Annual Report"),
        None,
        Some("Annual Report"),
        None,
        Some("Annual Report"),
    ]);
    let dropped = running(&pages);
    assert_eq!(dropped.iter().filter(|set| !set.is_empty()).count(), 3);
}

#[test]
fn heights_further_apart_than_the_tolerance_do_not_repeat() {
    let pages: Vec<Vec<Candidate>> = [40.0, 46.0, 52.0, 58.0]
        .iter()
        .map(|y| page_of(vec![body(), footer("Annual Report", *y)]))
        .collect();
    assert!(running(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn heights_within_the_tolerance_repeat() {
    let pages: Vec<Vec<Candidate>> = [40.0, 41.0, 42.5, 40.5]
        .iter()
        .map(|y| page_of(vec![body(), footer("Annual Report", *y)]))
        .collect();
    assert!(running(&pages).iter().all(|set| set.len() == 1));
}

#[test]
fn the_same_text_at_the_other_edge_does_not_repeat() {
    let pages = vec![
        page_of(vec![body(), footer("Annual Report", 40.0)]),
        page_of(vec![footer("Annual Report", 740.0), body()]),
        page_of(vec![body(), footer("Annual Report", 40.0)]),
        page_of(vec![footer("Annual Report", 740.0), body()]),
        page_of(vec![body()]),
    ];
    assert!(running(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_page_with_no_candidates_reads_to_nothing() {
    assert!(running(&[]).is_empty());
}

#[test]
fn a_heading_that_repeats_at_the_top_of_every_page_is_not_running() {
    let heading = |number: usize| {
        let Block::Text(mut block) = block_at(&format!("Chapter {number}"), 740.0, 760.0) else {
            unreachable!("block_at builds a text block")
        };
        block.lines[0].size = 18.0;
        Block::Text(block)
    };
    let pages: Vec<Vec<Candidate>> = (1..=5)
        .map(|number| {
            let long_body = block_at(&"Body text ".repeat(20), 300.0, 500.0);
            page_of(vec![heading(number), long_body])
        })
        .collect();
    let dropped = running(&pages);
    assert!(dropped.iter().all(HashSet::is_empty), "{dropped:?}");
}
