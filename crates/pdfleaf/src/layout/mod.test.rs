use super::*;
use crate::text::Drawing;
use std::sync::Arc;

fn glyph(text: &str, x: f64, y: f64, direction: Direction) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: y,
        x1: x + 10.0,
        y1: y + 10.0,
        origin_x: x,
        origin_y: y,
        size: 10.0,
        direction,
        vertical: false,
        mirrored: false,
        font: Arc::new(crate::text::FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn lay_out(mut chars: Vec<TextChar>, rulings: &[Ruling]) -> Vec<Block> {
    super::lay_out(
        &mut chars,
        rulings,
        &Default::default(),
        &Default::default(),
        &[],
        &mut Default::default(),
    )
}

fn texts(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .flat_map(|block| block.lines().into_iter().map(|line| line.text.clone()))
        .collect()
}

#[test]
fn glyphs_that_run_one_way_are_laid_out_in_their_own_frame() {
    let chars = vec![
        glyph("a", 0.0, 100.0, Direction::Rightward),
        glyph("b", 10.0, 100.0, Direction::Rightward),
        glyph("x", 300.0, 0.0, Direction::Upward),
        glyph("y", 300.0, 10.0, Direction::Upward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["ab", "xy"]);
}

#[test]
fn the_largest_group_of_glyphs_comes_first() {
    let chars = vec![
        glyph("x", 300.0, 0.0, Direction::Upward),
        glyph("a", 0.0, 100.0, Direction::Rightward),
        glyph("b", 10.0, 100.0, Direction::Rightward),
        glyph("c", 20.0, 100.0, Direction::Rightward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["abc", "x"]);
}

#[test]
fn text_turned_a_half_turn_reads_in_its_own_direction() {
    let chars = vec![
        glyph("a", 100.0, 100.0, Direction::Leftward),
        glyph("b", 90.0, 100.0, Direction::Leftward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["ab"]);
}

#[test]
fn a_page_with_no_glyphs_lays_out_to_nothing() {
    assert!(lay_out(Vec::new(), &[]).is_empty());
}

#[test]
fn the_median_of_no_values_is_zero() {
    assert_eq!(median(std::iter::empty()), 0.0);
    assert_eq!(median([3.0, 1.0, 2.0].into_iter()), 2.0);
    assert_eq!(median([f64::NAN, 5.0].into_iter()), 5.0);
}

fn rule_lines(xs: &[f64], ys: &[f64]) -> Vec<Ruling> {
    use crate::text::Orientation;
    let mut rulings = Vec::new();
    for y in ys {
        rulings.push(Ruling {
            orientation: Orientation::Horizontal,
            at: *y,
            from: xs[0],
            to: xs[xs.len() - 1],
            width: 0.0,
        });
    }
    for x in xs {
        rulings.push(Ruling {
            orientation: Orientation::Vertical,
            at: *x,
            from: ys[0],
            to: ys[ys.len() - 1],
            width: 0.0,
        });
    }
    rulings
}

#[test]
fn a_table_is_ordered_as_one_unit_between_the_text_around_it() {
    let rulings = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let chars = vec![
        glyph("e", 0.0, 400.0, Direction::Rightward),
        glyph("a", 10.0, 160.0, Direction::Rightward),
        glyph("b", 110.0, 160.0, Direction::Rightward),
        glyph("c", 10.0, 110.0, Direction::Rightward),
        glyph("d", 110.0, 110.0, Direction::Rightward),
        glyph("f", 0.0, 20.0, Direction::Rightward),
    ];
    let blocks = lay_out(chars, &rulings);
    assert_eq!(blocks.len(), 3);
    assert!(matches!(blocks[0], Block::Text(_)));
    assert!(matches!(blocks[1], Block::Table(_)));
    assert!(matches!(blocks[2], Block::Text(_)));
    assert_eq!(texts(&blocks), vec!["e", "a", "b", "c", "d", "f"]);
}

#[test]
fn rotated_text_is_never_put_in_a_table() {
    let rulings = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let chars = vec![
        glyph("a", 10.0, 160.0, Direction::Upward),
        glyph("b", 110.0, 160.0, Direction::Upward),
    ];
    let blocks = lay_out(chars, &rulings);
    assert!(blocks.iter().all(|block| matches!(block, Block::Text(_))));
}

fn column_glyph(text: &str, x: f64, top: f64) -> TextChar {
    TextChar {
        x0: x - 5.0,
        x1: x + 5.0,
        y0: top - 10.0,
        y1: top,
        origin_x: x,
        origin_y: top,
        direction: Direction::Downward,
        vertical: true,
        ..glyph(text, 0.0, 0.0, Direction::Downward)
    }
}

#[test]
fn vertical_columns_read_top_to_bottom_and_right_to_left() {
    let mut chars = Vec::new();
    for (index, text) in ["春", "の", "海"].into_iter().enumerate() {
        chars.push(column_glyph(text, 100.0, 200.0 - 10.0 * index as f64));
    }
    for (index, text) in ["古", "池", "や"].into_iter().enumerate() {
        chars.push(column_glyph(text, 130.0, 200.0 - 10.0 * index as f64));
    }

    assert_eq!(texts(&lay_out(chars, &[])), vec!["古池や", "春の海"]);
}

#[test]
fn vertical_columns_stay_apart_from_rotated_text_that_runs_the_same_way() {
    let chars = vec![
        column_glyph("縦", 100.0, 200.0),
        column_glyph("書", 100.0, 190.0),
        glyph("a", 10.0, 200.0, Direction::Downward),
        glyph("b", 10.0, 190.0, Direction::Downward),
    ];

    let found = texts(&lay_out(chars, &[]));
    assert_eq!(found.len(), 2);
    assert!(found.contains(&"縦書".to_string()) && found.contains(&"ab".to_string()));
}

#[test]
fn a_vertical_column_leaves_horizontal_text_intact() {
    let mut chars = vec![
        glyph("a", 0.0, 20.0, Direction::Rightward),
        glyph("b", 10.0, 20.0, Direction::Rightward),
    ];
    chars.push(column_glyph("縦", 200.0, 200.0));
    chars.push(column_glyph("書", 200.0, 190.0));
    chars.push(column_glyph("き", 200.0, 180.0));

    assert_eq!(texts(&lay_out(chars, &[])), vec!["縦書き", "ab"]);
}

#[test]
fn a_line_shown_in_two_fonts_one_after_the_other_reads_as_one_line() {
    let mut chars: Vec<TextChar> = [("a", 0.0), ("b", 10.0), ("e", 40.0), ("f", 50.0)]
        .into_iter()
        .map(|(text, x)| glyph(text, x, 100.0, Direction::Rightward))
        .collect();
    chars.extend(
        [("c", 20.0), ("d", 30.0)].map(|(text, x)| glyph(text, x, 101.0, Direction::Rightward)),
    );
    chars.extend(
        [("g", 0.0), ("h", 10.0)].map(|(text, x)| glyph(text, x, 80.0, Direction::Rightward)),
    );

    assert_eq!(texts(&lay_out(chars, &[])), vec!["abcdef", "gh"]);
}

#[test]
fn a_glyph_drawn_twice_between_the_pieces_of_a_line_is_kept_once() {
    let mut chars: Vec<TextChar> = [("a", 0.0), ("b", 10.0), ("e", 40.0), ("f", 50.0)]
        .into_iter()
        .map(|(text, x)| glyph(text, x, 100.0, Direction::Rightward))
        .collect();
    chars.extend(
        [("c", 20.0), ("d", 30.0)].map(|(text, x)| glyph(text, x, 101.0, Direction::Rightward)),
    );
    chars.insert(
        2,
        TextChar {
            run: 9,
            ..glyph("b", 10.0, 100.0, Direction::Rightward)
        },
    );
    chars.push(TextChar {
        run: 9,
        ..glyph("e", 40.0, 100.0, Direction::Rightward)
    });

    assert_eq!(texts(&lay_out(chars, &[])), vec!["abcdef"]);
}

#[test]
fn the_median_agrees_with_sorting_for_equal_few_and_many_values() {
    assert_eq!(median([4.0, 4.0, 4.0].into_iter()), 4.0);
    assert_eq!(median([-0.0, 0.0].into_iter()).to_bits(), 0.0_f64.to_bits());
    let many: Vec<f64> = (0..101).map(|at| f64::from((at * 37) % 101)).collect();
    assert_eq!(median(many.iter().copied()), 50.0);
    let same = vec![2.5; 100];
    assert_eq!(median(same.into_iter()), 2.5);
    let almost: Vec<f64> = std::iter::repeat_n(1.0, 40)
        .chain(std::iter::once(9.0))
        .collect();
    assert_eq!(median(almost.into_iter()), 1.0);
}

fn shaded(mut chars: Vec<TextChar>, rulings: &[Ruling], grids: Vec<Ruling>) -> Vec<Block> {
    let shading = Shading {
        grids,
        ..Default::default()
    };
    super::lay_out(
        &mut chars,
        rulings,
        &shading,
        &Default::default(),
        &[],
        &mut Default::default(),
    )
}

fn four_cells() -> Vec<TextChar> {
    vec![
        glyph("a", 10.0, 160.0, Direction::Rightward),
        glyph("b", 110.0, 160.0, Direction::Rightward),
        glyph("c", 10.0, 110.0, Direction::Rightward),
        glyph("d", 110.0, 110.0, Direction::Rightward),
    ]
}

#[test]
fn the_edges_of_shaded_cells_make_a_table_where_no_ruling_does() {
    let grids = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let blocks = shaded(four_cells(), &[], grids);
    assert!(matches!(blocks[..], [Block::Table(_)]));
    assert!(
        lay_out(four_cells(), &[])
            .iter()
            .all(|block| matches!(block, Block::Text(_)))
    );
}

#[test]
fn shaded_cells_never_replace_a_table_the_rulings_found() {
    let rulings = rule_lines(&[0.0, 100.0, 200.0], &[100.0, 150.0, 200.0]);
    let grids = rule_lines(&[0.0, 50.0, 100.0, 200.0], &[100.0, 125.0, 150.0, 200.0]);
    assert_eq!(
        shaded(four_cells(), &rulings, grids),
        lay_out(four_cells(), &rulings)
    );
}

fn mirrored_glyph(text: &str, x: f64, y: f64, direction: Direction) -> TextChar {
    TextChar {
        mirrored: true,
        origin_y: y + 8.0,
        ..glyph(text, x, y, direction)
    }
}

fn box_of(chars: &[TextChar]) -> [f64; 4] {
    let edge = |pick: fn(&TextChar) -> f64, fold: fn(f64, f64) -> f64| {
        chars.iter().map(pick).reduce(fold).unwrap()
    };
    [
        edge(|c| c.x0, f64::min),
        edge(|c| c.y0, f64::min),
        edge(|c| c.x1, f64::max),
        edge(|c| c.y1, f64::max),
    ]
}

#[test]
fn mirrored_lines_read_top_to_bottom_and_each_left_to_right() {
    let chars = vec![
        mirrored_glyph("a", 110.0, 200.0, Direction::Leftward),
        mirrored_glyph("b", 100.0, 200.0, Direction::Leftward),
        mirrored_glyph("c", 110.0, 180.0, Direction::Leftward),
        mirrored_glyph("d", 100.0, 180.0, Direction::Leftward),
    ];

    assert_eq!(texts(&lay_out(chars, &[])), vec!["ab", "cd"]);
}

#[test]
fn a_mirrored_group_is_apart_from_the_plain_one() {
    let chars = vec![
        glyph("a", 0.0, 100.0, Direction::Rightward),
        glyph("b", 10.0, 100.0, Direction::Rightward),
        mirrored_glyph("x", 300.0, 100.0, Direction::Rightward),
        mirrored_glyph("y", 310.0, 100.0, Direction::Rightward),
        mirrored_glyph("z", 320.0, 100.0, Direction::Rightward),
    ];
    let blocks = lay_out(chars, &[]);

    assert_eq!(texts(&blocks), vec!["ab", "xyz"]);
}

#[test]
fn a_mirrored_horizontal_group_is_cut_with_the_plain_blocks_by_its_page_box() {
    let line = |text: &str, y: f64, mirrored: bool| -> Vec<TextChar> {
        text.chars()
            .enumerate()
            .map(|(at, c)| {
                let (x, direction) = match mirrored {
                    true => (60.0 - 10.0 * at as f64, Direction::Leftward),
                    false => (10.0 * at as f64, Direction::Rightward),
                };
                let base = glyph(&c.to_string(), x, y, direction);
                match mirrored {
                    true => TextChar {
                        mirrored: true,
                        origin_y: y + 8.0,
                        ..base
                    },
                    false => base,
                }
            })
            .collect()
    };
    let mut chars = line("plain top", 300.0, false);
    chars.extend(line("flip mid", 200.0, true));
    chars.extend(line("plain low long", 100.0, false));
    let blocks = lay_out(chars, &[]);

    assert_eq!(
        texts(&blocks),
        vec!["plain top", "flip mid", "plain low long"]
    );
}

#[test]
fn the_page_box_of_a_mirrored_block_is_the_box_of_its_glyphs() {
    for direction in [
        Direction::Rightward,
        Direction::Leftward,
        Direction::Upward,
        Direction::Downward,
    ] {
        let chars: Vec<TextChar> = [(0.0, 50.0), (10.0, 50.0), (0.0, 30.0), (10.0, 30.0)]
            .into_iter()
            .map(|(x, y)| mirrored_glyph("a", 100.0 + x, 200.0 + y, direction))
            .collect();
        let [x0, y0, x1, y1] = box_of(&chars);
        let blocks = lay_out(chars, &[]);
        let rects: Vec<Rect> = blocks
            .iter()
            .filter_map(|block| block.as_text().map(TextBlock::page_rect))
            .collect();
        let page = rects.iter().fold(rects[0], |all, rect| all.union(*rect));

        assert_eq!(
            [page.x0, page.y0, page.x1, page.y1],
            [x0, y0, x1, y1],
            "{direction:?}"
        );
    }
}

fn picture(kind: crate::text::DrawingKind, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> Drawing {
    Drawing {
        x0,
        y0,
        x1,
        y1,
        kind,
        slants: 0,
        ink: crate::text::ink::Ink::BLACK,
        filled: true,
    }
}

fn read_with_pictures(chars: Vec<TextChar>, pictures: &[Drawing]) -> Vec<String> {
    let mut chars = chars;
    let page = Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 600.0,
        y1: 800.0,
    };
    let drawn = Drawn {
        drawings: pictures,
        page,
    };
    let blocks = super::lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &drawn,
        &[],
        &mut Default::default(),
    );
    texts(&blocks)
}

fn row(word: &str, x: f64, y: f64) -> Vec<TextChar> {
    word.chars()
        .enumerate()
        .map(|(at, char)| {
            glyph(
                &char.to_string(),
                x + 10.0 * at as f64,
                y,
                Direction::Rightward,
            )
        })
        .collect()
}

fn two_columns_and_a_caption() -> Vec<TextChar> {
    let mut chars = row("Caption", 340.0, 600.0);
    chars.extend(row("Left", 50.0, 300.0));
    chars.extend(row("Right", 290.0, 300.0));
    chars.extend(row("Bottom", 290.0, 100.0));
    chars.extend(row("Under", 50.0, 100.0));
    chars
}

#[test]
fn a_picture_across_the_gutter_keeps_the_caption_before_the_columns() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let read = read_with_pictures(two_columns_and_a_caption(), &[image]);
    assert_eq!(read, ["Caption", "Left", "Under", "Right", "Bottom"]);
}

#[test]
fn a_picture_inside_one_column_leaves_the_order() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 250.0, 700.0));
    let read = read_with_pictures(two_columns_and_a_caption(), &[image]);
    assert_eq!(read, ["Left", "Under", "Caption", "Right", "Bottom"]);
}

