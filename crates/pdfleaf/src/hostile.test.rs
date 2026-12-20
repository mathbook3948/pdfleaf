pub const CONTENT: &str = "BT /F1 12 Tf 72 700 Td (Hello damaged world) Tj ET";
pub const GREETING: &str = "Hello damaged world";

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>";
const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

pub fn stream_object(extra: &str, data: &str) -> Vec<u8> {
    stream_with_length(extra, data, data.len())
}

pub fn stream_with_length(extra: &str, data: &str, length: usize) -> Vec<u8> {
    format!("<< {extra} /Length {length} >>\nstream\n{data}\nendstream").into_bytes()
}

pub fn blank_stream_object(extra: &str, length: usize) -> Vec<u8> {
    let mut object = format!("<< {extra} /Length {length} >>\nstream\n").into_bytes();
    object.extend_from_slice(&vec![b' '; length]);
    object.extend_from_slice(b"\nendstream");
    object
}

fn base_objects() -> Vec<Vec<u8>> {
    vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream_object("", CONTENT),
        HELVETICA.as_bytes().to_vec(),
    ]
}

pub fn assemble(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        file.extend_from_slice(body);
        file.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = file.len();
    file.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    file.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    file
}

pub fn valid_pdf() -> Vec<u8> {
    assemble(&base_objects())
}

pub fn with_objects(change: impl FnOnce(&mut Vec<Vec<u8>>)) -> Vec<u8> {
    let mut objects = base_objects();
    change(&mut objects);
    assemble(&objects)
}

pub fn with_content(content: &str) -> Vec<u8> {
    with_objects(|objects| objects[3] = stream_object("", content))
}

fn without_xref(file: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(file);
    let at = text.rfind("\nxref\n").map_or(file.len(), |at| at + 1);
    file[..at].to_vec()
}

pub fn tiny_rectangles(count: usize) -> Vec<u8> {
    let mut drawing = String::from(CONTENT);
    drawing.push('\n');
    for index in 0..count {
        drawing.push_str(&format!("{} 10 1 1 re f\n", index % 500));
    }
    with_content(&drawing)
}

const GRID_TEXT_LINES: usize = 60;

pub fn grid_text_line() -> String {
    "a".repeat(300)
}

pub fn empty_grids(count: usize) -> Vec<u8> {
    let mut content = String::new();
    for grid in 0..count {
        let y = 400.0 + 12.0 * grid as f64;
        for step in 0..3 {
            content.push_str(&format!("10 {} 590 0.5 re f\n", y + 3.0 * f64::from(step)));
        }
        for x in [10, 300, 590] {
            content.push_str(&format!("{x} {y} 0.5 6.5 re f\n"));
        }
    }
    content.push_str("BT /F1 2 Tf\n");
    for index in 0..GRID_TEXT_LINES {
        content.push_str(&format!(
            "1 0 0 1 12 {} Tm ({}) Tj\n",
            20 + index * 2,
            grid_text_line()
        ));
    }
    content.push_str("ET\n");
    let media_height = 600 + 12 * count;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

const SPACED_COLUMNS: usize = 50;

pub fn spaced_boxes(count: usize) -> Vec<u8> {
    let mut drawing = String::from(CONTENT);
    drawing.push('\n');
    let mut text = String::from("BT /F1 2 Tf\n");
    for index in 0..count {
        let (x, y) = (
            10 + 12 * (index % SPACED_COLUMNS),
            720 + 12 * (index / SPACED_COLUMNS),
        );
        drawing.push_str(&format!("{x} {y} 8 8 re S\n"));
        text.push_str(&format!("1 0 0 1 {} {} Tm (a) Tj\n", x + 3, y + 3));
        if index % 2 == 1 {
            text.push_str(&format!("1 0 0 1 {} {} Tm (b) Tj\n", x + 9, y + 3));
        }
    }
    text.push_str("ET\n");
    let media_height = 760 + 12 * count / SPACED_COLUMNS;
    let content = drawing + &text;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 640 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

const SHADE_COLUMNS: usize = 20;

fn shaded_page(content: &str, words: usize) -> Vec<u8> {
    let mut drawing = String::from(CONTENT);
    drawing.push('\n');
    drawing.push_str(content);
    drawing.push_str("BT /F1 4 Tf\n");
    for index in 0..words {
        drawing.push_str(&format!(
            "1 0 0 1 {} {} Tm (ab) Tj\n",
            2 + 10 * (index % SHADE_COLUMNS),
            302 + 10 * (index / SHADE_COLUMNS % 100)
        ));
    }
    drawing.push_str("ET\n");
    with_content(&drawing)
}

pub fn shaded_cells(count: usize) -> Vec<u8> {
    let mut drawing = String::new();
    for index in 0..count {
        let shade = 0.5 + 0.4 * ((index % 7) as f64 / 7.0);
        drawing.push_str(&format!(
            "{shade} g {} {} 10 10 re f\n",
            10 * (index % SHADE_COLUMNS),
            300 + 10 * (index / SHADE_COLUMNS)
        ));
    }
    shaded_page(&drawing, count)
}

const PANEL_ROWS: usize = 10;
const PANEL_LINES: [&str; 3] = [
    "our team grew fast this",
    "year and shipped three",
    "products to customers.",
];

pub fn shaded_panels(count: usize) -> Vec<u8> {
    let mut drawing = String::from(CONTENT);
    drawing.push('\n');
    let mut text = String::from("BT /F1 6 Tf\n");
    for index in 0..count {
        let (left, bottom) = (100 * (index % PANEL_ROWS), 300 + 100 * (index / PANEL_ROWS));
        for cell in 0..4 {
            let (x, y) = (left + 50 * (cell % 2), bottom + 50 * (cell / 2));
            let shade = 0.6 + 0.1 * (cell as f64);
            drawing.push_str(&format!("{shade} g {x} {y} 50 50 re f\n"));
            for (at, line) in PANEL_LINES.iter().enumerate() {
                text.push_str(&format!(
                    "1 0 0 1 {} {} Tm ({line}) Tj\n",
                    x + 2,
                    y + 40 - 8 * at
                ));
            }
        }
    }
    text.push_str("ET\n");
    drawing.push_str(&text);
    with_content(&drawing)
}

pub fn shaded_rows(count: usize) -> Vec<u8> {
    let mut drawing = String::new();
    for index in 0..count {
        drawing.push_str(&format!("0.9 g 10 {} 200 12 re f\n", 20 * index));
    }
    shaded_page(&drawing, count)
}

pub fn shaded_clutter(count: usize) -> Vec<u8> {
    let mut drawing = String::new();
    for index in 0..count {
        let shade = 0.5 + 0.4 * ((index % 11) as f64 / 11.0);
        drawing.push_str(&format!(
            "{shade} g {} 300 10 {} re f\n",
            10 * (index % 2),
            20 + index % 50
        ));
    }
    shaded_page(&drawing, count)
}

const NESTED_GRIDS: usize = 8;

pub fn crowd_under_nested_grids(glyphs: usize) -> Vec<u8> {
    let mut content = String::new();
    let (mut origin, mut width) = (10.0_f64, 5800.0_f64);
    for _ in 0..NESTED_GRIDS {
        let (mid, far) = (origin + width / 2.0, origin + width);
        for at in [origin, mid, far] {
            content.push_str(&format!("{origin} {at} {width} 0.5 re f\n"));
            content.push_str(&format!("{at} {origin} 0.5 {width} re f\n"));
        }
        origin += 3.0;
        width = width / 2.0 - 6.0;
    }
    content.push_str("BT /F1 2 Tf\n");
    for index in 0..glyphs {
        let rise = if index % 2 == 0 { 0.0 } else { 1.0 };
        content.push_str(&format!(
            "1 0 0 1 {} {} Tm (a) Tj\n",
            origin + 0.25 + 0.01 * (index % 40) as f64,
            origin + 0.25 + rise
        ));
    }
    content.push_str("ET\n");
    with_objects(|objects| {
        objects[2] = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 6000 6000] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".as_bytes().to_vec();
        objects[3] = stream_object("", &content);
    })
}

pub fn struck_hatched_and_highlighted_text(glyphs: usize) -> Vec<u8> {
    let end = 20 + 6 * glyphs;
    let row = "a".repeat(glyphs);
    let mut content = format!(
        "BT /F1 10 Tf 1 0 0 1 20 140 Tm ({row}) Tj 1 0 0 1 20 100 Tm ({row}) Tj 1 0 0 1 20 60 Tm ({row}) Tj ET\n"
    );
    for index in 0..glyphs {
        let x = 20 + 6 * index;
        let at = 141.0 + 3.0 * (index as f64 / glyphs as f64);
        let marked = 62.0 + (index as f64 / glyphs as f64);
        content.push_str(&format!("0.5 w 10 {at} m {} {at} l S\n", end + 10));
        content.push_str(&format!("{x} 102 m {} 102 l S\n", x + 6));
        content.push_str(&format!("8 w 20 {marked} m {end} {marked} l S\n"));
    }
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>", end + 40).into_bytes();
        objects[3] = stream_object("", &content);
        objects[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_vec();
    })
}

