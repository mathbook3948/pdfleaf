use pdfleaf::Document;

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>";

fn pdf_drawing(content: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        PAGE.to_string(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut file = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(file.len());
        file += &format!("{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let table = file.len();
    file += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        file += &format!("{offset:010} 00000 n \n");
    }
    file += &format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
        objects.len() + 1
    );
    file.into_bytes()
}

fn shade(x: f64, y: f64, width: f64, height: f64, gray: f64) -> String {
    format!("{gray} g {x} {y} {width} {height} re f\n0 g\n")
}

fn text(x: f64, y: f64, size: f64, words: &str) -> String {
    format!("BT /F1 {size} Tf {x} {y} Td ({words}) Tj ET\n")
}

fn read(content: &str) -> String {
    let document = Document::from_bytes(pdf_drawing(content)).unwrap();
    let markdown = document.markdown(..).unwrap();
    markdown
        .strip_prefix("<!-- page 1 -->\n\n")
        .unwrap_or(&markdown)
        .to_string()
}

fn zebra_rows() -> Vec<(&'static str, [&'static str; 2])> {
    vec![
        ("Item", ["What it covers", ""]),
        (
            "Fees",
            [
                "The fees we charge for opening",
                "and keeping the account active",
            ],
        ),
        (
            "Limits",
            [
                "The most you can send in one",
                "day to another bank account",
            ],
        ),
        (
            "Refunds",
            [
                "How long a refund takes to reach",
                "your account after we agree",
            ],
        ),
        (
            "Support",
            [
                "How to reach us by phone or",
                "by mail if something goes wrong",
            ],
        ),
        (
            "Closing",
            [
                "What happens to your money when",
                "you decide to close the account",
            ],
        ),
    ]
}

fn zebra_table(shaded: bool) -> String {
    let rows = zebra_rows();
    let mut content = String::new();
    let mut top = 700.0;
    let mut tops = Vec::new();
    for (index, (_, lines)) in rows.iter().enumerate() {
        let count = lines.iter().filter(|line| !line.is_empty()).count();
        let height = 14.0 * count as f64 + 10.0;
        tops.push((top, height));
        if shaded && index % 2 == 1 {
            content += &shade(60.0, top - height + 11.0, 380.0, height, 0.88);
        }
        top -= height;
    }
    for ((label, lines), (top, _)) in rows.iter().zip(tops) {
        content += &text(72.0, top, 10.0, label);
        for (line, text_line) in lines.iter().enumerate() {
            content += &text(170.0, top - 14.0 * line as f64, 10.0, text_line);
        }
    }
    content
}

#[test]
fn shaded_rows_decide_where_a_wrapped_entry_of_a_table_ends() {
    let plain = read(&zebra_table(false));
    let zebra = read(&zebra_table(true));
    assert!(
        plain.contains(
            "| Limits | The most you can send in one |\n| | day to another bank account |"
        ),
        "{plain}"
    );
    assert_eq!(
        zebra,
        "| Item | What it covers |\n| --- | --- |\n\
| Fees | The fees we charge for opening and keeping the account active |\n\
| Limits | The most you can send in one day to another bank account |\n\
| Refunds | How long a refund takes to reach your account after we agree |\n\
| Support | How to reach us by phone or by mail if something goes wrong |\n\
| Closing | What happens to your money when you decide to close the account |\n"
    );
}

fn shaded_grid() -> String {
    let questions = [
        ("Question", "Answer"),
        (
            "What does the plan cover for a family?",
            "It covers every member of the household listed on the policy.",
        ),
        (
            "How long does a claim take to settle?",
            "Most claims are settled within two weeks of the form arriving.",
        ),
        (
            "Who can I call about a late payment?",
            "Call the help desk and ask for the billing team on duty.",
        ),
    ];
    let mut content = String::new();
    let mut top = 700.0;
    for (row, (question, answer)) in questions.iter().enumerate() {
        let height = if row == 0 { 24.0 } else { 40.0 };
        let gray = if row == 0 { 0.7 } else { 0.9 };
        content += &shade(66.0, top - height, 200.0, height, gray);
        content += &shade(266.0, top - height, 260.0, height, gray + 0.05);
        for (x, words) in [(72.0, question), (272.0, answer)] {
            let split = words.len() / 2;
            let cut = words[split..]
                .find(' ')
                .map_or(words.len(), |at| split + at);
            content += &text(x, top - 14.0, 9.0, &words[..cut]);
            content += &text(x, top - 26.0, 9.0, words[cut..].trim());
        }
        top -= height;
    }
    content
}