#[test]
fn a_picture_behind_a_line_leaves_the_order() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 295.0, 330.0, 700.0));
    let read = read_with_pictures(two_columns_and_a_caption(), &[image]);
    assert_eq!(read, ["Left", "Under", "Caption", "Right", "Bottom"]);
}

#[test]
fn a_backdrop_picture_leaves_the_order() {
    let image = picture(crate::text::DrawingKind::Image, (0.0, 0.0, 600.0, 800.0));
    let read = read_with_pictures(two_columns_and_a_caption(), &[image]);
    assert_eq!(read, ["Left", "Under", "Caption", "Right", "Bottom"]);
}

fn caption_flags(chars: Vec<TextChar>, pictures: &[Drawing]) -> Vec<(String, bool)> {
    let mut chars = chars;
    let drawn = Drawn {
        drawings: pictures,
        page: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 600.0,
            y1: 800.0,
        },
    };
    let blocks = super::lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &drawn,
        &[],
        &mut Default::default(),
    );
    blocks
        .iter()
        .filter_map(Block::as_text)
        .map(|block| (block.lines[0].text.clone(), block.captions))
        .collect()
}

#[test]
fn a_block_touching_a_picture_from_below_is_a_caption() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let flags = caption_flags(row("Caption", 100.0, 485.0), &[image]);
    assert_eq!(flags, [("Caption".to_string(), true)]);
}

