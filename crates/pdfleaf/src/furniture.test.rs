use super::*;
use crate::layout::Line;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::plain_runs;
use crate::text::Direction;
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
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.to_string(),
        runs: plain_runs(text),
        rect,
        baseline: y0,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
    };
    Block::Text(TextBlock {
        code: false,
        lines: vec![line],
        rect,
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
        entry: None,
        right_margin: None,
        captions: false,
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
fn a_page_number_in_a_wide_bottom_margin_is_an_inside_candidate() {
    let found = candidates_of(&[body(), footer("3", 150.0)]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 1);
    assert_eq!(found[0].edge, Edge::Bottom);
    assert!(found[0].inside);
}

#[test]
fn words_in_a_wide_bottom_margin_are_no_candidate() {
    assert!(candidates_of(&[body(), footer("Draft", 150.0)]).is_empty());
}

#[test]
fn a_section_number_set_as_large_as_a_heading_is_no_inside_candidate() {
    let mut number = footer("2", 700.0);
    if let Block::Text(text) = &mut number {
        for line in &mut text.lines {
            line.size *= 2.0;
        }
    }
    assert!(candidates_of(&[number, body()]).is_empty());
}

#[test]
fn a_number_that_is_the_only_text_of_its_page_is_no_inside_candidate() {
    assert!(candidates_of(&[footer("3", 150.0)]).is_empty());
}

#[test]
fn page_numbers_in_a_wide_margin_drop_as_a_sequence_but_take_no_part_in_running_footers() {
    let pages: Vec<Vec<Candidate>> = (0..3)
        .map(|page| page_of(vec![body(), footer(&(page + 1).to_string(), 150.0)]))
        .collect();
    let numbered = page_numbers(&pages, &[0, 1, 2]);
    assert!(numbered.iter().all(|blocks| blocks.contains(&1)));
    let none = vec![HashSet::new(); 3];
    assert!(running(&pages, &none).iter().all(HashSet::is_empty));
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
fn a_footer_on_both_of_two_pages_stays_on_the_first() {
    let pages = pages_with_footer(&[Some("Annual Report"), Some("Annual Report")]);
    assert_eq!(dropped_pages(&running_of(&pages)), [false, true]);
}

#[test]
fn a_footer_on_one_of_two_pages_is_kept() {
    let pages = pages_with_footer(&[Some("Annual Report"), None]);
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_header_on_two_of_three_pages_stays_on_the_first() {
    let pages = pages_with_footer(&[None, Some("Annual Report"), Some("Annual Report")]);
    assert_eq!(dropped_pages(&running_of(&pages)), [false, false, true]);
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
        inside: false,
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
fn a_heading_is_left_open_until_a_copy_no_larger_than_the_body_drops_it() {
    let mut tracker = Tracker::new(4);
    let heading = candidate(0, Edge::Top, "Introduction", 750.0, true);
    assert_eq!(
        tracker.pass(0, std::slice::from_ref(&heading)),
        [Fate::Open]
    );
    assert_eq!(
        tracker.pass(1, std::slice::from_ref(&heading)),
        [Fate::Open]
    );
    let plain = candidate(0, Edge::Top, "Introduction", 750.0, false);
    assert_eq!(tracker.pass(2, &[plain]), [Fate::Dropped]);
}

#[test]
fn a_header_set_larger_than_the_body_of_one_page_only_is_running() {
    let pages: Vec<Vec<Candidate>> = [false, true, false]
        .into_iter()
        .map(|large| vec![candidate(0, Edge::Top, "build notes", 770.0, large)])
        .collect();
    assert_eq!(dropped_pages(&running_of(&pages)), [false, true, true]);
}

#[test]
fn a_header_set_larger_than_the_body_of_every_page_is_a_heading_and_stays() {
    let pages: Vec<Vec<Candidate>> = (0..3)
        .map(|_| vec![candidate(0, Edge::Top, "build notes", 770.0, true)])
        .collect();
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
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
        direction: crate::text::Direction::Rightward,
        figure: false,
        vertical: false,
        ..block
    });
    assert!(candidates_of(&[body(), tilted]).is_empty());
}

fn text_body() -> Block {
    let Block::Text(mut block) = body() else {
        unreachable!()
    };
    let line = block.lines[0].clone();
    block.lines = vec![line; 5];
    Block::Text(block)
}

fn turned_block(text: &str, direction: Direction, page: Rect) -> Block {
    let Rect { x0, y0, x1, y1 } = page;
    let group = match direction {
        Direction::Upward => Rect {
            x0: y0,
            y0: -x1,
            x1: y1,
            y1: -x0,
        },
        _ => Rect {
            x0: -y1,
            y0: x0,
            x1: -y0,
            y1: x1,
        },
    };
    let Block::Text(mut block) = block_at(text, 0.0, 10.0) else {
        unreachable!()
    };
    block.rect = group;
    block.direction = direction;
    Block::Text(block)
}

fn stamp(x0: f64, x1: f64, direction: Direction) -> Block {
    let page = Rect {
        x0,
        y0: 200.0,
        x1,
        y1: 600.0,
    };
    turned_block("Review copy", direction, page)
}

#[test]
fn a_turned_block_reads_its_box_on_the_page() {
    let page = Rect {
        x0: 20.0,
        y0: 200.0,
        x1: 32.0,
        y1: 600.0,
    };
    for direction in [Direction::Upward, Direction::Downward] {
        let Block::Text(block) = turned_block("Review copy", direction, page) else {
            unreachable!()
        };
        assert_eq!(block.page_rect(), page);
    }
}

#[test]
fn a_turned_block_left_of_the_body_is_a_candidate_at_the_side() {
    let found = page_of(vec![text_body(), stamp(20.0, 32.0, Direction::Upward)]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].block, 1);
    assert_eq!(found[0].edge, Edge::Side);
    assert_eq!(found[0].y, 20.0);
}

#[test]
fn the_gap_is_measured_from_the_nearer_side_of_the_page() {
    let left = page_of(vec![text_body(), stamp(20.0, 32.0, Direction::Upward)]);
    let right = page_of(vec![text_body(), stamp(580.0, 592.0, Direction::Downward)]);
    assert_eq!(right[0].edge, Edge::Side);
    assert_eq!(right[0].y, left[0].y);
}

#[test]
fn a_turned_block_inside_the_body_or_far_from_the_side_is_no_candidate() {
    assert!(page_of(vec![text_body(), stamp(100.0, 112.0, Direction::Upward)]).is_empty());
    assert!(page_of(vec![text_body(), stamp(320.0, 332.0, Direction::Upward)]).is_empty());
    assert!(page_of(vec![text_body(), stamp(580.0, 620.0, Direction::Downward)]).is_empty());
}

#[test]
fn a_turned_block_beside_a_wider_upright_block_is_no_candidate() {
    let wide = Block::Text(TextBlock {
        rect: Rect {
            x0: 10.0,
            ..rect(300.0, 500.0)
        },
        ..match text_body() {
            Block::Text(block) => block,
            Block::Table(_) | Block::Image(_) => unreachable!(),
        }
    });
    assert!(page_of(vec![wide, stamp(20.0, 32.0, Direction::Upward)]).is_empty());
}

#[test]
fn a_page_of_mostly_turned_lines_has_no_side_candidates() {
    let found = page_of(vec![
        body(),
        stamp(20.0, 32.0, Direction::Upward),
        stamp(40.0, 52.0, Direction::Upward),
    ]);
    assert!(found.is_empty());
}

#[test]
fn upright_columns_are_never_candidates_at_the_side() {
    let column = |x0: f64, x1: f64| match block_at("Column text", 300.0, 500.0) {
        Block::Text(block) => Block::Text(TextBlock {
            rect: Rect {
                x0,
                x1,
                ..block.rect
            },
            ..block
        }),
        Block::Table(_) | Block::Image(_) => unreachable!(),
    };
    assert!(page_of(vec![column(40.0, 280.0), column(330.0, 570.0)]).is_empty());
}

#[test]
fn a_turned_block_does_not_hide_the_footer_of_the_page() {
    let found = page_of(vec![
        text_body(),
        footer("Annual Report 1", 40.0),
        turned_block(
            "Review copy",
            Direction::Upward,
            Rect {
                x0: 20.0,
                y0: 20.0,
                x1: 32.0,
                y1: 120.0,
            },
        ),
    ]);
    let edges: Vec<Edge> = found.iter().map(|candidate| candidate.edge).collect();
    assert_eq!(edges, [Edge::Bottom, Edge::Side]);
}

fn pages_with_stamp(texts: &[Option<(&str, f64, Direction)>]) -> Vec<Vec<Candidate>> {
    texts
        .iter()
        .map(|text| match text {
            Some((text, x0, direction)) => {
                let page = Rect {
                    x0: *x0,
                    y0: 200.0,
                    x1: x0 + 12.0,
                    y1: 600.0,
                };
                page_of(vec![text_body(), turned_block(text, *direction, page)])
            }
            None => page_of(vec![text_body()]),
        })
        .collect()
}

#[test]
fn a_stamp_that_repeats_at_one_gap_is_running() {
    let up = |text| Some((text, 20.0, Direction::Upward));
    let pages = pages_with_stamp(&[up("Draft 1"), up("Draft 2"), up("Draft 3"), None]);
    let dropped = running_of(&pages);
    assert!(dropped[0].is_empty());
    assert_eq!(dropped[1], HashSet::from([1]));
    assert_eq!(dropped[2], HashSet::from([1]));
    assert!(dropped[3].is_empty());
}

#[test]
fn a_title_that_alternates_sides_is_running() {
    let left = Some(("Journal", 20.0, Direction::Upward));
    let right = Some(("Journal", 580.0, Direction::Downward));
    let pages = pages_with_stamp(&[left, right, left, right]);
    let dropped = running_of(&pages);
    assert_eq!(dropped_pages(&dropped), [false, true, true, true]);
}

#[test]
fn a_stamp_at_different_gaps_does_not_repeat() {
    let pages = pages_with_stamp(&[
        Some(("Draft", 20.0, Direction::Upward)),
        Some(("Draft", 30.0, Direction::Upward)),
        Some(("Draft", 40.0, Direction::Upward)),
    ]);
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_stamp_at_the_side_and_the_same_text_at_the_foot_do_not_repeat() {
    let pages: Vec<Vec<Candidate>> = (0..2)
        .map(|page| {
            if page == 0 {
                pages_with_stamp(&[Some(("Draft", 20.0, Direction::Upward))]).remove(0)
            } else {
                page_of(vec![text_body(), footer("Draft", 40.0)])
            }
        })
        .collect();
    assert!(running_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn turning_a_point_upright_and_back_onto_the_page_gives_the_point() {
    let directions = [
        Direction::Rightward,
        Direction::Upward,
        Direction::Leftward,
        Direction::Downward,
        Direction::along(3.0, 4.0).unwrap(),
    ];
    for direction in directions {
        let (x, y) = direction.upright(12.5, -7.25);
        let (x, y) = direction.onto_page(x, y);
        assert!(
            (x - 12.5).abs() < 1e-9 && (y + 7.25).abs() < 1e-9,
            "{direction:?}"
        );
    }
}

fn left_first(blocks: Vec<Block>) -> Vec<Rect> {
    let mut blocks = blocks;
    lead_with_left_margin(&mut blocks, PAGE);
    blocks.iter().map(Block::rect).collect()
}

#[test]
fn a_turned_block_in_the_left_margin_leads_the_page() {
    let (body, left) = (text_body(), stamp(20.0, 32.0, Direction::Upward));
    let expected = vec![left.rect(), body.rect()];
    assert_eq!(left_first(vec![body, left]), expected);
}

#[test]
fn a_turned_block_in_the_right_margin_or_inside_the_body_keeps_its_place() {
    for stamp in [
        stamp(580.0, 592.0, Direction::Downward),
        stamp(100.0, 112.0, Direction::Upward),
    ] {
        let blocks = vec![text_body(), stamp];
        let expected: Vec<Rect> = blocks.iter().map(Block::rect).collect();
        assert_eq!(left_first(blocks), expected);
    }
}

#[test]
fn a_page_of_mostly_turned_lines_keeps_its_order() {
    let blocks = vec![
        body(),
        stamp(20.0, 32.0, Direction::Upward),
        stamp(40.0, 52.0, Direction::Upward),
    ];
    let expected: Vec<Rect> = blocks.iter().map(Block::rect).collect();
    assert_eq!(left_first(blocks), expected);
}

fn listing_of(rows: &[(&str, f64)]) -> Block {
    typed_of(rows, true)
}

fn typed_of(rows: &[(&str, f64)], code: bool) -> Block {
    let Block::Text(mut block) = block_at("code", 0.0, 10.0) else {
        unreachable!("block_at builds a text block")
    };
    let template = block.lines[0].clone();
    block.lines = rows
        .iter()
        .map(|(text, baseline)| Line {
            text: text.to_string(),
            runs: plain_runs(text),
            baseline: *baseline,
            rect: rect(*baseline, baseline + 10.0),
            mono: Some(Box::new(crate::layout::Mono {
                x0: 72.0,
                pitch: 6.0,
                cells: text.len(),
                text: text.to_string(),
                listed: false,
                wraps: false,
            })),
            ..template.clone()
        })
        .collect();
    block.rect = block
        .lines
        .iter()
        .map(|line| line.rect)
        .reduce(|left, right| left.union(right))
        .unwrap();
    block.code = code;
    Block::Text(block)
}

fn page_with(blocks: Vec<Block>) -> crate::page::Page {
    crate::page::Page::new(blocks, PAGE)
}

fn shape(blocks: &[Block]) -> Vec<(usize, bool)> {
    blocks
        .iter()
        .filter_map(Block::as_text)
        .map(|block| (block.lines.len(), block.code))
        .collect()
}

fn texts(blocks: &[Block]) -> Vec<Vec<String>> {
    blocks
        .iter()
        .map(|block| block.lines().iter().map(|line| line.text.clone()).collect())
        .collect()
}

fn read_without(page: &mut crate::page::Page, removed: &[usize]) -> Vec<Vec<String>> {
    page.without(removed, texts)
}

fn dropped_of(pages: &[Vec<Block>]) -> Vec<HashSet<usize>> {
    let pages: Vec<crate::page::Page> = pages.iter().cloned().map(page_with).collect();
    let mut after_code = false;
    let found: Vec<Vec<Candidate>> = pages
        .iter()
        .map(|page| {
            let found = page.furniture_candidates(after_code);
            after_code = page.ends_in_code();
            found
        })
        .collect();
    let indices: Vec<usize> = (0..pages.len()).collect();
    dropped_blocks(&found, &indices)
}

fn header_over(rest: &[(&str, f64)]) -> Vec<Block> {
    let mut rows = vec![("build notes for run", 740.0)];
    rows.extend_from_slice(rest);
    vec![listing_of(&rows)]
}

#[test]
fn the_first_line_of_a_listing_at_the_top_edge_is_a_candidate_of_its_own() {
    let page = page_with(header_over(&[("a;", 726.0), ("b;", 714.0), ("c;", 702.0)]));
    let found = page.furniture_candidates(true);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].edge, found[0].block), (Edge::Top, 0));
    assert_eq!(shape(&page.blocks), [(1, false), (3, true)]);
}

#[test]
fn a_listing_of_two_lines_has_its_header_dropped_on_the_later_pages() {
    let pages = vec![
        header_over(&[("a;", 726.0), ("b;", 714.0), ("c;", 702.0)]),
        header_over(&[("d;", 726.0), ("e;", 714.0), ("f;", 702.0)]),
        header_over(&[("}", 726.0)]),
    ];
    let dropped = dropped_of(&pages);
    assert_eq!(
        dropped.iter().map(HashSet::len).collect::<Vec<_>>(),
        [0, 0, 1]
    );
    let mut last = page_with(pages[2].clone());
    let removed = sorted_of(&dropped[2]);
    assert_eq!(read_without(&mut last, &removed), [["}"]]);
    last.without(&removed, |kept| assert_eq!(shape(kept), [(1, true)]));
}

fn sorted_of(dropped: &HashSet<usize>) -> Vec<usize> {
    let mut sorted: Vec<usize> = dropped.iter().copied().collect();
    sorted.sort_unstable();
    sorted
}

#[test]
fn a_header_that_is_not_dropped_is_joined_back_to_its_listing() {
    let original = header_over(&[("a;", 726.0), ("b;", 714.0), ("c;", 702.0)]);
    let mut page = page_with(original.clone());
    let kept = page.without(&[], |kept| (shape(kept), kept[0].rect()));
    assert_eq!(kept, (vec![(4, true)], original[0].rect()));
    assert_eq!(shape(&page.blocks), [(1, false), (3, true)]);
}

#[test]
fn a_first_line_that_does_not_repeat_stays_in_its_listing() {
    let pages = vec![
        header_over(&[("a;", 726.0), ("b;", 714.0)]),
        vec![listing_of(&[
            ("let x = 1;", 740.0),
            ("b;", 726.0),
            ("c;", 714.0),
        ])],
        vec![listing_of(&[
            ("let y = 2;", 740.0),
            ("b;", 726.0),
            ("c;", 714.0),
        ])],
    ];
    let dropped = dropped_of(&pages);
    assert!(dropped.iter().all(HashSet::is_empty));
}

#[test]
fn a_closing_brace_that_starts_every_page_of_a_listing_stays() {
    for brace in ["}", "{", "});", "12"] {
        let pages: Vec<Vec<Block>> = (0..3)
            .map(|_| vec![listing_of(&[(brace, 740.0), ("a;", 726.0), ("b;", 714.0)])])
            .collect();
        let dropped = dropped_of(&pages);
        assert!(dropped.iter().all(HashSet::is_empty), "{brace}");
    }
}

#[test]
fn a_last_line_at_the_foot_is_set_apart_and_a_line_with_text_beyond_it_is_not() {
    let mut page = page_with(vec![listing_of(&[
        ("a;", 100.0),
        ("b;", 88.0),
        ("footer line", 50.0),
    ])]);
    assert_eq!(shape(&page.blocks), [(2, true), (1, false)]);
    assert_eq!(
        page.furniture_candidates(true)
            .iter()
            .map(|c| c.edge)
            .collect::<Vec<_>>(),
        [Edge::Bottom]
    );
    assert_eq!(page.without(&[], shape), [(3, true)]);
    let beyond = page_with(vec![
        block_at("Title", 775.0, 785.0),
        listing_of(&[("a;", 740.0), ("b;", 726.0), ("c;", 714.0)]),
    ]);
    assert_eq!(shape(&beyond.blocks), [(1, false), (3, true)]);
    let middle = page_with(vec![listing_of(&[("a;", 600.0), ("b;", 588.0)])]);
    assert_eq!(shape(&middle.blocks), [(2, true)]);
}

#[test]
fn a_listing_filling_the_page_is_whole_again_when_both_ends_are_kept_or_one_is_dropped() {
    let rows = [
        ("top line", 740.0),
        ("b;", 726.0),
        ("c;", 300.0),
        ("end line", 50.0),
    ];
    let mut page = page_with(vec![listing_of(&rows)]);
    assert_eq!(shape(&page.blocks), [(1, false), (2, true), (1, false)]);
    assert_eq!(page.without(&[], shape), [(4, true)]);
    assert_eq!(page.without(&[0], shape), [(3, true)]);
    assert_eq!(page.without(&[2], shape), [(3, true)]);
    assert_eq!(page.without(&[0, 2], shape), [(2, true)]);
    assert_eq!(shape(&page.blocks), [(1, false), (2, true), (1, false)]);
}

#[test]
fn a_listing_of_one_line_is_a_candidate_and_stays_code_when_kept() {
    let mut page = page_with(vec![listing_of(&[("only line", 740.0)])]);
    assert_eq!(page.furniture_candidates(true).len(), 1);
    assert_eq!(page.without(&[], shape), [(1, true)]);
    assert_eq!(page.without(&[0], shape), []);
}

#[test]
fn a_header_over_one_typed_line_that_is_no_listing_is_dropped_and_a_lone_typed_line_is_not_split() {
    let pages: Vec<Vec<Block>> = (0..3)
        .map(|_| {
            vec![typed_of(
                &[("build notes for run", 740.0), ("}", 726.0)],
                false,
            )]
        })
        .collect();
    let mut page = page_with(pages[2].clone());
    assert_eq!(shape(&page.blocks), [(1, false), (1, false)]);
    let dropped = dropped_of(&pages);
    assert_eq!(
        dropped.iter().map(HashSet::len).collect::<Vec<_>>(),
        [0, 1, 1]
    );
    assert_eq!(page.without(&[0], shape), [(1, false)]);
    assert_eq!(page.without(&[], shape), [(2, false)]);
    let alone = page_with(vec![typed_of(&[("12", 740.0)], false)]);
    assert_eq!(
        alone.furniture_candidates(true)[0]
            .page_number
            .map(|n| n.value),
        Some(12)
    );
}

#[test]
fn a_first_line_of_code_that_differs_from_page_to_page_only_in_its_digits_stays() {
    let pages: Vec<Vec<Block>> = (1..=3)
        .map(|at| {
            let first = format!("total[{at}] = compute({at});");
            vec![listing_of(&[
                (first.as_str(), 740.0),
                ("a;", 726.0),
                ("b;", 714.0),
            ])]
        })
        .collect();
    assert!(dropped_of(&pages).iter().all(HashSet::is_empty));
}

fn program(first: &str, closing: Block) -> Vec<Block> {
    vec![
        listing_of(&[(first, 740.0), ("a;", 726.0), ("b;", 714.0)]),
        closing,
    ]
}

#[test]
fn a_first_line_of_code_that_repeats_on_pages_that_follow_prose_stays() {
    let pages: Vec<Vec<Block>> = (0..4)
        .map(|_| program("#include <stdio.h>", block_at("Run it.", 600.0, 610.0)))
        .collect();
    assert!(dropped_of(&pages).iter().all(HashSet::is_empty));
}

#[test]
fn a_first_line_of_code_that_repeats_on_pages_that_follow_code_is_dropped() {
    let pages: Vec<Vec<Block>> = (0..4)
        .map(|_| vec![listing_of(&[("build notes for run", 740.0), ("a;", 726.0)])])
        .collect();
    let counts: Vec<usize> = dropped_of(&pages).iter().map(HashSet::len).collect();
    assert_eq!(counts, [0, 0, 1, 1]);
}

#[test]
fn a_page_number_under_a_listing_does_not_end_the_listing() {
    let page = |number: &str| {
        page_with(vec![
            listing_of(&[("a;", 600.0), ("b;", 588.0)]),
            block_at(number, 30.0, 40.0),
        ])
    };
    assert!(page("7").ends_in_code());
    let prose = page_with(vec![
        listing_of(&[("a;", 600.0), ("b;", 588.0)]),
        block_at("Run it.", 400.0, 410.0),
    ]);
    assert!(!prose.ends_in_code());
}

#[test]
fn a_typed_line_over_a_listing_that_repeats_stays_after_prose_and_goes_after_code() {
    let lone = |closing: Block| {
        vec![
            typed_of(&[("build notes for run", 740.0)], false),
            listing_of(&[("a;", 700.0), ("b;", 688.0)]),
            closing,
        ]
    };
    let after_prose: Vec<Vec<Block>> = (0..4)
        .map(|_| lone(block_at("Run it.", 400.0, 410.0)))
        .collect();
    assert!(dropped_of(&after_prose).iter().all(HashSet::is_empty));
    let after_code: Vec<Vec<Block>> = (0..4)
        .map(|_| {
            vec![
                typed_of(&[("build notes for run", 740.0)], false),
                listing_of(&[("a;", 700.0), ("b;", 688.0), ("c;", 300.0)]),
            ]
        })
        .collect();
    let counts: Vec<usize> = dropped_of(&after_code).iter().map(HashSet::len).collect();
    assert_eq!(counts, [0, 0, 1, 1]);
}
