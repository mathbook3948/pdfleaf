use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn page_markdown(document: &pdfleaf::Document, index: usize) -> String {
    let markdown = document.markdown(index..=index).unwrap();
    let marker = format!("<!-- page {} -->\n", index + 1);
    let body = markdown.strip_prefix(&marker).unwrap();
    body.strip_prefix('\n').unwrap_or(body).to_string()
}

#[test]
fn a_report_keeps_its_headings_lists_and_reading_order() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    assert_eq!(document.page_count(), 2);
    let markdown = page_markdown(&document, 0);
    assert!(markdown.starts_with("# Quarterly Report\n"), "{markdown}");
    assert!(markdown.contains("## Findings\n"), "{markdown}");
    assert!(
        markdown.contains("- The first finding, written plainly.\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n1. Open the file.\n2. Read the pages."),
        "{markdown}"
    );
    assert!(
        page_markdown(&document, 1).contains("Page two starts here"),
        "second page"
    );
}

#[test]
fn two_columns_read_down_each_column() {
    let document = pdfleaf::Document::open(fixture("two-columns.pdf")).unwrap();
    let text = page_markdown(&document, 0);
    let left = text.find("Left column first paragraph").unwrap();
    let left_last = text.find("Left column last paragraph").unwrap();
    let right = text.find("Right column first paragraph").unwrap();
    assert!(left < left_last && left_last < right, "{text}");
}

#[test]
fn a_whole_document_is_one_markdown_string_with_page_markers() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    assert!(markdown.starts_with("<!-- page 1 -->\n"), "{markdown}");
    assert!(markdown.contains("\n<!-- page 2 -->\n"), "{markdown}");
}