#[test]
fn a_block_touching_a_picture_from_above_is_a_caption() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let flags = caption_flags(row("Caption", 100.0, 710.0), &[image]);
    assert_eq!(flags, [("Caption".to_string(), true)]);
}

#[test]
fn a_line_between_the_picture_and_a_block_leaves_the_block_plain() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let mut chars = row("Caption", 100.0, 485.0);
    chars.extend(row("Below", 100.0, 455.0));
    let flags = caption_flags(chars, &[image]);
    assert_eq!(
        flags,
        [("Caption".to_string(), true), ("Below".to_string(), false)]
    );
}

#[test]
fn a_block_beside_a_picture_or_nearer_to_the_text_beyond_is_plain() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let mut chars = row("Aside", 400.0, 485.0);
    chars.extend(row("Far", 100.0, 300.0));
    chars.extend(row("Next", 100.0, 270.0));
    let flags = caption_flags(chars, &[image]);
    assert_eq!(
        flags,
        [
            ("Far".to_string(), false),
            ("Next".to_string(), false),
            ("Aside".to_string(), false)
        ]
    );
}

#[test]
fn a_block_alone_below_a_picture_is_a_caption_at_any_distance() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let flags = caption_flags(row("Far", 100.0, 300.0), &[image]);
    assert_eq!(flags, [("Far".to_string(), true)]);
}

