use super::*;
use crate::Document;
use crate::hostile::outline_base;
use crate::hostile::outline_item;
use crate::hostile::outline_pdf;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::TextBlock;
use crate::layout::uniform_runs;
use crate::store::Store;
use crate::text::Direction;
use crate::text::FontStyle;
use std::sync::Arc;

const PAGE: ObjRef = ObjRef {
    number: 3,
    generation: 0,
};

fn read(bytes: Vec<u8>) -> Outline {
    let store = Store::open(bytes.into_boxed_slice()).unwrap();
    let root = store.trailer().get("Root").unwrap().as_reference().unwrap();
    let catalog = store.shared(root).unwrap();
    let catalog = catalog.as_dictionary().unwrap();
    let roots = Roots {
        outlines: catalog.get("Outlines").unwrap().clone(),
        dests: catalog.get("Dests").cloned(),
        names: catalog.get("Names").cloned(),
    };
    Outline::read(&store, &roots)
}

fn outlined(extra: &str, items: &[String]) -> Outline {
    let base = outline_base(1);
    let mut objects = vec![format!("<< /Type /Outlines /First {} 0 R >>", base + 1)];
    objects.extend(items.iter().cloned());
    let extra = format!("/Outlines {base} 0 R {extra}");
    read(outline_pdf(&["BT ET"], 792, &extra, &objects))
}

fn summary(outline: &Outline) -> Vec<(String, u8, Option<f64>)> {
    outline
        .page(PAGE)
        .iter()
        .map(|entry| (entry.title.clone(), entry.depth, entry.top))
        .collect()
}

fn fit() -> &'static str {
    "/Dest [3 0 R /Fit]"
}

#[test]
fn nested_items_keep_their_depth_and_the_order_of_the_outline() {
    let items = [
        outline_item("One", &format!("{} /Next 10 0 R /First 8 0 R", fit())),
        outline_item("One A", &format!("{} /Next 9 0 R /First 11 0 R", fit())),
        outline_item("One B", fit()),
        outline_item("Two", fit()),
        outline_item("One A i", fit()),
    ];
    let outline = outlined("", &items);
    let titles: Vec<(String, u8)> = summary(&outline)
        .into_iter()
        .map(|(title, depth, _)| (title, depth))
        .collect();
    assert_eq!(
        titles,
        vec![
            ("One".to_string(), 1),
            ("One A".to_string(), 2),
            ("One A i".to_string(), 3),
            ("One B".to_string(), 2),
            ("Two".to_string(), 1),
        ]
    );
}

#[test]
fn a_cycle_in_next_and_in_first_is_read_once() {
    let items = [
        outline_item("Loop", &format!("{} /Next 8 0 R /First 8 0 R", fit())),
        outline_item("Back", &format!("{} /Next 7 0 R /First 7 0 R", fit())),
    ];
    let outline = outlined("", &items);
    let titles: Vec<String> = summary(&outline).into_iter().map(|entry| entry.0).collect();
    assert_eq!(titles, vec!["Loop".to_string(), "Back".to_string()]);
}

#[test]
fn depth_is_clamped_to_six_and_the_walk_stops_below_the_page_tree_limit() {
    let count = MAX_TREE_DEPTH + 5;
    let items: Vec<String> = (0..count)
        .map(|index| {
            outline_item(
                &format!("Level {index}"),
                &format!("{} /First {} 0 R", fit(), 8 + index),
            )
        })
        .collect();
    let outline = outlined("", &items);
    let found = summary(&outline);
    assert_eq!(found.len(), MAX_TREE_DEPTH);
    assert_eq!(found[0].1, 1);
    assert_eq!(found[5].1, 6);
    assert_eq!(found[MAX_TREE_DEPTH - 1].1, 6);
}

#[test]
fn a_destination_may_be_an_array_a_name_a_string_or_an_action() {
    let extra = "/Dests << /chap [3 0 R /XYZ 0 500 null] /wrapped << /D [3 0 R /FitH 400] >> >> /Names << /Dests 14 0 R >>";
    let items = [
        outline_item("Array", &format!("{} /Next 8 0 R", fit())),
        outline_item("Named", "/Dest /chap /Next 9 0 R"),
        outline_item("Wrapped", "/Dest /wrapped /Next 10 0 R"),
        outline_item("Action", "/A << /S /GoTo /D [3 0 R /Fit] >> /Next 11 0 R"),
        outline_item("Link", "/A << /S /URI /URI (http://x) >> /Next 12 0 R"),
        outline_item("Text", "/Dest (zeta) /Next 13 0 R"),
        outline_item("Missing", "/Dest /nowhere"),
        "<< /Names [(alpha) [3 0 R /Fit] (zeta) << /D [3 0 R /FitBH 300] >>] >>".to_string(),
    ];
    let outline = outlined(extra, &items);
    assert_eq!(
        summary(&outline),
        vec![
            ("Array".to_string(), 1, None),
            ("Named".to_string(), 1, Some(500.0)),
            ("Wrapped".to_string(), 1, Some(400.0)),
            ("Action".to_string(), 1, None),
            ("Text".to_string(), 1, Some(300.0)),
        ]
    );
}

