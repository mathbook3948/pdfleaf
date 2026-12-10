use crate::Document;
use crate::hostile::with_content;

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
        chart += &text(left - 20.0, bottom + 50.0 * at as f64 - 3.0, 8.0, tick);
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
         150 140 100 100 60 50 0 2019 2020 2021"
    );
}

#[test]
fn the_labels_of_a_chart_are_no_heading_even_in_a_large_size() {
    let content = paragraph(72.0, 700.0, &FIRST)
        + &bar_chart(360.0, 560.0)
        + &text(380.0, 735.0, 18.0, "Yield");
    let markdown = read(&content);
    assert!(!markdown.contains('#'), "{markdown}");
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
    let chart = "40 20 0 Mon Tue Wed Thu Fri";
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
         Source Cache pull push Reader"
    );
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