pub fn deep_forms(depth: usize) -> Vec<u8> {
    let first_form = 6;
    with_objects(|objects| {
        objects[2] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X {first_form} 0 R >> >> >>"
        )
        .into_bytes();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        for level in 0..depth {
            let next = first_form + level + 1;
            let data = if level + 1 == depth {
                "BT /F1 12 Tf 72 600 Td (deepest) Tj ET".to_string()
            } else {
                "BT /F1 12 Tf 72 650 Td (level) Tj ET /X Do".to_string()
            };
            objects.push(stream_object(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X {next} 0 R >> >>"
                ),
                &data,
            ));
        }
    })
}

pub fn fanned_forms(levels: usize) -> Vec<u8> {
    let first_form = 6;
    with_objects(|objects| {
        objects[2] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X {first_form} 0 R >> >> >>"
        )
        .into_bytes();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        for level in 0..levels {
            let next = first_form + level + 1;
            objects.push(stream_object(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X {next} 0 R >> >>"
                ),
                "BT /F1 12 Tf 72 650 Td (x) Tj ET /X Do /X Do",
            ));
        }
    })
}

pub fn self_drawing_form(draws: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &format!("{CONTENT}\n/X Do"));
        objects.push(stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >>",
            &format!("BT /F1 12 Tf 72 650 Td (again) Tj ET {}", "/X Do ".repeat(draws)),
        ));
    })
}

pub fn one_form_drawn_many_times(draws: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /F 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &"/F Do\n".repeat(draws));
        objects[4] = blank_stream_object("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", 4096);
    })
}

#[derive(Clone, Copy, Debug)]
pub enum Nesting {
    Array,
    Dictionary,
    Unclosed,
}

impl Nesting {
    pub const ALL: [Nesting; 3] = [Nesting::Array, Nesting::Dictionary, Nesting::Unclosed];

    fn value(self, depth: usize) -> String {
        match self {
            Nesting::Array => format!("{}{}", "[".repeat(depth), "]".repeat(depth)),
            Nesting::Dictionary => format!("{}1{}", "<< /A ".repeat(depth), " >>".repeat(depth)),
            Nesting::Unclosed => "[".repeat(depth * 50),
        }
    }
}

pub fn nested_as_object(depth: usize, nesting: Nesting) -> Vec<u8> {
    with_objects(|objects| objects.push(nesting.value(depth).into_bytes()))
}

pub fn nested_in_page(depth: usize, nesting: Nesting) -> Vec<u8> {
    let nested = nesting.value(depth);
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Extra {nested} >>").into_bytes();
    })
}

pub fn nested_in_content(depth: usize, nesting: Nesting) -> Vec<u8> {
    with_content(&format!("{CONTENT}\n{} TJ", nesting.value(depth)))
}

pub fn huge_object_references(count: usize) -> Vec<u8> {
    let references: String = (0..count)
        .map(|index| format!("{} 0 R ", 4_000_000_000_u64 + index as u64))
        .collect();
    with_objects(|objects| {
        objects[1] = format!("<< /Type /Pages /Kids [3 0 R {references}] /Count 1 >>").into_bytes();
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents [4 0 R {references}] /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
    })
}

pub fn inline_array_catalog(count: usize) -> Vec<u8> {
    let entries = "[1] ".repeat(count);
    with_objects(|objects| {
        objects[0] = format!("<< /Type /Catalog /Pages 2 0 R /Junk [{entries}] >>").into_bytes();
    })
}

pub fn xref_claiming(count: usize) -> Vec<u8> {
    let valid = valid_pdf();
    let text = String::from_utf8(valid.clone()).unwrap();
    let start = text.rfind("\nxref\n").unwrap() + 1;
    let end = text.rfind("trailer").unwrap();
    let mut bytes = valid[..start].to_vec();
    bytes.extend_from_slice(format!("xref\n4294967290 {count}\n").as_bytes());
    bytes.extend_from_slice(&b"0000000009 00000 n \n".repeat(6));
    bytes.extend_from_slice(&valid[end..]);
    bytes
}

pub fn page_tree(pages: usize, fan_out: usize) -> Vec<u8> {
    assemble(&tree_objects(pages, fan_out))
}

fn tree_objects(pages: usize, fan_out: usize) -> Vec<Vec<u8>> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        HELVETICA.as_bytes().to_vec(),
        stream_object("", CONTENT),
    ];
    let mut level: Vec<(usize, usize)> = Vec::new();
    for _ in 0..pages {
        objects.push(b"<< /Type /Page /Contents 4 0 R >>".to_vec());
        level.push((objects.len(), 1));
    }
    while level.len() > fan_out.max(2) {
        let mut parents = Vec::new();
        for group in level.chunks(fan_out.max(2)) {
            let kids: String = group
                .iter()
                .map(|(number, _)| format!("{number} 0 R "))
                .collect();
            let count: usize = group.iter().map(|(_, count)| count).sum();
            objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into_bytes());
            parents.push((objects.len(), count));
        }
        level = parents;
    }
    let kids: String = level
        .iter()
        .map(|(number, _)| format!("{number} 0 R "))
        .collect();
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {pages} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> >>"
    )
    .into_bytes();
    objects
}

pub fn flat_page_tree(pages: usize) -> Vec<u8> {
    page_tree(pages, usize::MAX)
}

pub fn deep_page_tree(depth: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[1] = b"<< /Type /Pages /Kids [6 0 R] /Count 1 >>".to_vec();
        for level in 0..depth {
            let next = 7 + level;
            let kids = if level + 1 == depth { 3 } else { next };
            objects.push(format!("<< /Type /Pages /Kids [{kids} 0 R] /Count 1 >>").into_bytes());
        }
    })
}

pub fn shared_node_page_tree(levels: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[1] = b"<< /Type /Pages /Kids [6 0 R] /Count 1 >>".to_vec();
        for level in 0..levels {
            let next = 7 + level;
            let kids = if level + 1 == levels {
                "3 0 R 3 0 R".to_string()
            } else {
                format!("{next} 0 R {next} 0 R")
            };
            objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count 1 >>").into_bytes());
        }
    })
}

pub fn repeated_kids(count: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            "3 0 R ".repeat(count)
        )
        .into_bytes();
    })
}

pub fn repeated_large_page(count: usize, junk: usize) -> Vec<u8> {
    with_objects(|objects| {
        let numbers: Vec<String> = (0..junk).map(|number| number.to_string()).collect();
        objects[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            "3 0 R ".repeat(count)
        )
        .into_bytes();
        objects[2] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Junk [{}] >>",
            numbers.join(" ")
        )
        .into_bytes();
    })
}

pub fn shared_font_pages(pages: usize) -> Vec<u8> {
    let entries = 200;
    let mut objects = tree_objects(pages, 8);
    let widths: String = (0..entries)
        .map(|index| format!("{} ", 500 + index))
        .collect();
    objects[2] = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Shared /FirstChar 32 /LastChar {} /Widths [{widths}] /ToUnicode {} 0 R >>",
        31 + entries,
        objects.len() + 1
    )
    .into_bytes();
    let mut map = String::from("1 begincodespacerange <00> <FF> endcodespacerange\n");
    map.push_str(&format!("{entries} beginbfchar\n"));
    for code in 0..entries {
        map.push_str(&format!("<{:02X}> <{:04X}>\n", code % 256, 0x4e00 + code));
    }
    map.push_str("endbfchar\n");
    objects.push(stream_object("", &map));
    assemble(&objects)
}

const FONT_PROGRAM_GROUPS: u32 = 3000;
const FONT_PROGRAM_SHOWN: u32 = 20;

fn font_program() -> Vec<u8> {
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&12u16.to_be_bytes());
    subtable.extend_from_slice(&0u16.to_be_bytes());
    subtable.extend_from_slice(&(16 + 12 * FONT_PROGRAM_GROUPS).to_be_bytes());
    subtable.extend_from_slice(&0u32.to_be_bytes());
    subtable.extend_from_slice(&FONT_PROGRAM_GROUPS.to_be_bytes());
    for index in 0..FONT_PROGRAM_GROUPS {
        let code = 0x4E00 + index;
        subtable.extend_from_slice(&code.to_be_bytes());
        subtable.extend_from_slice(&code.to_be_bytes());
        subtable.extend_from_slice(&(index + 1).to_be_bytes());
    }
    let mut cmap = Vec::new();
    cmap.extend_from_slice(&0u16.to_be_bytes());
    cmap.extend_from_slice(&1u16.to_be_bytes());
    cmap.extend_from_slice(&3u16.to_be_bytes());
    cmap.extend_from_slice(&10u16.to_be_bytes());
    cmap.extend_from_slice(&12u32.to_be_bytes());
    cmap.extend_from_slice(&subtable);
    let mut font = 0x0001_0000u32.to_be_bytes().to_vec();
    font.extend_from_slice(&1u16.to_be_bytes());
    font.extend_from_slice(&[0; 6]);
    font.extend_from_slice(b"cmap");
    font.extend_from_slice(&0u32.to_be_bytes());
    font.extend_from_slice(&28u32.to_be_bytes());
    font.extend_from_slice(&(cmap.len() as u32).to_be_bytes());
    font.extend_from_slice(&cmap);
    font
}