#[test]
fn a_string_destination_is_found_through_kids_and_limits_and_a_cycle_ends() {
    let extra = "/Names << /Dests 9 0 R >>";
    let items = [
        outline_item("Deep", "/Dest (m) /Next 8 0 R"),
        outline_item("Far", "/Dest (z)"),
        "<< /Kids [10 0 R 11 0 R 9 0 R] /Limits [(a) (z)] >>".to_string(),
        "<< /Limits [(a) (f)] /Names [(a) [3 0 R /Fit]] >>".to_string(),
        "<< /Limits [(g) (z)] /Kids [12 0 R] >>".to_string(),
        "<< /Limits [(m) (z)] /Names [(m) [3 0 R /XYZ 1 650 0] (z) [3 0 R /Fit]] >>".to_string(),
    ];
    let outline = outlined(extra, &items);
    assert_eq!(
        summary(&outline),
        vec![
            ("Deep".to_string(), 1, Some(650.0)),
            ("Far".to_string(), 1, None),
        ]
    );
}

#[test]
fn the_top_comes_from_xyz_fith_fitbh_and_fitr_only_when_it_is_a_number() {
    let dests = [
        "[3 0 R /XYZ 10 700 1]",
        "[3 0 R /XYZ 10 null 1]",
        "[3 0 R /FitH 650]",
        "[3 0 R /FitBH 640]",
        "[3 0 R /FitR 10 20 30 600]",
        "[3 0 R /FitV 5]",
        "[3 0 R /FitB]",
        "[3 0 R /FitH null]",
    ];
    let items: Vec<String> = dests
        .iter()
        .enumerate()
        .map(|(index, dest)| {
            let next = if index + 1 < dests.len() {
                format!("/Next {} 0 R", 8 + index)
            } else {
                String::new()
            };
            outline_item(&format!("T{index}"), &format!("/Dest {dest} {next}"))
        })
        .collect();
    let tops: Vec<Option<f64>> = summary(&outlined("", &items))
        .into_iter()
        .map(|entry| entry.2)
        .collect();
    assert_eq!(
        tops,
        vec![
            Some(700.0),
            None,
            Some(650.0),
            Some(640.0),
            Some(600.0),
            None,
            None,
            None
        ]
    );
}

#[test]
fn an_item_whose_destination_does_not_resolve_is_skipped_and_its_children_are_read() {
    let items = [
        outline_item("Lost", "/Dest [99 0 R /Fit] /First 8 0 R /Next 9 0 R"),
        outline_item("Child", fit()),
        outline_item("Sibling", "/Dest [ 5 /Fit ]"),
    ];
    let titles: Vec<(String, u8)> = summary(&outlined("", &items))
        .into_iter()
        .map(|entry| (entry.0, entry.1))
        .collect();
    assert_eq!(titles, vec![("Child".to_string(), 2)]);
}

#[test]
fn a_file_with_no_outline_reads_no_entries() {
    let outline = Outline::default();
    assert!(outline.page(PAGE).is_empty());
}

#[test]
fn a_title_is_a_pdf_text_string_on_one_line() {
    let items = [outline_item("Two\\nLines  here", fit())];
    assert_eq!(
        summary(&outlined("", &items))[0].0,
        "Two Lines here".to_string()
    );
}

#[test]
fn labels_are_left_out_of_the_words_a_title_matches_by() {
    let same = [
        ("III-A Google DeepDream", "A. Google DeepDream"),
        ("Mathematics", "2.1 Mathematics"),
        ("I Introduction", "I. INTRODUCTION"),
        ("Related Work", "related   work"),
        ("4.2: Results, Briefly", "Results; briefly"),
    ];
    for (title, text) in same {
        assert_eq!(key(title), key(text), "{title} and {text}");
        assert!(key(title).is_some(), "{title}");
    }
    assert_eq!(key("III-A Google DeepDream").unwrap(), "google deepdream");
    assert_ne!(key("Results"), key("Results and Discussion"));
    assert_eq!(key("IV").as_deref(), Some("iv"));
    assert_eq!(key("Mix").as_deref(), Some("mix"));
    assert_eq!(key("Civil Procedure").as_deref(), Some("civil procedure"));
    assert_eq!(key("Mild Dim Did").as_deref(), Some("mild dim did"));
    assert_eq!(key("XIV Results"), key("Results"));
    assert_eq!(key("MCMXCIV Results"), key("Results"));
    assert_eq!(key("IIII Results").as_deref(), Some("iiii results"));
    assert_eq!(key("2 Mix"), key("Mix"));
    assert_eq!(key("2.1"), None);
    assert_eq!(key("..."), None);
}

