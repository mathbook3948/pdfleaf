use crate::Document;
use crate::hostile::with_content;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::text::FontStyle;
use crate::text::ink::Ink;
use std::sync::Arc;

use super::Cluster;
use super::Drawn;
use super::clusters;
use super::detect;

fn read(content: &str) -> String {
    let markdown = Document::from_bytes(with_content(content))
        .unwrap()
        .markdown(..)
        .unwrap();
    markdown
        .replace("<!-- page 1 -->\n\n", "")
        .trim()
        .to_string()
}

fn text(x: f64, y: f64, size: f64, words: &str) -> String {
    format!("BT /F1 {size} Tf {x} {y} Td ({words}) Tj ET\n")
}

fn paragraph(x: f64, top: f64, lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(at, line)| text(x, top - 12.0 * at as f64, 10.0, line))
        .collect()
}

const FIRST: [&str; 4] = [
    "The harvest of the coastal farms grew over",
    "the three seasons that the survey followed,",
    "and the growers report that the yield rose",
    "in every district they were asked about.",
];

const SECOND: [&str; 4] = [
    "Rainfall stayed close to its long average,",
    "so the extra yield came from better seed,",
    "and from the new storage sheds that kept",
    "the crop dry until it could be sold.",
];

fn bar_chart(left: f64, bottom: f64) -> String {
    bar_chart_with(left, bottom, (20.0, 8.0))
}

fn bar_chart_with(left: f64, bottom: f64, (tick_gap, tick_size): (f64, f64)) -> String {
    let mut chart = String::from("0 G 0.5 w\n");
    chart += &format!("{left} {bottom} m {} {bottom} l S\n", left + 200.0);
    chart += &format!("{left} {bottom} m {left} {} l S\n", bottom + 160.0);
    for (at, (height, year, value)) in [
        (60.0, "2019", "60"),
        (140.0, "2020", "140"),
        (100.0, "2021", "100"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = left + 20.0 + 60.0 * at as f64;
        chart += &format!("0.3 g {x} {bottom} 36 {height} re f\n0 g\n");
        chart += &text(x + 6.0, bottom - 12.0, 8.0, year);
        chart += &text(x + 8.0, bottom + height + 4.0, 8.0, value);
    }
    for (at, tick) in ["0", "50", "100", "150"].into_iter().enumerate() {
        chart += &text(
            left - tick_gap,
            bottom + 50.0 * at as f64 - 3.0,
            tick_size,
            tick,
        );
    }
    chart
}

#[test]
fn the_labels_of_a_bar_chart_stay_together_beside_a_paragraph() {
    let content = paragraph(72.0, 700.0, &FIRST) + &bar_chart(360.0, 560.0);
    assert_eq!(
        read(&content),
        "The harvest of the coastal farms grew over the three seasons that the survey followed, \
         and the growers report that the yield rose in every district they were asked about.\n\n\
         150 140\n\n100\n\n100\n\n60\n\n50\n\n0\n\n2019 2020 2021"
    );
}

#[test]
fn a_large_label_among_the_bars_is_the_title_of_the_labels_below_it() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 650.0, 18.0, "Yield");
    let markdown = read(&content);
    assert!(markdown.contains("\n\n# Yield\n\n60\n\n"), "{markdown}");
    assert!(markdown.ends_with("2019 2020 2021"), "{markdown}");
}

#[test]
fn a_large_line_over_a_chart_is_its_title_and_not_a_label() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 735.0, 18.0, "Yield");
    let markdown = read(&content);
    assert!(markdown.contains("\n\n# Yield\n\n"), "{markdown}");
    assert!(
        markdown.ends_with("0\n\n2019 2020 2021") && !markdown.ends_with("Yield"),
        "{markdown}"
    );
}

#[test]
fn a_title_of_the_size_of_the_labels_stays_with_them() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 735.0, 8.0, "Yield");
    let markdown = read(&content);
    assert!(markdown.contains("\n\nYield\n\n150"), "{markdown}");
}

fn line_chart(left: f64, bottom: f64) -> String {
    let mut chart = String::from("0 G 0.5 w\n");
    chart += &format!("{left} {bottom} m {} {bottom} l S\n", left + 180.0);
    chart += &format!("{left} {bottom} m {left} {} l S\n", bottom + 120.0);
    chart += &format!(
        "1 w {} {} m {} {} l {} {} l {} {} l {} {} l S\n",
        left,
        bottom + 10.0,
        left + 45.0,
        bottom + 60.0,
        left + 90.0,
        bottom + 40.0,
        left + 135.0,
        bottom + 100.0,
        left + 180.0,
        bottom + 80.0
    );
    for (at, label) in ["Mon", "Tue", "Wed", "Thu", "Fri"].into_iter().enumerate() {
        chart += &text(left + 40.0 * at as f64, bottom - 12.0, 8.0, label);
    }
    for (at, tick) in ["0", "20", "40"].into_iter().enumerate() {
        chart += &text(left - 14.0, bottom + 40.0 * at as f64 - 3.0, 8.0, tick);
    }
    chart
}

#[test]
fn a_line_chart_in_the_second_column_is_not_read_into_either_column() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &paragraph(72.0, 640.0, &SECOND)
        + &paragraph(330.0, 700.0, &SECOND)
        + &line_chart(350.0, 480.0);
    let markdown = read(&content);
    let chart = "40\n\n20\n\n0\n\nMon Tue Wed Thu Fri";
    assert!(markdown.ends_with(chart), "{markdown}");
    let before = markdown.strip_suffix(chart).unwrap();
    assert!(
        before.contains("the crop dry until it could be sold.\n\n"),
        "{markdown}"
    );
    assert!(
        !before.contains("Mon") && !before.contains("40"),
        "{markdown}"
    );
}

#[test]
fn a_ruled_table_is_a_table_and_not_a_figure() {
    let mut content = String::from("0 G 0.5 w\n");
    for step in 0..4 {
        let at = 600.0 - 20.0 * step as f64;
        content += &format!("100 {at} m 280 {at} l S\n");
    }
    for step in 0..4 {
        let at = 100.0 + 60.0 * step as f64;
        content += &format!("{at} 540 m {at} 600 l S\n");
    }
    for (row, cells) in [
        ["Year", "Crop", "Tons"],
        ["2019", "Oat", "60"],
        ["2020", "Rye", "140"],
    ]
    .into_iter()
    .enumerate()
    {
        for (column, cell) in cells.into_iter().enumerate() {
            content += &text(
                106.0 + 60.0 * column as f64,
                586.0 - 20.0 * row as f64,
                9.0,
                cell,
            );
        }
    }
    assert_eq!(
        read(&content),
        "| Year | Crop | Tons |\n| --- | --- | --- |\n| 2019 | Oat | 60 |\n| 2020 | Rye | 140 |"
    );
}

#[test]
fn a_shaded_header_over_a_ruled_table_does_not_make_it_a_figure() {
    let mut content = String::from("0.85 g 100 580 180 20 re f\n0 g 0.5 w\n");
    for step in 0..4 {
        let at = 600.0 - 20.0 * step as f64;
        content += &format!("100 {at} m 280 {at} l S\n");
    }
    for step in 0..4 {
        let at = 100.0 + 60.0 * step as f64;
        content += &format!("{at} 540 m {at} 600 l S\n");
    }
    for (row, cells) in [
        ["Year", "Crop", "Tons"],
        ["2019", "Oat", "60"],
        ["2020", "Rye", "140"],
    ]
    .into_iter()
    .enumerate()
    {
        for (column, cell) in cells.into_iter().enumerate() {
            content += &text(
                106.0 + 60.0 * column as f64,
                586.0 - 20.0 * row as f64,
                9.0,
                cell,
            );
        }
    }
    let markdown = read(&content);
    assert!(markdown.starts_with("| Year | Crop | Tons |"), "{markdown}");
}