pub fn shared_font_program_pages(pages: usize) -> Vec<u8> {
    let mut objects = tree_objects(pages, 8);
    let first = objects.len() + 1;
    let shown: String = (1..=FONT_PROGRAM_SHOWN)
        .map(|glyph| format!("{glyph:04X}"))
        .collect();
    objects[2] = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /Big /Encoding /Identity-H /DescendantFonts [{first} 0 R] >>"
    )
    .into_bytes();
    objects[3] = stream_object("", &format!("BT /F1 12 Tf 72 700 Td <{shown}> Tj ET"));
    objects.push(
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Big /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity >>",
            first + 1
        )
        .into_bytes(),
    );
    objects.push(
        format!(
            "<< /Type /FontDescriptor /FontName /Big /Flags 4 /FontFile2 {} 0 R >>",
            first + 2
        )
        .into_bytes(),
    );
    let hex: String = font_program()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();
    objects.push(stream_object("/Filter /ASCIIHexDecode", &format!("{hex}>")));
    assemble(&objects)
}

const VERTICAL_RANGES: usize = 100;
pub fn many_headings(count: usize) -> Vec<u8> {
    let mut content = String::from("BT\n");
    for index in 0..count {
        let size = [10, 14, 18, 12][index % 4];
        content.push_str(&format!(
            "/F1 {size} Tf 1 0 0 1 {} {} Tm ({index}.{} Heading) Tj\n",
            20 + 7 * (index % 5),
            30 + 30 * index,
            index % 3,
        ));
    }
    content.push_str("ET\n");
    let height = 60 + 30 * count;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

const VERTICAL_SHOWN: &str = "034B034D034F0351";

pub fn many_vertical_columns(columns: usize) -> Vec<u8> {
    let ranges: String = (0..VERTICAL_RANGES)
        .map(|index| format!("{} {} -1000 500 880 ", 2000 + 10 * index, 2009 + 10 * index))
        .collect();
    let mut content = String::from("BT /F1 10 Tf\n");
    for column in 0..columns {
        content.push_str(&format!(
            "1 0 0 1 {} 750 Tm <{VERTICAL_SHOWN}> Tj\n",
            20 + 12 * column
        ));
    }
    content.push_str("ET\n");
    let width = 40 + 12 * columns;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
        objects[4] = format!("<< /Type /Font /Subtype /Type0 /BaseFont /Mincho /Encoding /Identity-V /DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Mincho /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> /DW 1000 /W2 [{ranges}] >>] >>").into_bytes();
    })
}

pub fn many_stacked_columns(columns: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for column in 0..columns {
        for row in 0..6 {
            content.push_str(&format!(
                "1 0 0 1 {} {} Tm <034B> Tj\n",
                20 + 12 * column,
                750 - 10 * row
            ));
        }
    }
    content.push_str("ET\n");
    let width = 40 + 12 * columns;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
        objects[4] = b"<< /Type /Font /Subtype /Type0 /BaseFont /Mincho /Encoding /Identity-H /DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Mincho /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> /DW 1000 >>] >>".to_vec();
    })
}

pub fn many_overprinted_runs(runs: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for run in 0..runs {
        let x = 20 + 6 * (run % 80);
        let y = 700 - 12 * (run / 80 % 50);
        for _ in 0..3 {
            content.push_str(&format!("1 0 0 1 {x} {y} Tm (Bold) Tj\n"));
        }
    }
    content.push_str("ET\n");
    with_objects(|objects| objects[3] = stream_object("", &content))
}

fn on_a_wide_page(content: &str) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20000 20000] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", content);
    })
}

pub fn turned(degrees: f64, x: f64, y: f64) -> String {
    let (sin, cos) = degrees.to_radians().sin_cos();
    format!("{cos:.9} {sin:.9} {:.9} {cos:.9} {x} {y} Tm", -sin)
}

pub fn many_tilted_lines(lines: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for line in 0..lines {
        let (x, y) = (
            100.0 + (line % 100) as f64 * 150.0,
            100.0 + (line / 100) as f64 * 150.0,
        );
        content.push_str(&format!("{} (tilted words) Tj\n", turned(30.0, x, y)));
    }
    content.push_str("ET\n");
    on_a_wide_page(&content)
}

pub fn many_tilted_angles(pairs: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for pair in 0..pairs {
        let (x, y) = (
            100.0 + (pair % 100) as f64 * 150.0,
            100.0 + (pair / 100) as f64 * 150.0,
        );
        let angle = 15.0 + (pair as f64 * 0.013) % 60.0;
        content.push_str(&format!("{} (ab) Tj\n", turned(angle, x, y)));
    }
    content.push_str("ET\n");
    on_a_wide_page(&content)
}

pub fn many_scattered_tilted_glyphs(glyphs: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for glyph in 0..glyphs {
        let (x, y) = (
            100.0 + (glyph % 100) as f64 * 150.0,
            100.0 + (glyph / 100) as f64 * 150.0,
        );
        let angle = 15.0 + (glyph as f64 * 0.013) % 60.0;
        content.push_str(&format!("{} (a) Tj\n", turned(angle, x, y)));
    }
    content.push_str("ET\n");
    on_a_wide_page(&content)
}

pub fn repeated_contents(references: usize) -> Vec<u8> {
    with_objects(|objects| {
        let listed = "4 0 R ".repeat(references);
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents [{listed}] /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &format!("{CONTENT}\n{}", "q Q ".repeat(250)));
    })
}

pub fn huge_content(operations: usize) -> Vec<u8> {
    let mut content = String::from(CONTENT);
    content.push('\n');
    content.push_str(&"q 1 0 0 1 0 0 cm Q\n".repeat(operations));
    with_content(&content)
}

pub fn huge_declared_length(length: usize) -> Vec<u8> {
    with_objects(|objects| objects[3] = stream_with_length("", CONTENT, length))
}

pub fn objects_without_an_index(count: usize) -> Vec<u8> {
    let mut objects = base_objects();
    for _ in 0..count {
        objects.push(b"<< /Type /Annot /Subtype /Text /Contents (note) >>".to_vec());
    }
    without_xref(&assemble(&objects))
}

pub fn obj_words_without_an_index(count: usize) -> Vec<u8> {
    let mut bytes = without_xref(&valid_pdf());
    bytes.extend_from_slice(&b"obj obj 1 obj 2 0 obj <<\n".repeat(count));
    bytes
}

pub fn nested_strings_without_an_index(depth: usize) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.extend_from_slice(&b"1 0 obj (".repeat(depth));
    bytes.extend(std::iter::repeat_n(b')', depth));
    bytes
}

pub fn unclosed_trailers_without_an_index(count: usize) -> Vec<u8> {
    let mut bytes = without_xref(&valid_pdf());
    bytes.extend_from_slice(&b"trailer << (".repeat(count));
    bytes
}

pub fn many_glyphs(glyphs: usize) -> Vec<u8> {
    let rows = glyphs / 40;
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..rows {
        let y = 12 * (rows - row) + 20;
        content.push_str(&format!(
            "1 0 0 1 72 {y} Tm (Name of item) Tj 1 0 0 1 250 {y} Tm (Date of it) Tj 1 0 0 1 420 {y} Tm (Total sum) Tj\n"
        ));
    }
    content.push_str("ET\n");
    let media_height = 12 * rows + 60;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn one_long_line(glyphs: usize) -> Vec<u8> {
    with_content(&format!(
        "BT /F1 1 Tf 0 700 Td ({}) Tj ET",
        "ab ".repeat(glyphs / 3)
    ))
}

pub fn glyphs_drawn_right_to_left(glyphs: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 1 Tf\n");
    for at in (0..glyphs).rev() {
        content.push_str(&format!(
            "1 0 0 1 {} 100 Tm (n) Tj\n",
            10.0 + at as f64 * 0.5
        ));
    }
    content.push_str("ET\n");
    with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40000 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec();
        objects[3] = stream_object("", &content);
    })
}