#[test]
fn every_heading_of_the_report_is_marked_up() {
    let document = pdfleaf::Document::open(fixture("report.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.contains("Numbered steps"), "{markdown}");
    let heading = markdown
        .lines()
        .find(|line| line.contains("Numbered steps"))
        .unwrap();
    assert!(heading.starts_with('#'), "{markdown}");
}

#[test]
fn wrapped_bullets_and_numbers_keep_their_markers() {
    let document = pdfleaf::Document::open(fixture("bullet-and-numbered-lists.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(
        markdown.contains("- Bullet one. This item is deliberately long"),
        "{markdown}"
    );
    assert!(markdown.contains("\n- Bullet two."), "{markdown}");
    assert!(markdown.contains("\n1. Numbered one."), "{markdown}");
    assert!(markdown.contains("\n2. Numbered two."), "{markdown}");
    assert!(markdown.contains("for the test."), "{markdown}");
}

#[test]
fn a_ruled_table_comes_out_as_a_github_table_after_its_paragraph() {
    let document = pdfleaf::Document::open(fixture("two-row-table.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert_eq!(
        markdown,
        "Table below.\n\n| Alpha | Beta | Gamma |\n| --- | --- | --- |\n| Delta | Epsilon | Zeta |\n"
    );
}

#[test]
fn a_table_without_rulings_is_found_from_its_aligned_text() {
    let document = pdfleaf::Document::open(fixture("table-without-rulings.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert_eq!(
        markdown,
        "# Regional Sales\n\nSales by region for the last quarter.\n\n| Region | Manager | Units |\n| --- | --- | --- |\n| North | Ada Lovelace | 1,200 |\n| South | Alan Turing | 950 |\n| East | Grace Hopper | 480 |\n| West | Edsger Dijkstra | 75 |\n\nFigures are preliminary and will be revised when the audit closes.\n"
    );
}

#[test]
fn three_columns_of_prose_read_down_each_column_and_are_not_a_table() {
    let document = pdfleaf::Document::open(fixture("three-columns-of-prose.pdf")).unwrap();
    assert_eq!(document.page_count(), 2);
    let text = document.markdown(..).unwrap();
    assert!(!text.contains('|'), "{text}");
    let order: Vec<usize> = [
        "Alpha paragraph",
        "Bravo paragraph",
        "Charlie paragraph",
        "Delta paragraph",
        "Echo paragraph",
        "Foxtrot paragraph",
        "Golf paragraph",
        "Hotel paragraph",
    ]
    .iter()
    .map(|marker| text.find(marker).unwrap())
    .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    let after_numbers = text.find("service has been extended").unwrap();
    assert!(
        text.find("Golf paragraph").unwrap() < after_numbers,
        "{text}"
    );
    assert!(
        after_numbers < text.find("Hotel paragraph").unwrap(),
        "{text}"
    );
}

#[test]
fn line_numbers_beside_a_transcript_are_left_out() {
    let document = pdfleaf::Document::open(fixture("line-numbered-transcript.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(!markdown.contains('|'), "{markdown}");
    assert!(
        markdown
            .split("\n\n")
            .all(|block| !block.chars().all(|char| char.is_ascii_digit())),
        "{markdown}"
    );
    assert!(
        markdown.contains("the witness said that he had walked along the river road toward the mill just after the church bell struck six"),
        "{markdown}"
    );
    assert!(
        markdown.ends_with("That is all I remember, he finished.\n"),
        "{markdown}"
    );
}

#[test]
fn a_table_of_phrases_in_lower_case_stays_a_table() {
    let document = pdfleaf::Document::open(fixture("table-of-lowercase-phrases.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert_eq!(
        markdown,
        "Lamp settings by mode.\n\n| Mode | Effect on the lamp | Default |\n| --- | --- | --- |\n| dusk | turns the lamp on at sunset | on |\n| night | dims the lamp to a low glow | low |\n| dawn | brightens the lamp before sunrise | off |\n| away | repeats the evening schedule daily | off |\n| guest | keeps the hall light on all night | on |\n| quiet | mutes the chime when it switches | on |\n"
    );
}

#[test]
fn a_bordered_table_with_a_spanning_header_keeps_the_text_around_it() {
    let document =
        pdfleaf::Document::open(fixture("bordered-table-with-colspan-header.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert_eq!(
        markdown,
        "Before the table.\n\n<table>\n<tr><th colspan=\"2\">Fruit prices</th><th>Unit</th></tr>\n<tr><td>Apple</td><td>1.20</td><td>kg</td></tr>\n<tr><td>Pear</td><td>2.50</td><td>kg</td></tr>\n</table>\n\nAfter the table.\n"
    );
}

#[test]
fn table_cells_of_two_lines_are_joined_with_a_space() {
    let document =
        pdfleaf::Document::open(fixture("bordered-table-with-two-line-cells.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert_eq!(
        markdown,
        "| Name | Address |\n| --- | --- |\n| Alice | 12 Oak Street Springfield |\n| Bob | 7 Pine Road Shelbyville |\n"
    );
}

#[test]
fn a_landscape_page_keeps_its_text() {
    let document = pdfleaf::Document::open(fixture("landscape-page.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.contains("Landscape"), "{markdown}");
    assert!(
        markdown.contains("plenty of text on a wide line to check the geometry handling."),
        "{markdown}"
    );
}

#[test]
fn a_page_with_rotate_keeps_its_text() {
    let document = pdfleaf::Document::open(fixture("rotated-90-page.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.contains("Bold Heading Here"), "{markdown}");
    assert!(
        markdown.contains("Body text follows the heading"),
        "{markdown}"
    );
}

#[test]
fn a_page_range_returns_exactly_those_pages() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    assert_eq!(document.page_count(), 5);
    let markdown = document.markdown(1..3).unwrap();
    assert!(markdown.starts_with("<!-- page 2 -->\n"), "{markdown}");
    assert!(markdown.contains("\n<!-- page 3 -->\n"), "{markdown}");
    assert!(markdown.contains("Chapter 2"), "{markdown}");
    assert!(markdown.contains("Chapter 3"), "{markdown}");
    for absent in [
        "<!-- page 1 -->",
        "<!-- page 4 -->",
        "Chapter 1",
        "Chapter 4",
    ] {
        assert!(!markdown.contains(absent), "{absent} in {markdown}");
    }
    assert_eq!(markdown.matches("<!-- page").count(), 2);
}

#[test]
fn a_chapter_heading_at_the_top_of_every_page_is_not_a_running_header() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    for number in 1..=5 {
        let heading = format!("# Chapter {number}\n");
        assert!(
            markdown.contains(&heading),
            "{heading} missing in {markdown}"
        );
    }
}

#[test]
fn a_range_past_the_end_is_out_of_range() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    for error in [
        document.markdown(99..).unwrap_err(),
        document.markdown(5..6).unwrap_err(),
        document.markdown(0..=5).unwrap_err(),
        document.markdown(..6).unwrap_err(),
    ] {
        assert_eq!(error.kind(), pdfleaf::ErrorKind::PageOutOfRange);
    }
    assert!(document.markdown(4..5).is_ok());
    assert!(document.markdown(4..).is_ok());
    assert_eq!(document.markdown(5..).unwrap(), "");
    assert_eq!(document.markdown(2..2).unwrap(), "");
}

#[test]
fn a_whole_range_equals_every_page_in_turn() {
    let document = pdfleaf::Document::open(fixture("five-pages.pdf")).unwrap();
    assert_eq!(
        document.markdown(..).unwrap(),
        document.markdown(0..document.page_count()).unwrap()
    );
}

#[test]
fn korean_accents_and_ligature_words_come_back_exactly() {
    let document = pdfleaf::Document::open(fixture("korean-accents-ligatures.pdf")).unwrap();
    let text = page_markdown(&document, 0);
    for expected in [
        "한국어 문장입니다. 안녕하세요.",
        "Café naïve résumé Zürich",
        "efficient",
        "fjord",
        "office",
        "fluffy waffle",
    ] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
}

#[test]
fn a_bold_heading_is_marked_up_and_the_body_is_not() {
    let document = pdfleaf::Document::open(fixture("bold-heading-and-body.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.starts_with("# Bold Heading Here\n"), "{markdown}");
    let body = markdown
        .lines()
        .find(|line| line.contains("Body text follows"))
        .unwrap();
    assert!(!body.starts_with('#'), "{markdown}");
}

const BODY_PARAGRAPHS: usize = 40;

fn numbered_paragraph_positions(text: &str) -> Vec<usize> {
    (1..=BODY_PARAGRAPHS)
        .map(|number| {
            text.find(&format!("Paragraph {number}. "))
                .unwrap_or_else(|| panic!("paragraph {number} is missing: {text}"))
        })
        .collect()
}

#[test]
fn a_document_leaves_out_its_running_header_and_page_numbers() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    assert_eq!(document.page_count(), 4);
    let markdown = document.markdown(..).unwrap();
    assert_eq!(
        markdown.matches("Quarterly Report").count(),
        1,
        "{markdown}"
    );
    let first_page = markdown.split("<!-- page 2 -->").next().unwrap();
    assert!(first_page.contains("Quarterly Report"), "{markdown}");
    let bare_numbers = markdown
        .lines()
        .filter(|line| line.trim().parse::<usize>().is_ok())
        .count();
    assert_eq!(bare_numbers, 0, "{markdown}");
    let positions = numbered_paragraph_positions(&markdown);
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{markdown}"
    );
}

#[test]
fn a_paragraph_across_a_page_break_is_not_interrupted_by_furniture() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    let marker = markdown.find("<!-- page 2 -->\n\n").unwrap();
    let before = markdown[..marker].trim_end();
    let after = markdown[marker + "<!-- page 2 -->\n\n".len()..].trim_start();
    assert!(before.ends_with("The quick survey"), "{before}");
    assert!(after.starts_with("of the quarter shows"), "{after}");
}

#[test]
fn a_page_alone_keeps_its_number_and_its_header() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    let markdown = page_markdown(&document, 1);
    assert!(markdown.starts_with("Quarterly Report\n"), "{markdown}");
    assert!(markdown.trim_end().ends_with('2'), "{markdown}");
}

#[test]
fn a_range_keeps_the_header_on_its_own_first_page_and_drops_the_numbers() {
    let document = pdfleaf::Document::open(fixture("running-header-and-page-numbers.pdf")).unwrap();
    let markdown = document.markdown(1..).unwrap();
    assert_eq!(
        markdown.matches("Quarterly Report").count(),
        1,
        "{markdown}"
    );
    assert!(
        markdown.starts_with("<!-- page 2 -->\n\nQuarterly Report"),
        "{markdown}"
    );
    assert!(!markdown.trim_end().ends_with('4'), "{markdown}");
}

#[test]
fn a_cover_year_at_the_bottom_stays() {
    let document = pdfleaf::Document::open(fixture("cover-with-year-at-bottom.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    assert!(markdown.contains("2024"), "{markdown}");
}

#[test]
fn words_that_read_as_numerals_at_page_bottoms_stay() {
    let document = pdfleaf::Document::open(fixture("numeral-words-at-page-bottoms.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    for word in ["mix", "CV", "MD", "DC"] {
        assert!(
            markdown.lines().any(|line| line == word),
            "{word}\n{markdown}"
        );
    }
}

#[test]
fn a_note_repeated_at_the_top_of_every_page_appears_once_on_the_first() {
    let document =
        pdfleaf::Document::open(fixture("note-repeated-at-top-of-every-page.pdf")).unwrap();
    let markdown = document.markdown(..).unwrap();
    let note = "Note: all figures are in thousands of dollars.";
    assert_eq!(markdown.matches(note).count(), 1, "{markdown}");
    let first_page = markdown.split("<!-- page 2 -->").next().unwrap();
    assert!(first_page.contains(note), "{markdown}");
}

fn text_at(x: u32, y: u32, text: &str) -> String {
    format!("BT /F1 10 Tf {x} {y} Td ({text}) Tj ET\n")
}

fn inline_pdf(pages: &[String]) -> Vec<u8> {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::new(),
        String::from("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ];
    let mut kids = Vec::new();
    for content in pages {
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
        let contents = objects.len();
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R /Resources << /Font << /F1 3 0 R >> >> >>"
        ));
        kids.push(format!("{} 0 R", objects.len()));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        kids.len()
    );
    let mut file = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.push_str(&format!("{} 0 obj\n{body}\nendobj\n", index + 1));
    }
    let xref_at = file.len();
    file.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        file.push_str(&format!("{offset:010} 00000 n \n"));
    }
    file.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    ));
    file.into_bytes()
}

fn numbered_pages(count: usize, number: impl Fn(usize) -> String) -> Vec<String> {
    (0..count)
        .map(|page| {
            let mut content = text_at(72, 600, &format!("Body text of page {page}."));
            content.push_str(&text_at(300, 50, &number(page)));
            content
        })
        .collect()
}

#[test]
fn a_table_header_repeated_on_every_page_is_the_header_of_the_one_table_the_pages_make() {
    let pages: Vec<String> = (0..5)
        .map(|page| {
            let mut content = text_at(72, 760, "Name");
            content.push_str(&text_at(250, 760, "Date"));
            content.push_str(&text_at(400, 760, "Amount"));
            for row in 0..4 {
                let y = 736 - row * 20;
                content.push_str(&text_at(72, y, &format!("Person {}", page * 4 + row)));
                content.push_str(&text_at(250, y, "2024-01-01"));
                content.push_str(&text_at(400, y, &format!("{}", (page * 4 + row) * 13)));
            }
            content
        })
        .collect();
    let document = pdfleaf::Document::from_bytes(inline_pdf(&pages)).unwrap();
    let markdown = document.markdown(..).unwrap();
    assert_eq!(
        markdown.matches("| Name | Date | Amount |").count(),
        1,
        "{markdown}"
    );
    assert!(!markdown.contains("# Name"), "{markdown}");
    assert!(markdown.contains("Person 19"), "{markdown}");
}

#[test]
fn a_source_line_right_below_an_unruled_table_stays_outside_its_last_row() {
    let mut content = String::new();
    let rows = [
        ("Country", "GDP", "Growth"),
        ("Korea", "1.7", "2.1%"),
        ("Japan", "4.2", "1.0%"),
        ("France", "3.0", "0.9%"),
    ];
    for (index, (name, gdp, growth)) in rows.iter().enumerate() {
        let y = 700 - index as u32 * 12;
        content.push_str(&text_at(72, y, name));
        content.push_str(&text_at(250, y, gdp));
        content.push_str(&text_at(400, y, growth));
    }
    content.push_str(&text_at(72, 652, "Source: OECD"));
    let document = pdfleaf::Document::from_bytes(inline_pdf(&[content])).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.contains("| France | 3.0 | 0.9% |"), "{markdown}");
    assert!(markdown.contains("\nSource: OECD"), "{markdown}");
    assert!(!markdown.contains("France Source"), "{markdown}");
}

#[test]
fn printed_numbers_that_start_past_the_first_page_are_all_dropped() {
    let pages = numbered_pages(7, |page| (page.saturating_sub(2)).to_string());
    let document = pdfleaf::Document::from_bytes(inline_pdf(&pages)).unwrap();
    let markdown = document.markdown(2..7).unwrap();
    let lines: Vec<&str> = markdown.lines().collect();
    assert!(
        lines.iter().all(|line| line.parse::<usize>().is_err()),
        "{markdown}"
    );
    assert!(markdown.contains("Body text of page 6."), "{markdown}");
}

#[test]
fn a_year_among_numbered_pages_stays_and_the_numbers_go() {
    let pages = numbered_pages(5, |page| {
        if page == 0 {
            "2024".into()
        } else {
            (page + 1).to_string()
        }
    });
    let document = pdfleaf::Document::from_bytes(inline_pdf(&pages)).unwrap();
    let markdown = document.markdown(..).unwrap();
    let lines: Vec<&str> = markdown.lines().collect();
    assert!(lines.contains(&"2024"), "{markdown}");
    for number in ["2", "3", "4", "5"] {
        assert!(!lines.contains(&number), "{number}\n{markdown}");
    }
}

#[test]
fn emphasis_and_web_links_are_kept_in_markdown() {
    let document = pdfleaf::Document::open(fixture("links-and-emphasis.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let expected = "# Links and emphasis\n\
\n\
Plain words then **bold words** and *italic words* and ***both together*** in one paragraph, \
with a [first link][1] and a second link, \
[which goes on for several words of text and so wraps onto the next line][2], \
before it ends.\n\
\n\
- Read the [list link][3] now.\n\
\n\
[1]: https://example.com/first\n\
[2]: https://example.com/second\n\
[3]: https://example.com/list\n";
    assert_eq!(markdown, expected);
}

#[test]
fn nested_and_lettered_lists_keep_their_levels() {
    let document = pdfleaf::Document::open(fixture("nested-lists.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let expected = "Shopping and plans\n\n\
- Groceries for the week\n  \
- Fruit and vegetables\n    \
- Apples from the market\n    \
- Pears from the garden\n  \
- Bread and dairy\n    \
1. Fresh bread from the bakery\n    \
2. Milk and butter\n\
- Hardware store\n\n\
The plan has three parts.\n\n\
- a. Choose the venue\n\
- b. Send the invitations\n\
- c. Order the food\n\n\
That ends the plan.\n";
    assert_eq!(markdown, expected);
}

#[test]
fn japanese_and_chinese_list_markers_make_lists_and_prose_stays_prose() {
    let document = pdfleaf::Document::open(fixture("cjk-list-markers.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let expected = "日本語の手順は次のとおりです。\n\n\
- ａ ねじ止め端子を使うこと。\n\
- ｂ ねじなし端子を使うこと。\n\
- ｃ 工具を用いずに接続すること。\n\n\
次に条件を示します。\n\n\
1. 第一の条件を満たすこと。\n\
2. 第二の条件を満たすこと。\n\
3. 第三の条件を満たすこと。\n\n\
続いて操作の順序です。\n\n\
- ① 電源を入れる。\n\
- ② 画面を確認する。\n\
- ③ 設定を保存する。\n\n\
買い物のメモです。\n\n\
- りんごを買う。\n\
- みかんを買う。\n\n\
一年は十二か月あります。\n\n\
中文说明如下。\n\n\
- 一、总则适用于所有部门。\n\
- 二、分则适用于各个部门。\n\
- 三、附则自公布之日起施行。\n\n\
下面是具体事项。\n\n\
- （一）新增发行股份。\n\
- （二）回购已发行股份。\n\n\
结尾只有一个①符号。\n";
    assert_eq!(markdown, expected);
}

#[test]
fn lists_of_different_marker_kinds_stay_apart_and_a_lone_circled_paragraph_stays_prose() {
    let document = pdfleaf::Document::open(fixture("mixed-list-marker-kinds.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let expected = "一は数の始まりであり、多くの文化で特別な意味を持つ。この段落は本文として続く文章である。\n\n\
二つ目の段落もまた漢数字で始まるが、これは目録ではなく普通の文である。\n\n\
次の記号①は本文中の参照であって、一つしかない。\n\n\
① だけで始まる段落がひとつだけある場合も本文である。\n\n\
- ① 最初の項目\n\
- ② 二番目の項目\n\
- ③ 三番目の項目\n\n\
* ａ 全角の項目一\n\
* ｂ 全角の項目二\n\n\
- 一、総則について述べる。\n\
- 二、定義について述べる。\n";
    assert_eq!(markdown, expected);
}

#[test]
fn a_list_that_restarts_skips_or_descends_keeps_the_numbers_of_its_source() {
    let document = pdfleaf::Document::open(fixture("list-marker-restarts.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let expected = "- ① 一つ目\n- ② 二つ目\n- ① また一つ目\n- ② また二つ目\n\n本文の段落。\n\n\
③ 逆順三\n\n② 逆順二\n\n① 逆順一\n\n本文の段落。\n\n\
1. one\n2. two\n\n1) again one\n2) again two\n\nBody text.\n\n\
3. three\n\n2) two\n\n1. one\n\nBody text.\n\n\
1. one\n2. two\n\n5) five\n6) six\n\nBody text.\n\n\
- a. letter one\n- b. letter two\n- i. roman one\n- ii. roman two\n\nBody text.\n";
    assert_eq!(markdown, expected);
}

const FOOTNOTES_PAGE_ONE: &str = "<!-- page 1 -->\n\
\n\
# Field Notes\n\
\n\
The survey covered six districts[^1] and every sample was labelled on site. \
Water was kept in sealed bottles and the reference formula was H<sub>2</sub>O throughout the trial.\n\
\n\
Readings were averaged over three days[^2] before they were entered in the log, \
and the log was checked twice.\n\
\n\
[^1]: Districts follow the 2019 boundary map.\n\
\n\
[^2]: Days with heavy rain were excluded from the average.\n";

const FOOTNOTES_PAGE_TWO: &str = "<!-- page 2 -->\n\
\n\
The second page reports the results of the follow-up visit[^3] \
and compares them with the first round of readings.\n\
\n\
Differences stayed small in every district[^4] and no sample was lost.\n\
\n\
[^3]: The follow-up took place in the spring.\n\
\n\
[^4]: Small means under two percent of the first reading.\n";

#[test]
fn footnotes_become_markdown_footnotes_and_a_subscript_keeps_its_place() {
    let document = pdfleaf::Document::open(fixture("footnotes.pdf")).unwrap();
    assert_eq!(
        document.markdown(..).unwrap(),
        format!("{FOOTNOTES_PAGE_ONE}\n{FOOTNOTES_PAGE_TWO}")
    );
}

#[test]
fn a_page_read_alone_numbers_its_footnotes_from_one() {
    let document = pdfleaf::Document::open(fixture("footnotes.pdf")).unwrap();
    let second = document.markdown(1..=1).unwrap();
    assert!(second.contains("visit[^1]"), "{second}");
    assert!(second.contains("\n[^1]: The follow-up"), "{second}");
}

fn text_run(size: u32, rise: i32, text: &str) -> String {
    format!("/F1 {size} Tf {rise} Ts ({text}) Tj ")
}

fn page_with_note(note: &str, footer: &str) -> String {
    let mut content = String::from("BT 72 600 Td ");
    content.push_str(&text_run(
        12,
        0,
        "A long enough sentence sets the size of the body text on this page",
    ));
    content.push_str(&text_run(7, 4, "1"));
    content.push_str(&text_run(12, 0, " and then it goes on."));
    content.push_str("ET\n");
    content.push_str(&format!("BT 72 50 Td /F1 8 Tf (1 {note}) Tj ET\n"));
    if !footer.is_empty() {
        content.push_str(&format!("BT 72 20 Td /F1 8 Tf ({footer}) Tj ET\n"));
    }
    content
}

#[test]
fn a_footnote_repeated_on_every_page_is_not_taken_for_a_running_footer() {
    let pages: Vec<String> = (0..3)
        .map(|_| page_with_note("Source: the annual survey.", ""))
        .collect();
    let document = pdfleaf::Document::from_bytes(inline_pdf(&pages)).unwrap();
    let markdown = document.markdown(..).unwrap();
    for label in 1..=3 {
        let definition = format!("[^{label}]: Source: the annual survey.\n");
        assert_eq!(markdown.matches(&definition).count(), 1, "{markdown}");
    }
}

#[test]
fn a_running_footer_set_small_is_still_dropped_beside_a_footnote() {
    let pages: Vec<String> = (0..3)
        .map(|page| page_with_note(&format!("Note of page {page}."), "Confidential report"))
        .collect();
    let document = pdfleaf::Document::from_bytes(inline_pdf(&pages)).unwrap();
    let markdown = document.markdown(..).unwrap();
    assert_eq!(
        markdown.matches("Confidential report").count(),
        1,
        "{markdown}"
    );
    for page in 0..3 {
        let note = format!("[^{}]: Note of page {page}.\n", page + 1);
        assert!(markdown.contains(&note), "{markdown}");
    }
}

#[test]
fn raised_text_with_no_footnote_on_its_page_renders_as_sup() {
    let content = format!(
        "BT 72 600 Td {}{}{}ET\n",
        text_run(12, 0, "E equals mc"),
        text_run(7, 4, "2"),
        text_run(12, 0, " in the famous formula.")
    );
    let document = pdfleaf::Document::from_bytes(inline_pdf(&[content])).unwrap();
    assert_eq!(
        document.markdown(..).unwrap(),
        "<!-- page 1 -->\n\nE equals mc<sup>2</sup> in the famous formula.\n"
    );
}

const LOREM: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor";

fn flush_wrapped_items(name: &str, markers: [&str; 3]) {
    let document = pdfleaf::Document::open(fixture(name)).unwrap();
    let markdown = page_markdown(&document, 0);
    let lines: Vec<&str> = markdown.lines().collect();
    assert_eq!(lines.len(), 5, "{markdown}");
    for (marker, line) in markers.iter().zip(&lines[..3]) {
        assert!(line.starts_with(&format!("{marker} {LOREM}")), "{markdown}");
        assert!(
            line.contains(" ut labore et dolore magna aliqua "),
            "{markdown}"
        );
    }
    assert_eq!(lines[3], "");
    assert_eq!(
        lines[4],
        "After the list comes a closing paragraph that is plain."
    );
}

#[test]
fn numbered_items_wrapped_flush_with_their_marker_stay_one_list() {
    flush_wrapped_items(
        "numbered-items-wrapped-flush-with-marker.pdf",
        ["1.", "2.", "3."],
    );
}

#[test]
fn lettered_items_wrapped_flush_with_their_marker_stay_one_list() {
    flush_wrapped_items(
        "lettered-items-wrapped-flush-with-marker.pdf",
        ["- a)", "- b)", "- c)"],
    );
}

#[test]
fn numbered_items_that_are_each_one_full_line_stay_a_list() {
    let document =
        pdfleaf::Document::open(fixture("numbered-items-each-one-full-line.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let lines: Vec<&str> = markdown.lines().collect();
    assert_eq!(lines.len(), 6, "{markdown}");
    for (index, line) in lines[..4].iter().enumerate() {
        assert_eq!(
            *line,
            format!("{}. {LOREM} incididun", index + 1),
            "{markdown}"
        );
    }
    assert_eq!(lines[4], "");
    assert_eq!(
        lines[5],
        "After the list comes a closing paragraph that is plain."
    );
}

#[test]
fn prose_lines_that_start_with_initials_stay_a_paragraph() {
    let document =
        pdfleaf::Document::open(fixture("prose-lines-starting-with-initials.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0),
        "A. Smith wrote the first draft of this report in the spring of that year and B. Jones \
         replied with a long list of questions about the method used.\n"
    );
}

#[test]
fn a_wrapped_line_that_starts_with_a_number_stays_in_its_paragraph() {
    let document = pdfleaf::Document::open(fixture("prose-wrapped-before-a-number.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0),
        "The committee met on several occasions and the vote was finally recorded on page 3. \
         The result was then published for everyone to read in the annual bulletin.\n"
    );
}

#[test]
fn files_locked_only_by_an_owner_password_read_like_the_plain_file() {
    let plain = pdfleaf::Document::open(fixture("bold-heading-and-body.pdf"))
        .unwrap()
        .markdown(..)
        .unwrap();
    for name in [
        "encrypted-rc4-40.pdf",
        "encrypted-rc4-128.pdf",
        "encrypted-aes-128.pdf",
        "encrypted-aes-256.pdf",
    ] {
        let document = pdfleaf::Document::open(fixture(name)).unwrap();
        assert_eq!(document.markdown(..).unwrap(), plain, "{name}");
    }
}

#[test]
fn files_with_a_user_password_and_an_empty_owner_password_read_like_the_plain_file() {
    let plain = pdfleaf::Document::open(fixture("bold-heading-and-body.pdf"))
        .unwrap()
        .markdown(..)
        .unwrap();
    for name in [
        "encrypted-empty-owner-password-rc4-40.pdf",
        "encrypted-empty-owner-password-rc4-r3-40.pdf",
        "encrypted-empty-owner-password-rc4-128.pdf",
        "encrypted-empty-owner-password-aes-128.pdf",
        "encrypted-empty-owner-password-aes-256.pdf",
    ] {
        let document = pdfleaf::Document::open(fixture(name)).unwrap();
        assert_eq!(document.markdown(..).unwrap(), plain, "{name}");
    }
}

#[test]
fn an_encrypted_file_with_object_streams_reads_like_the_plain_file() {
    let plain = pdfleaf::Document::open(fixture("two-columns.pdf"))
        .unwrap()
        .markdown(..)
        .unwrap();
    let document =
        pdfleaf::Document::open(fixture("encrypted-aes-256-object-streams.pdf")).unwrap();
    assert_eq!(document.markdown(..).unwrap(), plain);
}

#[test]
fn a_file_that_needs_a_user_password_is_refused_as_encrypted() {
    let error = pdfleaf::Document::open(fixture("encrypted-with-user-password.pdf")).unwrap_err();
    assert_eq!(error.kind(), pdfleaf::ErrorKind::Encrypted);
}

#[test]
fn a_stream_with_its_own_crypt_filter_reads_like_the_plain_file() {
    let plain = pdfleaf::Document::open(fixture("bold-heading-and-body.pdf"))
        .unwrap()
        .markdown(..)
        .unwrap();
    let document =
        pdfleaf::Document::open(fixture("encrypted-stream-with-its-own-crypt-filter.pdf")).unwrap();
    assert_eq!(document.markdown(..).unwrap(), plain);
}

#[test]
fn a_type3_font_whose_glyph_names_carry_their_codes_reads_as_text() {
    let document = pdfleaf::Document::open(fixture("type3-glyph-names-carry-codes.pdf")).unwrap();
    assert_eq!(page_markdown(&document, 0).trim(), "Ideology as ritual");
}

#[test]
fn a_composite_truetype_font_without_to_unicode_reads_through_its_cmap() {
    let document =
        pdfleaf::Document::open(fixture("identity-h-truetype-without-to-unicode.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0).trim(),
        "Faktura sprzeda\u{17C}y 2021"
    );
}

#[test]
fn a_cff_font_without_an_encoding_entry_reads_through_its_own_encoding() {
    let document =
        pdfleaf::Document::open(fixture("cff-glyph-names-without-encoding.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0).trim(),
        "\u{416}\u{443}\u{440}\u{43D}\u{430}\u{43B}"
    );
}

#[test]
fn text_in_a_layer_the_file_hides_by_default_is_left_out() {
    let document = pdfleaf::Document::open(fixture("optional-content-hidden-layer.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(
        markdown.contains("The visible layer says the report is final."),
        "{markdown}"
    );
    assert!(
        markdown.contains("A second visible paragraph follows the hidden one."),
        "{markdown}"
    );
    assert!(!markdown.contains("hidden layer"), "{markdown}");
    assert!(!markdown.contains("confidential"), "{markdown}");
}

#[test]
fn legacy_cmaps_without_to_unicode_give_the_text_of_their_character_collection() {
    let document = pdfleaf::Document::open(fixture("legacy-cmaps-without-to-unicode.pdf")).unwrap();
    let text = page_markdown(&document, 0);
    for expected in ["你好世界", "日本語のテキスト", "한국어", "中文字"] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
}

#[test]
fn an_adobe_ordering_gives_the_text_of_identity_encoded_identifiers() {
    let document =
        pdfleaf::Document::open(fixture("identity-h-with-adobe-japan1-ordering.pdf")).unwrap();
    assert!(page_markdown(&document, 0).contains("あいうえお"));
}

#[test]
fn vertical_columns_read_top_to_bottom_and_right_to_left() {
    let document = pdfleaf::Document::open(fixture("vertical-columns.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0),
        "古池や蛙飛びこむ水の音\n\n春の海終日のたりのたりかな\n\nVertical text sample\n"
    );
}

#[test]
fn vertical_text_set_glyph_by_glyph_in_a_horizontal_font_reads_as_columns() {
    let document = pdfleaf::Document::open(fixture("vertical-set-glyph-by-glyph.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0),
        "古池や、蛙飛びこむ。\n\n春の海、終日のたりのたりかな。\n\n横書きの行\n\nVertical text sample\n"
    );
}

#[test]
fn heading_levels_are_the_same_on_every_page_of_a_document() {
    let document = pdfleaf::Document::open(fixture("headings-across-pages.pdf")).unwrap();
    assert_eq!(document.page_count(), 3);
    let markdown = document.markdown(..).unwrap();
    let headings: Vec<&str> = markdown
        .lines()
        .filter(|line| line.starts_with('#') || line.starts_with("<!--"))
        .collect();
    assert_eq!(
        headings,
        [
            "<!-- page 1 -->",
            "# Annual Field Report",
            "## Northern District",
            "### Methods",
            "<!-- page 2 -->",
            "## Southern District",
            "### Findings",
            "<!-- page 3 -->",
            "### Appendix Notes",
        ],
        "{markdown}"
    );
}

#[test]
fn a_page_read_alone_has_the_heading_levels_of_its_whole_document() {
    let document = pdfleaf::Document::open(fixture("headings-across-pages.pdf")).unwrap();
    let markdown = page_markdown(&document, 2);
    assert!(markdown.starts_with("### Appendix Notes\n"), "{markdown}");
}

fn heading_lines(markdown: &str) -> Vec<String> {
    markdown
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

#[test]
fn reading_page_by_page_gives_the_headings_of_reading_the_whole_document() {
    for name in [
        "headings-across-pages.pdf",
        "five-pages.pdf",
        "report.pdf",
        "footnotes.pdf",
        "running-header-and-page-numbers.pdf",
        "note-repeated-at-top-of-every-page.pdf",
        "numeral-words-at-page-bottoms.pdf",
    ] {
        let whole = pdfleaf::Document::open(fixture(name)).unwrap();
        let expected = heading_lines(&whole.markdown(..).unwrap());
        let by_page = pdfleaf::Document::open(fixture(name)).unwrap();
        let mut found = Vec::new();
        for index in 0..by_page.page_count() {
            found.extend(heading_lines(&by_page.markdown(index..=index).unwrap()));
        }
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn a_section_number_set_apart_from_its_title_is_one_heading() {
    let document = pdfleaf::Document::open(fixture("section-numbers-set-apart.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    for heading in [
        "# 1 Introduction\n",
        "# 2 Materials and Methods\n",
        "## 2.1 Sampling Design\n",
        "### 2.1.1 Site Selection\n",
        "# 3 Results\n",
    ] {
        assert!(markdown.contains(heading), "{heading} in {markdown}");
    }
}

#[test]
fn bold_headings_at_the_body_size_rank_by_the_depth_of_their_numbers() {
    let document = pdfleaf::Document::open(fixture("numbered-bold-headings.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    for heading in [
        "# 1 Introduction\n",
        "## 2.1 Sampling Design\n",
        "### 2.1.1 Site Selection\n",
    ] {
        assert!(markdown.contains(heading), "{heading} in {markdown}");
    }
}

#[test]
fn bold_captions_table_headers_and_numbers_are_not_headings() {
    let document = pdfleaf::Document::open(fixture("bold-captions-and-labels.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let headings: Vec<&str> = markdown
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect();
    assert_eq!(headings, ["# Results Overview"], "{markdown}");
    assert!(
        markdown.contains("Figure 1: Rainfall by district"),
        "{markdown}"
    );
}

#[test]
fn text_overprinted_for_fake_bold_or_a_shadow_reads_once() {
    let document = pdfleaf::Document::open(fixture("fake-bold-overprinted.pdf")).unwrap();
    assert_eq!(
        page_markdown(&document, 0),
        "# Annual Report\n\nHello llama 000 balloon\n\n## Shadowed title\n\nShown twice. Shown twice.\n\nShown twice.\n"
    );
}

#[test]
fn bullets_a_browser_draws_as_images_make_a_list_and_a_lone_icon_or_a_table_icon_do_not() {
    let document = pdfleaf::Document::open(fixture("image-bullet-lists.pdf")).unwrap();
    let expected = [
        "Packing list for the trip.",
        "",
        "- Tent and sleeping bags",
        "- Stove, fuel, and a lighter",
        "- Water filter",
        "- First aid kit",
        "",
        "Warning heading set alone",
        "",
        "Plain prose follows the single icon and stays a paragraph of its own.",
        "",
        "| Alpha cell |",
        "| --- |",
        "| Beta cell |",
        "| Gamma cell |",
        "",
        "The end of the page is plain prose that follows the table.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn bullets_a_browser_draws_as_shapes_make_nested_lists_and_colored_swatches_do_not() {
    let document = pdfleaf::Document::open(fixture("vector-bullet-lists.pdf")).unwrap();
    let expected = [
        "Packing list for the trip.",
        "",
        "- Tent and sleeping bags",
        "- Stove, fuel, and a lighter",
        "- Water filter",
        "  - Spare cartridge",
        "  - Cleaning brush",
        "    - Soft cloth",
        "    - Mild soap",
        "- First aid kit",
        "",
        "Steps to pitch the tent.",
        "",
        "1. Clear the ground.",
        "2. Lay out the footprint.",
        "3. Raise the poles.",
        "",
        "Revenue",
        "",
        "Costs",
        "",
        "Profit",
        "",
        "The end of the page is plain prose that follows the legend.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn markers_set_a_hanging_indent_away_from_their_text_head_their_items() {
    let document = pdfleaf::Document::open(fixture("hanging-markers-far-from-text.pdf")).unwrap();
    let expected = [
        "Terms of the loan agreement.",
        "",
        "- The borrower repays the principal in equal monthly installments over the full term of the loan.",
        "- Interest accrues daily.",
        "- Late payments carry a fee.",
        "",
        "Conditions precedent.",
        "",
        "1. The borrower delivers audited accounts for the last two financial years of the business.",
        "2. The lender receives the signed security documents.",
        "3. No default is continuing.",
        "",
        "Plain prose follows the lists and starts at the left margin.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn a_bullet_list_that_goes_on_in_the_second_column_stays_at_the_first_level() {
    let document = pdfleaf::Document::open(fixture("bullet-list-in-two-columns.pdf")).unwrap();
    let expected = [
        "# Checklist",
        "",
        "- Check the tire pressure before the ride.",
        "- Oil the chain and wipe off the excess.",
        "- Test both brakes at a walking pace.",
        "",
        "- Pack a spare tube and a small pump.",
        "- Fill the bottles with water.",
        "- Charge the lights overnight.",
        "- Tighten the bolts on the rack.",
        "- Carry a copy of the route.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn a_checked_box_before_a_line_leaves_the_line_plain() {
    let document = pdfleaf::Document::open(fixture("checked-boxes-before-lines.pdf")).unwrap();
    let expected = [
        "A paragraph of body text that sits above the rows here.",
        "",
        "Revenue grew this year",
        "",
        "Costs stayed flat",
        "",
        "Margin improved",
        "",
        "Cash on hand rose",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn a_borderless_table_with_wrapped_descriptions_keeps_one_row_per_entry() {
    let document =
        pdfleaf::Document::open(fixture("borderless-table-with-wrapped-descriptions.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let rows: Vec<&str> = markdown.lines().filter(|l| l.starts_with('|')).collect();
    assert_eq!(rows.len(), 9, "{markdown}");
    assert!(
        rows[0].starts_with("| Alpha | Record summary any module"),
        "{markdown}"
    );
    assert!(rows[0].ends_with(" | 29.00 |"), "{markdown}");
    assert!(
        rows[8].starts_with("| Hotel | Each while writes"),
        "{markdown}"
    );
}

#[test]
fn a_borderless_table_with_padded_cells_is_read_across_its_rows() {
    let document =
        pdfleaf::Document::open(fixture("borderless-table-with-padded-cells.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(
        markdown.contains("| alpha | and the and input warnings from record and | 721 | ok |"),
        "{markdown}"
    );
    assert!(
        markdown.contains("| juliet | fields module summary the a writes | 421 | ok |"),
        "{markdown}"
    );
}

#[test]
fn a_borderless_table_of_two_wrapped_columns_is_not_read_column_by_column() {
    let document =
        pdfleaf::Document::open(fixture("borderless-table-of-two-wrapped-columns.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let rows: Vec<&str> = markdown.lines().filter(|l| l.starts_with('|')).collect();
    assert_eq!(rows.len(), 9, "{markdown}");
    assert!(
        rows[2].starts_with("| Stream file the record stream it fields")
            && rows[2].contains(" | From the the stream each parsing"),
        "{markdown}"
    );
}

#[test]
fn lettered_choices_set_in_two_columns_read_row_by_row() {
    let document = pdfleaf::Document::open(fixture("choice-grids.pdf")).unwrap();
    let expected = [
        "Which sentence is right about the animals of the farm?",
        "",
        "- (A) Paris is in France",
        "- (B) Rome is in Spain",
        "- (C) Berlin is in Italy",
        "- (D) Madrid is in Peru",
        "",
        "The end of the page.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn circled_choices_set_in_a_grid_are_a_list_not_a_table() {
    let document = pdfleaf::Document::open(fixture("circled-choice-grids.pdf")).unwrap();
    let expected = [
        "1. 프랑스의 수도는 어디인가?",
        "",
        "- ① 파리",
        "- ② 로마",
        "- ③ 베를린",
        "- ④ 마드리드",
        "- ⑤ 런던",
        "- ⑥ 빈",
        "",
        "2. 페루의 수도는 어디인가?",
        "",
        "- ① 리마",
        "- ② 키토",
        "- ③ 보고타",
        "- ④ 라파스",
        "- ⑤ 산티아고",
        "- ⑥ 몬테비데오",
        "",
        "The end of the page.",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn bare_numbered_choices_set_in_grids_read_row_by_row_and_data_tables_stay_tables() {
    let document = pdfleaf::Document::open(fixture("bare-number-grids.pdf")).unwrap();
    let expected = [
        "Pick the fruit you like best.",
        "",
        "1 apple",
        "",
        "2 pear",
        "",
        "3 plum",
        "",
        "4 fig",
        "",
        "5 kiwi",
        "",
        "6 lime",
        "",
        "Pick the speed.",
        "",
        "1 2.5 m/s",
        "",
        "2 5.0 m/s",
        "",
        "3 7.5 m/s",
        "",
        "4 10.0 m/s",
        "",
        "5 12.5 m/s",
        "",
        "6 15.0 m/s",
        "",
        "Three columns.",
        "",
        "1 Paris",
        "",
        "2 Rome",
        "",
        "3 Berlin",
        "",
        "4 Madrid",
        "",
        "5 London",
        "",
        "6 Vienna",
        "",
        "7 Oslo",
        "",
        "8 Lima",
        "",
        "9 Kyiv",
        "",
        "Scores.",
        "",
        "| No. | Name | Score |",
        "| --- | --- | --- |",
        "| 1 | Ann | 90 |",
        "| 2 | Bob | 85 |",
        "| 3 | Cy | 70 |",
        "| 4 | Di | 66 |",
        "",
        "Times.",
        "",
        "| 1 | 2 | 3 |",
        "| --- | --- | --- |",
        "| 2 | 4 | 6 |",
        "| 3 | 6 | 9 |",
        "",
        "Years.",
        "",
        "| 2019 | 2020 | 2021 |",
        "| --- | --- | --- |",
        "| 2022 | 2023 | 2024 |",
        "| 2025 | 2026 | 2027 |",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
    let expected = [
        "Prices.",
        "",
        "| 1 kg | 2 kg |",
        "| --- | --- |",
        "| 3 kg | 4 kg |",
        "| 5 kg | 6 kg |",
        "",
        "Prices headed.",
        "",
        "| Weight | Weight |",
        "| --- | --- |",
        "| 1 kg | 2 kg |",
        "| 3 kg | 4 kg |",
        "",
        "Calendar.",
        "",
        "| 1 | 2 | 3 | 4 | 5 | 6 | 7 |",
        "| --- | --- | --- | --- | --- | --- | --- |",
        "| 8 | 9 | 10 | 11 | 12 | 13 | 14 |",
        "| 15 | 16 | 17 | 18 | 19 | 20 | 21 |",
        "",
        "The end of the page.",
        "",
    ];
    assert_eq!(page_markdown(&document, 1), expected.join("\n"));
}

#[test]
fn bare_numbered_choices_made_by_a_word_processor_read_row_by_row() {
    let document = pdfleaf::Document::open(fixture("bare-number-choice-grids-writer.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(!markdown.contains('|'));
    let numbers: Vec<&str> = markdown
        .lines()
        .filter(|line| line.starts_with(|first: char| first.is_ascii_digit()))
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        numbers,
        [
            "1", "2", "3", "4", "5", "6", "1", "2", "3", "4", "5", "6", "1", "2", "3", "4", "5",
            "6", "7", "8", "9"
        ]
    );
}

#[test]
fn choices_of_different_lanes_in_two_columns_read_row_by_row() {
    let document = pdfleaf::Document::open(fixture("mixed-choice-lanes.pdf")).unwrap();
    let expected = [
        "1. 프랑스의 수도는 어디인가?",
        "",
        "- ① 파리",
        "- ② 로마",
        "- ③ 베를린",
        "- ④ 마드리드",
        "",
        "2. Which city is the capital of Peru?",
        "",
        "- (A) Lima is in Peru",
        "- (B) Quito is in Peru",
        "- (C) Bogota is in Peru",
        "- (D) La Paz is in Peru",
        "",
        "3. 이탈리아의 수도는 어디인가?",
        "",
        "1) 밀라노",
        "2) 로마",
        "3) 나폴리",
        "4) 토리노",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

#[test]
fn choices_of_different_lanes_set_with_tab_stops_read_row_by_row() {
    let document = pdfleaf::Document::open(fixture("mixed-choice-lanes-writer.pdf")).unwrap();
    let expected = [
        "Which is the best answer to question one?",
        "",
        "- ① alpha one",
        "- ② bravo two",
        "- ③ charlie three",
        "- ④ delta four",
        "",
        "Which is the best answer to question two?",
        "",
        "- (A) echo five",
        "- (B) foxtrot six",
        "- (C) golf seven",
        "- (D) hotel eight",
        "",
        "다음 중 옳은 것은 무엇입니까?",
        "",
        "1. 나무 하나",
        "2. 바다 둘",
        "3. 하늘 셋",
        "4. 구름 넷",
        "",
    ];
    assert_eq!(page_markdown(&document, 0), expected.join("\n"));
}

fn first_page(name: &str) -> String {
    let document = pdfleaf::Document::open(fixture(name)).unwrap();
    page_markdown(&document, 0)
}

#[test]
fn a_listing_is_fenced_with_its_lines_indentation_and_blank_line() {
    let markdown = first_page("code-listings.pdf");
    let listing = "```\nfn main() {\n    let doc = open(\"a.pdf\");\n    // keep *stars* and _under_ \
and # hashes as they are\n    for page in doc.pages() {\n        println!(\"{}\", page.markdown());\n    \
}\n\n    let x = 1;   // a trailing comment\n}\n```\n";
    assert!(markdown.contains(listing), "{markdown}");
}

#[test]
fn a_fence_is_longer_than_the_backticks_inside_the_listing() {
    let markdown = first_page("code-listings.pdf");
    assert!(
        markdown.contains("````\n$ echo ```fenced```\n$ cargo run\n````\n"),
        "{markdown}"
    );
}

#[test]
fn prose_around_a_listing_stays_prose() {
    let markdown = first_page("code-listings.pdf");
    assert!(
        markdown.starts_with("# Reading a page\n\nThe parser reads"),
        "{markdown}"
    );
    assert!(
        markdown.ends_with("\nThat is all there is to it.\n"),
        "{markdown}"
    );
}

#[test]
fn a_listing_set_in_a_word_processor_style_is_fenced() {
    let markdown = first_page("code-listing-writer.pdf");
    assert!(
        markdown.contains(
            "```\n#!/bin/sh\nset -e\nfor crate in core text; do\n    cargo build -p \"$crate\" --release\n\
done\n\nif [ -n \"$CI\" ]; then\n    cargo test --workspace\nfi\n```\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_table_set_in_a_monospace_font_stays_a_table() {
    let markdown = first_page("code-in-a-table.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
    assert!(
        markdown.contains("| --format | md | choose the output |"),
        "{markdown}"
    );
}

#[test]
fn a_page_typed_wholly_in_one_fixed_font_is_not_a_code_block() {
    let markdown = first_page("typewritten-page.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
}

#[test]
fn a_monospace_word_in_prose_is_not_a_code_block() {
    let markdown = first_page("code-face-word-in-prose.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
    assert!(markdown.contains("page_text(x);"), "{markdown}");
}

#[test]
fn a_page_of_proportional_text_has_no_code_block() {
    assert!(!first_page("report.pdf").contains("```"));
}

#[test]
fn a_monospace_word_in_a_sentence_is_an_inline_code_span() {
    let markdown = first_page("inline-code-in-prose.pdf");
    assert!(
        markdown.contains(
            "Call `read_document()` to open a file, then pass `--release` to the build. The \
configuration lives in `/etc/hosts` on most systems, and a long name such as \
`some_long_identifier_name` wraps"
        ),
        "{markdown}"
    );
}

#[test]
fn an_inline_code_span_sits_in_a_heading_beside_bold_text_and_inside_a_link() {
    let markdown = first_page("inline-code-in-prose.pdf");
    assert!(
        markdown.starts_with("# Reading with `open_page()`\n\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("**Use** **`cargo build`** **now** for a bold sentence"),
        "{markdown}"
    );
    assert!(
        markdown.contains("[the `docs.rs` page][1] or [`https://example.com/x`][2]"),
        "{markdown}"
    );
}

#[test]
fn an_inline_code_span_keeps_its_text_as_typed_and_its_fence_clear_of_the_backticks_in_it() {
    let markdown = first_page("inline-code-in-prose.pdf");
    assert!(
        markdown.contains(
            "such as ``a`b`` keeps its backtick, a pipe as in `a|b` and stars as in `*ptr * 2` stay"
        ),
        "{markdown}"
    );
}

#[test]
fn an_inline_code_span_sits_in_a_list_item_and_a_table_cell() {
    let markdown = first_page("inline-code-in-prose.pdf");
    assert!(markdown.contains("- Run `make test` first\n"), "{markdown}");
    assert!(
        markdown.contains("| Use `--fast` | quick build |"),
        "{markdown}"
    );
    assert!(markdown.contains("| Use `a\\|b` | pipe |"), "{markdown}");
}

#[test]
fn a_word_processor_source_text_style_is_an_inline_code_span() {
    let markdown = first_page("inline-code-writer.pdf");
    assert!(
        markdown.starts_with("# Notes on `read_page()`\n\nCall `read_document()` to open"),
        "{markdown}"
    );
    assert!(
        markdown.contains("pass `--release` to the build")
            && markdown.contains("in `/etc/hosts` on"),
        "{markdown}"
    );
}

#[test]
fn a_line_that_is_all_monospace_stays_plain_while_a_word_in_a_sentence_is_code() {
    let markdown = first_page("code-face-word-in-prose.pdf");
    assert!(markdown.contains("\n\npage_text(x);\n\n"), "{markdown}");
    assert!(
        markdown.contains("Use `read_all()` in a sentence"),
        "{markdown}"
    );
}

#[test]
fn a_page_typed_wholly_in_one_fixed_font_has_no_inline_code() {
    assert!(!first_page("typewritten-page.pdf").contains('`'));
}

#[test]
fn values_in_a_fixed_font_beside_proportional_labels_are_not_inline_code() {
    let markdown = first_page("inline-code-form-values.pdf");
    assert!(!markdown.contains('`'), "{markdown}");
    assert!(
        markdown.contains("Name of payee JOHN Q SMITH"),
        "{markdown}"
    );
}

#[test]
fn tabular_figures_in_a_proportional_font_are_not_inline_code() {
    assert!(!first_page("inline-code-tabular-figures.pdf").contains('`'));
}

fn whole(name: &str) -> String {
    pdfleaf::Document::open(fixture(name))
        .unwrap()
        .markdown(..)
        .unwrap()
}

fn fence_lines(markdown: &str) -> Vec<usize> {
    markdown
        .lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with("```"))
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn a_listing_that_runs_over_a_page_break_is_one_fence() {
    let markdown = whole("code-across-pages-writer.pdf");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(
        markdown.contains(
            "    total[59] = compute(values[59], offset);\n<!-- page 2 -->\n    total[60] = compute"
        ),
        "{markdown}"
    );
    assert!(
        markdown.ends_with(
            "    total[70] = compute(values[70], offset);\n}\n```\n\nAfter the listing ends, the text \
goes on in its own words and is plain prose again.\n"
        ),
        "{markdown}"
    );
}

#[test]
fn the_tail_of_a_listing_that_fails_the_gate_goes_on_as_code() {
    let markdown = whole("code-tail-across-pages-writer.pdf");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(
        markdown.ends_with("    put row 59\n<!-- page 2 -->\nend run\n```\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n<!-- page 2 -->\nend run\n"),
        "{markdown}"
    );
}

#[test]
fn a_listing_over_three_pages_is_one_fence() {
    let markdown = whole("code-three-pages-writer.pdf");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(
        markdown.contains("\n<!-- page 2 -->\n    total["),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n<!-- page 3 -->\n    total["),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n}\n```\n\nAfter the listing ends"),
        "{markdown}"
    );
}

#[test]
fn prose_after_the_end_of_a_listing_is_not_code() {
    let markdown = whole("code-then-prose-writer.pdf");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(
        markdown.ends_with(
            "<!-- page 2 -->\n\nAfter the listing ends, the text goes on in its own words and is \
plain prose again, on a page of its own.\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_listing_in_another_font_or_size_starts_its_own_fence() {
    for name in [
        "code-in-another-font-writer.pdf",
        "code-in-another-size-writer.pdf",
    ] {
        let markdown = whole(name);
        let fences = fence_lines(&markdown);
        assert_eq!(fences.len(), 4, "{name}\n{markdown}");
        assert!(
            markdown.contains("\n```\n\n<!-- page 2 -->\n\n```\nfn more("),
            "{name}\n{markdown}"
        );
    }
}

fn copies_of(markdown: &str, text: &str) -> usize {
    markdown
        .lines()
        .filter(|line| line.trim_start_matches("# ") == text)
        .count()
}

#[test]
fn a_prose_header_over_a_page_of_code_is_one_running_header() {
    let markdown = whole("running-header-over-code-pages-writer.pdf");
    assert_eq!(copies_of(&markdown, "build notes for run"), 1, "{markdown}");
    assert!(
        markdown.starts_with("<!-- page 1 -->\n\nbuild notes for run\n"),
        "{markdown}"
    );
}

#[test]
fn a_monospace_header_on_the_last_page_stays_out_of_the_fence() {
    let markdown = whole("code-header-on-the-last-page-writer.pdf");
    assert_eq!(copies_of(&markdown, "build notes for run"), 1, "{markdown}");
    assert!(
        markdown.contains("\n<!-- page 4 -->\n   total["),
        "{markdown}"
    );
}

#[test]
fn a_monospace_header_over_one_code_line_on_the_last_page_stays_out_of_the_fence() {
    let markdown = whole("code-header-over-a-lone-brace-writer.pdf");
    assert_eq!(copies_of(&markdown, "build notes for run"), 1, "{markdown}");
    assert!(markdown.contains("\n<!-- page 3 -->\n}\n```"), "{markdown}");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
}

#[test]
fn a_closing_brace_at_the_top_of_every_page_of_a_listing_stays() {
    let markdown = whole("closing-brace-at-the-top-of-every-page-writer.pdf");
    assert_eq!(copies_of(&markdown, "}"), 2, "{markdown}");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
}

#[test]
fn a_listing_that_starts_a_page_with_its_own_code_stays_whole() {
    let markdown = whole("listing-continued-at-the-top-of-a-page-writer.pdf");
    assert!(
        markdown.contains("<!-- page 2 -->\n   total[13]"),
        "{markdown}"
    );
    assert!(
        markdown.contains("<!-- page 3 -->\n   total[25]"),
        "{markdown}"
    );
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
}

#[test]
fn the_first_line_of_a_program_on_every_page_of_an_exercise_book_stays() {
    let markdown = whole("exercise-book-one-program-per-page-writer.pdf");
    assert_eq!(copies_of(&markdown, "#include <stdio.h>"), 6, "{markdown}");
}

#[test]
fn the_first_line_of_a_program_set_off_by_a_blank_line_on_every_page_stays() {
    let markdown = whole("exercise-book-one-program-per-page-with-a-blank-line-writer.pdf");
    assert_eq!(copies_of(&markdown, "#include <stdio.h>"), 6, "{markdown}");
}

#[test]
fn a_table_header_row_repeated_on_every_page_is_kept_once() {
    let markdown = whole("table-header-repeated-on-every-page-writer.pdf");
    let pages = markdown.matches("<!-- page ").count();
    assert!(pages >= 3, "{markdown}");
    assert_eq!(
        markdown.matches("| Item | Count | Quantity |").count(),
        1,
        "{markdown}"
    );
}

#[test]
fn a_section_heading_repeated_on_every_page_stays() {
    let markdown = whole("section-heading-repeated-on-every-page-writer.pdf");
    assert_eq!(copies_of(&markdown, "Summary"), 3, "{markdown}");
}

#[test]
fn a_range_that_starts_inside_a_listing_reads_its_page_as_a_fence_of_its_own() {
    for (name, last) in [
        ("code-across-pages-writer.pdf", 2),
        ("code-three-pages-writer.pdf", 3),
    ] {
        let document = pdfleaf::Document::open(fixture(name)).unwrap();
        let markdown = document.markdown(1..last).unwrap();
        assert!(
            markdown.starts_with("<!-- page 2 -->\n\n```\n"),
            "{name}\n{markdown}"
        );
        assert_eq!(fence_lines(&markdown).len(), 2, "{name}\n{markdown}");
        assert!(!markdown.contains("\\["), "{name}\n{markdown}");
    }
}

#[test]
fn a_range_that_starts_on_the_tail_of_a_listing_reads_it_as_the_page_alone() {
    let document = pdfleaf::Document::open(fixture("code-tail-across-pages-writer.pdf")).unwrap();
    let markdown = document.markdown(1..2).unwrap();
    assert!(markdown.starts_with("<!-- page 2 -->\n\n"), "{markdown}");
    assert!(fence_lines(&markdown).is_empty(), "{markdown}");
}

#[test]
fn a_page_of_nothing_but_code_is_one_fence() {
    let markdown = first_page("all-code-page-writer.pdf");
    assert!(
        markdown.starts_with(
            "```\nfn tally(values: &[i64], offset: i64) -> i64 {\n    let mut total = 0;\n    \
total += values[1] + offset;\n"
        ),
        "{markdown}"
    );
    assert!(markdown.ends_with("    total\n}\n```\n"), "{markdown}");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(!markdown.contains("\\["), "{markdown}");
}

#[test]
fn a_document_of_one_line_of_prose_and_a_long_listing_is_one_fence() {
    let document = pdfleaf::Document::open(fixture("mostly-code-document-writer.pdf")).unwrap();
    assert_eq!(document.page_count(), 3);
    let markdown = document.markdown(..).unwrap();
    assert!(
        markdown.starts_with(
            "<!-- page 1 -->\n\nThe function below adds the values it is given.\n\n```\nfn tally("
        ),
        "{markdown}"
    );
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    let fences = fence_lines(&markdown);
    let lines: Vec<&str> = markdown.lines().collect();
    for page in ["<!-- page 2 -->", "<!-- page 3 -->"] {
        let at = lines.iter().position(|line| *line == page).unwrap();
        assert!(fences[0] < at && at < fences[1], "{page}\n{markdown}");
    }
    assert!(!markdown.contains("\\["), "{markdown}");
}

#[test]
fn a_middle_page_of_a_listing_read_alone_is_a_fence() {
    let document = pdfleaf::Document::open(fixture("mostly-code-document-writer.pdf")).unwrap();
    let markdown = document.markdown(1..2).unwrap();
    assert!(
        markdown.starts_with("<!-- page 2 -->\n\n```\n"),
        "{markdown}"
    );
    assert!(markdown.ends_with("\n```\n"), "{markdown}");
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(!markdown.contains("\\["), "{markdown}");
}

#[test]
fn a_typewritten_letter_in_a_fixed_font_stays_prose() {
    let markdown = first_page("typewritten-letter-writer.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
    assert!(!markdown.contains('|'), "{markdown}");
    assert!(
        markdown.contains("\n\nDear Mr Perkins,\n\nThank you for your letter"),
        "{markdown}"
    );
    assert!(
        markdown.contains("usual carrier.\n\nShould the parcel"),
        "{markdown}"
    );
}

#[test]
fn a_page_of_figures_in_columns_in_a_fixed_font_is_a_table() {
    let markdown = first_page("mono-number-table-writer.pdf");
    assert!(
        markdown.starts_with(
            "| Year | Q1 | Q2 | Q3 | Q4 |\n| --- | --- | --- | --- | --- |\n\
| 1960 | 100 | 200 | 150 | 90 |\n| 1961 | 103 | 207 | 151 | 101 |\n"
        ),
        "{markdown}"
    );
    assert_eq!(
        markdown
            .lines()
            .filter(|line| line.starts_with("| 19"))
            .count(),
        30,
        "{markdown}"
    );
    assert!(!markdown.contains("```"), "{markdown}");
}

#[test]
fn a_plain_text_report_with_a_header_row_is_a_table_between_its_title_and_its_note() {
    let markdown = first_page("plain-text-report-writer.pdf");
    assert!(
        markdown.starts_with(
            "QUARTERLY SALES BY REGION\n\n| Region | Units | Share % | Rank |\n\
| --- | --- | --- | --- |\n| North | 1204 | 18.5 | 1 |\n| North West | 987 | 14.2 | 2 |\n"
        ),
        "{markdown}"
    );
    assert!(
        markdown
            .contains("| Northern Ireland | 233 | 3.4 | 10 |\n\nSource: sales ledger, March.\n"),
        "{markdown}"
    );
}

#[test]
fn a_cell_wrapped_in_the_first_row_of_a_plain_text_table_stays_in_its_row() {
    let markdown = first_page("plain-text-table-with-a-wrapped-first-row-writer.pdf");
    assert!(
        markdown.contains(
            "| Name | Role |\n| --- | --- |\n| Ada | Engineer and team lead |\n| Grace | Admiral |\n\
| Linus | Maintainer |\n| Ken | Author |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_cell_wrapped_in_the_last_row_of_a_plain_text_table_stays_in_its_row() {
    let markdown = first_page("plain-text-table-with-a-wrapped-last-row.pdf");
    assert!(
        markdown.contains(
            "| Phone | A number where the office may reach you in the working day, with the area code. |\n"
        ),
        "{markdown}"
    );
    assert!(markdown.trim_end().ends_with("area code. |"), "{markdown}");
}

#[test]
fn a_note_that_would_have_fit_on_the_last_line_of_a_plain_text_table_stays_text() {
    let markdown = first_page("plain-text-table-with-a-note-that-fits-the-line-above.pdf");
    assert!(markdown.contains("| Phone | A number. |\n"), "{markdown}");
    assert!(
        markdown
            .trim_end()
            .ends_with("\n\nNote: all fields are required."),
        "{markdown}"
    );
}

#[test]
fn a_cell_wrapped_in_the_middle_of_a_plain_text_table_stays_in_its_row() {
    let markdown = first_page("plain-text-table-with-a-wrapped-middle-row-writer.pdf");
    assert!(
        markdown.contains(
            "| Name | Role |\n| --- | --- |\n| Ada | Engineer |\n| Grace | Admiral and fleet lead |\n\
| Linus | Maintainer |\n| Ken | Author |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_listing_of_assignments_and_comments_padded_into_columns_stays_code() {
    let markdown = first_page("aligned-assignments-code-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
    assert!(
        markdown.contains("```\nRED        = 1\nGREEN      = 2\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("    result = 0        # the sum so far\n"),
        "{markdown}"
    );
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
}

#[test]
fn a_list_of_single_words_in_a_fixed_font_is_no_table() {
    let markdown = first_page("single-column-list-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
}

#[test]
fn a_plain_text_dump_of_paragraphs_in_a_fixed_font_stays_prose() {
    let markdown = first_page("plain-text-dump-writer.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
    assert!(
        markdown.contains("usual carrier.\n\nShould the parcel"),
        "{markdown}"
    );
}

#[test]
fn a_range_that_ends_inside_a_listing_closes_its_fence() {
    let document = pdfleaf::Document::open(fixture("code-three-pages-writer.pdf")).unwrap();
    let markdown = document.markdown(0..2).unwrap();
    assert_eq!(fence_lines(&markdown).len(), 2, "{markdown}");
    assert!(markdown.ends_with("\n```\n"), "{markdown}");
}

#[test]
fn a_two_column_index_reads_down_the_left_column_then_the_right_one_entry_by_entry() {
    let markdown = first_page("book-index-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
    let at = |entry: &str| {
        markdown
            .find(&format!("\n- {entry}\n"))
            .unwrap_or_else(|| panic!("{entry} is not an entry of its own in {markdown}"))
    };
    let order = [
        "Acrobat, 13",
        "Arrays, 7, 9\u{2013}11, 15, 22, 31, 40, 52, 66, 78, 80",
        "Cycles, 17\u{2013}19",
        "Dijkstra, Edsger, 109, 119",
        "Disks, 77, 78",
        "Documents, portable, 12, 19, 25\u{2013}29, 34, 41, 47, 55",
        "Iteration, 18",
    ];
    let places: Vec<usize> = order.iter().map(|entry| at(entry)).collect();
    assert!(places.is_sorted(), "{markdown}");
}

#[test]
fn the_subentries_of_an_index_nest_under_their_main_entry() {
    let markdown = first_page("book-index-writer.pdf");
    assert!(
        markdown.contains("\n- Adobe, 12, 45\u{2013}47\n  - Reader, 14\n- Algorithms, 101\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains(
            "\n- Binary trees, 88\u{2013}90\n  - balancing, 91\u{2013}95\n  - traversal, 96\n- Bits"
        ),
        "{markdown}"
    );
}

#[test]
fn a_main_entry_of_an_index_with_no_page_numbers_heads_its_subentries() {
    let markdown = first_page("book-index-levels-writer.pdf");
    assert!(
        markdown.contains("\n- Arrays\n  - dynamic, 7, 9\n  - fixed size, 12\n- Atlas"),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n- Binary trees\n  - balancing, 91\u{2013}95\n  - traversal, 96\n"),
        "{markdown}"
    );
}

#[test]
fn the_turnover_lines_of_an_index_entry_stay_in_it_at_every_level() {
    let markdown = first_page("book-index-levels-writer.pdf");
    let sorting = "\n  - sorting, 102\u{2013}110, 118, 121, 130, 134, 140, 152, 160, 171, \
183, 190, 200, 211\n";
    assert!(markdown.contains(sorting), "{markdown}");
    let atlas =
        "\n- Atlas of early printing, 33, 35, 40, 41, 52, 58, 59, 66, 71, 80, 82, 90, 91, 93, 99\n";
    assert!(markdown.contains(atlas), "{markdown}");
    let documents = "\n- Documents, portable, 12, 19, 25\u{2013}29, 34, 41, 47, 55, 60, 61, \
70, 71, 80, 81\n  - fonts in, 26\n";
    assert!(markdown.contains(documents), "{markdown}");
}

#[test]
fn the_subentries_that_open_the_right_column_of_an_index_stay_under_the_entry_that_ends_the_left() {
    let markdown = first_page("book-index-levels-writer.pdf");
    assert!(
        markdown.contains("\n- Compilers\n  - lexing, 141\n  - parsing, 143"),
        "{markdown}"
    );
    assert!(
        markdown.contains("\n- Cycles, 17\u{2013}19\n"),
        "{markdown}"
    );
}

#[test]
fn a_list_of_prices_and_a_glossary_beside_an_index_style_page_stay_tables() {
    let markdown = first_page("book-index-negatives-writer.pdf");
    assert!(markdown.contains("| Widget | $4.50 |"), "{markdown}");
    assert!(
        markdown.contains("| Glossary | A list of words |"),
        "{markdown}"
    );
}

#[test]
fn the_long_entries_of_a_two_column_index_that_wrap_stay_one_entry_each() {
    let markdown = first_page("book-index-turnover-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
    let binary = "\n- Binary trees, theory and practice of the subject as taught in early schools, \
4, 18, 30, 45, 59\n- Compilers, 6\n";
    assert!(markdown.contains(binary), "{markdown}");
    assert!(!markdown.contains("59 Compilers"), "{markdown}");
    let networks = "\n- Networks, theory and practice of the subject as taught in early schools, \
16, 30, 42, 57, 71\n- Algorithms, 18\n";
    assert!(markdown.contains(networks), "{markdown}");
}

#[test]
fn a_column_of_an_index_that_opens_with_subentries_still_reads_as_an_index() {
    let markdown = first_page("book-index-orphan-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
    let opening = "\n- continued item 0, 5\n- continued item 1, 6\n";
    assert!(markdown.contains(opening), "{markdown}");
    assert!(markdown.contains("\n- Algorithms, 2\n"), "{markdown}");
    let second = "\n- orphan at column top, 77\n  - more sub 0, 9\n  - more sub 1, 10\n";
    assert!(markdown.contains(second), "{markdown}");
}

#[test]
fn the_short_last_page_of_an_index_reads_as_one_list() {
    let document =
        pdfleaf::Document::open(fixture("book-index-short-last-page-writer.pdf")).unwrap();
    let markdown = page_markdown(&document, 1);
    assert!(!markdown.contains('|'), "{markdown}");
    let list = "- 51, 63, 71\n- history, 101\n- Memory\n  - basics of, 15, 19\n    - proofs, 23\n";
    assert!(markdown.contains(list), "{markdown}");
    let second = "\n- Networks\n  - basics of, 16, 20\n    - proofs, 24\n";
    assert!(markdown.contains(second), "{markdown}");
}

#[test]
fn a_lower_case_row_with_an_empty_cell_is_not_a_wrapped_header() {
    let markdown = first_page("table-with-a-lower-case-row-with-an-empty-cell-writer.pdf");
    assert!(
        markdown.contains("| Country | Capital | Population |"),
        "{markdown}"
    );
    assert!(markdown.contains("| france | paris |"), "{markdown}");
    assert!(!markdown.contains("Country france"), "{markdown}");
}

#[test]
fn a_wrapped_header_joins_over_a_column_of_figures_with_one_placeholder() {
    let markdown = first_page("table-header-wrap-with-a-placeholder-cell-writer.pdf");
    assert!(
        markdown.contains(
            "| Region | Net sales | Gross margin | Unit cost |\n| --- | --- | --- | --- |\n\
| North | 1204 | 31 | 8.4 |\n| South | 980 | n/a | 7.9 |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_wrapped_header_joins_over_a_column_where_a_dash_repeats() {
    let markdown = first_page("table-header-wrap-with-repeated-placeholders-writer.pdf");
    assert!(
        markdown.contains(
            "| Region | Net sales | Gross margin | Unit cost |\n| --- | --- | --- | --- |\n\
| North | 1204 | - | 8.4 |\n| South | 980 | - | - |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_wrapped_header_joins_over_columns_with_different_placeholder_words() {
    let markdown = first_page("table-header-wrap-with-words-in-figure-columns-writer.pdf");
    assert!(
        markdown.contains(
            "| Item | Order total | Ship date | Amount due |\n| --- | --- | --- | --- |\n\
| Desk | 1204 | pending | 8.4 |\n| Chair | 980 | 12 | 7.9 |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_wrapped_header_joins_over_a_column_of_names() {
    let markdown = first_page("table-header-wrap-over-a-column-of-names-writer.pdf");
    assert!(
        markdown.contains(
            "| Code | Mission name | Launch year | Crew size |\n| --- | --- | --- | --- |\n\
| A1 | Mercury | 1961 | 1 |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn a_wrapped_header_joins_over_a_column_of_status_words() {
    let markdown = first_page("table-header-wrap-over-a-column-of-status-words-writer.pdf");
    assert!(
        markdown.contains(
            "| Region | Net sales | Audit done | Unit cost |\n| --- | --- | --- | --- |\n\
| North | 1204 | yes | 8.4 |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn the_section_rows_of_a_grouped_table_stay_body_rows() {
    let markdown = first_page("table-header-wrap-over-grouped-sections-writer.pdf");
    assert!(
        markdown.contains(
            "| Region | Sales | Margin | Cost |\n| --- | --- | --- | --- |\n\
| | Europe | Europe | Europe |\n| North | 1204 | 31 | 8.4 |\n"
        ),
        "{markdown}"
    );
    assert!(
        markdown.contains("| | Asia | Asia | Asia |\n"),
        "{markdown}"
    );
}

#[test]
fn two_neighbouring_columns_fused_in_the_first_rows_stay_two_columns() {
    let markdown = first_page("table-fused-columns-under-a-wrapped-header-writer.pdf");
    assert!(
        markdown.contains(
            "| Code | Mission Mercury | Year early | Crew solo |\n| --- | --- | --- | --- |\n\
| A1 | Gemini | 1965 | 2 |\n| A2 | Apollo | 1967 | 3 |\n"
        ),
        "{markdown}"
    );
}

#[test]
fn two_columns_of_plain_text_prose_read_one_after_the_other() {
    let markdown = first_page("typed-two-columns-plain-text.pdf");
    let council = markdown.find("A vote is set for next month.").unwrap();
    let library = markdown.find("In other news the library").unwrap();
    assert!(council < library, "{markdown}");
    assert!(
        markdown.contains("The council met on Monday to discuss the new road."),
        "{markdown}"
    );
    assert!(
        markdown.contains("Volunteers are still needed for the summer."),
        "{markdown}"
    );
}

#[test]
fn two_columns_of_prose_typed_in_a_fixed_font_read_one_after_the_other() {
    let markdown = first_page("typed-two-columns-writer.pdf");
    let left = "The council met on Monday to discuss the new road. Members agreed that the plan \
should go to the public before any work starts, and that the cost should be shared by the two \
towns that will use it most. A vote is set for next month, and a notice will be posted at the \
town hall on the first of the week so that every resident may read it.";
    let right = "In other news the library will open late on Fridays from June.";
    assert!(markdown.contains(left), "{markdown}");
    assert!(markdown.find(left) < markdown.find(right), "{markdown}");
    assert!(!markdown.contains('|'), "{markdown}");
}

#[test]
fn a_listing_of_trailing_comments_in_a_fixed_font_keeps_its_lines_whole() {
    let markdown = first_page("aligned-trailing-comments-code-writer.pdf");
    assert!(!markdown.contains('|'), "{markdown}");
    assert!(
        markdown.contains("```\ntotal = 0            -- the sum so far of all the items we have seen\nfor i in items"),
        "{markdown}"
    );
}

#[test]
fn a_listing_of_aligned_double_dash_comments_keeps_every_line_in_a_fence() {
    let markdown = first_page("typed-listing-with-double-dash-comments.pdf");
    let listing = "```\nlocal x = 1          -- start\nlocal y = x + 2      -- add two\n\
for i = 1, 10 do     -- loop\n  y = y * i          -- scale\nend                  -- done\n```\n";
    assert!(markdown.contains(listing), "{markdown}");
    assert!(!markdown.contains('|'), "{markdown}");
}

#[test]
fn a_column_of_heading_marks_beside_typed_prose_is_not_a_listing() {
    let markdown = first_page("typed-heading-marks-beside-prose.pdf");
    assert!(!markdown.contains("```"), "{markdown}");
    assert!(
        markdown.contains("before the fire, which I understand are kept in the basement store"),
        "{markdown}"
    );
}

#[test]
fn a_form_answer_below_its_label_is_not_pulled_into_the_label() {
    let markdown = first_page("form-answer-below-label.pdf");
    assert!(markdown.contains("Jane Smith"), "{markdown}");
    assert!(!markdown.contains("signed Jane Smith"), "{markdown}");
    assert!(
        !markdown.contains("district where it lies 12 High"),
        "{markdown}"
    );
}

#[test]
fn a_line_with_a_code_set_far_from_its_words_is_not_a_heading() {
    let markdown = first_page("running-header-with-a-far-code.pdf");
    assert!(
        markdown.starts_with("RIVERSIDE COMMUNITY COLLEGE OF ARTS AND SCIENCES AND ARTS ENG101\n"),
        "{markdown}"
    );
    assert!(markdown.contains("# Household survey\n"), "{markdown}");
}

#[test]
fn a_title_set_apart_from_its_number_and_short_of_the_margin_is_a_heading() {
    let markdown = first_page("chapter-with-a-title-set-apart.pdf");
    assert!(markdown.contains("# Chapter 3 Methods\n"), "{markdown}");
    assert!(markdown.contains("# Chapter 4 Results\n"), "{markdown}");
}

#[test]
fn headings_only_the_tags_mark_are_headings() {
    let document =
        pdfleaf::Document::open(fixture("tagged-body-size-headings-writer.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    assert!(markdown.starts_with("# CHAPTER 7.\n"), "{markdown}");
    assert!(
        markdown.contains("\n## Methods of the study\n"),
        "{markdown}"
    );
    assert!(markdown.contains("\n## Findings by campus\n"), "{markdown}");
    assert_eq!(markdown.matches("\n#").count(), 2, "{markdown}");
}

#[test]
fn a_second_paragraph_of_a_list_item_and_the_list_under_it_stay_in_the_item() {
    let document = pdfleaf::Document::open(fixture("list-item-paragraphs.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let starts: Vec<String> = markdown
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| line.split(". The").next().unwrap_or(line).to_string())
        .collect();
    assert_eq!(
        starts,
        [
            "Steps to follow:",
            "1. Step 1 text",
            "   A second paragraph of the step",
            "   1. Detail a",
            "   2. Detail b",
            "2. Step 2 text",
            "   A second paragraph of the step",
            "   1. Detail a",
            "   2. Detail b",
            "Closing paragraph",
        ],
        "{markdown}"
    );
}

#[test]
fn bullets_before_korean_chinese_and_japanese_items_start_their_items() {
    let document = pdfleaf::Document::open(fixture("cjk-bullets-writer.pdf")).unwrap();
    let markdown = page_markdown(&document, 0);
    let items: Vec<&str> = markdown
        .lines()
        .filter(|line| line.starts_with("- "))
        .collect();
    assert_eq!(
        items,
        [
            "- 첫째 항목입니다.",
            "- 둘째 항목은 조금 더 길게 씁니다.",
            "- 셋째",
            "- 第一项内容。",
            "- 第二项 内容 比较 长。",
            "- 最初の 項目です。",
            "- 二番目の 項目。",
        ]
    );
    assert!(!markdown.contains('\u{2022}'), "{markdown}");
}
