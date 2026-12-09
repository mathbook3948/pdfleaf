use super::*;
use crate::layout::lines;

const SIZE: f64 = 10.0;

fn glyph(text: &str, x: f64, baseline: f64) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: baseline - SIZE * 0.2,
        x1: x + SIZE * 0.5,
        y1: baseline + SIZE * 0.8,
        origin_x: x,
        origin_y: baseline,
        size: SIZE,
        direction: Direction::Rightward,
        vertical: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        annotation: false,
    }
}

fn word(text: &str, x: f64, baseline: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| glyph(&char.to_string(), x + at as f64 * SIZE * 0.5, baseline))
        .collect()
}

fn disc(x: f64, baseline: f64) -> Dot {
    Dot {
        x0: x,
        y0: baseline + 2.0,
        x1: x + 3.0,
        y1: baseline + 5.0,
        round: true,
        filled: true,
        stroked: false,
        ink: Ink::BLACK,
    }
}

fn inks(chars: &[TextChar]) -> Vec<Ink> {
    chars.iter().map(|_| Ink::BLACK).collect()
}

fn page(rows: &[(f64, f64, &str)]) -> Vec<TextChar> {
    rows.iter()
        .flat_map(|(x, baseline, text)| word(text, *x, *baseline))
        .collect()
}

fn lines_of(chars: Vec<TextChar>) -> Vec<String> {
    lines::build(&chars)
        .into_iter()
        .map(|line| line.text)
        .collect()
}

#[test]
fn two_dots_in_one_column_become_bullets_in_front_of_their_lines() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

#[test]
fn a_bullet_goes_just_before_the_glyph_it_leads_in_the_content_stream() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    let texts: Vec<&str> = out.iter().map(|char| &*char.text).collect();
    assert_eq!(
        texts,
        vec!["\u{2022}", "O", "n", "e", "\u{2022}", "T", "w", "o"]
    );
    assert_eq!(out[0].origin_y, 100.0);
    assert_eq!(out[0].size, SIZE);
}

#[test]
fn a_lone_dot_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let out = insert(chars.clone(), &marks, &[disc(15.0, 100.0)], &[], &[]);
    assert_eq!(out, chars);
}