pub fn glyphs_on_many_baselines(glyphs: usize) -> Vec<u8> {
    const PER_BASELINE: usize = 400;
    let mut content = String::from("BT /F1 1 Tf\n");
    for at in 0..glyphs {
        let (x, y) = (
            5.0 + (at % PER_BASELINE) as f64 * 3.5,
            50.0 + (at / PER_BASELINE) as f64 * 1.5,
        );
        content.push_str(&format!("1 0 0 1 {x} {y} Tm (n) Tj\n"));
    }
    content.push_str("ET\n");
    let height = 100 + glyphs / PER_BASELINE * 2;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2000 {height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn two_big_pieces_then_many_small(glyphs: usize) -> Vec<u8> {
    const ADVANCE: f64 = 0.556;
    const PER_ROW: usize = 4500;
    let mut content = String::from("BT /F1 1 Tf\n");
    let mut separators = 0;
    let mut separator = |content: &mut String| {
        let (x, y) = (
            10.0 + (separators % PER_ROW) as f64 * 3.0,
            3000.0 + (separators / PER_ROW) as f64 * 10.0,
        );
        separators += 1;
        content.push_str(&format!("1 0 0 1 {x:.4} {y:.4} Tm (n) Tj\n"));
    };
    let first = 10.0 + ADVANCE * glyphs as f64 - 0.2;
    for at in 0..glyphs {
        let x = first + at as f64 * ADVANCE;
        content.push_str(&format!("1 0 0 1 {x:.4} 403.9 Tm (n) Tj\n"));
    }
    separator(&mut content);
    for at in 0..glyphs {
        let x = 10.0 + at as f64 * ADVANCE;
        content.push_str(&format!("1 0 0 1 {x:.4} 404.1 Tm (n) Tj\n"));
    }
    let end = first + glyphs as f64 * ADVANCE;
    for at in 0..glyphs {
        separator(&mut content);
        let x = end + at as f64 * ADVANCE;
        content.push_str(&format!("1 0 0 1 {x:.4} 403.9 Tm (n) Tj\n"));
    }
    content.push_str("ET\n");
    let width = (end + glyphs as f64 * ADVANCE).max(10.0 + 3.0 * PER_ROW as f64) as usize + 100;
    let height = 3100 + glyphs / PER_ROW * 10;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

const FUSED_PITCH: usize = 30;
const FUSED_ROWS: usize = 3;

pub fn fused_cells(count: usize) -> Vec<u8> {
    let top = 100 + 12 * (FUSED_ROWS + 1);
    let end = 20 + FUSED_PITCH * count + 40;
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..FUSED_ROWS {
        let y = top - 12 * row;
        for cell in 0..count {
            content.push_str(&format!(
                "1 0 0 1 {} {y} Tm (a) Tj\n",
                20 + FUSED_PITCH * cell
            ));
        }
        content.push_str(&format!("1 0 0 1 {end} {y} Tm (z) Tj\n"));
    }
    let y = top - 12 * FUSED_ROWS;
    let words: Vec<String> = (0..count).map(|cell| format!("wxy{}", cell % 10)).collect();
    content.push_str(&format!("1 0 0 1 {end} {y} Tm (z) Tj\n"));
    content.push_str(&format!("1 0 0 1 20 {y} Tm ({}) Tj\nET\n", words.join(" ")));
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>", end + 80, top + 40).into_bytes();
        objects[3] = stream_object("", &content);
        objects[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_vec();
    })
}

const SHEET_ROWS: usize = 9;
const SHEET_PITCH: usize = 25;

pub fn figure_sheet(columns: usize) -> Vec<u8> {
    let top = 100 + 12 * SHEET_ROWS;
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..SHEET_ROWS {
        let y = top - 12 * row;
        content.push_str(&format!("1 0 0 1 20 {y} Tm (Row) Tj\n"));
        for column in 0..columns {
            let text = match row % 3 {
                2 => "ab".to_string(),
                _ => (100 + (row + column) % 800).to_string(),
            };
            let x = 60 + SHEET_PITCH * column;
            content.push_str(&format!("1 0 0 1 {x} {y} Tm ({text}) Tj\n"));
        }
    }
    content.push_str("ET\n");
    let width = 60 + SHEET_PITCH * columns + 40;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>", top + 40).into_bytes();
        objects[3] = stream_object("", &content);
        objects[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec();
    })
}

pub fn many_fonts_on_one_line(fonts: usize) -> Vec<u8> {
    let first_font = 6;
    let listed: String = (0..fonts)
        .map(|index| format!("/G{index} {} 0 R ", first_font + index))
        .collect();
    let mut content = String::from("BT 1 0 0 1 0 700 Tm\n");
    for index in 0..fonts {
        content.push_str(&format!("/G{index} 1 Tf (a) Tj\n"));
    }
    content.push_str("ET\n");
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << {listed} >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
        for index in 0..fonts {
            objects.push(
                format!("<< /Type /Font /Subtype /Type1 /BaseFont /Face{index} >>").into_bytes(),
            );
        }
    })
}

pub fn huge_dictionary(keys: usize) -> Vec<u8> {
    let extra: String = (0..keys)
        .map(|index| format!("/K{index} {index} "))
        .collect();
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> {extra} >>").into_bytes();
    })
}

pub fn many_links(count: usize) -> Vec<u8> {
    let links: String = (0..count)
        .map(|index| {
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [72 690 300 710] /A << /S /URI /URI (http://link.test/{index}) >> >> "
            )
        })
        .collect();
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{links}] >>").into_bytes();
        objects[3] = stream_object("", "BT /F1 12 Tf 72 695 Td (Hello damaged world) Tj ET");
    })
}

pub fn alternating_emphasis(runs: usize) -> Vec<u8> {
    let mut content = String::from("BT 1 0 0 1 0 700 Tm\n");
    for index in 0..runs {
        let font = if index % 2 == 0 { "F1" } else { "F2" };
        content.push_str(&format!("/{font} 1 Tf (ab ) Tj\n"));
    }
    content.push_str("ET\n");
    with_objects(|objects| {
        objects[2] = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>".as_bytes().to_vec();
        objects[3] = stream_object("", &content);
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    })
}

pub fn many_marked_lines(lines: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..lines {
        let y = 12 * (lines - row) + 20;
        content.push_str(&format!("1 0 0 1 72 {y} Tm (line {row} of text) Tj\n"));
    }
    content.push_str("ET\n");
    let links: String = (0..lines)
        .map(|row| {
            let y = 12 * (lines - row) + 20;
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [72 {} 200 {}] /A << /S /URI /URI (http://link.test/{row}) >> >> ",
                y - 2,
                y + 9
            )
        })
        .collect();
    let media_height = 12 * lines + 60;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{links}] >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

fn list_page(items: usize, line: impl Fn(usize) -> (usize, String)) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let (x, text) = line(row);
        let y = 12 * (items - row) + 20;
        content.push_str(&format!("1 0 0 1 {x} {y} Tm ({text}) Tj\n"));
    }
    content.push_str("ET\n");
    let media_height = 12 * items + 60;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1000 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

fn page_of_content(content: &str, media_height: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", content);
    })
}

const CHART_ACROSS: usize = 4;

pub fn many_charts(count: usize) -> Vec<u8> {
    let mut content = String::new();
    for index in 0..count {
        let left = 20 + 140 * (index % CHART_ACROSS);
        let bottom = 40 + 100 * (index / CHART_ACROSS);
        content.push_str(&format!("{left} {bottom} m {} {bottom} l S\n", left + 100));
        for (bar, height) in [30, 60, 45].into_iter().enumerate() {
            content.push_str(&format!(
                "0.4 g {} {bottom} 20 {height} re f 0 g\nBT /F1 6 Tf 1 0 0 1 {} {} Tm (v{bar}) Tj ET\n",
                left + 10 + 30 * bar,
                left + 12 + 30 * bar,
                bottom + height + 3
            ));
        }
        content.push_str(&format!(
            "BT /F1 6 Tf 1 0 0 1 {left} {} Tm (low) Tj ET\n",
            bottom - 8
        ));
    }
    page_of_content(&content, 100 * (count / CHART_ACROSS + 2))
}

pub fn one_chart_of_many_bars(count: usize) -> Vec<u8> {
    let mut content = String::from("20 40 m 20000 40 l S\n");
    for bar in 0..count {
        let height = 20 + (bar * 7) % 50;
        content.push_str(&format!(
            "0.4 g {} 40 4 {height} re f 0 g\nBT /F1 3 Tf 1 0 0 1 {} {} Tm (v) Tj ET\n",
            20 + 6 * bar,
            20 + 6 * bar,
            40 + height + 2
        ));
    }
    page_of_content(&content, 200)
}

pub fn vector_bullet_list(items: usize) -> Vec<u8> {
    let mut content = String::new();
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "60 {y} m 63 {y} 63 {} 61.5 {} c 60 {} 60 {y} 60 {y} c h f\nBT /F1 10 Tf 1 0 0 1 72 {} Tm (item number {row}) Tj ET\n",
            y + 3,
            y + 3,
            y + 3,
            y - 2
        ));
    }
    page_of_content(&content, 12 * items + 60)
}

const IMAGE: &str =
    "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8";
const INLINE_IMAGE: &str = "BI /W 2 /H 2 /CS /G /BPC 8 ID abcd EI";

pub fn page_with_image(content: &str, media_height: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 6 0 R /Im2 7 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", content);
        objects.push(stream_object(IMAGE, &"x".repeat(64)));
        objects.push(stream_object(IMAGE, &"y".repeat(64)));
    })
}

fn picture_item(picture: &str, row: usize, y: usize, x: usize) -> String {
    format!(
        "q 8 0 0 8 60 {} cm {picture} Q\nBT /F1 10 Tf 1 0 0 1 {x} {y} Tm (item number {row}) Tj ET\n",
        y + 1
    )
}

pub fn image_bullet_list(items: usize) -> Vec<u8> {
    let mut content = String::new();
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        let picture = if row % 2 == 0 { "/Im1 Do" } else { "/Im2 Do" };
        content.push_str(&picture_item(picture, row, y, 72));
    }
    page_with_image(&content, 12 * items + 60)
}