#[test]
fn a_block_with_another_block_between_it_and_the_picture_is_plain() {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let mut chars = row("Body", 100.0, 470.0);
    chars.extend(row("Quote", 100.0, 440.0));
    let flags = caption_flags(chars, &[image]);
    assert_eq!(
        flags,
        [("Body".to_string(), true), ("Quote".to_string(), false)]
    );
}

fn words(text: &str, x: f64, y: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .map(|(at, char)| {
            glyph(
                &char.to_string(),
                x + 10.0 * at as f64,
                y,
                Direction::Rightward,
            )
        })
        .collect()
}

fn body_lines(top: f64) -> Vec<TextChar> {
    let mut chars = words("the body text runs the full width of the page", 50.0, top);
    chars.extend(words(
        "and wraps on to a second line of body text a",
        50.0,
        top - 12.0,
    ));
    chars.extend(words("that stops short.", 50.0, top - 24.0));
    chars
}

fn set_in_lines(top: f64) -> Vec<TextChar> {
    let mut chars = words("a quotation set in from both sides", 100.0, top);
    chars.extend(words(
        "of the page and wrapped on its own",
        100.0,
        top - 12.0,
    ));
    chars.extend(words("measure ends here.", 100.0, top - 24.0));
    chars
}

fn picture_page(chars: Vec<TextChar>) -> (Vec<(String, bool)>, String) {
    let image = picture(crate::text::DrawingKind::Image, (50.0, 500.0, 330.0, 700.0));
    let flags = caption_flags(chars.clone(), &[image]);
    let mut chars = chars;
    let drawn = Drawn {
        drawings: &[image],
        page: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 600.0,
            y1: 800.0,
        },
    };
    let blocks = super::lay_out(
        &mut chars,
        &[],
        &Default::default(),
        &drawn,
        &[],
        &mut Default::default(),
    );
    (flags, crate::markdown::render(&blocks))
}