fn diagram(left: f64, top: f64) -> String {
    let mut chart = String::from("0 G 0.5 w\n");
    let boxes = [
        (left, top, "Source"),
        (left + 160.0, top, "Cache"),
        (left + 80.0, top - 120.0, "Reader"),
    ];
    for (x, y, label) in boxes {
        chart += &format!("{x} {y} 60 24 re S\n");
        chart += &text(x + 8.0, y + 8.0, 9.0, label);
    }
    chart += &format!(
        "{} {} m {} {} l S\n",
        left + 30.0,
        top,
        left + 90.0,
        top - 96.0
    );
    chart += &format!(
        "0 g {} {} m {} {} l {} {} l h f\n",
        left + 90.0,
        top - 96.0,
        left + 82.0,
        top - 84.0,
        left + 94.0,
        top - 84.0
    );
    chart += &format!(
        "{} {} m {} {} l S\n",
        left + 190.0,
        top,
        left + 130.0,
        top - 96.0
    );
    chart += &format!(
        "{} {} m {} {} l {} {} l h f\n",
        left + 130.0,
        top - 96.0,
        left + 126.0,
        top - 83.0,
        left + 138.0,
        top - 85.0
    );
    chart += &text(left + 20.0, top - 50.0, 8.0, "pull");
    chart += &text(left + 150.0, top - 50.0, 8.0, "push");
    chart
}

#[test]
fn the_labels_of_a_diagram_of_boxes_and_arrows_stay_together() {
    let content = paragraph(72.0, 700.0, &FIRST) + &diagram(330.0, 680.0);
    assert_eq!(
        read(&content),
        "The harvest of the coastal farms grew over the three seasons that the survey followed, \
         and the growers report that the yield rose in every district they were asked about.\n\n\
         Source Cache\n\npull push\n\nReader"
    );
}

fn disc(cx: f64, cy: f64, r: f64) -> String {
    let k = 0.5523 * r;
    format!(
        "{} {cy} m {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c f\n",
        cx + r,
        cx + r,
        cy + k,
        cx + k,
        cy + r,
        cy + r,
        cx - k,
        cy + r,
        cx - r,
        cy + k,
        cx - r,
        cx - r,
        cy - k,
        cx - k,
        cy - r,
        cy - r,
        cx + k,
        cy - r,
        cx + r,
        cy - k,
        cx + r,
    )
}

#[test]
fn the_center_word_of_a_donut_is_a_label_and_not_a_title() {
    let mut content = paragraph(72.0, 700.0, &FIRST);
    content += "0.8 g\n";
    content += &disc(450.0, 600.0, 80.0);
    content += "0.5 g\n";
    content += &disc(450.0, 600.0, 60.0);
    content += "0.9 g\n";
    content += &disc(450.0, 600.0, 40.0);
    content += "0 g\n";
    content += &text(436.0, 596.0, 14.0, "Total");
    content += &text(350.0, 600.0, 8.0, "North");
    content += &text(520.0, 640.0, 8.0, "South");
    content += &text(430.0, 700.0, 8.0, "East");
    content += &text(430.0, 500.0, 8.0, "West");
    let markdown = read(&content);
    assert!(!markdown.contains('#'), "{markdown}");
    assert!(markdown.contains("Total"), "{markdown}");
    let (_, rest) = (markdown.find("Total"), markdown.find("North"));
    assert!(rest.is_some(), "{markdown}");
}

#[test]
fn a_big_value_over_a_bar_is_a_label_and_not_a_title() {
    let mut content = paragraph(72.0, 700.0, &FIRST) + &bar_chart(360.0, 560.0);
    content += &text(384.0, 580.0, 14.0, "Low");
    content += &text(440.0, 600.0, 14.0, "Peak");
    let markdown = read(&content);
    assert!(!markdown.contains('#'), "{markdown}");
    assert!(markdown.contains("Peak"), "{markdown}");
}

#[test]
fn a_title_with_a_speck_under_its_center_is_still_a_title() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &disc(425.0, 739.0, 4.0)
        + &text(380.0, 735.0, 18.0, "Yield");
    let markdown = read(&content);
    assert!(markdown.contains("\n\n# Yield\n\n"), "{markdown}");
}

#[test]
fn a_row_of_boxes_with_labels_and_no_scatter_is_left_as_it_was() {
    let mut content = String::from("0 G 0.5 w\n");
    for (at, label) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
        let x = 100.0 + 90.0 * at as f64;
        content += &format!("0.8 g {x} 600 70 24 re f\n0 g\n");
        content += &text(x + 8.0, 608.0, 9.0, label);
    }
    assert_eq!(read(&content), "Alpha\n\nBeta\n\nGamma");
}

fn bars_across(top: f64) -> String {
    let rows = [
        ("Safe and easy ways to travel", None, "42%", 200.0),
        (
            "Fewer trips by car in a week",
            Some("and in a month"),
            "0%",
            4.0,
        ),
        ("Better health", None, "13%", 80.0),
    ];
    let mut chart = format!("0 G 0.5 w\n72 {} m 72 {} l S\n", top - 120.0, top + 20.0);
    for (at, (label, wrapped, value, length)) in rows.into_iter().enumerate() {
        let y = top - 40.0 * at as f64;
        chart += &format!(
            "0.9 g 72 {} 330 30 re f\n0.3 g 72 {} {length} 8 re f\n0 g\n",
            y - 14.0,
            y - 3.0
        );
        chart += &text(76.0, y, 8.0, label);
        if let Some(wrapped) = wrapped {
            chart += &text(76.0, y - 10.0, 8.0, wrapped);
        }
        chart += &text(80.0 + length, y, 8.0, value);
    }
    for (at, tick) in ["0%", "20%", "40%"].into_iter().enumerate() {
        chart += &text(72.0 + 100.0 * at as f64, top - 130.0, 8.0, tick);
    }
    chart
}

#[test]
fn a_value_beside_a_wrapped_label_stays_on_its_own_row() {
    let content = paragraph(72.0, 700.0, &FIRST) + &bars_across(600.0);
    let markdown = read(&content);
    let figure = markdown.split_once("\n\n").unwrap().1;
    assert_eq!(
        figure,
        "Safe and easy ways to travel 42%\n\nFewer trips by car in a week 0%\n\n\
         and in a month\n\nBetter health 13%\n\n0% 20% 40%"
    );
}

#[test]
fn a_chart_alone_on_a_page_is_read_as_a_figure() {
    let markdown = read(&bar_chart(200.0, 400.0));
    assert!(markdown.contains("150 140\n\n"), "{markdown}");
    assert_eq!(markdown.matches("\n\n").count(), 6, "{markdown}");
}

#[test]
fn a_tick_set_far_from_the_axis_is_taken_by_the_gap_to_the_box() {
    let content = paragraph(72.0, 700.0, &FIRST) + &bar_chart_with(360.0, 560.0, (27.0, 8.0));
    let markdown = read(&content);
    let body = markdown.split("\n\n").skip(1).collect::<Vec<_>>();
    assert_eq!(body.len(), 7, "{markdown}");
    assert!(body.contains(&"0"), "{markdown}");
}

