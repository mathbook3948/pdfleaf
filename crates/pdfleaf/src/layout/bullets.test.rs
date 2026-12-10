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
        cell: None,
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
    let out = insert(chars, &marks, &dots);
    assert_eq!(lines_of(out), vec!["\u{2022} One", "\u{2022} Two"]);
}

#[test]
fn a_bullet_goes_just_before_the_glyph_it_leads_in_the_content_stream() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots);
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
    let out = insert(chars.clone(), &marks, &[disc(15.0, 100.0)]);
    assert_eq!(out, chars);
}

#[test]
fn dots_in_different_columns_do_not_vouch_for_each_other() {
    let chars = page(&[(30.0, 100.0, "One"), (90.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(75.0, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    let rings = insert(chars.clone(), &marks, &[ring(100.0), ring(80.0)]);
    assert_eq!(lines_of(rings), vec!["\u{25E6} One", "\u{25E6} Two"]);
    let squares = insert(chars, &marks, &[square(100.0), square(80.0)]);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
}

#[test]
fn a_dot_whose_glyph_has_no_known_color_is_no_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let dots = [disc(15.0, 100.0), disc(15.0, 80.0)];
    assert_eq!(insert(chars.clone(), &[], &dots), chars);
}

#[test]
fn a_dot_after_text_on_its_line_is_part_of_the_line() {
    let mut chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    chars.extend(word("A", 10.0, 100.0));
    chars.extend(word("B", 10.0, 80.0));
    let marks = inks(&chars);
    let dots = [disc(15.5, 100.0), disc(15.5, 80.0)];
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
}

#[test]
fn text_set_apart_on_the_left_does_not_stop_a_dot_from_leading_its_line() {
    let mut chars = page(&[(130.0, 100.0, "One"), (130.0, 80.0, "Two")]);
    chars.extend(page(&[(10.0, 100.0, "Left"), (10.0, 80.0, "Text")]));
    let marks = inks(&chars);
    let dots = [disc(115.0, 100.0), disc(115.0, 80.0)];
    let out = insert(chars, &marks, &dots);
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
    assert_eq!(insert(near.clone(), &marks, &dots), near);
    let far = page(&[(85.0, 100.0, "One"), (85.0, 80.0, "Two")]);
    assert_eq!(insert(far.clone(), &inks(&far), &dots), far);
    let hanging = page(&[(50.0, 100.0, "One"), (50.0, 80.0, "Two")]);
    let out = insert(hanging.clone(), &inks(&hanging), &dots);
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
        assert_eq!(insert(chars.clone(), &marks, &dots), chars, "{side}");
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
        assert_eq!(insert(chars.clone(), &marks, &dots), chars, "{lift}");
    }
}

#[test]
fn two_dots_over_one_glyph_make_one_bullet() {
    let chars = page(&[(30.0, 100.0, "One"), (30.0, 80.0, "Two")]);
    let marks = inks(&chars);
    let dots = [disc(15.0, 100.0), disc(15.2, 100.0), disc(15.0, 80.0)];
    let out = insert(chars, &marks, &dots);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
}

#[test]
fn a_page_without_dots_is_returned_as_it_is() {
    let chars = page(&[(30.0, 100.0, "One")]);
    assert_eq!(insert(chars.clone(), &inks(&chars), &[]), chars);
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
    work::measure(|| insert(chars, &marks, &dots)).1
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
        work::measure(|| insert(chars, &marks, &dots)).1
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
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
    let out = insert(chars, &marks, &dots);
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
        assert_eq!(insert(chars.clone(), &marks, &dots), chars, "{marker:?}");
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
    let out = insert(chars, &marks, &dots);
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
    assert_eq!(insert(chars.clone(), &marks, &dots), chars);
}