fn line(text: &str, x0: f64, baseline: f64) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: LineTag::None,
        text: text.to_string(),
        runs: uniform_runs(text, false),
        rect: Rect {
            x0,
            y0: baseline - 2.0,
            x1: x0 + 6.0 * text.len() as f64,
            y1: baseline + 8.0,
        },
        baseline,
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
        size: 10.0,
        font: Arc::new(FontStyle::default()),
    }
}

fn block(text: &str, baseline: f64) -> Block {
    let lines: Vec<Line> = text
        .split('\n')
        .enumerate()
        .map(|(index, text)| line(text, 50.0, baseline - 12.0 * index as f64))
        .collect();
    let rect = lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap();
    Block::Text(TextBlock {
        code: false,
        lines,
        rect,
        tilted: false,
        direction: Direction::Rightward,
        mirrored: false,
        figure: false,
        vertical: false,
        entry: None,
        right_margin: None,
        captions: false,
    })
}

fn geometry() -> PageGeometry {
    PageGeometry {
        crop_box: [0.0, 0.0, 612.0, 792.0],
        rotate: 0,
    }
}

fn entry(title: &str, depth: u8, top: Option<f64>) -> Entry {
    Entry {
        title: title.to_string(),
        depth,
        top,
    }
}

fn tags(blocks: &[Block]) -> Vec<Option<LineTag>> {
    blocks
        .iter()
        .map(|block| {
            let lines = block.lines();
            let first = lines.first()?.tag;
            lines.iter().all(|line| line.tag == first).then_some(first)
        })
        .collect()
}

#[test]
fn a_block_whose_words_equal_the_title_takes_the_depth_as_a_heading_tag() {
    let mut blocks = vec![
        block("Some body text that goes on", 700.0),
        block("A. Google DeepDream", 600.0),
        block("Google DeepDream and more", 500.0),
        block("Wrapped\nheading", 400.0),
    ];
    let entries = [
        entry("III-A Google DeepDream", 2, None),
        entry("Wrapped heading", 3, None),
    ];
    apply(&mut blocks, &entries, &geometry());
    assert_eq!(
        tags(&blocks),
        vec![
            Some(LineTag::None),
            Some(LineTag::Bookmarked(2)),
            Some(LineTag::None),
            Some(LineTag::Bookmarked(3)),
        ]
    );
}

#[test]
fn a_block_with_extra_words_or_a_tag_of_its_own_is_left_alone() {
    let mut tagged = block("Results", 500.0);
    if let Block::Text(text) = &mut tagged {
        text.lines[0].tag = LineTag::Paragraph;
    }
    let mut blocks = vec![block("Results and more", 600.0), tagged];
    apply(&mut blocks, &[entry("Results", 1, None)], &geometry());
    assert_eq!(
        tags(&blocks),
        vec![Some(LineTag::None), Some(LineTag::Paragraph)]
    );
}

#[test]
fn a_tagged_heading_at_the_top_takes_its_entry_from_a_contents_line_above_it() {
    let mut heading = block("1.1 Mathematics", 400.0);
    if let Block::Text(text) = &mut heading {
        text.lines[0].tag = LineTag::Heading(2);
    }
    let mut blocks = vec![block("1.1 Mathematics . . . . .", 700.0), heading];
    apply(
        &mut blocks,
        &[entry("Mathematics", 2, Some(410.0))],
        &geometry(),
    );
    assert_eq!(
        tags(&blocks),
        vec![Some(LineTag::None), Some(LineTag::Heading(2))]
    );
}

#[test]
fn a_block_of_two_tags_is_left_alone() {
    let mut mixed = block("Results\nagain", 500.0);
    if let Block::Text(text) = &mut mixed {
        text.lines[1].tag = LineTag::Heading(1);
    }
    let mut blocks = vec![mixed];
    apply(&mut blocks, &[entry("Results again", 2, None)], &geometry());
    assert_eq!(tags(&blocks), vec![None]);
}

#[test]
fn two_candidates_are_told_apart_by_the_top_and_each_is_taken_once() {
    let mut blocks = vec![
        block("Summary", 700.0),
        block("Summary", 400.0),
        block("Summary", 100.0),
    ];
    let entries = [
        entry("Summary", 1, Some(405.0)),
        entry("Summary", 2, Some(690.0)),
        entry("Summary", 3, Some(405.0)),
        entry("Summary", 4, Some(405.0)),
    ];
    apply(&mut blocks, &entries, &geometry());
    assert_eq!(
        tags(&blocks),
        vec![
            Some(LineTag::Bookmarked(2)),
            Some(LineTag::Bookmarked(1)),
            Some(LineTag::Bookmarked(3)),
        ]
    );
}