fn page_frame_with_prose() -> String {
    let mut content = String::from("0 G 2 w\n40 40 532 712 re S\n");
    for at in 0..6 {
        content += &paragraph(72.0, 700.0 - 60.0 * at as f64, &FIRST);
    }
    content
}

#[test]
fn a_frame_around_the_page_is_no_figure() {
    let markdown = read(&page_frame_with_prose());
    assert_eq!(markdown.matches("\n\n").count(), 5, "{markdown}");
}

#[test]
fn a_row_of_shaded_cards_with_short_labels_is_no_figure() {
    let mut content = paragraph(72.0, 700.0, &FIRST);
    for (at, label) in ["Fast", "Safe", "Free", "Open"].into_iter().enumerate() {
        let x = 72.0 + 100.0 * at as f64;
        content += &format!("0.9 g {x} 500 80 60 re f\n0 g\n");
        content += &text(x + 8.0, 540.0, 10.0, label);
        content += &text(x + 8.0, 520.0, 10.0, "Under five");
    }
    let markdown = read(&content);
    assert!(!markdown.contains("Fast Safe"), "{markdown}");
}

#[test]
fn a_diagram_alone_on_a_page_is_read_as_a_figure() {
    assert_eq!(
        read(&diagram(200.0, 500.0)),
        "Source Cache\n\npull push\n\nReader"
    );
}

#[test]
fn a_chart_of_many_bars_is_one_figure() {
    let mut content = String::from("0 G 0.5 w\n60 400 m 560 400 l S\n60 400 m 60 560 l S\n");
    for at in 0..40 {
        let x = 66.0 + 12.0 * at as f64;
        let height = 20.0 + 3.0 * (at % 7) as f64;
        content += &format!("0.3 g {x} 400 8 {height} re f\n0 g\n");
    }
    for (at, tick) in ["0", "20", "40", "60"].into_iter().enumerate() {
        content += &text(40.0, 397.0 + 20.0 * at as f64, 8.0, tick);
    }
    content += &text(300.0, 380.0, 8.0, "Week");
    assert_eq!(read(&content), "60\n\n40\n\n20\n\n0\n\nWeek");
}

fn shape(kind: DrawingKind, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> Drawing {
    Drawing {
        x0,
        y0,
        x1,
        y1,
        kind,
        slants: 0,
        ink: Ink::BLACK,
        filled: true,
    }
}

const LETTER: Rect = Rect {
    x0: 0.0,
    y0: 0.0,
    x1: 612.0,
    y1: 792.0,
};

#[test]
fn strips_as_wide_as_the_page_are_backdrops_even_when_each_pair_leaves_a_hairline() {
    let strips: Vec<Drawing> = (0..12)
        .map(|at| {
            let y = 792.0 - 26.1 * (at + 1) as f64;
            shape(DrawingKind::Image, (0.0, y, 612.0, y + 26.0))
        })
        .collect();
    assert!(clusters(&strips, &LETTER, 10.0, &[]).is_empty());
}

#[test]
fn a_drawing_that_bridges_two_open_clusters_joins_them_whatever_their_order() {
    let drawings = [
        shape(DrawingKind::Solid, (10.0, 0.0, 100.0, 10.0)),
        shape(DrawingKind::Solid, (20.0, 30.0, 110.0, 40.0)),
        shape(DrawingKind::Solid, (30.0, 5.0, 50.0, 35.0)),
    ];
    let found = clusters(&drawings, &LETTER, 10.0, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].figural, 3);
}

#[test]
fn only_a_bounded_number_of_clusters_stay_open_and_the_sweep_keeps_their_order() {
    let drawings: Vec<Drawing> = (0..200)
        .map(|at| {
            let y = 3.0 * at as f64;
            shape(DrawingKind::Solid, (100.0, y, 130.0, y + 2.0))
        })
        .collect();
    let found = clusters(&drawings, &LETTER, 10.0, &[]);
    assert_eq!(found.len(), 200);
    assert!(found.iter().all(|cluster| cluster.figural == 1));
}

#[test]
fn a_long_line_between_two_labels_of_one_row_is_part_of_that_row() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(330.0, 538.0, 8.0, "Alpha")
        + &text(400.0, 538.0, 8.0, "Beta Gamma Delta Epsilon Zeta")
        + &text(565.0, 538.0, 8.0, "Omega");
    let markdown = read(&content);
    assert!(
        markdown.ends_with("\n\nAlpha Beta Gamma Delta Epsilon Zeta Omega"),
        "{markdown}"
    );
}

#[test]
fn a_long_line_beside_the_labels_of_a_row_and_not_between_them_stays_text() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(330.0, 538.0, 8.0, "Alpha")
        + &text(565.0, 538.0, 8.0, "Omega")
        + &text(400.0, 526.0, 8.0, "Beta Gamma Delta Epsilon Zeta");
    let markdown = read(&content);
    assert!(!markdown.contains("Alpha Beta"), "{markdown}");
}

#[test]
fn the_tail_of_a_wrapped_caption_stays_with_its_line_and_out_of_the_figure() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(
            397.0,
            540.0,
            8.0,
            "Distribution of the harvest of the coastal farms in 2019-",
        )
        + &text(397.0, 531.0, 8.0, "2020");
    let markdown = read(&content);
    assert!(
        markdown.ends_with(
            "2019 2020 2021\n\nDistribution of the harvest of the coastal farms in 2019-2020"
        ),
        "{markdown}"
    );
}

#[test]
fn short_labels_stacked_under_a_chart_still_join_the_figure() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(397.0, 540.0, 8.0, "Alpha")
        + &text(397.0, 531.0, 8.0, "Beta");
    let markdown = read(&content);
    assert!(
        markdown.ends_with("2019 2020 2021\n\nAlpha\n\nBeta"),
        "{markdown}"
    );
}

fn label(x: f64, baseline: f64, size: f64, words: &str) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: words.to_string(),
        runs: plain_runs(words),
        rect: Rect {
            x0: x,
            y0: baseline - 0.2 * size,
            x1: x + words.chars().count() as f64 * size * 0.5,
            y1: baseline + 0.8 * size,
        },
        baseline,
        size,
        font: Arc::new(FontStyle::default()),
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
    }
}

fn bars_with_ticks() -> (Vec<Drawing>, Vec<Line>) {
    let mut drawings = vec![
        shape(DrawingKind::Straight, (360.0, 560.0, 560.0, 560.5)),
        shape(DrawingKind::Straight, (360.0, 560.0, 360.5, 720.0)),
    ];
    let mut lines = Vec::new();
    for (at, (height, year, value)) in [
        (60.0, "2019", "60"),
        (140.0, "2020", "140"),
        (100.0, "2021", "100"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 380.0 + 60.0 * at as f64;
        drawings.push(shape(
            DrawingKind::Solid,
            (x, 560.0, x + 36.0, 560.0 + height),
        ));
        lines.push(label(x + 6.0, 548.0, 8.0, year));
        lines.push(label(x + 8.0, 564.0 + height, 8.0, value));
    }
    for (at, tick) in ["0", "50", "100", "150"].into_iter().enumerate() {
        lines.push(label(346.0, 557.0 + 50.0 * at as f64, 8.0, tick));
    }
    (drawings, lines)
}

const PORTRAIT: Drawn<'static> = Drawn {
    drawings: &[],
    page: LETTER,
};

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

