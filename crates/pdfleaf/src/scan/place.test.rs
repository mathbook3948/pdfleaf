use super::*;
use crate::text::Orientation;

const PAGE: (f64, f64) = (612.0, 792.0);

fn frame() -> Frame {
    Frame {
        ctm: [200.0, 0.0, 0.0, 100.0, 10.0, 20.0],
        width: 100.0,
        height: 50.0,
    }
}

fn found(rotation: u16, text: &str, word: PixelBox, line: PixelBox) -> Found {
    Found {
        lines: vec![Line {
            bounds: line,
            words: vec![Word {
                text: text.to_string(),
                bounds: word,
            }],
        }],
        rules: Vec::new(),
        rotation,
    }
}

fn placed(found: &Found, frame: &Frame, run: usize) -> PageContent {
    let mut content = PageContent::default();
    let mut next = run;
    place(
        found,
        frame,
        PAGE,
        &Cover::default(),
        &mut next,
        &mut content,
    );
    content
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

fn boxes(content: &PageContent) -> Vec<[f64; 4]> {
    content
        .chars
        .iter()
        .map(|glyph| [glyph.x0, glyph.y0, glyph.x1, glyph.y1])
        .collect()
}

fn assert_boxes(content: &PageContent, expected: &[[f64; 4]]) {
    let found = boxes(content);
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (found, expected) in found.iter().zip(expected) {
        assert!(
            found.iter().zip(expected).all(|(a, b)| close(*a, *b)),
            "{found:?} against {expected:?}"
        );
    }
}

#[test]
fn an_upright_word_is_split_evenly_along_its_box_and_stands_on_the_line_foot() {
    let content = placed(
        &found(0, "abcd", [10.0, 10.0, 40.0, 30.0], [5.0, 8.0, 60.0, 34.0]),
        &frame(),
        0,
    );
    assert_boxes(
        &content,
        &[
            [30.0, 52.0, 45.0, 104.0],
            [45.0, 52.0, 60.0, 104.0],
            [60.0, 52.0, 75.0, 104.0],
            [75.0, 52.0, 90.0, 104.0],
        ],
    );
    let second = &content.chars[1];
    assert_eq!(&*second.text, "b");
    assert!(close(second.origin_x, 45.0) && close(second.origin_y, 52.0));
    assert!(close(second.size, 52.0));
    assert_eq!(second.direction, Direction::Rightward);
    assert!(!second.vertical && !second.apart && second.annotation && !second.fixed);
    assert!(!second.clipped && second.clip.is_none() && second.cell.is_none());
    assert!(second.link.is_none() && second.tag == Tag::None);
    assert_eq!(content.inks, vec![Ink::BLACK; 4]);
}

#[test]
fn a_page_turned_a_quarter_in_the_image_reads_upward() {
    let content = placed(
        &found(90, "ab", [10.0, 5.0, 30.0, 45.0], [8.0, 5.0, 34.0, 45.0]),
        &frame(),
        0,
    );
    assert_boxes(
        &content,
        &[[26.0, 30.0, 78.0, 70.0], [26.0, 70.0, 78.0, 110.0]],
    );
    assert_eq!(content.chars[0].direction, Direction::Upward);
    assert!(close(content.chars[0].origin_x, 78.0));
    assert!(close(content.chars[0].origin_y, 30.0));
    assert!(close(content.chars[0].size, 52.0));
}

#[test]
fn an_upside_down_page_reads_leftward_from_the_right() {
    let content = placed(
        &found(180, "ab", [10.0, 10.0, 40.0, 30.0], [5.0, 8.0, 60.0, 34.0]),
        &frame(),
        0,
    );
    assert_boxes(
        &content,
        &[[60.0, 52.0, 90.0, 104.0], [30.0, 52.0, 60.0, 104.0]],
    );
    assert_eq!(content.chars[0].direction, Direction::Leftward);
    assert!(close(content.chars[0].origin_x, 90.0));
    assert!(close(content.chars[0].origin_y, 104.0));
}

#[test]
fn a_page_turned_three_quarters_reads_downward() {
    let content = placed(
        &found(270, "ab", [10.0, 5.0, 30.0, 45.0], [8.0, 5.0, 34.0, 45.0]),
        &frame(),
        0,
    );
    assert_boxes(
        &content,
        &[[26.0, 70.0, 78.0, 110.0], [26.0, 30.0, 78.0, 70.0]],
    );
    assert_eq!(content.chars[0].direction, Direction::Downward);
    assert!(close(content.chars[0].origin_x, 26.0));
    assert!(close(content.chars[0].origin_y, 110.0));
}

#[test]
fn an_image_drawn_turned_on_the_page_turns_its_text_with_it() {
    let turned = Frame {
        ctm: [0.0, 200.0, -100.0, 0.0, 150.0, 20.0],
        width: 100.0,
        height: 50.0,
    };
    let content = placed(
        &found(0, "ab", [10.0, 10.0, 50.0, 30.0], [5.0, 8.0, 60.0, 34.0]),
        &turned,
        0,
    );
    assert_eq!(content.chars[0].direction, Direction::Upward);
    assert!(content.chars[0].y1 <= content.chars[1].y0 + 1e-6);
}

#[test]
fn an_image_drawn_at_a_slant_gives_tilted_glyphs_with_their_cell() {
    let angle = 30f64.to_radians();
    let (sin, cos) = angle.sin_cos();
    let slanted = Frame {
        ctm: [
            200.0 * cos,
            200.0 * sin,
            -100.0 * sin,
            100.0 * cos,
            100.0,
            0.0,
        ],
        width: 100.0,
        height: 50.0,
    };
    let content = placed(
        &found(0, "ab", [10.0, 10.0, 50.0, 30.0], [5.0, 8.0, 60.0, 34.0]),
        &slanted,
        0,
    );
    let glyph = &content.chars[0];
    assert!(glyph.direction.is_tilted());
    let cell = glyph.cell.unwrap();
    assert!(close(cell[0], 0.0) && close(cell[1], 0.0));
    assert!(close(cell[2], 40.0));
    assert!(close(cell[3], glyph.size));
}

#[test]
fn each_word_gets_a_fresh_run_from_the_number_given() {
    let mut content = PageContent::default();
    let mut found = found(0, "ab", [10.0, 10.0, 20.0, 30.0], [5.0, 8.0, 60.0, 34.0]);
    found.lines[0].words.push(Word {
        text: "cd".to_string(),
        bounds: [30.0, 10.0, 40.0, 30.0],
    });
    let mut run = 7;
    place(
        &found,
        &frame(),
        PAGE,
        &Cover::default(),
        &mut run,
        &mut content,
    );
    let runs: Vec<usize> = content.chars.iter().map(|glyph| glyph.run).collect();
    assert_eq!(runs, vec![7, 7, 8, 8]);
    assert_eq!(run, 9);
}

#[test]
fn an_empty_word_and_a_word_off_the_page_add_nothing() {
    let mut off = found(0, "ab", [10.0, 10.0, 40.0, 30.0], [5.0, 8.0, 60.0, 34.0]);
    off.lines[0].words.push(Word {
        text: String::new(),
        bounds: [10.0, 10.0, 40.0, 30.0],
    });
    let far = Frame {
        ctm: [200.0, 0.0, 0.0, 100.0, 5000.0, 20.0],
        width: 100.0,
        height: 50.0,
    };
    assert!(placed(&off, &far, 0).chars.is_empty());
    assert_eq!(placed(&off, &frame(), 0).chars.len(), 2);
}

#[test]
fn a_word_with_wide_characters_splits_by_character() {
    let content = placed(
        &found(
            0,
            "\u{d55c}\u{ae00}",
            [10.0, 10.0, 30.0, 30.0],
            [5.0, 8.0, 60.0, 34.0],
        ),
        &frame(),
        0,
    );
    assert_eq!(content.chars.len(), 2);
    assert_eq!(&*content.chars[1].text, "\u{ae00}");
}

#[test]
fn rules_along_the_axes_become_rulings_and_slanted_ones_are_dropped() {
    let mut text = found(0, "a", [10.0, 10.0, 20.0, 30.0], [5.0, 8.0, 60.0, 34.0]);
    text.rules = vec![
        [10.0, 25.0, 90.0, 25.0],
        [50.0, 5.0, 50.0, 45.0],
        [0.0, 0.0, 50.0, 50.0],
        [30.0, 30.0, 30.0, 30.0],
    ];
    let content = placed(&text, &frame(), 0);
    assert_eq!(content.rulings.len(), 2);
    let horizontal = content.rulings[0];
    assert_eq!(horizontal.orientation, Orientation::Horizontal);
    assert!(
        close(horizontal.at, 70.0) && close(horizontal.from, 30.0) && close(horizontal.to, 190.0)
    );
    let vertical = content.rulings[1];
    assert_eq!(vertical.orientation, Orientation::Vertical);
    assert!(close(vertical.at, 110.0) && close(vertical.from, 30.0) && close(vertical.to, 110.0));
}

#[test]
fn a_frame_with_a_negative_a_maps_a_pixel_to_the_mirror_of_its_stored_column() {
    let mirrored = Frame {
        ctm: [-200.0, 0.0, 0.0, 100.0, 210.0, 20.0],
        ..frame()
    };
    assert_eq!(mirrored.page(10.0, 10.0), (30.0, 100.0));
    assert_eq!(frame().page(10.0, 10.0), (30.0, 100.0));
    assert_eq!(mirrored.vector(1.0, 0.0), (2.0, 0.0));
}

#[test]
fn a_word_read_in_a_mirrored_image_lands_where_the_page_shows_it() {
    let mirrored = Frame {
        ctm: [-200.0, 0.0, 0.0, 100.0, 210.0, 20.0],
        ..frame()
    };
    let content = placed(
        &found(0, "abcd", [10.0, 10.0, 40.0, 30.0], [5.0, 8.0, 60.0, 34.0]),
        &mirrored,
        0,
    );
    assert_boxes(
        &content,
        &[
            [30.0, 52.0, 45.0, 104.0],
            [45.0, 52.0, 60.0, 104.0],
            [60.0, 52.0, 75.0, 104.0],
            [75.0, 52.0, 90.0, 104.0],
        ],
    );
    assert_eq!(content.chars[0].direction, Direction::Rightward);
}

#[test]
fn a_word_read_upside_down_in_a_flipped_image_lands_upright_on_the_page() {
    let flipped = Frame {
        ctm: [200.0, 0.0, 0.0, -100.0, 10.0, 120.0],
        ..frame()
    };
    let content = placed(
        &found(
            180,
            "ab",
            [60.0, 20.0, 90.0, 40.0],
            [40.0, 16.0, 95.0, 42.0],
        ),
        &flipped,
        0,
    );
    assert_boxes(
        &content,
        &[[30.0, 52.0, 60.0, 104.0], [60.0, 52.0, 90.0, 104.0]],
    );
    assert_eq!(content.chars[0].direction, Direction::Rightward);
    assert!(close(content.chars[0].origin_x, 30.0));
    assert!(close(content.chars[0].origin_y, 52.0));
}

#[test]
fn a_rule_in_a_mirrored_image_is_mapped_through_the_mirror() {
    let mirrored = Frame {
        ctm: [-200.0, 0.0, 0.0, 100.0, 210.0, 20.0],
        ..frame()
    };
    let mut content = PageContent::default();
    let mut run = 0;
    let found = Found {
        lines: Vec::new(),
        rules: vec![[10.0, 25.0, 40.0, 25.0]],
        rotation: 0,
    };
    place(
        &found,
        &mirrored,
        PAGE,
        &Cover::default(),
        &mut run,
        &mut content,
    );
    assert_eq!(content.rulings.len(), 1);
    let rule = &content.rulings[0];
    assert!(close(rule.from, 30.0) && close(rule.to, 90.0) && close(rule.at, 70.0));
}
