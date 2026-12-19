use super::*;

fn page_text(items: &[&str], tail: &str) -> (Rendered, Vec<Range<usize>>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    for (at, item) in items.iter().enumerate() {
        if at > 0 {
            text.push_str("\n\n");
        }
        let start = text.len();
        text.push_str(item);
        spans.push(start..text.len());
    }
    text.push_str(tail);
    (
        Rendered {
            text,
            slots: Vec::new(),
        },
        spans,
    )
}

fn variant_of(rendered: Rendered) -> Variant {
    Variant {
        stats: None,
        body: Some(10.0),
        notes: 0,
        text: Text::Whole(rendered),
        seams: Seams::default(),
    }
}

fn cut_text(base: &[&str], kept: &[&str], tail: &str) -> Option<String> {
    let (whole, spans) = page_text(base, tail);
    let (other, other_spans) = page_text(kept, tail);
    let (cuts, _, _) = cuts_to(&whole, &spans, &other, &other_spans)?;
    Some(whole.cut(&cuts).text)
}

#[test]
fn the_items_a_variant_leaves_out_are_cut_with_their_separators() {
    let base = ["head", "one", "two", "foot"];
    let tail = "\n[^]: note\n";
    for kept in [
        vec!["head", "one", "two", "foot"],
        vec!["one", "two", "foot"],
        vec!["head", "one", "two"],
        vec!["one", "two"],
        vec!["head", "foot"],
        vec!["two"],
    ] {
        let (other, _) = page_text(&kept, tail);
        assert_eq!(cut_text(&base, &kept, tail), Some(other.text), "{kept:?}");
    }
}

#[test]
fn an_item_the_base_does_not_have_gives_no_cuts() {
    assert_eq!(cut_text(&["a", "b"], &["a", "c"], ""), None);
    assert_eq!(cut_text(&["a", "b"], &["b", "a"], ""), None);
}

#[test]
fn a_variant_that_is_the_base_without_items_is_kept_as_cuts_and_any_other_is_kept_whole() {
    let (whole, spans) = page_text(&["head", "body"], "\n");
    let (same, same_spans) = page_text(&["body"], "\n");
    let patched_same = patched(&whole, &spans, variant_of(same), &same_spans);
    assert!(
        matches!(patched_same.text, Text::Cut(ref cuts) if cuts.as_slice() == std::slice::from_ref(&(0..6)))
    );
    let (other, other_spans) = page_text(&["body"], "\n\nnew tail\n");
    let patched_other = patched(&whole, &spans, variant_of(other), &other_spans);
    assert!(matches!(patched_other.text, Text::Whole(_)));
    let (empty, no_spans) = page_text(&[], "");
    let patched_empty = patched(&whole, &spans, variant_of(empty), &no_spans);
    assert!(matches!(patched_empty.text, Text::Whole(_)));
}

#[test]
fn blocks_taken_out_for_a_read_are_put_back_where_they_were() {
    use crate::layout::Block;
    let (a, b, c) = (
        Block::Text(text("a")),
        Block::Text(text("b")),
        Block::Text(text("c")),
    );
    let blocks = vec![a.clone(), b.clone(), c.clone(), a.clone()];
    let mut page = Page::new(blocks, Rect::default());
    let seen = page.without(&[1, 3], |kept| kept.to_vec());
    assert_eq!(seen, vec![a.clone(), c.clone()]);
    assert_eq!(page.blocks, vec![a.clone(), b, c, a]);
}

fn text(word: &str) -> crate::layout::TextBlock {
    crate::layout::TextBlock {
        code: false,
        entry: None,
        right_margin: None,
        captions: false,
        lines: vec![crate::layout::Line {
            mono: None,
            annotation: false,
            tag: crate::layout::LineTag::None,
            text: word.to_string(),
            runs: crate::layout::plain_runs(word),
            rect: Rect::default(),
            baseline: 0.0,
            size: 10.0,
            font: std::sync::Arc::new(crate::text::FontStyle::default()),
            first_word: 0.0,
            bullet: 0,
            splits_word: false,
            words: Vec::new(),
        }],
        rect: Rect::default(),
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
    }
}

#[test]
fn a_digest_names_the_variant_for_the_blocks_dropped() {
    let digest = Digest {
        index: 0,
        fixed: vec![(0, true), (4, false)],
        open: vec![1, 3],
        variants: (0..4).map(|_| variant_of(Rendered::default())).collect(),
        late: None,
    };
    let dropped = |blocks: &[usize]| blocks.iter().copied().collect::<HashSet<usize>>();
    assert_eq!(digest.mask(&dropped(&[0])), Some(0));
    assert_eq!(digest.mask(&dropped(&[0, 1])), Some(1));
    assert_eq!(digest.mask(&dropped(&[0, 3])), Some(2));
    assert_eq!(digest.mask(&dropped(&[0, 1, 3])), Some(3));
    assert_eq!(digest.mask(&dropped(&[1])), None);
    assert_eq!(digest.mask(&dropped(&[0, 4])), None);
}

#[test]
fn the_ends_of_the_first_and_last_item_of_a_variant_are_found_in_the_base() {
    let (whole, spans) = page_text(&["head", "one", "two", "foot"], "\n");
    let (other, other_spans) = page_text(&["one", "two"], "\n");
    let (_, first, last) = cuts_to(&whole, &spans, &other, &other_spans).unwrap();
    assert_eq!((first, last), (spans[1].end, spans[2].end));
}

#[test]
fn the_paragraphs_that_join_across_pages_are_found_in_what_a_cut_text_writes() {
    let (whole, spans) = page_text(&["head", "one", "two", "foot"], "\n");
    let cuts = vec![0..spans[1].start, spans[2].end..spans[3].end];
    let mut out = String::from("before ");
    let ends = (Some(spans[1].end), Some(spans[2].end));
    let joins = Joins { open: None, ends };
    let marks = whole.write_after(&cuts, &mut out, 1, &mut Links::new(1), &[], joins);
    assert_eq!(out, "before one\n\ntwo\n");
    assert_eq!(marks.lead, Some(7..10));
    assert_eq!(marks.trail, Some(15));
}