pub fn inline_image_bullet_list(items: usize) -> Vec<u8> {
    let mut content = String::new();
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&picture_item(INLINE_IMAGE, row, y, 72));
    }
    page_with_image(&content, 12 * items + 60)
}

pub fn checked_box_list(items: usize) -> Vec<u8> {
    let mut content = String::new();
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "60 {} 8 8 re S 61 {y} 5 5 re f\nBT /F1 10 Tf 1 0 0 1 72 {y} Tm (item number {row}) Tj ET\n",
            y - 1
        ));
    }
    page_of_content(&content, 12 * items + 60)
}

pub fn marker_set_apart_list(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "1 0 0 1 60 {y} Tm ({}.) Tj 1 0 0 1 100 {y} Tm (item number {row}) Tj\n",
            row % 900 + 1
        ));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * items + 60)
}

pub fn far_marker_list(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "1 0 0 1 60 {y} Tm ({}.) Tj 1 0 0 1 300 {y} Tm (item number {row}) Tj\n",
            row % 900 + 1
        ));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * items + 60)
}

pub fn alike_far_markers(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        let value = row % 2 + 1;
        content.push_str(&format!(
            "1 0 0 1 60 {y} Tm ({value}.) Tj 1 0 0 1 {} {y} Tm (item number {row}) Tj\n",
            300 + row % 250 * 7
        ));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * items + 60)
}

pub fn misaligned_far_markers(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 1 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        let value = row % 2 + 1;
        content.push_str(&format!(
            "1 0 0 1 60 {y} Tm ({value}.) Tj 1 0 0 1 {} {y} Tm (item) Tj\n",
            100 + row * 2
        ));
    }
    content.push_str("ET\n");
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 14000 {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>", 12 * items + 60).into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn numbered_table(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "1 0 0 1 72 {y} Tm ({}.) Tj 1 0 0 1 200 {y} Tm (name {row}) Tj 1 0 0 1 350 {y} Tm ({}) Tj\n",
            row % 900 + 1,
            row % 90 + 10
        ));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * items + 60)
}

pub fn numbered_table_with_inner_gap(items: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let y = 12 * (items - row) + 20;
        content.push_str(&format!(
            "1 0 0 1 72 {y} Tm ({}.) Tj 1 0 0 1 200 {y} Tm (Alice) Tj \
             1 0 0 1 250 {y} Tm (Kim) Tj 1 0 0 1 400 {y} Tm ({}) Tj\n",
            row + 1,
            row % 90 + 10
        ));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * items + 60)
}

pub fn list_in_two_columns(items: usize) -> Vec<u8> {
    let rows = items / 2 + 1;
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..items {
        let (x, line) = if row < rows {
            (72, row)
        } else {
            (320, row - rows)
        };
        let y = 12 * (rows - line) + 20;
        content.push_str(&format!("1 0 0 1 {x} {y} Tm (- item number {row}) Tj\n"));
    }
    content.push_str("ET\n");
    page_of_content(&content, 12 * rows + 60)
}

const PROSE_WORDS: [&str; 7] = [
    "lantern", "river", "quiet", "window", "harbor", "copper", "meadow",
];

fn prose_line(row: usize, column: usize) -> String {
    (0..5)
        .map(|word| PROSE_WORDS[(row * 3 + column * 2 + word) % PROSE_WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn prose_columns(rows: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..rows {
        let y = 12 * (rows - row) + 20;
        for column in 0..3 {
            let x = 40 + 190 * column;
            let text = prose_line(row, column);
            content.push_str(&format!("1 0 0 1 {x} {y} Tm ({text}) Tj\n"));
        }
    }
    content.push_str("ET\n");
    let media_height = 12 * rows + 60;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn numbered_prose(rows: usize) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for row in 0..rows {
        let y = 12 * (rows - row) + 20;
        let text = prose_line(row, 0);
        content.push_str(&format!("1 0 0 1 40 {y} Tm ({}) Tj\n", row % 25 + 1));
        content.push_str(&format!("1 0 0 1 100 {y} Tm ({text}) Tj\n"));
    }
    content.push_str("ET\n");
    let media_height = 12 * rows + 60;
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {media_height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn long_list(items: usize) -> Vec<u8> {
    list_page(items, |row| (72, format!("- item number {row}")))
}

pub fn long_numbered_list(items: usize) -> Vec<u8> {
    list_page(items, |row| {
        (72, format!("{}. item number {row}", row % 900 + 1))
    })
}

pub fn long_lettered_list(items: usize) -> Vec<u8> {
    list_page(items, |row| {
        let letter = char::from(b'a' + (row % 26) as u8);
        (72, format!("{letter}\\) item number {row}."))
    })
}

pub fn deepening_list(items: usize) -> Vec<u8> {
    list_page(items, |row| {
        (72 + 20 * (row % 40), format!("- item number {row}"))
    })
}

pub fn sawtooth_list(items: usize) -> Vec<u8> {
    list_page(items, |row| {
        let step = row % 12;
        (
            72 + 20 * step.min(11 - step) * (step / 6 + 1),
            format!("- item number {row}"),
        )
    })
}

fn footnote_page(count: usize, spacing: usize, mark_of: impl Fn(usize) -> usize) -> Vec<u8> {
    let half = 16usize.max(spacing) * count + 60;
    let mut content = String::new();
    for row in 0..count {
        let y = 2 * half - 30 - 16 * row;
        let mark = mark_of(row);
        content.push_str(&format!(
            "BT 1 0 0 1 72 {y} Tm /F1 12 Tf (A claim number {row}) Tj /F1 7 Tf 5 Ts ({mark}) Tj 0 Ts /F1 12 Tf ( and more words after it) Tj ET\n"
        ));
    }
    for row in 0..count {
        let y = 20 + spacing * (count - row);
        content.push_str(&format!(
            "BT 1 0 0 1 72 {y} Tm /F1 7 Tf ({} note text of the footnote) Tj ET\n",
            mark_of(row)
        ));
    }
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>", 2 * half).into_bytes();
        objects[3] = stream_object("", &content);
    })
}

pub fn many_footnote_marks(count: usize) -> Vec<u8> {
    footnote_page(count, 9, |row| row % 900 + 1)
}

pub fn many_separate_footnotes(count: usize) -> Vec<u8> {
    footnote_page(count, 40, |row| row % 900 + 1)
}

pub fn many_footnotes_with_one_mark(count: usize) -> Vec<u8> {
    footnote_page(count, 40, |_| 1)
}

const LAYER_PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /Properties << /L 6 0 R >> >> >>";

pub fn layered_pdf(
    catalog_extra: &str,
    page_properties: &str,
    content: &str,
    mut more: Vec<Vec<u8>>,
) -> Vec<u8> {
    with_objects(|objects| {
        objects[0] = format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>").into_bytes();
        objects[2] = LAYER_PAGE.replace("/L 6 0 R", page_properties).into_bytes();
        objects[3] = stream_object("", content);
        objects.push(b"<< /Type /OCG /Name (Layer) >>".to_vec());
        objects.append(&mut more);
    })
}

const HIDE_L: &str = "/OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> >>";

pub fn nested_hidden_marks(depth: usize) -> Vec<u8> {
    let content = format!(
        "BT /F1 12 Tf 72 700 Td (kept) Tj {}(hidden) Tj {}ET",
        "/OC /L BDC ".repeat(depth),
        "EMC ".repeat(depth)
    );
    layered_pdf(HIDE_L, "/L 6 0 R", &content, vec![])
}

pub fn many_memberships(count: usize) -> Vec<u8> {
    let properties: String = (0..count)
        .map(|index| format!("/P{index} {} 0 R ", 7 + index))
        .collect();
    let content = format!(
        "BT /F1 12 Tf 72 700 Td (kept) Tj {}ET",
        (0..count)
            .map(|index| format!("/OC /P{index} BDC (hidden) Tj EMC "))
            .collect::<String>()
    );
    let memberships = (0..count)
        .map(|_| {
            b"<< /Type /OCMD /VE [/And 6 0 R [/Not [/Or 6 0 R 6 0 R]] [/Or 6 0 R 6 0 R]] >>"
                .to_vec()
        })
        .collect();
    layered_pdf(
        HIDE_L,
        &format!("/L 6 0 R {properties}"),
        &content,
        memberships,
    )
}

pub fn one_membership_drawn_many_times(draws: usize) -> Vec<u8> {
    let content = format!(
        "BT /F1 12 Tf 72 700 Td (kept) Tj {}ET",
        "/OC /M BDC (hidden) Tj EMC ".repeat(draws)
    );
    let members = "6 0 R ".repeat(1000);
    layered_pdf(
        HIDE_L,
        "/M 7 0 R",
        &content,
        vec![format!("<< /Type /OCMD /OCGs [{members}] /P /AllOff >>").into_bytes()],
    )
}

pub fn huge_off_array(count: usize) -> Vec<u8> {
    let listed = "6 0 R ".repeat(count);
    let catalog = format!(
        "/OCProperties << /OCGs [6 0 R] /D << /BaseState /OFF /OFF [{listed}] /ON [{listed}] >> >>"
    );
    layered_pdf(
        &catalog,
        "/L 6 0 R",
        "BT /F1 12 Tf 72 700 Td /OC /L BDC (kept) Tj EMC ET",
        vec![],
    )
}

pub fn cyclic_expressions(count: usize) -> Vec<u8> {
    let content = format!(
        "BT /F1 12 Tf 72 700 Td (kept) Tj {}ET",
        "/OC /M BDC (hidden) Tj EMC ".repeat(count)
    );
    layered_pdf(
        HIDE_L,
        "/M 7 0 R",
        &content,
        vec![
            b"<< /Type /OCMD /VE [/And 6 0 R 8 0 R] >>".to_vec(),
            b"[/Or 6 0 R 8 0 R 8 0 R]".to_vec(),
        ],
    )
}

const WIDGET_APPEARANCE: &str = "BT /F1 10 Tf 2 4 Td (Filled) Tj ET";

pub fn widgets_sharing_appearance_of(count: usize, length: usize) -> Vec<u8> {
    let widgets: String = (0..count)
        .map(|index| {
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [72 {} 172 {}] /AP << /N 6 0 R >> >> ",
                10 + index * 30,
                28 + index * 30
            )
        })
        .collect();
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{widgets}] >>").into_bytes();
        let mut appearance = format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 100 18] /Resources << /Font << /F1 5 0 R >> >> /Length {} >>\nstream\n",
            length + WIDGET_APPEARANCE.len() + 1
        )
        .into_bytes();
        appearance.extend_from_slice(&vec![b' '; length]);
        appearance.extend_from_slice(WIDGET_APPEARANCE.as_bytes());
        appearance.extend_from_slice(b"\nendstream");
        objects.push(appearance);
    })
}