#[test]
fn dots_in_different_columns_do_not_vouch_for_each_other() {
    let chars = page(&[(30.0, 100.0, "One"), (90.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(75.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn dots_of_different_shapes_do_not_vouch_for_each_other() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let square = Dot {
        round: false,
        ..disc(15.0, 80.0)
    };
    let dots = [disc(15.0, 100.0), square];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn each_shape_has_its_own_glyph() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let ring = |baseline| Dot {
        filled: false,
        ..disc(15.0, baseline)
    };
    let square = |baseline| Dot {
        round: false,
        ..disc(15.0, baseline)
    };
    let rings = insert(chars.clone(), &marks, &[ring(100.0), ring(80.0)], &[], &[]);
    assert_eq!(lines_of(rings), vec!["\u{25E6} One", "\u{25E6} Two"]);
    let squares = insert(chars, &marks, &[square(100.0), square(80.0)], &[], &[]);
    assert_eq!(lines_of(squares), vec!["\u{25AA} One", "\u{25AA} Two"]);
}

#[test]
fn an_outline_that_is_neither_round_nor_filled_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let hollow = |baseline| Dot {
        round: false,
        filled: false,
        ..disc(15.0, baseline)
    };
    let dots = [hollow(100.0), hollow(80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_dot_painted_in_another_color_than_the_text_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let red = Ink::from_operator(b"rg", &[], &[1.0, 0.0, 0.0]).unwrap();
    let swatch = |baseline| Dot {
        ink: red,
        ..disc(15.0, baseline)
    };
    let dots = [swatch(100.0), swatch(80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_dot_whose_glyph_has_no_known_color_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    assert_eq!(insert(chars.clone(), &[], &dots, &[], &[]), chars);
}

#[test]
fn a_dot_after_text_on_its_line_is_part_of_the_line() {
    let mut chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    chars.extend(word("A", 10.0, 100.0));
    chars.extend(word("B", 10.0, 80.0));
    let marks = inks(&chars);
    let dots = [disc(15.5, 100.0), disc(15.5, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn text_set_apart_on_the_left_does_not_stop_a_dot_from_leading_its_line() {
    let mut chars = page(&[(130.0, 100.0, "One"), (130.0, 80.0, "Two")]);
    chars.extend(page(&[(10.0, 100.0, "Left"), (10.0, 80.0, "Text")]));
    let marks = inks(&chars);
    let dots = [disc(115.0, 100.0), disc(115.0, 80.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(
        out.iter().filter(|char| *char.text == *"\u{2022}").count(),
        2
    );
}

#[test]
fn a_dot_has_to_sit_a_gap_away_from_the_text_but_not_beyond_a_hanging_indent() {
    let near = page(&[(18.5, 100.0, "One"), (18.5, 80.0, "Two")]);
    let marks = inks(&near);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    assert_eq!(insert(near.clone(), &marks, &dots, &[], &[]), near);
    let far = page(&[(85.0, 100.0, "One"), (85.0, 80.0, "Two")]);
    assert_eq!(insert(far.clone(), &inks(&far), &dots, &[], &[]), far);
    let hanging = page(&[(50.0, 100.0, "One"), (50.0, 80.0, "Two")]);
    let out = insert(hanging.clone(), &inks(&hanging), &dots, &[], &[]);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

#[test]
fn a_dot_the_size_of_a_letter_or_a_speck_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let sized = |side: f64, baseline: f64| Dot {
        x1: 15.0 + side,
        y1: baseline + 2.0 + side,
        ..disc(15.0, baseline)
    };
    for side in [0.5, 9.0] {
        let dots = [sized(side, 100.0), sized(side, 80.0)];
        assert_eq!(
            insert(chars.clone(), &marks, &dots, &[], &[]),
            chars,
            "{side}"
        );
    }
}

#[test]
fn a_dot_that_is_not_about_square_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let bar = |baseline| Dot {
        x1: 15.0 + 6.0,
        ..disc(15.0, baseline)
    };
    let dots = [bar(100.0), bar(80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_dot_below_the_baseline_or_above_the_letters_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    for lift in [-6.0, 12.0] {
        let moved = |baseline: f64| Dot {
            y0: baseline + lift,
            y1: baseline + lift + 3.0,
            ..disc(15.0, baseline)
        };
        let dots = [moved(100.0), moved(80.0)];
        assert_eq!(
            insert(chars.clone(), &marks, &dots, &[], &[]),
            chars,
            "{lift}"
        );
    }
}

#[test]
fn two_dots_over_one_glyph_make_one_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.2, 100.0), disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(
        out.iter().filter(|char| *char.text == *"\u{2022}").count(),
        2
    );
}

#[test]
fn glyphs_that_are_not_upright_or_not_horizontal_never_take_a_bullet() {
    let mut chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    for char in &mut chars {
        char.vertical = true;
    }
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_page_without_dots_is_returned_as_it_is() {
    let chars = page(&[(30.0, 100.0, "One")]);
    assert_eq!(insert(chars.clone(), &inks(&chars), &[], &[], &[]), chars);
}

fn counted(items: usize) -> u64 {
    let mut chars = Vec::new();
    let mut dots = Vec::new();
    for item in 0..items {
        let baseline = 20.0 + item as f64 * 15.0;
        chars.extend(word("Item text", 30.0, baseline));
        dots.push(disc(15.0, baseline));
    }
    let marks = inks(&chars);
    work::measure(|| insert(chars, &marks, &dots, &[], &[])).1
}

#[test]
fn the_work_grows_with_the_number_of_glyphs_and_dots_and_not_faster() {
    let small = counted(500);
    let large = counted(2_000);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn many_dots_on_one_crowded_line_still_cost_in_step_with_their_number() {
    let count = |glyphs: usize| {
        let chars: Vec<TextChar> = (0..glyphs)
            .map(|at| glyph("x", 30.0 + at as f64 * 5.0, 100.0))
            .collect();
        let marks = inks(&chars);
        let dots: Vec<Dot> = (0..glyphs)
            .map(|at| disc(15.0 + at as f64 * 0.01, 100.0))
            .collect();
        work::measure(|| insert(chars, &marks, &dots, &[], &[])).1
    };
    let small = count(1_000);
    let large = count(4_000);
    assert!(large <= 6 * small + 2_000, "{small} then {large}");
}

#[test]
fn a_dot_in_front_of_text_larger_than_the_body_leads_a_heading_and_is_no_bullet() {
    let mut chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    for char in &mut chars {
        char.size = 14.0;
    }
    chars.extend(page(&[(
        30.0,
        60.0,
        "Body text of the page runs long here",
    )]));
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

fn frame(dot: &Dot) -> Dot {
    Dot {
        x0: dot.x0 - 2.0,
        y0: dot.y0 - 2.0,
        x1: dot.x1 + 2.0,
        y1: dot.y1 + 2.0,
        round: false,
        filled: false,
        stroked: true,
        ..*dot
    }
}

#[test]
fn a_filled_square_inside_a_stroked_square_is_a_checked_box_and_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let square = |baseline| Dot {
        round: false,
        ..disc(15.0, baseline)
    };
    let dots = [
        frame(&square(100.0)),
        square(100.0),
        frame(&square(80.0)),
        square(80.0),
    ];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_disc_inside_a_ring_is_a_radio_button_and_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let ring = |baseline| Dot {
        round: true,
        ..frame(&disc(15.0, baseline))
    };
    let dots = [ring(100.0), disc(15.0, 100.0), ring(80.0), disc(15.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_shape_beside_another_of_its_size_is_not_nested_in_it() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let twin = Dot {
        x0: 15.5,
        x1: 18.5,
        ..disc(15.0, 100.0)
    };
    let dots = [disc(15.0, 100.0), twin, disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

#[test]
fn nesting_is_found_among_many_shapes_in_work_that_grows_in_step() {
    let work_for = |rows: usize| {
        let dots: Vec<Dot> = (0..rows)
            .map(|row| disc(15.0, 700.0 - row as f64 * 12.0))
            .collect();
        crate::work::measure(|| nested(&dots)).1
    };
    let (small, large) = (work_for(200), work_for(2_000));
    assert!(large <= small * 11, "{small} then {large}");
}

#[test]
fn a_dot_before_a_glyph_that_is_a_marker_already_adds_no_bullet() {
    for marker in ["*", "-", "\u{2022}", "\u{2013}"] {
        let mut chars = word(marker, 30.0, 100.0);
        chars.extend(word("One", 40.0, 100.0));
        chars.extend(word(marker, 30.0, 80.0));
        chars.extend(word("Two", 40.0, 80.0));
        let marks = inks(&chars);
        let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
        assert_eq!(
            insert(chars.clone(), &marks, &dots, &[], &[]),
            chars,
            "{marker:?}"
        );
    }
}

fn white_core(dot: &Dot) -> Dot {
    Dot {
        x0: dot.x0 + 1.0,
        y0: dot.y0 + 1.0,
        x1: dot.x1 - 1.0,
        y1: dot.y1 - 1.0,
        ink: Ink::from_operator(b"g", &[], &[1.0]).unwrap(),
        ..*dot
    }
}

#[test]
fn a_filled_shape_holding_a_smaller_one_in_white_is_a_hollow_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let outer = |baseline| Dot {
        x1: 20.0,
        y1: baseline + 8.0,
        ..disc(15.0, baseline)
    };
    let dots = [
        outer(100.0),
        white_core(&outer(100.0)),
        outer(80.0),
        white_core(&outer(80.0)),
    ];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

#[test]
fn a_stroked_and_filled_frame_holding_a_white_shape_is_still_a_box() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let outer = |baseline| Dot {
        x1: 20.0,
        y1: baseline + 8.0,
        stroked: true,
        ..disc(15.0, baseline)
    };
    let dots = [
        outer(100.0),
        white_core(&outer(100.0)),
        outer(80.0),
        white_core(&outer(80.0)),
    ];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

fn pic(x: f64, baseline: f64) -> Pic {
    Pic {
        id: PicId::Inline(1),
        x0: x,
        y0: baseline + 0.5,
        x1: x + 8.0,
        y1: baseline + 8.5,
        ink: Ink::UNKNOWN,
    }
}

fn picture(id: u64, x: f64, baseline: f64, side: f64) -> Pic {
    Pic {
        id: PicId::Inline(id),
        x0: x,
        y0: baseline + 0.5,
        x1: x + side,
        y1: baseline + 0.5 + side,
        ink: Ink::UNKNOWN,
    }
}

fn picture_page() -> Vec<TextChar> {
    page(&[
        (30.0, 100.0, "One"),
        (30.0, 80.0, "Two"),
        (30.0, 60.0, "Three"),
    ])
}

#[test]
fn images_of_one_size_in_one_column_become_bullets_in_front_of_their_lines() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(18.0, 80.0), pic(18.0, 60.0)];
    let out = insert(chars, &marks, &[], &pics, &[]);
    assert_eq!(
        lines_of(out),
        vec!["\u{2022} One", "\u{2022} Two", "\u{2022} Three"]
    );
}

#[test]
fn different_images_of_one_size_do_not_vouch_for_each_other() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [
        picture(1, 18.0, 100.0, 8.0),
        picture(2, 18.0, 80.0, 8.0),
        picture(3, 18.0, 60.0, 8.0),
    ];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn two_emoji_starting_lines_of_one_paragraph_are_no_bullets() {
    let chars = page(&[
        (30.0, 100.0, "We had a great quarter"),
        (18.0, 88.0, "and the team grew"),
        (30.0, 76.0, "Revenue doubled while"),
        (18.0, 64.0, "costs stayed flat"),
    ]);
    let marks = inks(&chars);
    let pics = [picture(1, 18.0, 100.0, 8.0), picture(2, 18.0, 76.0, 8.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

fn emoji_page() -> Vec<TextChar> {
    page(&[
        (30.0, 100.0, "We had a great quarter and the"),
        (18.0, 88.0, "team grew by four people"),
        (30.0, 76.0, "Revenue doubled while costs are"),
        (18.0, 64.0, "flat and customers stayed"),
    ])
}

#[test]
fn one_emoji_starting_lines_one_and_three_of_a_paragraph_is_no_bullet() {
    let chars = emoji_page();
    let marks = inks(&chars);
    let pics = [picture(1, 18.0, 100.0, 8.0), picture(1, 18.0, 76.0, 8.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn a_wrapped_image_bullet_list_with_hanging_lines_stays_a_list() {
    let chars = page(&[
        (30.0, 100.0, "We had a great quarter and the"),
        (30.0, 88.0, "team grew by four people"),
        (30.0, 76.0, "Revenue doubled while costs are"),
        (30.0, 64.0, "flat and customers stayed"),
    ]);
    let marks = inks(&chars);
    let pics = [picture(1, 18.0, 100.0, 8.0), picture(1, 18.0, 76.0, 8.0)];
    let out = insert(chars, &marks, &[], &pics, &[]);
    assert_eq!(
        lines_of(out),
        vec![
            "\u{2022} We had a great quarter and the",
            "team grew by four people",
            "\u{2022} Revenue doubled while costs are",
            "flat and customers stayed",
        ]
    );
}

#[test]
fn a_wrapped_dot_list_with_hanging_lines_stays_a_list() {
    let chars = page(&[
        (30.0, 100.0, "We had a great quarter and the"),
        (30.0, 88.0, "team grew by four people"),
        (30.0, 76.0, "Revenue doubled while costs are"),
        (30.0, 64.0, "flat and customers stayed"),
    ]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 76.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(
        lines_of(out),
        vec![
            "\u{2022} We had a great quarter and the",
            "team grew by four people",
            "\u{2022} Revenue doubled while costs are",
            "flat and customers stayed",
        ]
    );
}

#[test]
fn dots_in_front_of_lines_one_and_three_of_a_paragraph_are_no_bullets() {
    let chars = emoji_page();
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 76.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots, &[], &[]), chars);
}

#[test]
fn a_short_last_item_above_a_flush_paragraph_stays_a_bullet() {
    let chars = page(&[
        (30.0, 100.0, "One"),
        (30.0, 88.0, "Two"),
        (
            18.0,
            76.0,
            "A closing paragraph that runs along the whole width",
        ),
    ]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 88.0)];
    let out = insert(chars, &marks, &dots, &[], &[]);
    assert_eq!(
        lines_of(out),
        vec![
            "\u{2022} One",
            "\u{2022} Two",
            "A closing paragraph that runs along the whole width",
        ]
    );
}

#[test]
fn a_one_line_item_followed_by_another_item_stays_a_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 88.0, "Two")]);
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(18.0, 88.0)];
    let out = insert(chars, &marks, &[], &pics, &[]);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

const WRAPPED: [(&str, &str); 4] = [
    (
        "Install the package from the registry and pin the",
        "version you tested against.",
    ),
    (
        "Open the settings page and turn on the sync option for",
        "every device you own.",
    ),
    (
        "Restart the service so that it reads the new settings",
        "from disk again.",
    ),
    (
        "Check the log for errors and report anything that looks",
        "wrong to the team.",
    ),
];

fn wrapped_items(wraps: [bool; 4], second_x: f64) -> (Vec<TextChar>, Vec<f64>) {
    let mut rows = Vec::new();
    let mut ys = Vec::new();
    let mut y = 700.0;
    for ((first, second), wrap) in WRAPPED.iter().zip(wraps) {
        ys.push(y);
        rows.push((30.0, y, *first));
        if wrap {
            y -= 12.0;
            rows.push((second_x, y, *second));
        }
        y -= 16.0;
    }
    (page(&rows), ys)
}

fn bullets_in(chars: Vec<TextChar>) -> usize {
    lines_of(chars)
        .iter()
        .filter(|line| line.starts_with('\u{2022}'))
        .count()
}

fn dot_bullets(wraps: [bool; 4], second_x: f64) -> usize {
    let (chars, ys) = wrapped_items(wraps, second_x);
    let marks = inks(&chars);
    let dots: Vec<Dot> = ys.iter().map(|y| disc(15.0, *y)).collect();
    bullets_in(insert(chars, &marks, &dots, &[], &[]))
}

fn picture_bullets(wraps: [bool; 4], second_x: f64) -> usize {
    let (chars, ys) = wrapped_items(wraps, second_x);
    let marks = inks(&chars);
    let pics: Vec<Pic> = ys.iter().map(|y| picture(1, 15.0, *y, 4.0)).collect();
    bullets_in(insert(chars, &marks, &[], &pics, &[]))
}

#[test]
fn dots_whose_wrapped_lines_come_back_to_the_marker_stay_bullets() {
    assert_eq!(dot_bullets([true; 4], 15.0), 4);
}

#[test]
fn dots_whose_wrapped_lines_hang_under_the_text_stay_bullets() {
    assert_eq!(dot_bullets([true; 4], 30.0), 4);
}

#[test]
fn images_whose_wrapped_lines_come_back_to_the_marker_stay_bullets() {
    assert_eq!(picture_bullets([true; 4], 15.0), 4);
}

#[test]
fn dots_where_only_some_items_wrap_flush_stay_bullets() {
    assert_eq!(dot_bullets([true, false, true, false], 15.0), 4);
}

#[test]
fn images_where_only_some_items_wrap_flush_stay_bullets() {
    assert_eq!(picture_bullets([true, false, true, false], 15.0), 4);
}

#[test]
fn a_dot_below_a_short_flush_line_stays_a_bullet() {
    let chars = page(&[
        (30.0, 100.0, "One"),
        (30.0, 88.0, "Two"),
        (30.0, 76.0, "Three is the longest line of the whole list"),
        (15.0, 64.0, "and runs on to the end of it"),
        (30.0, 52.0, "Four"),
    ]);
    let marks = inks(&chars);
    let dots = [
        disc(15.0, 100.0),
        disc(15.0, 88.0),
        disc(15.0, 76.0),
        disc(15.0, 52.0),
    ];
    assert_eq!(bullets_in(insert(chars, &marks, &dots, &[], &[])), 4);
}

#[test]
fn a_column_of_one_image_growing_each_row_is_no_list() {
    let chars = page(&[
        (40.0, 100.0, "One"),
        (40.0, 82.0, "Two"),
        (40.0, 64.0, "Three"),
        (40.0, 46.0, "Four"),
    ]);
    let marks = inks(&chars);
    let mut side = 6.0;
    let mut pics = Vec::new();
    for baseline in [100.0, 82.0, 64.0, 46.0] {
        pics.push(picture(1, 30.0 - side, baseline, side));
        side *= 1.12;
    }
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn slide_icons_that_are_all_different_images_are_no_list() {
    let chars = page(&[
        (30.0, 100.0, "Fast setup"),
        (30.0, 40.0, "Works offline"),
        (30.0, -20.0, "Shares with your team"),
        (30.0, -80.0, "Keeps every version"),
    ]);
    let marks = inks(&chars);
    let pics: Vec<Pic> = [100.0, 40.0, -20.0, -80.0]
        .iter()
        .enumerate()
        .map(|(at, baseline)| picture(at as u64, 16.0, *baseline, 8.0))
        .collect();
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn sizes_equal_up_to_float_rounding_make_one_look() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [
        picture(1, 18.0, 100.0, 8.0),
        picture(1, 18.0, 80.0, 8.0 + 1e-9),
        picture(1, 18.0, 60.0, 8.0 - 1e-9),
    ];
    let out = insert(chars, &marks, &[], &pics, &[]);
    assert_eq!(lines_of(out)[2], "\u{2022} Three");
}

#[test]
fn an_image_higher_than_the_distance_to_the_next_baseline_is_no_bullet() {
    let chars = page(&[
        (30.0, 100.0, "One"),
        (30.0, 90.0, "Two"),
        (30.0, 80.0, "Three"),
    ]);
    let marks = inks(&chars);
    let tall: Vec<Pic> = [100.0, 90.0, 80.0]
        .iter()
        .map(|baseline| picture(1, 16.0, *baseline, 12.0))
        .collect();
    assert_eq!(insert(chars.clone(), &marks, &[], &tall, &[]), chars);
    let fits: Vec<Pic> = [100.0, 90.0, 80.0]
        .iter()
        .map(|baseline| picture(1, 18.0, *baseline, 8.0))
        .collect();
    assert_eq!(
        lines_of(insert(chars, &marks, &[], &fits, &[]))[0],
        "\u{2022} One"
    );
}

#[test]
fn a_lone_image_before_a_line_is_no_bullet() {
    let chars = picture_page();
    let marks = inks(&chars);
    assert_eq!(
        insert(chars.clone(), &marks, &[], &[pic(18.0, 100.0)], &[]),
        chars
    );
}

#[test]
fn images_of_different_sizes_do_not_vouch_for_each_other() {
    let chars = picture_page();
    let marks = inks(&chars);
    let mut small = pic(18.0, 80.0);
    small.x1 = small.x0 + 4.0;
    small.y1 = small.y0 + 4.0;
    let pics = [pic(18.0, 100.0), small];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn images_in_different_columns_do_not_vouch_for_each_other() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(2.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn an_image_taller_than_the_text_is_no_bullet() {
    let chars = picture_page();
    let marks = inks(&chars);
    let big = |baseline: f64| {
        let mut big = pic(10.0, baseline);
        big.x1 = big.x0 + 16.0;
        big.y1 = big.y0 + 16.0;
        big
    };
    let pics = [big(100.0), big(80.0), big(60.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn a_speck_of_an_image_is_no_bullet() {
    let chars = picture_page();
    let marks = inks(&chars);
    let speck = |baseline: f64| {
        let mut speck = pic(24.0, baseline);
        speck.x1 = speck.x0 + 1.0;
        speck.y1 = speck.y0 + 1.0;
        speck
    };
    let pics = [speck(100.0), speck(80.0), speck(60.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn an_image_off_the_height_of_the_letters_is_no_bullet() {
    let chars = picture_page();
    let marks = inks(&chars);
    let low = |baseline: f64| {
        let mut low = pic(18.0, baseline);
        low.y0 = baseline - 12.0;
        low.y1 = baseline - 4.0;
        low
    };
    let pics = [low(100.0), low(80.0), low(60.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn an_image_before_text_larger_than_the_body_leads_a_heading_and_is_no_bullet() {
    let mut chars = page(&[(30.0, 100.0, "Title")]);
    chars.iter_mut().for_each(|char| char.size = 18.0);
    chars.extend(page(&[
        (30.0, 60.0, "Body one is here"),
        (30.0, 48.0, "Body two is here"),
        (30.0, 36.0, "Body three is here"),
    ]));
    let marks = inks(&chars);
    let out = insert(
        chars.clone(),
        &marks,
        &[],
        &[pic(14.0, 100.0), pic(14.0, 100.0)],
        &[],
    );
    assert_eq!(out, chars);
}

#[test]
fn a_ruled_cell_wall_between_the_image_and_the_text_keeps_the_image_a_cell_picture() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(18.0, 80.0), pic(18.0, 60.0)];
    let wall = Ruling {
        orientation: Orientation::Vertical,
        at: 28.0,
        from: 40.0,
        to: 120.0,
    };
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[wall]), chars);
    let far = Ruling { at: 10.0, ..wall };
    let out = insert(chars, &marks, &[], &pics, &[far]);
    assert_eq!(lines_of(out)[0], "\u{2022} One");
}

#[test]
fn a_stencil_image_must_be_the_color_of_the_text() {
    let chars = picture_page();
    let marks = inks(&chars);
    let red = Ink::from_operator(b"rg", &[], &[1.0, 0.0, 0.0]).unwrap();
    let stencil = |baseline: f64, ink: Ink| Pic {
        ink,
        ..pic(18.0, baseline)
    };
    let wrong = [stencil(100.0, red), stencil(80.0, red), stencil(60.0, red)];
    assert_eq!(insert(chars.clone(), &marks, &[], &wrong, &[]), chars);
    let right = [
        stencil(100.0, Ink::BLACK),
        stencil(80.0, Ink::BLACK),
        stencil(60.0, Ink::BLACK),
    ];
    assert_eq!(
        lines_of(insert(chars, &marks, &[], &right, &[]))[0],
        "\u{2022} One"
    );
}

#[test]
fn an_image_in_front_of_a_list_marker_adds_no_bullet() {
    let chars = page(&[(30.0, 100.0, "- One"), (30.0, 80.0, "- Two")]);
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(18.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &[], &pics, &[]), chars);
}

#[test]
fn a_vector_bullet_and_an_image_over_one_glyph_make_one_bullet() {
    let chars = picture_page();
    let marks = inks(&chars);
    let pics = [pic(18.0, 100.0), pic(18.0, 80.0), pic(18.0, 60.0)];
    let dots = [disc(18.0, 100.0), disc(18.0, 80.0)];
    let out = insert(chars.clone(), &marks, &dots, &pics[..2], &[]);
    assert_eq!(out.len(), chars.len() + 2);
}

fn picture_work(rows: usize, rulings: usize) -> u64 {
    let chars = page(
        &(0..rows)
            .map(|row| (30.0, 12.0 * (rows - row) as f64 + 20.0, "item"))
            .collect::<Vec<_>>(),
    );
    let marks = inks(&chars);
    let pics: Vec<Pic> = (0..rows)
        .map(|row| pic(18.0, 12.0 * (rows - row) as f64 + 20.0))
        .collect();
    let walls: Vec<Ruling> = (0..rulings)
        .map(|at| Ruling {
            orientation: Orientation::Vertical,
            at: 10.0 + (at % 3) as f64,
            from: 0.0,
            to: 1.0,
        })
        .collect();
    work::measure(|| insert(chars, &marks, &[], &pics, &walls)).1
}

#[test]
fn the_work_grows_with_the_number_of_images_and_not_faster() {
    let small = picture_work(500, 0);
    let large = picture_work(2_000, 0);
    assert!(large <= 5 * small, "{small} then {large}");
}

#[test]
fn many_rulings_beside_many_images_cost_in_step_with_their_number() {
    let small = picture_work(500, 500);
    let large = picture_work(2_000, 2_000);
    assert!(large <= 5 * small, "{small} then {large}");
}

fn markdown_of(file: Vec<u8>) -> String {
    crate::Document::from_bytes(file)
        .unwrap()
        .markdown(..)
        .unwrap()
}

fn items_of(markdown: &str) -> Vec<&str> {
    markdown
        .lines()
        .filter(|line| line.contains("item number"))
        .collect()
}

#[test]
fn a_list_bulleted_with_image_xobjects_reads_as_a_list() {
    let markdown = markdown_of(crate::hostile::image_bullet_list(6));
    let items = items_of(&markdown);
    assert_eq!(items.len(), 6, "{markdown}");
    assert!(
        items.iter().all(|line| line.starts_with("- ")),
        "{markdown}"
    );
}

#[test]
fn a_list_bulleted_with_inline_images_reads_as_a_list() {
    let markdown = markdown_of(crate::hostile::inline_image_bullet_list(6));
    let items = items_of(&markdown);
    assert_eq!(items.len(), 6, "{markdown}");
    assert!(
        items.iter().all(|line| line.starts_with("- ")),
        "{markdown}"
    );
}

#[test]
fn one_icon_before_one_heading_is_no_list() {
    let content = "q 14 0 0 14 60 700 cm /Im1 Do Q\nBT /F1 18 Tf 1 0 0 1 80 700 Tm (Chapter heading) Tj ET\n\
                   BT /F1 10 Tf 1 0 0 1 72 660 Tm (A paragraph of plain body text follows the heading.) Tj ET\n";
    let markdown = markdown_of(crate::hostile::page_with_image(content, 792));
    assert!(markdown.contains("Chapter heading"), "{markdown}");
    assert!(
        !markdown.lines().any(|line| line.starts_with("- ")),
        "{markdown}"
    );
}

#[test]
fn one_icon_before_one_plain_line_is_no_list() {
    let content = "q 8 0 0 8 60 701 cm /Im1 Do Q\nBT /F1 10 Tf 1 0 0 1 72 700 Tm (item number 0) Tj ET\n\
                   BT /F1 10 Tf 1 0 0 1 72 680 Tm (item number 1) Tj ET\n";
    let markdown = markdown_of(crate::hostile::page_with_image(content, 792));
    assert!(
        !markdown.lines().any(|line| line.starts_with("- ")),
        "{markdown}"
    );
}

#[test]
fn icons_in_the_cells_of_a_ruled_table_are_no_bullets() {
    let mut content = String::from(
        "0.5 w\n50 600 m 300 600 l S\n50 600 m 50 700 l S\n100 600 m 100 700 l S\n300 600 m 300 700 l S\n",
    );
    for row in 0..4 {
        let y = 676 - 24 * row;
        content.push_str(&format!(
            "50 {} m 300 {} l S\nq 8 0 0 8 60 {} cm /Im1 Do Q\nBT /F1 10 Tf 1 0 0 1 104 {y} Tm (item number {row}) Tj ET\n",
            y - 6,
            y - 6,
            y
        ));
    }
    let markdown = markdown_of(crate::hostile::page_with_image(&content, 792));
    assert_eq!(items_of(&markdown).len(), 4, "{markdown}");
    assert!(markdown.contains("| item number 0 |"), "{markdown}");
    assert!(
        items_of(&markdown)
            .iter()
            .all(|line| !line.starts_with("- ")),
        "{markdown}"
    );
}
