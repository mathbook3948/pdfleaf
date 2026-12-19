use super::*;
use crate::text::CellId;
use crate::text::FontStyle;
use crate::text::Tag;

const SIZE: f64 = 10.0;

fn glyph(text: &str, x: f64, run: usize, tag: Tag) -> TextChar {
    TextChar {
        text: text.into(),
        x0: x,
        y0: 100.0 - SIZE * 0.2,
        x1: x + SIZE * 0.5,
        y1: 100.0 + SIZE * 0.8,
        origin_x: x,
        origin_y: 100.0,
        size: SIZE,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run,
        apart: false,
        cell: None,
        annotation: false,
        tag,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn toggle(x: f64, run: usize, appearance: Range<usize>) -> Toggle {
    let mut glyph = glyph("\u{2612}", x, run, Tag::None);
    glyph.annotation = true;
    (glyph.y0, glyph.x1, glyph.y1) = (98.0, x + 10.0, 108.0);
    Toggle { glyph, appearance }
}

fn text(chars: &[TextChar]) -> String {
    chars.iter().map(|char| &*char.text).collect()
}

#[test]
fn a_seated_mark_takes_the_tag_of_the_glyph_it_reads_with() {
    for tag in [Tag::Cell(CellId(3)), Tag::Heading(2), Tag::Paragraph] {
        let mut chars = vec![glyph("O", 20.0, 0, tag), glyph("K", 25.0, 0, tag)];
        seat(&mut chars, vec![toggle(5.0, 9, 1..2)]);
        assert_eq!(text(&chars), "\u{2612} OK");
        assert!(chars.iter().all(|char| char.tag == tag), "{tag:?}");
        assert!(chars.iter().all(|char| !char.annotation), "{tag:?}");
    }
}

#[test]
fn a_box_listed_twice_reads_one_mark_and_leaves_out_both_appearances() {
    let mut chars = vec![
        glyph("O", 20.0, 0, Tag::None),
        glyph("K", 25.0, 0, Tag::None),
        glyph("v", 7.0, 1, Tag::None),
        glyph("v", 7.0, 2, Tag::None),
    ];
    seat(
        &mut chars,
        vec![toggle(5.0, 9, 1..2), toggle(5.0, 10, 2..3)],
    );
    assert_eq!(text(&chars), "\u{2612} OK");
}

#[test]
fn a_mark_with_no_glyph_on_its_line_is_left_out_and_its_appearance_stays() {
    let mut far = glyph("O", 20.0, 0, Tag::None);
    (far.origin_y, far.y0, far.y1) = (300.0, 298.0, 308.0);
    let mut chars = vec![far, glyph("v", 7.0, 1, Tag::None)];
    seat(&mut chars, vec![toggle(5.0, 9, 1..2)]);
    assert_eq!(text(&chars), "Ov");
}