fn detect_near_chart(extra: Line) -> (Vec<String>, Vec<String>) {
    let (drawings, mut lines) = bars_with_ticks();
    lines.push(extra);
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    let kept = figures
        .iter()
        .flat_map(|figure| texts(&figure.lines))
        .map(str::to_string)
        .collect();
    (kept, texts(&rest).into_iter().map(str::to_string).collect())
}

#[test]
fn a_sentence_of_japanese_beside_a_chart_is_no_label() {
    let sentence = "このような語は大量にある";
    let (kept, rest) = detect_near_chart(label(370.0, 730.0, 8.0, sentence));
    assert!(kept.contains(&"150".to_string()), "{kept:?}");
    assert!(!kept.contains(&sentence.to_string()), "{kept:?}");
    assert_eq!(rest, [sentence]);
}

#[test]
fn a_short_cjk_name_beside_a_chart_is_a_label() {
    let (kept, rest) = detect_near_chart(label(370.0, 730.0, 8.0, "売上高"));
    assert!(kept.contains(&"売上高".to_string()), "{kept:?}");
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn a_bulleted_line_beside_a_chart_is_no_label() {
    for item in [
        "\u{2022} Zipf\u{306e}\u{6cd5}\u{5247}",
        "\u{2022} Zipf law",
        "1. Zipf law",
    ] {
        let (kept, rest) = detect_near_chart(label(370.0, 730.0, 8.0, item));
        assert!(!kept.contains(&item.to_string()), "{kept:?}");
        assert_eq!(rest, [item]);
    }
}

#[test]
fn a_negative_tick_is_a_label_though_a_hyphen_opens_a_bullet() {
    let (kept, _) = detect_near_chart(label(340.0, 540.0, 8.0, "-50"));
    assert!(kept.contains(&"-50".to_string()), "{kept:?}");
}

#[test]
fn a_wide_filled_area_on_a_landscape_slide_stays_a_figure() {
    let page = Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 792.0,
        y1: 612.0,
    };
    let drawings = [
        shape(DrawingKind::Straight, (30.0, 200.0, 770.0, 200.5)),
        shape(DrawingKind::Straight, (30.0, 200.0, 30.5, 400.0)),
        shape(DrawingKind::Bent, (30.0, 200.0, 770.0, 380.0)),
    ];
    let mut lines: Vec<Line> = ["Jan", "Mar", "May", "Jul", "Sep", "Nov"]
        .into_iter()
        .enumerate()
        .map(|(at, month)| label(60.0 + 120.0 * at as f64, 188.0, 8.0, month))
        .collect();
    for (at, tick) in ["0", "20", "40", "60"].into_iter().enumerate() {
        lines.push(label(12.0, 197.0 + 60.0 * at as f64, 8.0, tick));
    }
    let drawn = Drawn {
        drawings: &drawings,
        page,
    };
    let (figures, rest) = detect(&drawn, lines);
    assert_eq!(figures.len(), 1, "{rest:?}");
    assert!(rest.is_empty(), "{rest:?}");
    let found = clusters(&drawings, &page, 8.0, &[]);
    assert_eq!(found.len(), 1);
}

#[test]
fn a_band_as_wide_as_the_page_and_a_few_lines_tall_is_a_backdrop_and_a_taller_one_is_not() {
    let band = |height: f64| {
        [shape(
            DrawingKind::Solid,
            (0.0, 100.0, 612.0, 100.0 + height),
        )]
    };
    assert!(clusters(&band(30.0), &LETTER, 10.0, &[]).is_empty());
    assert_eq!(clusters(&band(60.0), &LETTER, 10.0, &[]).len(), 1);
}

#[test]
fn a_column_as_tall_as_the_page_and_a_few_lines_wide_is_a_backdrop() {
    let column = |width: f64| {
        [shape(
            DrawingKind::Solid,
            (100.0, 0.0, 100.0 + width, 792.0),
        )]
    };
    assert!(clusters(&column(30.0), &LETTER, 10.0, &[]).is_empty());
    assert_eq!(clusters(&column(60.0), &LETTER, 10.0, &[]).len(), 1);
}

#[test]
fn two_titles_of_one_size_are_both_titles() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 735.0, 18.0, "Yield")
        + &text(380.0, 758.0, 18.0, "Sales");
    let markdown = read(&content);
    assert!(markdown.contains("\n\n# Sales Yield\n\n150"), "{markdown}");
}

fn backdrop_over(left: f64, bottom: f64, top: f64) -> String {
    format!(
        "0.9 g {} {bottom} 260 {} re f\n0 g\n",
        left - 30.0,
        top - bottom
    )
}

fn position(markdown: &str, needle: &str) -> usize {
    markdown
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} in {markdown}"))
}

#[test]
fn a_title_under_a_backdrop_that_covers_it_is_read_before_its_figure() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &backdrop_over(360.0, 520.0, 770.0)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 745.0, 18.0, "Yield");
    let markdown = read(&content);
    assert!(
        position(&markdown, "# Yield") < position(&markdown, "150 140"),
        "{markdown}"
    );
}

#[test]
fn two_titles_split_a_figure_into_two_panels_each_after_its_title() {
    let content = backdrop_over(360.0, 260.0, 770.0)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 745.0, 18.0, "Yield")
        + &bar_chart(360.0, 300.0)
        + &text(380.0, 485.0, 18.0, "Sales");
    let markdown = read(&content);
    let panel = "150 140\n\n100\n\n100\n\n60\n\n50\n\n0\n\n2019 2020 2021";
    assert_eq!(
        markdown.replace("\n\n## ", "\n\n# "),
        format!("# Yield\n\n{panel}\n\n# Sales\n\n{panel}"),
        "{markdown}"
    );
}

#[test]
fn a_panel_starts_below_its_title_whatever_the_backdrop_over_it() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Solid, (330.0, 520.0, 590.0, 770.0)));
    let title = label(380.0, 745.0, 18.0, "Yield");
    let title_bottom = title.rect.y0;
    lines.push(title);
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert_eq!(texts(&rest), ["Yield"]);
    assert_eq!(figures.len(), 1);
    assert!(figures[0].rect.y1 <= title_bottom, "{:?}", figures[0].rect);
}

#[test]
fn a_title_over_a_chart_alone_on_the_page_is_a_heading() {
    let content = bar_chart(200.0, 400.0) + &text(210.0, 600.0, 18.0, "Test of figures");
    let markdown = read(&content);
    assert!(markdown.starts_with("# Test of figures\n\n"), "{markdown}");
}

#[test]
fn a_longer_line_among_the_names_of_one_row_of_categories_is_read_in_its_place() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(330.0, 538.0, 8.0, "Brunei")
        + &text(361.0, 538.0, 8.0, "Cambodia")
        + &text(405.0, 538.0, 8.0, "Indonesia")
        + &text(448.0, 538.0, 8.0, "Lao Peoples Democratic Republic")
        + &text(576.0, 538.0, 8.0, "Malaysia");
    let markdown = read(&content);
    assert!(
        markdown
            .ends_with("\n\nBrunei Cambodia Indonesia Lao Peoples Democratic Republic Malaysia"),
        "{markdown}"
    );
}

#[test]
fn titles_in_one_row_split_a_figure_into_panels_side_by_side() {
    let content = String::from("0.9 g 30 520 560 250 re f\n0 g\n")
        + &bar_chart(60.0, 560.0)
        + &text(80.0, 745.0, 18.0, "Yield")
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 745.0, 18.0, "Sales");
    let markdown = read(&content);
    let panel = "150 140\n\n100\n\n100\n\n60\n\n50\n\n0\n\n2019 2020 2021";
    assert_eq!(
        markdown,
        format!("# Yield\n\n{panel}\n\n# Sales\n\n{panel}"),
        "{markdown}"
    );
}