pub fn widgets_under_parent(widgets: usize, kids: usize) -> Vec<u8> {
    let parent = 7 + widgets;
    let annots: String = (0..widgets)
        .map(|index| format!("{} 0 R ", 7 + index))
        .collect();
    let padding = "5 0 R ".repeat(kids);
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [{annots}] >>").into_bytes();
        objects.push(stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 18] /Resources << /Font << /F1 5 0 R >> >>",
            WIDGET_APPEARANCE,
        ));
        for index in 0..widgets {
            objects.push(
                format!(
                    "<< /Type /Annot /Subtype /Widget /Parent {parent} 0 R /Rect [72 {} 172 {}] /AP << /N 6 0 R >> >>",
                    10 + index % 700,
                    28 + index % 700
                )
                .into_bytes(),
            );
        }
        objects.push(format!("<< /FT /Tx /Ff 0 /Q 1 /Kids [{annots}{padding}] >>").into_bytes());
    })
}

pub fn widgets_sharing_appearance(count: usize) -> Vec<u8> {
    let widgets: String = (0..count)
        .map(|index| {
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [72 {} 172 {}] /AP << /N 6 0 R >> >> ",
                10 + index % 700,
                28 + index % 700
            )
        })
        .collect();
    with_objects(|objects| {
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{widgets}] >>").into_bytes();
        objects.push(stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 18] /Resources << /Font << /F1 5 0 R >> >>",
            WIDGET_APPEARANCE,
        ));
    })
}

pub fn widget_nested_under_parents(depth: usize) -> Vec<u8> {
    with_objects(|objects| {
        objects[2] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [6 0 R] >>".to_vec();
        objects.push(
            b"<< /Type /Annot /Subtype /Widget /Rect [72 10 172 28] /Parent 7 0 R >>".to_vec(),
        );
        for level in 0..depth {
            let parent = 8 + level;
            objects.push(format!("<< /Parent {parent} 0 R >>").into_bytes());
        }
        objects.push(b"<< /FT /Tx >>".to_vec());
    })
}

fn tagged_pdf(content: &str, tree: Vec<Vec<u8>>) -> Vec<u8> {
    with_objects(|objects| {
        objects[0] =
            b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
                .to_vec();
        objects[3] = stream_object("", content);
        objects.extend(tree);
    })
}

fn struct_root(kids: &str) -> Vec<u8> {
    format!("<< /Type /StructTreeRoot /K {kids} >>").into_bytes()
}

fn struct_element(kind: &str, kids: &str) -> Vec<u8> {
    format!("<< /Type /StructElem /S /{kind} /P 6 0 R /Pg 3 0 R /K {kids} >>").into_bytes()
}

pub const FIGURE_CONTENT: &str = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\n/Figure << /MCID 0 >> BDC q 200 0 0 100 72 500 cm /Im1 Do Q EMC\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";

pub fn figure_pdf(content: &str, figures: &[String]) -> Vec<u8> {
    let kids: String = (0..figures.len())
        .map(|index| format!("{} 0 R ", 7 + index))
        .collect();
    let mut tree = vec![struct_root(&format!("[{kids}]"))];
    tree.extend(figures.iter().map(|entries| {
        format!("<< /Type /StructElem /S /Figure /P 6 0 R /Pg 3 0 R {entries} >>").into_bytes()
    }));
    let image = 7 + figures.len();
    with_objects(|objects| {
        objects[0] =
            b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
                .to_vec();
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 {image} 0 R >> >> >>").into_bytes();
        objects[3] = stream_object("", content);
        objects.extend(tree);
        objects.push(stream_object(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8",
            "x",
        ));
    })
}

const STAMP_CONTENT: &str = "BT /F1 12 Tf 72 700 Td (Above the figure) Tj ET\nBT /F1 12 Tf 72 400 Td (Below the figure) Tj ET";

pub fn stamp_pdf(
    kind: &str,
    appearance: Option<&str>,
    annotations: &[String],
    figures: &[String],
) -> Vec<u8> {
    stamp_pdf_on(STAMP_CONTENT, kind, appearance, annotations, figures)
}

pub fn stamp_pdf_on(
    content: &str,
    kind: &str,
    appearance: Option<&str>,
    annotations: &[String],
    figures: &[String],
) -> Vec<u8> {
    let first = 7 + annotations.len();
    let kids: String = (0..figures.len())
        .map(|index| format!("{} 0 R ", first + index))
        .collect();
    let refs: String = (0..annotations.len())
        .map(|index| format!("{} 0 R ", 7 + index))
        .collect();
    let drawn = first + figures.len();
    let normal = match appearance {
        Some(_) => format!("/AP << /N {drawn} 0 R >>"),
        None => String::new(),
    };
    let mut tree: Vec<Vec<u8>> = vec![struct_root(&format!("[{kids}]"))];
    tree.extend(annotations.iter().map(|entries| {
        format!("<< /Type /Annot /Subtype /Stamp /P 3 0 R {normal} {entries} >>").into_bytes()
    }));
    tree.extend(figures.iter().map(|entries| {
        format!("<< /Type /StructElem /S /{kind} /P 6 0 R /Pg 3 0 R {entries} >>").into_bytes()
    }));
    tree.extend(appearance.map(|content| {
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 100] /Resources << /Font << /F1 5 0 R >> >>",
            content,
        )
    }));
    with_objects(|objects| {
        objects[0] =
            b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
                .to_vec();
        objects[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{refs}] >>").into_bytes();
        objects[3] = stream_object("", content);
        objects.extend(tree);
    })
}

pub fn many_stamps(count: usize) -> Vec<u8> {
    let annotations: Vec<String> = (0..count)
        .map(|index| format!("/Rect [72 {} 90 {}]", 20 + index % 300, 30 + index % 300))
        .collect();
    let figures: Vec<String> = (0..count)
        .map(|index| {
            format!(
                "/Alt (Stamp {index}) /K << /Type /OBJR /Pg 3 0 R /Obj {} 0 R >>",
                7 + index
            )
        })
        .collect();
    stamp_pdf("Figure", None, &annotations, &figures)
}

pub fn many_figures(count: usize) -> Vec<u8> {
    let mut content = String::from(CONTENT);
    content.push('\n');
    for index in 0..count {
        let y = 20 + index % 700;
        content.push_str(&format!(
            "/Figure << /MCID {index} >> BDC q 10 0 0 10 72 {y} cm /Im1 Do Q EMC\n"
        ));
    }
    let figures: Vec<String> = (0..count)
        .map(|index| format!("/Alt (Figure {index}) /K {index}"))
        .collect();
    figure_pdf(&content, &figures)
}

pub fn one_long_alt(length: usize) -> Vec<u8> {
    let alt = "word ".repeat(length / 5);
    figure_pdf(FIGURE_CONTENT, &[format!("/Alt ({alt}) /K 0")])
}

pub fn wide_structure(count: usize) -> Vec<u8> {
    let kids: String = (0..count)
        .map(|index| format!("{} 0 R ", 7 + index))
        .collect();
    let mut tree = vec![struct_root(&format!("[{kids}]"))];
    tree.extend((0..count).map(|index| struct_element("H1", &index.to_string())));
    tagged_pdf(CONTENT, tree)
}

pub fn deep_structure(depth: usize) -> Vec<u8> {
    let mut tree = vec![struct_root("7 0 R")];
    tree.extend((0..depth).map(|level| match level + 1 == depth {
        true => struct_element("Div", "0"),
        false => struct_element("Div", &format!("[{} 0 R]", 8 + level)),
    }));
    tagged_pdf(CONTENT, tree)
}