#[test]
fn an_entry_without_a_top_takes_the_first_block_in_reading_order() {
    let mut blocks = vec![block("Summary", 100.0), block("Summary", 700.0)];
    apply(&mut blocks, &[entry("Summary", 1, None)], &geometry());
    assert_eq!(
        tags(&blocks),
        vec![Some(LineTag::Bookmarked(1)), Some(LineTag::None)]
    );
}

#[test]
fn the_top_is_mapped_through_the_rotation_and_the_crop_box() {
    let turned = PageGeometry {
        crop_box: [0.0, 100.0, 612.0, 892.0],
        rotate: 180,
    };
    let mut blocks = vec![block("Summary", 100.0), block("Summary", 700.0)];
    apply(&mut blocks, &[entry("Summary", 1, Some(790.0))], &turned);
    assert_eq!(
        tags(&blocks),
        vec![Some(LineTag::Bookmarked(1)), Some(LineTag::None)]
    );
}

#[test]
fn text_that_is_not_a_structural_block_is_never_taken() {
    let mut blocks = vec![block("Summary", 700.0)];
    if let Block::Text(text) = &mut blocks[0] {
        text.tilted = true;
    }
    apply(&mut blocks, &[entry("Summary", 1, None)], &geometry());
    assert_eq!(tags(&blocks), vec![Some(LineTag::None)]);
}

const BODY: &str = "BT /F1 11 Tf 72 560 Td (The method we use is described in the following paragraphs of this section.) Tj ET\n";

fn end_to_end(second: &str, extra: &str, more: &[String]) -> String {
    let first = "BT /F1 11 Tf 72 700 Td (Contents) Tj ET\nBT /F1 11 Tf 72 660 Td (Methods) Tj ET\n";
    let base = outline_base(2);
    let mut objects = vec![
        format!("<< /Type /Outlines /First {} 0 R >>", base + 1),
        outline_item("Methods", "/Dest [5 0 R /XYZ 72 710 null]"),
    ];
    objects.extend(more.iter().cloned());
    let extra = format!("/Outlines {base} 0 R {extra}");
    let bytes = outline_pdf(&[first, second], 792, &extra, &objects);
    Document::from_bytes(bytes).unwrap().markdown(..).unwrap()
}

#[test]
fn a_body_size_line_an_entry_points_at_is_a_heading_and_the_same_text_on_another_page_is_not() {
    let second = format!("BT /F1 11 Tf 72 700 Td (Methods) Tj ET\n{BODY}");
    let text = end_to_end(&second, "", &[]);
    let (first, rest) = text.split_once("<!-- page 2 -->").unwrap();
    assert!(
        first.contains("Methods") && !first.contains("# Methods"),
        "{text}"
    );
    assert!(rest.contains("# Methods"), "{text}");
}

#[test]
fn a_line_smaller_than_the_body_that_an_entry_points_at_is_a_heading() {
    let second = format!("BT /F1 8 Tf 72 700 Td (METHODS) Tj ET\n{BODY}{BODY}");
    let text = end_to_end(&second, "", &[]);
    let (_, rest) = text.split_once("<!-- page 2 -->").unwrap();
    assert!(rest.contains("# METHODS"), "{text}");
}

#[test]
fn a_paragraph_tag_on_the_line_keeps_it_a_paragraph() {
    let second = format!("/P << /MCID 0 >> BDC BT /F1 11 Tf 72 700 Td (Methods) Tj ET EMC\n{BODY}");
    let base = outline_base(2);
    let root = base + 2;
    let tree = vec![
        format!("<< /Type /StructTreeRoot /K [{} 0 R] >>", root + 1),
        format!("<< /Type /StructElem /S /P /P {root} 0 R /Pg 5 0 R /K 0 >>"),
    ];
    let text = end_to_end(&second, &format!("/StructTreeRoot {root} 0 R"), &tree);
    assert!(text.contains("Methods"), "{text}");
    assert!(!text.contains("# Methods"), "{text}");
}

#[test]
fn a_file_without_an_outline_is_read_as_before() {
    let bytes = outline_pdf(&["BT /F1 11 Tf 72 700 Td (Methods) Tj ET"], 792, "", &[]);
    let text = Document::from_bytes(bytes).unwrap().markdown(..).unwrap();
    assert!(
        text.contains("Methods") && !text.contains("# Methods"),
        "{text}"
    );
}