fn figure_texts(figures: &[super::Figure]) -> Vec<&str> {
    figures
        .iter()
        .flat_map(|figure| texts(&figure.lines))
        .collect()
}

#[test]
fn a_title_alone_in_one_tile_of_a_tiled_image_background_stays_a_title() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Image, (330.0, 730.0, 590.0, 780.0)));
    drawings.push(shape(DrawingKind::Image, (330.0, 540.0, 460.7, 730.4)));
    drawings.push(shape(DrawingKind::Image, (460.0, 540.0, 590.0, 730.4)));
    lines.push(label(380.0, 745.0, 18.0, "Yield"));
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert_eq!(texts(&rest), ["Yield"]);
    assert_eq!(figures.len(), 1);
}

#[test]
fn a_title_alone_in_an_image_that_overlaps_the_others_and_meets_no_edge_is_a_label() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Image, (330.0, 730.0, 590.0, 780.0)));
    drawings.push(shape(DrawingKind::Image, (330.0, 540.0, 450.0, 740.0)));
    drawings.push(shape(DrawingKind::Image, (470.0, 540.0, 590.0, 740.0)));
    lines.push(label(380.0, 745.0, 18.0, "Yield"));
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert!(rest.is_empty(), "{:?}", texts(&rest));
    assert!(figure_texts(&figures).contains(&"Yield"));
}

#[test]
fn two_wrapped_lines_of_the_largest_size_are_labels_when_one_sits_in_a_box() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Solid, (480.0, 692.0, 580.0, 740.0)));
    lines.push(label(500.0, 700.0, 14.0, "Peak"));
    lines.push(label(500.0, 683.2, 14.0, "Season"));
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert!(rest.is_empty(), "{:?}", texts(&rest));
    let kept = figure_texts(&figures);
    assert!(
        kept.contains(&"Peak") && kept.contains(&"Season"),
        "{kept:?}"
    );
}

#[test]
fn two_side_by_side_wrapped_titles_are_each_a_run_of_labels_when_one_line_sits_in_a_box() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Solid, (480.0, 692.0, 580.0, 740.0)));
    drawings.push(shape(DrawingKind::Solid, (385.0, 692.0, 440.0, 740.0)));
    lines.push(label(500.0, 700.0, 14.0, "Peak"));
    lines.push(label(390.0, 699.5, 14.0, "Alpha"));
    lines.push(label(500.0, 683.2, 14.0, "Season"));
    lines.push(label(390.0, 682.7, 14.0, "Beta"));
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert!(rest.is_empty(), "{:?}", texts(&rest));
    let kept = figure_texts(&figures);
    for word in ["Peak", "Season", "Alpha", "Beta"] {
        assert!(kept.contains(&word), "{kept:?}");
    }
}

#[test]
fn images_whose_facing_edges_are_chained_by_a_third_edge_are_not_merged() {
    let image = |x0: f64, y0: f64, x1: f64, y1: f64| Rect { x0, y0, x1, y1 };
    let images = [
        image(0.0, 0.0, 10.0, 10.0),
        image(11.8, 0.0, 20.0, 10.0),
        image(10.9, 100.0, 30.0, 110.0),
    ];
    assert_eq!(super::tile_images(&images).len(), 3);
}

#[test]
fn two_large_lines_that_do_not_stack_are_judged_one_by_one() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(shape(DrawingKind::Solid, (480.0, 692.0, 580.0, 740.0)));
    lines.push(label(500.0, 700.0, 14.0, "Peak"));
    lines.push(label(380.0, 745.0, 14.0, "Season"));
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (_, rest) = detect(&drawn, lines);
    assert_eq!(texts(&rest), ["Season"]);
}

#[test]
fn the_top_node_of_an_org_chart_is_a_label() {
    let drawings = vec![
        shape(DrawingKind::Solid, (310.0, 700.0, 410.0, 730.0)),
        shape(DrawingKind::Straight, (359.5, 671.0, 360.5, 700.0)),
        shape(DrawingKind::Straight, (325.0, 670.0, 445.0, 671.0)),
        shape(DrawingKind::Solid, (300.0, 640.0, 350.0, 670.0)),
        shape(DrawingKind::Solid, (360.0, 640.0, 410.0, 670.0)),
        shape(DrawingKind::Solid, (420.0, 640.0, 470.0, 670.0)),
    ];
    let lines = vec![
        label(330.0, 708.0, 14.0, "Director"),
        label(305.0, 652.0, 8.0, "Sales"),
        label(365.0, 652.0, 8.0, "Ops"),
        label(425.0, 652.0, 8.0, "Dev"),
    ];
    let drawn = Drawn {
        drawings: &drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    assert!(rest.is_empty(), "{:?}", texts(&rest));
    assert!(figure_texts(&figures).contains(&"Director"));
}

#[test]
fn tiling_images_counts_work_in_proportion_to_the_images() {
    let tiles = |count: usize| -> u64 {
        let rects: Vec<Rect> = (0..count)
            .map(|at| Rect {
                x0: 10.0 * at as f64,
                y0: 0.0,
                x1: 10.0 * (at + 1) as f64,
                y1: 10.0,
            })
            .collect();
        let (merged, counted) = crate::work::measure(|| super::tile_images(&rects));
        assert_eq!(merged.len(), 1);
        counted
    };
    assert!(
        tiles(200) <= 2 * tiles(100) + 16,
        "{} {}",
        tiles(100),
        tiles(200)
    );
}

fn rgb(red: f64, green: f64, blue: f64) -> Ink {
    Ink::from_operator(b"rg", &[], &[red, green, blue]).unwrap()
}

fn series_ink(at: usize) -> Ink {
    let palette = [
        (0.1, 0.3, 0.8),
        (0.9, 0.4, 0.1),
        (0.2, 0.6, 0.3),
        (0.7, 0.2, 0.6),
    ];
    let (red, green, blue) = palette[at % 4];
    rgb(red, green, blue)
}

fn key(swatches: &[(f64, f64)], x: f64, size: f64, kind: DrawingKind) -> (Vec<Drawing>, Vec<Line>) {
    key_of(
        swatches,
        x,
        (0.8 * size, 0.8 * size),
        size,
        kind,
        series_ink,
    )
}

fn key_of(
    swatches: &[(f64, f64)],
    x: f64,
    (width, height): (f64, f64),
    size: f64,
    kind: DrawingKind,
    ink: impl Fn(usize) -> Ink,
) -> (Vec<Drawing>, Vec<Line>) {
    let names = ["Sales", "Costs", "Profit", "Taxes"];
    let drawings = swatches
        .iter()
        .enumerate()
        .map(|(at, &(_, baseline))| {
            let bottom = baseline - 0.1 * size;
            Drawing {
                ink: ink(at),
                ..shape(kind, (x, bottom, x + width, bottom + height))
            }
        })
        .collect();
    let lines = swatches
        .iter()
        .enumerate()
        .map(|(at, &(_, baseline))| label(x + 1.2 * size, baseline, size, names[at % 4]))
        .collect();
    (drawings, lines)
}

fn detect_all(drawings: &[Drawing], lines: Vec<Line>) -> (Vec<String>, Vec<String>) {
    let drawn = Drawn {
        drawings,
        ..PORTRAIT
    };
    let (figures, rest) = detect(&drawn, lines);
    (
        figure_texts(&figures)
            .into_iter()
            .map(str::to_string)
            .collect(),
        texts(&rest).into_iter().map(str::to_string).collect(),
    )
}

fn wedges() -> Vec<Drawing> {
    vec![
        shape(DrawingKind::Bent, (100.0, 100.0, 180.0, 180.0)),
        shape(DrawingKind::Bent, (140.0, 120.0, 200.0, 190.0)),
        shape(DrawingKind::Bent, (120.0, 90.0, 190.0, 150.0)),
        shape(DrawingKind::Bent, (110.0, 140.0, 170.0, 200.0)),
    ]
}

#[test]
fn a_key_beside_a_pie_with_no_other_label_is_the_text_of_the_pie() {
    let mut drawings = wedges();
    let (swatches, names) = key(
        &[(0.0, 170.0), (0.0, 155.0), (0.0, 140.0), (0.0, 125.0)],
        250.0,
        8.0,
        DrawingKind::Solid,
    );
    drawings.extend(swatches);
    let (figure, rest) = detect_all(&drawings, names);
    assert_eq!(figure, ["Sales", "Costs", "Profit", "Taxes"]);
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn a_key_beside_a_chart_comes_after_its_ticks_and_not_between_them() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Solid,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    let tail = figure.len() - 3;
    assert_eq!(figure[tail..], ["Sales", "Costs", "Profit"], "{figure:?}");
    assert!(figure[..tail].contains(&"100".to_string()), "{figure:?}");
}

#[test]
fn a_key_in_one_row_comes_after_the_labels_of_the_chart() {
    let (mut drawings, mut lines) = bars_with_ticks();
    for (at, name) in ["Sales", "Costs"].into_iter().enumerate() {
        let x = 380.0 + 70.0 * at as f64;
        drawings.push(Drawing {
            ink: series_ink(at),
            ..shape(DrawingKind::Solid, (x, 731.0, x + 6.0, 737.0))
        });
        lines.push(label(x + 10.0, 731.0, 8.0, name));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(figure[figure.len() - 2..], ["Sales", "Costs"], "{figure:?}");
}

#[test]
fn an_entry_of_a_key_that_wraps_keeps_its_second_line() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, mut names) = key(
        &[(0.0, 650.0), (0.0, 630.0), (0.0, 610.0)],
        565.0,
        8.0,
        DrawingKind::Solid,
    );
    drawings.extend(swatches);
    lines.append(&mut names);
    lines.push(label(577.0, 620.0, 8.0, "and more"));
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    let tail = figure.len() - 4;
    assert_eq!(
        figure[tail..],
        ["Sales", "Costs", "and more", "Profit"],
        "{figure:?}"
    );
}