#[test]
fn a_set_in_caption_right_under_a_picture_is_flagged_and_not_a_quote() {
    let mut chars = set_in_lines(475.0);
    chars.extend(body_lines(400.0));
    let (flags, markdown) = picture_page(chars);
    assert_eq!(
        flags[0],
        ("a quotation set in from both sides".to_string(), true)
    );
    assert!(!markdown.contains("> "));
}

#[test]
fn a_set_in_quote_far_below_a_picture_is_not_flagged_and_stays_a_quote() {
    let mut chars = set_in_lines(300.0);
    chars.extend(body_lines(230.0));
    let (flags, markdown) = picture_page(chars);
    assert_eq!(
        flags[0],
        ("a quotation set in from both sides".to_string(), false)
    );
    assert!(markdown.contains("> a quotation set in"));
}

#[test]
fn a_set_in_quote_after_body_below_a_picture_is_not_flagged_and_stays_a_quote() {
    let mut chars = body_lines(475.0);
    chars.extend(set_in_lines(400.0));
    chars.extend(body_lines(325.0));
    let (flags, markdown) = picture_page(chars);
    assert_eq!(
        flags[1],
        ("a quotation set in from both sides".to_string(), false)
    );
    assert!(markdown.contains("> a quotation set in"));
}

fn tall_lines(texts: &[&str], x: f64, top: f64, pitch: f64, height: f64) -> Vec<TextChar> {
    texts
        .iter()
        .enumerate()
        .flat_map(|(at, text)| {
            let bottom = 800.0 - top - pitch * at as f64 - height;
            let mut chars = words(text, x, bottom);
            chars.iter_mut().for_each(|char| char.y1 = bottom + height);
            chars
        })
        .collect()
}

