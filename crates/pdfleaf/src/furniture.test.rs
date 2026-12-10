use super::*;
use crate::layout::Line;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::plain_runs;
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
        annotation: false,
        text: text.to_string(),
        runs: plain_runs(text),
        rect,
        baseline: y0,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
        first_word: 0.0,
        bullet: 0,
        words: Vec::new(),
    };
    Block::Text(TextBlock {
        lines: vec![line],
        rect,
        tilted: false,
        figure: false,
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
        assert!(parse_page_number(text).is_some(), "{text}");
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
        assert!(parse_page_number(text).is_some(), "{text}");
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
        assert!(parse_page_number(text).is_some(), "{text}");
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
        assert!(parse_page_number(text).is_none(), "{text}");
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
    assert!(found[0].page_number.is_some());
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
fn a_page_number_block_reads_its_value_and_style() {
    let number = |text: &str| parse_page_number(text).map(|found| (found.value, found.style));
    assert_eq!(number("Page 4 of 12"), Some((4, NumberStyle::Arabic)));
    assert_eq!(number("- iv -"), Some((4, NumberStyle::LowerRoman)));
    assert_eq!(number("XIV"), Some((14, NumberStyle::UpperRoman)));
    let found = candidates_of(&[footer("Title", 740.0), body(), footer("- 4 -", 40.0)]);
    assert_eq!(found[1].page_number.map(|found| found.value), Some(4));
    assert!(found[0].page_number.is_none());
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

fn running_of(pages: &[Vec<Candidate>]) -> Vec<HashSet<usize>> {
    running(pages, &vec![HashSet::new(); pages.len()])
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
    let dropped = running_of(&pages);
    assert!(dropped[0].is_empty());
    assert_eq!(dropped[1], HashSet::from([1]));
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
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_footer_on_both_of_two_pages_is_kept() {
    let pages = pages_with_footer(&[Some("Annual Report"), Some("Annual Report")]);
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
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
    let dropped = running_of(&pages);
    assert!(dropped[0].is_empty());
    assert_eq!(dropped.iter().filter(|set| !set.is_empty()).count(), 2);
}

#[test]
fn heights_further_apart_than_the_tolerance_do_not_repeat() {
    let pages: Vec<Vec<Candidate>> = [40.0, 46.0, 52.0, 58.0]
        .iter()
        .map(|y| page_of(vec![body(), footer("Annual Report", *y)]))
        .collect();
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn heights_within_the_tolerance_repeat() {
    let pages: Vec<Vec<Candidate>> = [40.0, 41.0, 42.5, 40.5]
        .iter()
        .map(|y| page_of(vec![body(), footer("Annual Report", *y)]))
        .collect();
    let dropped = running_of(&pages);
    assert!(dropped[0].is_empty());
    assert!(dropped[1..].iter().all(|set| set.len() == 1));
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
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_page_with_no_candidates_reads_to_nothing() {
    assert!(running_of(&[]).is_empty());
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
    let dropped = running_of(&pages);
    assert!(dropped.iter().all(HashSet::is_empty), "{dropped:?}");
}

fn numbers_dropped(texts: &[Option<&str>], first_index: usize) -> Vec<HashSet<usize>> {
    let indices: Vec<usize> = (first_index..first_index + texts.len()).collect();
    page_numbers(&pages_with_footer(texts), &indices)
}

fn dropped_pages(dropped: &[HashSet<usize>]) -> Vec<bool> {
    dropped.iter().map(|set| !set.is_empty()).collect()
}

#[test]
fn a_repeated_top_block_stays_on_the_first_page_only() {
    let pages: Vec<Vec<Candidate>> = (0..5)
        .map(|_| {
            page_of(vec![
                footer("Note: all figures are in thousands.", 740.0),
                body(),
            ])
        })
        .collect();
    let dropped = running_of(&pages);
    assert!(dropped[0].is_empty());
    for page in &dropped[1..] {
        assert_eq!(*page, HashSet::from([0]));
    }
}

#[test]
fn the_first_copy_is_the_lowest_page_even_when_the_group_skips_pages() {
    let pages = pages_with_footer(&[
        None,
        Some("Annual Report"),
        Some("Annual Report"),
        None,
        Some("Annual Report"),
    ]);
    let dropped = running_of(&pages);
    assert_eq!(dropped_pages(&dropped), [false, false, true, false, true]);
}

#[test]
fn a_page_number_sequence_at_the_bottom_is_dropped() {
    let texts = ["1", "2", "3", "4", "5"].map(Some);
    let dropped = numbers_dropped(&texts, 0);
    assert!(dropped.iter().all(|set| *set == HashSet::from([1])));
}

#[test]
fn a_sequence_starting_at_an_offset_is_dropped() {
    let texts = ["1", "2", "3", "4", "5"].map(Some);
    let dropped = numbers_dropped(&texts, 3);
    assert!(dropped.iter().all(|set| *set == HashSet::from([1])));
}

#[test]
fn a_lone_year_in_a_one_page_range_is_kept() {
    assert!(numbers_dropped(&[Some("2024")], 0)[0].is_empty());
}

#[test]
fn a_year_that_breaks_the_offset_is_kept_and_the_numbers_are_dropped() {
    let texts = [Some("2024"), Some("2"), Some("3"), Some("4"), Some("5")];
    let dropped = numbers_dropped(&texts, 0);
    assert_eq!(dropped_pages(&dropped), [false, true, true, true, true]);
}

#[test]
fn a_word_that_reads_as_a_numeral_alone_among_numbered_pages_is_kept() {
    for word in ["mix", "CV", "MD", "DC"] {
        let texts = [Some("1"), Some("2"), Some(word), Some("4"), Some("5")];
        let dropped = numbers_dropped(&texts, 0);
        assert_eq!(
            dropped_pages(&dropped),
            [true, true, false, true, true],
            "{word}"
        );
    }
}

#[test]
fn a_roman_sequence_is_dropped() {
    let texts = ["i", "ii", "iii", "iv"].map(Some);
    let dropped = numbers_dropped(&texts, 0);
    assert!(dropped.iter().all(|set| *set == HashSet::from([1])));
}

#[test]
fn styles_and_edges_do_not_combine() {
    let texts = [Some("1"), Some("ii"), Some("III"), Some("4"), Some("5")];
    let dropped = numbers_dropped(&texts, 0);
    assert_eq!(dropped_pages(&dropped), [true, false, false, true, true]);
    let pages = vec![
        page_of(vec![body(), footer("1", 40.0)]),
        page_of(vec![footer("2", 740.0), body()]),
    ];
    let dropped = page_numbers(&pages, &[0, 1]);
    assert!(dropped.iter().all(HashSet::is_empty));
}

#[test]
fn two_agreeing_pages_are_enough_in_a_two_page_range() {
    let dropped = numbers_dropped(&[Some("1"), Some("2")], 0);
    assert_eq!(dropped_pages(&dropped), [true, true]);
}

#[test]
fn years_at_the_foot_of_two_pages_of_a_longer_range_are_kept() {
    let texts = [None, Some("2019"), Some("2020"), None, None];
    let dropped = numbers_dropped(&texts, 0);
    assert!(dropped.iter().all(HashSet::is_empty), "{dropped:?}");
}

#[test]
fn page_numbers_do_not_count_toward_a_running_group() {
    let pages = pages_with_footer(&[Some("1"), Some("2"), Some("3"), Some("4")]);
    let numbered = page_numbers(&pages, &[0, 1, 2, 3]);
    let dropped = running(&pages, &numbered);
    assert!(dropped.iter().all(HashSet::is_empty));
}

#[test]
fn a_page_number_that_is_no_sequence_still_counts_toward_a_running_group() {
    let pages = pages_with_footer(&[Some("7"), Some("7"), Some("7"), Some("7")]);
    let numbered = page_numbers(&pages, &[0, 1, 2, 3]);
    assert!(numbered.iter().all(HashSet::is_empty));
    let dropped = running(&pages, &numbered);
    assert_eq!(dropped_pages(&dropped), [false, true, true, true]);
}

fn candidate(block: usize, edge: Edge, text: &str, y: f64, heading: bool) -> Candidate {
    Candidate {
        block,
        edge,
        key: digits_as_placeholder(text),
        y,
        page_number: parse_page_number(text),
        heading,
    }
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % bound
    }
}

fn pages_from(seed: u64, count: usize) -> Vec<Vec<Candidate>> {
    let mut random = Lcg(seed);
    let headers = ["Alpha Report", "Beta Report", "Chapter 3"];
    let heights = [750.0, 751.5, 760.0];
    let offset = random.next(5) as i64 - 2;
    (0..count)
        .map(|page| {
            let mut found = Vec::new();
            if random.next(10) < 8 {
                let text = headers[random.next(3) as usize];
                let y = heights[random.next(3) as usize];
                found.push(candidate(
                    found.len(),
                    Edge::Top,
                    text,
                    y,
                    random.next(8) == 0,
                ));
            }
            match random.next(4) {
                0 => {}
                1 => found.push(candidate(
                    found.len(),
                    Edge::Bottom,
                    "Draft copy",
                    30.0,
                    false,
                )),
                _ => {
                    let value = if random.next(6) == 0 {
                        random.next(300) as i64
                    } else {
                        page as i64 + offset
                    };
                    found.push(candidate(
                        found.len(),
                        Edge::Bottom,
                        &value.max(1).to_string(),
                        20.0,
                        false,
                    ));
                }
            }
            found
        })
        .collect()
}

#[test]
fn what_a_tracker_decides_never_changes_when_the_later_pages_arrive() {
    for seed in 0..300 {
        let count = 3 + (seed % 40) as usize;
        let pages = pages_from(seed, count);
        let skipped: Vec<bool> = (0..count)
            .map(|page| seed % 5 == 0 && page % 7 == 3)
            .collect();
        let mut tracker = Tracker::new(count);
        let mut decided = Vec::new();
        let mut read = Vec::new();
        let mut indices = Vec::new();
        for (page, candidates) in pages.iter().enumerate() {
            if skipped[page] {
                tracker.skip();
                continue;
            }
            decided.push(tracker.pass(page, candidates));
            read.push(candidates.clone());
            indices.push(page);
        }
        let dropped = dropped_blocks(&read, &indices);
        for ((fates, candidates), dropped) in decided.iter().zip(&read).zip(&dropped) {
            for (fate, candidate) in fates.iter().zip(candidates) {
                match fate {
                    Fate::Dropped => assert!(dropped.contains(&candidate.block), "seed {seed}"),
                    Fate::Kept => assert!(!dropped.contains(&candidate.block), "seed {seed}"),
                    Fate::Open => {}
                }
            }
        }
    }
}

#[test]
fn a_tracker_leaves_few_blocks_open_in_a_long_range() {
    let pages: Vec<Vec<Candidate>> = (0..100)
        .map(|page| {
            vec![
                candidate(0, Edge::Top, "Annual Report", 750.0, false),
                candidate(1, Edge::Bottom, &(page + 1).to_string(), 20.0, false),
            ]
        })
        .collect();
    let mut tracker = Tracker::new(pages.len());
    let open: Vec<usize> = pages
        .iter()
        .enumerate()
        .map(|(page, candidates)| {
            tracker
                .pass(page, candidates)
                .iter()
                .filter(|fate| **fate == Fate::Open)
                .count()
        })
        .collect();
    assert_eq!(open[0], 2);
    assert_eq!(open[1], 2);
    assert_eq!(open[2], 1);
    assert_eq!(open[48], 1);
    assert_eq!(open[49..], [0; 51]);
}

#[test]
fn a_block_that_is_a_heading_without_being_a_number_is_kept_at_once() {
    let mut tracker = Tracker::new(10);
    let fates = tracker.pass(0, &[candidate(0, Edge::Top, "Introduction", 750.0, true)]);
    assert_eq!(fates, [Fate::Kept]);
}

#[test]
fn a_header_seen_on_the_last_pages_only_is_kept_once_too_few_pages_are_left() {
    let mut tracker = Tracker::new(10);
    for page in 0..7 {
        tracker.pass(page, &[]);
    }
    let fates = tracker.pass(7, &[candidate(0, Edge::Top, "Late Title", 750.0, false)]);
    assert_eq!(fates, [Fate::Kept]);
    let mut tracker = Tracker::new(10);
    let fates = tracker.pass(0, &[candidate(0, Edge::Top, "Early Title", 750.0, false)]);
    assert_eq!(fates, [Fate::Open]);
}

#[test]
fn a_tilted_block_is_never_a_candidate() {
    let Block::Text(block) = footer("SAMPLE", 20.0) else {
        unreachable!();
    };
    let tilted = Block::Text(TextBlock {
        tilted: true,
        figure: false,
        ..block
    });
    assert!(candidates_of(&[body(), tilted]).is_empty());
}