#[test]
fn a_column_of_boxes_far_from_any_chart_is_no_key() {
    let (swatches, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        100.0,
        8.0,
        DrawingKind::Solid,
    );
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_list_with_small_images_as_bullets_beside_a_chart_is_no_key() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        8.0,
        DrawingKind::Image,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_column_of_check_boxes_beside_a_chart_is_no_key() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        8.0,
        DrawingKind::Straight,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_column_of_filled_check_boxes_of_one_color_beside_a_chart_is_no_key() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (6.4, 6.4),
        8.0,
        DrawingKind::Solid,
        |_| rgb(0.2, 0.2, 0.2),
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_column_of_square_bullets_beside_a_chart_is_no_key_for_their_size_alone() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (2.64, 2.64),
        8.0,
        DrawingKind::Solid,
        series_ink,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_column_of_square_bullets_of_one_color_beside_a_chart_is_no_key() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (2.64, 2.64),
        8.0,
        DrawingKind::Solid,
        |_| Ink::BLACK,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_key_of_dots_beside_a_chart_comes_after_its_ticks() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (dots, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Bent,
    );
    drawings.extend(dots);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    let tail = figure.len() - 3;
    assert_eq!(figure[tail..], ["Sales", "Costs", "Profit"], "{figure:?}");
    assert!(figure[..tail].contains(&"100".to_string()), "{figure:?}");
}

#[test]
fn a_key_of_dots_beside_a_pie_with_no_other_label_is_the_text_of_the_pie() {
    let mut drawings = wedges();
    let (dots, names) = key(
        &[(0.0, 170.0), (0.0, 155.0), (0.0, 140.0), (0.0, 125.0)],
        250.0,
        8.0,
        DrawingKind::Bent,
    );
    drawings.extend(dots);
    let (figure, rest) = detect_all(&drawings, names);
    assert_eq!(figure, ["Sales", "Costs", "Profit", "Taxes"]);
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn a_key_of_a_dot_a_triangle_and_a_box_is_one_legend() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (mut handles, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Bent,
    );
    handles[2].kind = DrawingKind::Solid;
    drawings.extend(handles);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(figure[figure.len() - 3..], ["Sales", "Costs", "Profit"]);
}