#[test]
fn a_caption_whose_two_gaps_differ_by_less_than_its_line_slack_is_flagged() {
    let image = picture(
        crate::text::DrawingKind::Image,
        (100.0, 558.0, 500.0, 700.0),
    );
    let mut chars = tall_lines(
        &[
            "a caption set in from both sides",
            "of the page and wrapped on its",
            "own measure with a third line",
            "that ends here.",
        ],
        146.8,
        252.3,
        14.5,
        14.3,
    );
    chars.extend(tall_lines(
        &[
            "the body text runs the full width of the page and wraps on",
            "to a second line of body text that stops",
            "short of the edge.",
        ],
        90.1,
        320.3,
        14.5,
        14.3,
    ));
    let (flags, markdown) = {
        let flags = caption_flags(chars.clone(), &[image]);
        let mut chars = chars;
        let drawn = Drawn {
            drawings: &[image],
            page: Rect {
                x0: 0.0,
                y0: 0.0,
                x1: 600.0,
                y1: 800.0,
            },
        };
        let blocks = super::lay_out(
            &mut chars,
            &[],
            &Default::default(),
            &drawn,
            &[],
            &mut Default::default(),
        );
        (flags, crate::markdown::render(&blocks))
    };
    assert_eq!(
        flags[0],
        ("a caption set in from both sides".to_string(), true)
    );
    assert!(!markdown.contains("> "));
}