pub fn nested_direct_structure(count: usize) -> Vec<u8> {
    let numbers: String = (0..count).map(|index| format!("{index} ")).collect();
    let mut kids = format!("[{numbers}]");
    for _ in 0..30 {
        kids = format!("[<< /S /Div /Pg 3 0 R /K {kids} >>]");
    }
    tagged_pdf(CONTENT, vec![struct_root(&kids)])
}

pub fn cyclic_structure(count: usize) -> Vec<u8> {
    let mut tree = vec![struct_root("7 0 R")];
    tree.extend((0..count).map(|index| {
        let next = 7 + (index + 1) % count;
        let own = 7 + index;
        struct_element("Div", &format!("[{next} 0 R 7 0 R {own} 0 R {index}]"))
    }));
    tagged_pdf(CONTENT, tree)
}

pub fn repeated_kid(count: usize) -> Vec<u8> {
    let kids = "8 0 R ".repeat(count);
    let tree = vec![
        struct_root("7 0 R"),
        struct_element("Div", &format!("[{kids}]")),
        struct_element("H1", "0"),
    ];
    tagged_pdf(CONTENT, tree)
}

pub fn many_tagged_marks(count: usize) -> Vec<u8> {
    let marks: String = (0..count)
        .map(|index| format!("/P << /MCID {index} >> BDC EMC "))
        .collect();
    let content = format!("{CONTENT}\n{marks}");
    tagged_pdf(
        &content,
        vec![struct_root("7 0 R"), struct_element("H1", "0")],
    )
}

pub fn nested_tagged_marks(depth: usize) -> Vec<u8> {
    let content = format!(
        "BT /F1 12 Tf 72 700 Td {}(Hello) Tj {}ET",
        "/Span << /MCID 0 >> BDC ".repeat(depth),
        "EMC ".repeat(depth)
    );
    tagged_pdf(
        &content,
        vec![struct_root("7 0 R"), struct_element("H1", "0")],
    )
}

pub struct Spot {
    pub kind: &'static str,
    pub text: String,
    pub attributes: String,
    pub at: (f64, f64),
}

pub fn spot(kind: &'static str, text: &str, at: (f64, f64)) -> Spot {
    Spot {
        kind,
        text: text.to_string(),
        attributes: String::new(),
        at,
    }
}

pub fn spanning(mut spot: Spot, spans: &str) -> Spot {
    spot.attributes = format!("/A << /O /Table {spans} >>");
    spot
}

fn allocate(objects: &mut Vec<Vec<u8>>) -> usize {
    objects.push(Vec::new());
    5 + objects.len()
}

/// A page whose tagged tables are the given ones: each is its rows of cells and how many of the
/// first rows are set under a `THead`, the rest then going under a `TBody`.
pub fn tagged_tables(tables: &[(Vec<Vec<Spot>>, usize)]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![Vec::new()];
    let mut content = String::new();
    let mut mcid = 0;
    let mut table_refs = String::new();
    for (rows, head_rows) in tables {
        let table = allocate(&mut objects);
        table_refs.push_str(&format!("{table} 0 R "));
        let mut groups = Vec::new();
        if *head_rows > 0 {
            groups.push(("THead", 0..*head_rows, allocate(&mut objects)));
            groups.push(("TBody", *head_rows..rows.len(), allocate(&mut objects)));
        }
        let mut row_refs = Vec::new();
        for row in rows {
            let number = allocate(&mut objects);
            row_refs.push(number);
            let mut kids = String::new();
            for spot in row {
                let cell = allocate(&mut objects);
                content.push_str(&format!(
                    "/{} << /MCID {mcid} >> BDC BT /F1 12 Tf {} {} Td ({}) Tj ET EMC\n",
                    spot.kind, spot.at.0, spot.at.1, spot.text
                ));
                kids.push_str(&format!("{cell} 0 R "));
                objects[cell - 6] = format!(
                    "<< /S /{} /Pg 3 0 R /K {mcid} {} >>",
                    spot.kind, spot.attributes
                )
                .into_bytes();
                mcid += 1;
            }
            objects[number - 6] = struct_element("TR", &format!("[{kids}]"));
        }
        let refs = |range: std::ops::Range<usize>| -> String {
            range.map(|at| format!("{} 0 R ", row_refs[at])).collect()
        };
        match groups.is_empty() {
            true => {
                objects[table - 6] = struct_element("Table", &format!("[{}]", refs(0..rows.len())))
            }
            false => {
                let heads: String = groups
                    .iter()
                    .map(|(_, _, at)| format!("{at} 0 R "))
                    .collect();
                objects[table - 6] = struct_element("Table", &format!("[{heads}]"));
                for (kind, range, at) in groups {
                    objects[at - 6] = struct_element(kind, &format!("[{}]", refs(range)));
                }
            }
        }
    }
    objects[0] = struct_root(&format!("[{table_refs}]"));
    tagged_pdf(&content, objects)
}

pub fn many_tagged_tables(count: usize) -> Vec<u8> {
    let tables: Vec<(Vec<Vec<Spot>>, usize)> = (0..count)
        .map(|table| {
            let (x, y) = (20.0, 780.0 - 40.0 * table as f64);
            let rows = (0..2)
                .map(|row| {
                    (0..2)
                        .map(|col| {
                            let at = (x + 110.0 * col as f64, y - 16.0 * row as f64);
                            spot("TD", "a", at)
                        })
                        .collect()
                })
                .collect();
            (rows, 0)
        })
        .collect();
    tagged_tables(&tables)
}

pub fn one_huge_row_over_many_tiny_ones(count: usize) -> Vec<u8> {
    let mut rows: Vec<Vec<Spot>> = vec![
        (0..count)
            .map(|col| spot("TD", "a", (110.0 * col as f64, 780.0)))
            .collect(),
    ];
    rows.extend((0..count).map(|row| {
        vec![
            spot("TD", "b", (0.0, 760.0 - 16.0 * row as f64)),
            spot("TD", "c", (110.0, 760.0 - 16.0 * row as f64)),
        ]
    }));
    tagged_tables(&[(rows, 0)])
}

pub fn huge_spans(count: usize) -> Vec<u8> {
    let rows: Vec<Vec<Spot>> = (0..count)
        .map(|row| {
            (0..2)
                .map(|col| {
                    let at = (110.0 * col as f64, 780.0 - 16.0 * row as f64);
                    spanning(spot("TD", "a", at), "/ColSpan 1000000 /RowSpan 1000000")
                })
                .collect()
        })
        .collect();
    tagged_tables(&[(rows, 0)])
}

pub fn type3_font(procs: &[(&str, Vec<u8>)], bbox: &str) -> Vec<Vec<u8>> {
    let names: String = procs
        .iter()
        .enumerate()
        .map(|(index, (name, _))| format!("{} /{name} ", 97 + index))
        .collect();
    let refs: String = procs
        .iter()
        .enumerate()
        .map(|(index, (name, _))| format!("/{name} {} 0 R ", 7 + index))
        .collect();
    let widths: String = procs.iter().map(|_| "40 ").collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream_object("", CONTENT),
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox {bbox} /FontMatrix [1 0 0 1 0 0] /FirstChar 97 /LastChar {} /Widths [{widths}] /Encoding << /Type /Encoding /Differences [{names}] >> /CharProcs 6 0 R >>",
            96 + procs.len()
        )
        .into_bytes(),
        format!("<< {refs}>>").into_bytes(),
    ];
    objects.extend(procs.iter().map(|(_, data)| data.clone()));
    objects
}

pub fn type3_words(words: usize, bbox: &str) -> Vec<u8> {
    let tall = stream_object("", "40 0 0 -14 38 58 d1 q 0 0 40 72 re f Q");
    let procs = [("a", tall.clone()), ("b", tall)];
    let mut objects = type3_font(&procs, bbox);
    let mut page = String::from("BT /F1 0.24 Tf\n");
    for word in 0..words {
        let column = word % 8;
        let row = word / 8;
        let x = 20.0 + 70.0 * column as f64;
        let y = 780.0 - 20.0 * row as f64;
        page.push_str(&format!(
            "1 0 0 1 {x} {y} Tm (a) Tj 1 0 0 1 {} {y} Tm (b) Tj\n",
            x + 10.3
        ));
    }
    page.push_str("ET");
    objects[3] = stream_object("", &page);
    assemble(&objects)
}

pub fn type3_damaged(endless: usize) -> Vec<u8> {
    let tall = stream_object("", "40 0 0 -14 38 58 d1 q 0 0 40 72 re f Q");
    let endless = stream_object("", &"1 ".repeat(endless));
    let procs = [
        ("a", tall),
        ("b", b"12".to_vec()),
        ("c", endless),
        ("missing", b"null".to_vec()),
    ];
    let mut objects = type3_font(&procs, "[0 0 0 0]");
    objects[3] = stream_object("", "BT /F1 0.24 Tf 10 700 Td (abcd) Tj ET");
    assemble(&objects)
}