#[test]
fn a_key_of_dots_in_one_row_comes_after_the_labels_of_the_chart() {
    let (mut drawings, mut lines) = bars_with_ticks();
    for (at, name) in ["Sales", "Costs"].into_iter().enumerate() {
        let x = 380.0 + 70.0 * at as f64;
        drawings.push(Drawing {
            ink: series_ink(at),
            ..shape(DrawingKind::Bent, (x, 731.0, x + 6.0, 737.0))
        });
        lines.push(label(x + 10.0, 731.0, 8.0, name));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(figure[figure.len() - 2..], ["Sales", "Costs"], "{figure:?}");
}

fn assert_no_key(handles: Vec<Drawing>, names: Vec<Line>) {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.extend(handles);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Sales", "Costs", "Profit"]);
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_column_of_dots_of_one_ink_beside_a_chart_is_no_key() {
    let (dots, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (6.4, 6.4),
        8.0,
        DrawingKind::Bent,
        |_| Ink::BLACK,
    );
    assert_no_key(dots, names);
}

#[test]
fn dots_too_small_for_a_marker_are_no_key_even_in_two_inks() {
    let (dots, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (2.4, 2.4),
        8.0,
        DrawingKind::Bent,
        series_ink,
    );
    assert_no_key(dots, names);
}

#[test]
fn bent_dashes_that_are_not_square_are_no_key() {
    let (dots, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (6.4, 3.2),
        8.0,
        DrawingKind::Bent,
        series_ink,
    );
    assert_no_key(dots, names);
}

#[test]
fn radio_buttons_with_a_dot_in_the_chosen_one_are_no_key() {
    let (mut rings, names) = key_of(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        600.0,
        (6.4, 6.4),
        8.0,
        DrawingKind::Bent,
        |_| rgb(0.4, 0.4, 0.4),
    );
    rings.push(Drawing {
        ink: rgb(0.1, 0.3, 0.8),
        ..shape(DrawingKind::Bent, (601.5, 635.5, 604.9, 638.9))
    });
    assert_no_key(rings, names);
}

#[test]
fn data_points_with_no_labels_beside_them_are_no_key() {
    let points: Vec<Drawing> = (0..12)
        .map(|at| {
            let x = 120.0 + 25.0 * at as f64;
            Drawing {
                ink: series_ink(at),
                ..shape(DrawingKind::Bent, (x, 600.0, x + 6.0, 606.0))
            }
        })
        .collect();
    let (mut drawings, lines) = bars_with_ticks();
    drawings.extend(points);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(!rest.is_empty() || !figure.is_empty());
    assert!(!figure.contains(&"Sales".to_string()), "{figure:?}");
}

#[test]
fn a_key_of_dots_among_a_thousand_data_points_is_found() {
    let (mut drawings, mut lines) = bars_with_ticks();
    for at in 0..1000 {
        let (x, y) = (
            120.0 + (at % 40) as f64 * 5.0,
            420.0 + (at / 40) as f64 * 5.0,
        );
        drawings.push(Drawing {
            ink: series_ink(at),
            ..shape(DrawingKind::Bent, (x, y, x + 3.0, y + 3.0))
        });
    }
    let (dots, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Bent,
    );
    drawings.extend(dots);
    lines.extend(names);
    let (figure, _) = detect_all(&drawings, lines);
    assert_eq!(
        figure[figure.len() - 3..],
        ["Sales", "Costs", "Profit"],
        "{figure:?}"
    );
}

#[test]
fn a_data_point_painted_under_a_key_beside_a_label_is_not_its_dot() {
    let (mut drawings, mut lines) = bars_with_ticks();
    drawings.push(Drawing {
        ink: series_ink(3),
        ..shape(DrawingKind::Bent, (570.0, 648.0, 576.0, 654.0))
    });
    let (dots, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Bent,
    );
    drawings.extend(dots);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(
        figure[figure.len() - 3..],
        ["Sales", "Costs", "Profit"],
        "{figure:?}"
    );
}

#[test]
fn finding_keys_among_data_points_counts_work_in_proportion_to_the_points() {
    let count = |points: usize| -> u64 {
        let drawings: Vec<Drawing> = (0..points)
            .map(|at| {
                let (x, y) = (
                    50.0 + (at % 100) as f64 * 5.0,
                    100.0 + (at / 100) as f64 * 5.0,
                );
                Drawing {
                    ink: series_ink(at),
                    ..shape(DrawingKind::Bent, (x, y, x + 3.0, y + 3.0))
                }
            })
            .collect();
        let lines = vec![label(0.0, 50.0, 8.0, "Axis")];
        crate::work::measure(|| super::legends::find(&drawings, &lines, 8.0)).1
    };
    assert!(
        count(2000) <= 2 * count(1000) + 64,
        "{} {}",
        count(1000),
        count(2000)
    );
}

#[test]
fn boxes_that_do_not_stack_at_a_steady_pitch_are_no_key() {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (swatches, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 590.0), (0.0, 560.0)],
        600.0,
        8.0,
        DrawingKind::Solid,
    );
    drawings.extend(swatches);
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert_eq!(rest, ["Profit", "Taxes"]);
    assert!(figure.contains(&"Costs".to_string()), "{figure:?}");
}

#[test]
fn finding_keys_counts_work_in_proportion_to_the_boxes() {
    let count = |rows: usize| -> u64 {
        let baselines: Vec<(f64, f64)> = (0..rows)
            .map(|at| (0.0, 700.0 - 15.0 * at as f64))
            .collect();
        let mut drawings = Vec::new();
        let mut lines = Vec::new();
        for column in 0..4 {
            let (boxes, mut names) = key(
                &baselines,
                50.0 + 120.0 * column as f64,
                8.0,
                DrawingKind::Solid,
            );
            drawings.extend(boxes);
            lines.append(&mut names);
        }
        let (found, counted) =
            crate::work::measure(|| super::legends::find(&drawings, &lines, 8.0));
        assert_eq!(found.len(), 4);
        counted
    };
    assert!(
        count(40) <= 2 * count(20) + 64,
        "{} {}",
        count(20),
        count(40)
    );
}

fn curve(kind: DrawingKind, slants: usize, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> Drawing {
    Drawing {
        slants,
        ..shape(kind, (x0, y0, x1, y1))
    }
}

fn chart_frame() -> (Vec<Drawing>, Vec<Line>) {
    let mut drawings = vec![
        shape(DrawingKind::Straight, (100.0, 400.0, 400.0, 400.5)),
        shape(DrawingKind::Straight, (100.0, 400.0, 100.5, 600.0)),
    ];
    let mut lines = Vec::new();
    for at in 0..5 {
        let x = 100.0 + 60.0 * at as f64;
        drawings.push(shape(DrawingKind::Straight, (x, 396.0, x + 0.5, 400.0)));
        lines.push(label(x - 3.0, 385.0, 8.0, &format!("{at}")));
        let y = 400.0 + 50.0 * at as f64;
        drawings.push(shape(DrawingKind::Straight, (96.0, y, 100.0, y + 0.5)));
        lines.push(label(80.0, y - 3.0, 8.0, &format!("{}", 5 * at)));
    }
    (drawings, lines)
}

fn series_spans() -> [(f64, f64, f64, f64); 3] {
    [
        (110.0, 410.0, 390.0, 470.0),
        (110.0, 450.0, 390.0, 540.0),
        (110.0, 500.0, 390.0, 590.0),
    ]
}

#[test]
fn several_curves_over_one_span_are_a_chart_and_not_a_strip() {
    let (mut drawings, lines) = chart_frame();
    for span in series_spans() {
        drawings.push(curve(DrawingKind::Bent, 5, span));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.contains(&"20".to_string()), "{figure:?}");
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn several_areas_over_one_span_are_a_chart_and_not_a_strip() {
    let (mut drawings, lines) = chart_frame();
    for span in series_spans() {
        drawings.push(curve(DrawingKind::Bent, 4, span));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.contains(&"20".to_string()), "{figure:?}");
    assert!(rest.is_empty(), "{rest:?}");
}

fn text_line(words: &str) -> Line {
    label(150.0, 500.0, 10.0, words)
}

#[test]
fn a_radical_on_a_word_is_no_curve() {
    let word = text_line("bonjour");
    let radical = curve(DrawingKind::Bent, 3, (152.0, 499.0, 160.0, 508.0));
    assert_eq!(Cluster::of(&radical, &[]).curves, 1);
    assert_eq!(Cluster::of(&radical, &[word]).curves, 0);
}

#[test]
fn a_path_through_the_band_of_a_line_is_a_series() {
    let word = text_line("bonjour");
    let series = curve(DrawingKind::Bent, 5, (152.0, 480.0, 300.0, 530.0));
    assert_eq!(Cluster::of(&series, &[word]).curves, 1);
}

#[test]
fn a_flat_series_across_a_plot_off_every_line_is_a_curve() {
    let (mut drawings, mut lines) = chart_frame();
    for span in series_spans() {
        let flat = (span.0, span.1, span.2, span.1 + 6.0);
        drawings.push(curve(DrawingKind::Bent, 8, flat));
    }
    lines.push(label(500.0, 300.0, 10.0, "elsewhere"));
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.contains(&"20".to_string()), "{figure:?}");
    assert!(rest.contains(&"elsewhere".to_string()), "{rest:?}");
}

#[test]
fn bent_boxes_over_one_span_with_no_run_of_slants_stay_a_strip() {
    let (mut drawings, lines) = chart_frame();
    for span in series_spans() {
        drawings.push(curve(DrawingKind::Bent, 2, span));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.is_empty(), "{figure:?}");
    assert_eq!(rest.len(), 10, "{rest:?}");
}

#[test]
fn a_table_with_rulings_across_its_width_is_no_figure() {
    let mut drawings = Vec::new();
    let mut lines = Vec::new();
    for row in 0..4 {
        let y = 600.0 - 20.0 * row as f64;
        drawings.push(shape(DrawingKind::Straight, (100.0, y, 400.0, y + 0.5)));
        drawings.push(shape(DrawingKind::Solid, (100.0, y - 18.0, 400.0, y - 1.0)));
        for (at, word) in ["Name", "Qty", "Cost"].into_iter().enumerate() {
            lines.push(label(110.0 + 100.0 * at as f64, y - 14.0, 8.0, word));
        }
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.is_empty(), "{figure:?}");
    assert_eq!(rest.len(), 12, "{rest:?}");
}

#[test]
fn stacked_underlines_are_no_figure() {
    let mut drawings = Vec::new();
    let mut lines = Vec::new();
    for row in 0..4 {
        let y = 600.0 - 20.0 * row as f64;
        drawings.push(shape(
            DrawingKind::Straight,
            (100.0, y - 2.0, 400.0, y - 1.5),
        ));
        lines.push(label(100.0, y, 8.0, "Sign"));
        lines.push(label(250.0, y, 8.0, "Date"));
    }
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(figure.is_empty(), "{figure:?}");
    assert_eq!(rest.len(), 8, "{rest:?}");
}

fn line_key(inks: [Ink; 3]) -> (Vec<Drawing>, Vec<Line>) {
    let mut drawings = Vec::new();
    let mut lines = Vec::new();
    for (at, name) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
        let baseline = 560.0 - 12.0 * at as f64;
        drawings.push(Drawing {
            ink: inks[at],
            ..shape(
                DrawingKind::Straight,
                (300.0, baseline + 3.0, 320.0, baseline + 3.0),
            )
        });
        lines.push(label(326.0, baseline, 8.0, name));
    }
    (drawings, lines)
}

