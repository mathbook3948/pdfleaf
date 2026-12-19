use super::*;
use crate::layout::Line;
use crate::layout::Picture;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn picture(alt: &str, x0: f64, x1: f64, top: f64) -> Block {
    Block::Image(Picture {
        rect: Rect {
            x0,
            y0: top - 20.0,
            x1,
            y1: top,
        },
        alt: alt.into(),
    })
}

fn named(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            Item::Block(Block::Image(picture)) => format!("[{}]", picture.alt),
            Item::Block(block) => block.lines()[0].text.clone(),
            Item::Placed(block) => block.lines[0].text.clone(),
            Item::Panels { .. } => "panels".into(),
            Item::Obstacle(_) => "obstacle".into(),
        })
        .collect()
}

fn text(label: &str, x0: f64, x1: f64, top: f64) -> Item {
    let rect = Rect {
        x0,
        y0: top - 10.0,
        x1,
        y1: top,
    };
    Item::Block(Block::Text(TextBlock {
        code: false,
        entry: None,
        right_margin: None,
        captions: false,
        lines: vec![Line {
            mono: None,
            annotation: false,
            tag: crate::layout::LineTag::None,
            text: label.into(),
            runs: plain_runs(label),
            rect,
            baseline: top - 8.0,
            size: 10.0,
            font: Arc::new(FontStyle::default()),
            first_word: 0.0,
            bullet: 0,
            splits_word: false,
            words: Vec::new(),
        }],
        rect,
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
    }))
}

#[test]
fn a_full_width_picture_goes_before_the_first_block_below_its_top() {
    let order = vec![
        text("a1", 0.0, 40.0, 100.0),
        text("a2", 0.0, 40.0, 60.0),
        text("b1", 60.0, 100.0, 100.0),
        text("b2", 60.0, 100.0, 60.0),
    ];
    let placed = insert(order, vec![picture("p", 0.0, 100.0, 80.0)]);
    assert_eq!(named(&placed), ["a1", "[p]", "a2", "b1", "b2"]);
}

#[test]
fn a_picture_in_one_column_goes_before_the_text_of_that_column() {
    let order = vec![
        text("a1", 0.0, 40.0, 100.0),
        text("b1", 60.0, 100.0, 100.0),
        text("b2", 60.0, 100.0, 60.0),
    ];
    let placed = insert(order, vec![picture("p", 60.0, 100.0, 80.0)]);
    assert_eq!(named(&placed), ["a1", "b1", "[p]", "b2"]);
}

#[test]
fn a_picture_below_its_band_goes_after_the_last_block_in_it() {
    let order = vec![
        text("a1", 0.0, 40.0, 100.0),
        text("b1", 60.0, 100.0, 100.0),
        text("c1", 0.0, 40.0, 90.0),
    ];
    let placed = insert(order, vec![picture("p", 60.0, 100.0, 20.0)]);
    assert_eq!(named(&placed), ["a1", "b1", "[p]", "c1"]);
}

#[test]
fn pictures_alone_keep_the_order_of_their_tops() {
    let placed = insert(
        Vec::new(),
        vec![
            picture("low", 0.0, 10.0, 10.0),
            picture("high", 0.0, 10.0, 50.0),
        ],
    );
    assert_eq!(named(&placed), ["[high]", "[low]"]);
}