#[test]
fn shaded_cells_that_share_their_edges_make_a_table() {
    let markdown = read(&shaded_grid());
    assert!(
        markdown.starts_with("| Question | Answer |\n| --- | --- |\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains(
            "| What does the plan cover for a family? | It covers every member of the household listed on the policy. |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn the_same_cells_without_shading_are_not_a_table() {
    let content: String = shaded_grid()
        .lines()
        .filter(|line| !line.ends_with("re f"))
        .map(|line| format!("{line}\n"))
        .collect();
    let markdown = read(&content);
    assert!(!markdown.contains('|'), "{markdown}");
}

fn body_rows() -> String {
    let rows = [
        ("Fruit", "Origin", "Price"),
        ("Apple", "Chile", "1.20"),
        ("Pear", "Peru", "2.50"),
        ("Plum", "Spain", "3.10"),
        ("Kiwi", "Italy", "4.00"),
    ];
    let mut content = String::new();
    for (index, (first, second, third)) in rows.iter().enumerate() {
        let y = 700.0 - 20.0 * index as f64;
        content += &text(72.0, y, 11.0, first);
        content += &text(200.0, y, 11.0, second);
        content += &text(330.0, y, 11.0, third);
    }
    content
}

#[test]
fn a_shaded_header_row_over_an_aligned_body_is_the_header_of_one_table() {
    let content = shade(66.0, 695.0, 330.0, 20.0, 0.8) + &body_rows();
    assert_eq!(
        read(&content),
        "| Fruit | Origin | Price |\n| --- | --- | --- |\n\
| Apple | Chile | 1.20 |\n| Pear | Peru | 2.50 |\n| Plum | Spain | 3.10 |\n| Kiwi | Italy | 4.00 |\n"
    );
}

fn paragraph() -> String {
    text(72.0, 700.0, 11.0, "Note")
        + &text(
            72.0,
            680.0,
            11.0,
            "This is a boxed paragraph of ordinary prose that",
        )
        + &text(
            72.0,
            665.0,
            11.0,
            "wraps over several lines inside the shaded box and",
        )
        + &text(72.0, 650.0, 11.0, "is not a table of any kind at all.")
}

#[test]
fn a_shaded_box_around_a_paragraph_is_not_a_table() {
    let markdown = read(&(shade(66.0, 600.0, 330.0, 120.0, 0.9) + &paragraph()));
    assert!(!markdown.contains('|'), "{markdown}");
    assert!(
        markdown.contains("is not a table of any kind at all."),
        "{markdown}"
    );
}

#[test]
fn a_shaded_page_background_is_not_a_table() {
    let markdown = read(&(shade(0.0, 0.0, 612.0, 792.0, 0.95) + &paragraph()));
    assert!(!markdown.contains('|'), "{markdown}");
}

#[test]
fn a_shaded_page_background_leaves_a_table_on_it_as_it_was() {
    let content = shade(0.0, 0.0, 612.0, 792.0, 0.95) + &body_rows();
    assert_eq!(read(&content), read(&body_rows()));
}

const BODY: [&str; 4] = [
    "Our team grew fast this",
    "year and shipped three",
    "products to customers",
    "in new markets.",
];

fn panels(ruled: bool) -> String {
    let mut content = String::new();
    let origins = [(36.0, 400.0), (306.0, 400.0), (36.0, 130.0), (306.0, 130.0)];
    for (index, (x, y)) in origins.into_iter().enumerate() {
        if ruled {
            content += &format!("0 G 1 w {x} {y} 270 270 re S\n");
        } else {
            content += &shade(x, y, 270.0, 270.0, 0.85 + 0.03 * index as f64);
        }
        content += &text(x + 12.0, y + 240.0, 14.0, &format!("Section {}", index + 1));
        for (line, words) in BODY.iter().enumerate() {
            content += &text(x + 12.0, y + 210.0 - 14.0 * line as f64, 10.0, words);
        }
    }
    content
}

fn read_panels() -> String {
    let paragraph = BODY.join(" ");
    (1..=4)
        .map(|section| format!("# Section {section}\n\n{paragraph}\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn shaded_panels_of_headed_paragraphs_are_read_one_by_one() {
    assert_eq!(read(&panels(false)), read_panels());
}

#[test]
fn ruled_panels_of_headed_paragraphs_are_read_one_by_one() {
    assert_eq!(read(&panels(true)), read_panels());
}

#[test]
fn ruled_cards_of_a_heading_over_two_lines_are_read_one_by_one() {
    let mut content = String::new();
    for (index, (x, y)) in [(36.0, 400.0), (306.0, 400.0), (36.0, 300.0), (306.0, 300.0)]
        .into_iter()
        .enumerate()
    {
        content += &format!("0 G 1 w {x} {y} 270 100 re S\n");
        content += &text(x + 12.0, y + 70.0, 14.0, &format!("Card {}", index + 1));
        content += &text(x + 12.0, y + 45.0, 10.0, "Keeps every plan in one place");
        content += &text(x + 12.0, y + 31.0, 10.0, "and shows it to the whole team.");
    }
    let markdown = read(&content);
    assert!(!markdown.contains('|'), "{markdown}");
    for card in 1..=4 {
        assert!(markdown.contains(&format!("Card {card}")), "{markdown}");
    }
}

#[test]
fn a_ruled_table_with_short_names_and_wrapped_descriptions_stays_a_table() {
    let mut content = String::new();
    let rows = [("Fees", 0), ("Limits", 1), ("Refunds", 2)];
    for (index, (name, _)) in rows.iter().enumerate() {
        let top = 700.0 - 60.0 * index as f64;
        content += &format!("0 G 1 w 60 {} 120 60 re S\n", top - 50.0);
        content += &format!("0 G 1 w 180 {} 260 60 re S\n", top - 50.0);
        content += &text(70.0, top - 10.0, 10.0, name);
        for (line, words) in BODY[..3].iter().enumerate() {
            content += &text(190.0, top - 10.0 - 14.0 * line as f64, 10.0, words);
        }
    }
    let markdown = read(&content);
    assert!(
        markdown.contains(
            "| Limits | Our team grew fast this year and shipped three products to customers |"
        ),
        "{markdown}"
    );
}