fn curves_with_key(inks: [Ink; 3]) -> (Vec<String>, Vec<String>) {
    let (mut drawings, mut lines) = chart_frame();
    for span in series_spans() {
        drawings.push(curve(DrawingKind::Bent, 5, span));
    }
    let (marks, names) = line_key(inks);
    drawings.extend(marks);
    lines.extend(names);
    detect_all(&drawings, lines)
}

#[test]
fn a_key_of_short_lines_comes_after_the_labels_of_its_chart() {
    let (figure, rest) = curves_with_key([series_ink(0), series_ink(1), series_ink(2)]);
    assert!(rest.is_empty(), "{rest:?}");
    let tail = figure.len() - 3;
    assert_eq!(figure[tail..], ["Alpha", "Beta", "Gamma"], "{figure:?}");
}

#[test]
fn dashes_of_one_color_beside_text_are_no_key() {
    let (figure, rest) = curves_with_key([series_ink(0); 3]);
    assert!(rest.is_empty(), "{rest:?}");
    let tail = figure.len() - 3;
    assert_ne!(figure[tail..], ["Alpha", "Beta", "Gamma"], "{figure:?}");
}

fn polyline(points: &[(f64, f64)]) -> String {
    let mut path = String::new();
    for (at, (x, y)) in points.iter().enumerate() {
        path += &format!("{x:.3} {y:.3} {}\n", if at == 0 { "m" } else { "l" });
    }
    path + "h S\n"
}

fn rounded_box(left: f64, bottom: f64, (width, height): (f64, f64), radius: f64) -> String {
    let corners = [
        (left + width - radius, bottom + radius, -90.0),
        (left + width - radius, bottom + height - radius, 0.0),
        (left + radius, bottom + height - radius, 90.0),
        (left + radius, bottom + radius, 180.0),
    ];
    let mut points = Vec::new();
    for (cx, cy, from) in corners {
        for step in 0..=4 {
            let angle = (from + 22.5 * step as f64).to_radians();
            points.push((cx + radius * angle.cos(), cy + radius * angle.sin()));
        }
    }
    polyline(&points)
}

fn polygon_circle(cx: f64, cy: f64, radius: f64) -> String {
    let points: Vec<(f64, f64)> = (0..24)
        .map(|at| {
            let angle = (7.5 + 15.0 * at as f64).to_radians();
            (cx + radius * angle.cos(), cy + radius * angle.sin())
        })
        .collect();
    polyline(&points)
}

fn labels_of_strip() -> String {
    let mut content = String::new();
    for (at, year) in ["2019", "2020", "2021"].into_iter().enumerate() {
        content += &text(120.0 + 100.0 * at as f64, 470.0, 8.0, year);
    }
    for (at, tick) in ["0", "50", "100", "150"].into_iter().enumerate() {
        content += &text(80.0, 480.0 + 25.0 * at as f64, 8.0, tick);
    }
    content
}

fn assert_strip(shapes: impl Iterator<Item = String>) {
    let drawn = String::from("0 G 1 w\n") + &shapes.collect::<String>() + &labels_of_strip();
    assert_eq!(read(&drawn), read(&labels_of_strip()));
}

#[test]
fn a_strip_of_rounded_boxes_drawn_as_polylines_is_no_figure() {
    assert_strip(
        (0..3).map(|at| rounded_box(100.0 + 100.0 * at as f64, 490.0, (100.0, 60.0), 12.0)),
    );
}

#[test]
fn a_strip_of_circles_drawn_as_polygons_is_no_figure() {
    assert_strip((0..3).map(|at| polygon_circle(150.0 + 100.0 * at as f64, 520.0, 52.0)));
}

fn outlined_key(edge_first: bool) -> Vec<String> {
    let (mut drawings, mut lines) = bars_with_ticks();
    let (fills, names) = key(
        &[(0.0, 650.0), (0.0, 635.0), (0.0, 620.0)],
        565.0,
        8.0,
        DrawingKind::Bent,
    );
    for fill in fills {
        let edge = Drawing {
            ink: Ink::BLACK,
            filled: false,
            ..fill
        };
        if edge_first {
            drawings.extend([edge, fill]);
        } else {
            drawings.extend([fill, edge]);
        }
    }
    lines.extend(names);
    let (figure, rest) = detect_all(&drawings, lines);
    assert!(rest.is_empty(), "{rest:?}");
    figure
}

#[test]
fn a_key_of_filled_dots_with_a_black_edge_painted_after_is_one_legend() {
    let figure = outlined_key(false);
    assert_eq!(
        figure[figure.len() - 3..],
        ["Sales", "Costs", "Profit"],
        "{figure:?}"
    );
}

#[test]
fn a_key_of_filled_dots_with_a_black_edge_painted_before_is_one_legend() {
    let figure = outlined_key(true);
    assert_eq!(
        figure[figure.len() - 3..],
        ["Sales", "Costs", "Profit"],
        "{figure:?}"
    );
}

#[test]
fn free_images_are_picked_among_those_that_clear_the_text_before_the_cap() {
    let mut images: Vec<Drawing> = (0..super::MAX_OBSTACLES + 5)
        .map(|at| shape(DrawingKind::Image, (0.0, 0.0, 200.0 + at as f64, 200.0)))
        .collect();
    images.push(shape(DrawingKind::Image, (400.0, 400.0, 420.0, 420.0)));
    let page = Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 1_000.0,
        y1: 1_000.0,
    };
    let drawn = Drawn {
        drawings: &images,
        page,
    };
    let held = [Rect {
        x0: 50.0,
        y0: 50.0,
        x1: 100.0,
        y1: 60.0,
    }];
    let found = super::free_images(&drawn, &held, &[], vec![10.0]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].x0, 400.0);
}