pub fn type3_shared_stream(blank: usize) -> Vec<u8> {
    const CODES: usize = 100;
    let mut head = b"40 0 0 -14 38 58 d1 0 0 40 72 re f".to_vec();
    head.resize(head.len() + blank, b' ');
    let deflated = miniz_oxide::deflate::compress_to_vec_zlib(&head, 6);
    let mut shared = format!(
        "<< /Filter /FlateDecode /Length {} >>\nstream\n",
        deflated.len()
    )
    .into_bytes();
    shared.extend_from_slice(&deflated);
    shared.extend_from_slice(b"\nendstream");
    let names: String = (0..CODES)
        .map(|index| format!("{} /g{index} ", 97 + index))
        .collect();
    let refs: String = (0..CODES)
        .map(|index| format!("/g{index} 7 0 R "))
        .collect();
    let widths: String = (0..CODES).map(|_| "40 ").collect();
    let shown: String = (0..CODES)
        .map(|index| format!("{:02x}", 97 + index))
        .collect();
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        PAGE.as_bytes().to_vec(),
        stream_object("", &format!("BT /F1 0.24 Tf 10 700 Td <{shown}> Tj ET")),
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] /FontMatrix [1 0 0 1 0 0] /FirstChar 97 /LastChar {} /Widths [{widths}] /Encoding << /Type /Encoding /Differences [{names}] >> /CharProcs 6 0 R >>",
            96 + CODES
        )
        .into_bytes(),
        format!("<< {refs}>>").into_bytes(),
        shared,
    ];
    assemble(&objects)
}

pub fn outline_base(pages: usize) -> usize {
    4 + 2 * pages
}

pub fn outline_pdf(contents: &[&str], height: usize, extra: &str, objects: &[String]) -> Vec<u8> {
    let count = contents.len();
    let kids: Vec<String> = (0..count)
        .map(|page| format!("{} 0 R", 3 + 2 * page))
        .collect();
    let font = 3 + 2 * count;
    let mut all = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {extra} >>").into_bytes(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            kids.join(" ")
        )
        .into_bytes(),
    ];
    for (page, content) in contents.iter().enumerate() {
        all.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 {height}] /Contents {} 0 R /Resources << /Font << /F1 {font} 0 R >> >> >>", 4 + 2 * page).into_bytes());
        all.push(stream_object("", content));
    }
    all.push(HELVETICA.as_bytes().to_vec());
    all.extend(objects.iter().map(|object| object.clone().into_bytes()));
    assemble(&all)
}

pub fn outline_item(title: &str, links: &str) -> String {
    format!("<< /Title ({title}) {links} >>")
}

#[derive(Clone, Copy, PartialEq)]
enum Dests {
    Arrays,
    NameTree,
    Catalog,
}

fn crowded_outline(count: usize, same_title: bool, dests: Dests) -> Vec<u8> {
    let height = 60 + 30 * count;
    let mut content = String::from("BT /F1 11 Tf\n");
    for index in 0..count {
        let word = if same_title {
            String::new()
        } else {
            format!(" {index}")
        };
        content.push_str(&format!(
            "1 0 0 1 72 {} Tm (Heading{word}) Tj\n",
            30 + 30 * index
        ));
    }
    content.push_str("ET\n");
    let base = outline_base(1);
    let mut objects = vec![format!("<< /Type /Outlines /First {} 0 R >>", base + 1)];
    for index in 0..count {
        let next = if index + 1 < count {
            format!("/Next {} 0 R", base + 2 + index)
        } else {
            String::new()
        };
        let dest = match dests {
            Dests::NameTree => format!("/Dest (d{index})"),
            Dests::Catalog => format!("/Dest /d{index}"),
            Dests::Arrays => format!("/Dest [3 0 R /XYZ 0 {} null]", 40 + 30 * index),
        };
        let word = if same_title {
            String::new()
        } else {
            format!(" {index}")
        };
        objects.push(outline_item(
            &format!("Heading{word}"),
            &format!("{dest} {next}"),
        ));
    }
    let mut extra = format!("/Outlines {base} 0 R");
    if dests == Dests::Catalog {
        let held = base + count + 1;
        extra.push_str(&format!(" /Dests {held} 0 R"));
        let names: String = (0..count)
            .map(|index| format!("/d{index} [3 0 R /XYZ 0 {} null] ", 40 + 30 * index))
            .collect();
        objects.push(format!("<< {names}>>"));
    }
    if dests == Dests::NameTree {
        let tree = base + count + 1;
        extra.push_str(&format!(" /Names << /Dests {tree} 0 R >>"));
        let kids: String = (0..count)
            .map(|index| format!("{} 0 R ", tree + 1 + index))
            .collect();
        objects.push(format!("<< /Kids [{kids}] >>"));
        for index in 0..count {
            objects.push(format!(
                "<< /Limits [(d{index}) (d{index})] /Names [(d{index}) [3 0 R /Fit]] >>"
            ));
        }
    }
    outline_pdf(&[&content], height, &extra, &objects)
}

pub fn crowded_outline_pdf(count: usize) -> Vec<u8> {
    crowded_outline(count, false, Dests::Arrays)
}

pub fn same_title_outline_pdf(count: usize) -> Vec<u8> {
    crowded_outline(count, true, Dests::Arrays)
}

pub fn catalog_dests_outline_pdf(count: usize) -> Vec<u8> {
    crowded_outline(count, false, Dests::Catalog)
}

pub fn name_tree_outline_pdf(count: usize) -> Vec<u8> {
    crowded_outline(count, false, Dests::NameTree)
}

const ROW_WORDS: [&str; 7] = [
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf",
];

pub fn full_row(step: usize) -> String {
    (0..ROW_WORDS.len())
        .map(|at| ROW_WORDS[(at + step) % ROW_WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn rows_at(x: u32, top: u32, rows: &[String], noted: Option<usize>) -> String {
    rows.iter()
        .enumerate()
        .map(|(at, row)| {
            let y = top - 14 * at as u32;
            match (noted == Some(at), row.split_once(' ')) {
                (true, Some((word, rest))) => format!(
                    "BT /F1 12 Tf {x} {y} Td ({word}) Tj /F1 7 Tf 4 Ts (1) Tj 0 Ts /F1 12 Tf ( {rest}) Tj ET\n"
                ),
                _ => format!("BT /F1 12 Tf {x} {y} Td ({row}) Tj ET\n"),
            }
        })
        .collect()
}

pub fn paged(contents: &[String]) -> Vec<u8> {
    let kids: String = (0..contents.len())
        .map(|at| format!("{} 0 R ", 4 + 2 * at))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> >>",
            contents.len()
        )
        .into_bytes(),
        HELVETICA.as_bytes().to_vec(),
    ];
    for (at, content) in contents.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
                5 + 2 * at
            )
            .into_bytes(),
        );
        objects.push(stream_object("", content));
    }
    assemble(&objects)
}

pub fn carried_pages(pages: usize) -> Vec<u8> {
    let contents: Vec<String> = (0..pages)
        .map(|page| {
            let rows: Vec<String> = (0..12).map(|row| full_row(page * 12 + row)).collect();
            let mut content = rows_at(72, 700, &rows, Some(2));
            content.push_str(&format!(
                "BT /F1 8 Tf 72 50 Td (1 Note on page {page}.) Tj ET\n"
            ));
            content
        })
        .collect();
    paged(&contents)
}

pub fn carried_items(pages: usize) -> Vec<u8> {
    let contents: Vec<String> = (0..pages)
        .map(|page| {
            let rows: Vec<String> = (0..12).map(|row| full_row(page * 12 + row)).collect();
            match page {
                0 => format!(
                    "BT /F1 12 Tf 72 700 Td (1.) Tj 18 0 Td ({}) Tj ET\n{}",
                    rows[0],
                    rows_at(90, 686, &rows[1..], None)
                ),
                _ => rows_at(90, 700, &rows, None),
            }
        })
        .collect();
    paged(&contents)
}

pub fn ruled_rows(x: u32, top: u32, widths: &[u32], rows: &[Vec<String>]) -> String {
    let mut content = String::new();
    for (at, row) in rows.iter().enumerate() {
        let bottom = top - 20 * (at as u32 + 1);
        let mut left = x;
        for (cell, width) in row.iter().zip(widths) {
            content.push_str(&format!("{left} {bottom} {width} 20 re S\n"));
            content.push_str(&format!(
                "BT /F1 10 Tf {} {} Td ({cell}) Tj ET\n",
                left + 4,
                bottom + 6
            ));
            left += width;
        }
    }
    content
}

pub fn store_rows(range: std::ops::Range<usize>) -> Vec<Vec<String>> {
    range
        .map(|at| {
            vec![
                format!("Store {at}"),
                format!("City {at}"),
                format!("{}", 100 + at),
            ]
        })
        .collect()
}

pub fn header_row() -> Vec<String> {
    ["Store", "City", "Revenue"].map(String::from).to_vec()
}

pub fn table_pages(pages: usize) -> Vec<u8> {
    let contents: Vec<String> = (0..pages)
        .map(|page| {
            let mut rows = vec![header_row()];
            rows.extend(store_rows(page * 30..page * 30 + 30));
            ruled_rows(72, 740, &[120, 120, 120], &rows)
        })
        .collect();
    paged(&contents)
}
