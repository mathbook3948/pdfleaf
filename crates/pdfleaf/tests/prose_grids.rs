use pdfleaf::Document;

const P: [&str; 4] = [
    "The service keeps working when one",
    "region fails, because every write is",
    "copied to two other regions before",
    "the client hears that it succeeded.",
];
const Q: [&str; 3] = [
    "Running three regions costs more and",
    "adds latency to each write, which",
    "matters for chatty clients.",
];
const R: [&str; 3] = [
    "Teams must learn a new deploy flow",
    "and the old scripts stop working",
    "after the move is done.",
];

struct Cell {
    lines: Vec<&'static str>,
    bold_first: bool,
}

fn cell(lines: &[&'static str]) -> Cell {
    Cell {
        lines: lines.to_vec(),
        bold_first: false,
    }
}

fn titled(lines: &[&'static str]) -> Cell {
    Cell {
        bold_first: true,
        ..cell(lines)
    }
}

fn with_title(title: &'static str, body: &[&'static str]) -> Vec<&'static str> {
    std::iter::once(title).chain(body.iter().copied()).collect()
}

fn grid(case: &str) -> Vec<Vec<Cell>> {
    match case {
        "proscons" => vec![
            vec![cell(&["Pros"]), cell(&["Cons"])],
            vec![cell(&P), cell(&Q)],
            vec![cell(&R), cell(&P)],
            vec![cell(&Q), cell(&R)],
        ],
        "proscons0" => vec![
            vec![cell(&P), cell(&Q)],
            vec![cell(&R), cell(&P)],
            vec![cell(&Q), cell(&R)],
        ],
        "compare" => vec![
            vec![
                cell(&["Option A"]),
                cell(&["Option B"]),
                cell(&["Option C"]),
            ],
            vec![cell(&P), cell(&Q), cell(&R)],
            vec![cell(&R), cell(&P), cell(&Q)],
        ],
        "reqs" => (1..=4)
            .map(|k| {
                vec![
                    cell(&[["R1", "R2", "R3", "R4"][k - 1]]),
                    cell(if k % 2 == 1 { &P } else { &Q }),
                    cell(&["High"]),
                ]
            })
            .fold(
                vec![vec![
                    cell(&["ID"]),
                    cell(&["Requirement"]),
                    cell(&["Priority"]),
                ]],
                |mut rows, row| {
                    rows.push(row);
                    rows
                },
            ),
        "matrix" => vec![
            vec![cell(&[""]), cell(&["Plan A"]), cell(&["Plan B"])],
            vec![cell(&["Cost"]), cell(&P), cell(&Q)],
            vec![cell(&["Risk"]), cell(&R), cell(&P)],
            vec![cell(&["Speed"]), cell(&Q), cell(&R)],
        ],
        _ => vec![
            vec![
                titled(&with_title("Growth", &P)),
                titled(&with_title("Costs", &Q)),
            ],
            vec![
                titled(&with_title("People", &R)),
                titled(&with_title("Plans", &P)),
            ],
        ],
    }
}

fn content(case: &str, ruled: bool) -> String {
    let rows = grid(case);
    let width = 540.0 / rows[0].len() as f64;
    let fills = ["0.88 0.92 1", "0.96 0.96 0.96"];
    let mut top = 740.0;
    let mut out = String::new();
    for (i, row) in rows.iter().enumerate() {
        let height = if row.iter().any(|cell| cell.lines.len() > 1) {
            80.0
        } else {
            24.0
        };
        let y = top - height;
        for (j, cell) in row.iter().enumerate() {
            let x = 36.0 + j as f64 * width;
            if ruled {
                out += &format!("0 G 0.8 w {x:.1} {y:.1} {width:.1} {height} re S\n");
            } else {
                out += &format!(
                    "{} rg {x:.1} {y:.1} {width:.1} {height} re f\n",
                    fills[(i + j) % 2]
                );
            }
            for (k, line) in cell.lines.iter().enumerate() {
                let font = if cell.bold_first && k == 0 {
                    "/F2"
                } else {
                    "/F1"
                };
                let baseline = y + height - 12.0 - 11.0 * k as f64;
                out += &format!(
                    "0 g BT {font} 9 Tf {:.1} {baseline:.1} Td ({line}) Tj ET\n",
                    x + 4.0
                );
            }
        }
        top = y;
    }
    out
}

fn pdf(content: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>".to_string(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string(),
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

fn read(case: &str, ruled: bool) -> String {
    Document::from_bytes(pdf(&content(case, ruled)))
        .unwrap()
        .markdown(..)
        .unwrap()
}

fn is_table(case: &str, ruled: bool) {
    let markdown = read(case, ruled);
    assert!(markdown.contains("| --- |"), "{case} {ruled}: {markdown}");
    assert!(!markdown.contains('#'), "{case} {ruled}: {markdown}");
}

fn is_panels(case: &str, ruled: bool) {
    let markdown = read(case, ruled);
    assert!(!markdown.contains('|'), "{case} {ruled}: {markdown}");
    for title in ["Growth", "Costs", "People", "Plans"] {
        assert!(markdown.contains(&format!("# {title}")), "{markdown}");
    }
}

#[test]
fn a_ruled_pros_and_cons_table_stays_a_table() {
    is_table("proscons", true);
}

#[test]
fn a_shaded_pros_and_cons_table_stays_a_table() {
    is_table("proscons", false);
}

#[test]
fn a_ruled_prose_table_without_a_header_stays_a_table() {
    is_table("proscons0", true);
}

#[test]
fn a_shaded_prose_table_without_a_header_stays_a_table() {
    is_table("proscons0", false);
}

#[test]
fn a_ruled_comparison_table_stays_a_table() {
    is_table("compare", true);
}

#[test]
fn a_shaded_comparison_table_stays_a_table() {
    is_table("compare", false);
}

#[test]
fn a_ruled_requirements_table_stays_a_table() {
    is_table("reqs", true);
}

#[test]
fn a_shaded_requirements_table_stays_a_table() {
    is_table("reqs", false);
}

#[test]
fn a_ruled_matrix_with_a_first_column_of_labels_stays_a_table() {
    is_table("matrix", true);
}

#[test]
fn a_shaded_matrix_with_a_first_column_of_labels_stays_a_table() {
    is_table("matrix", false);
}

#[test]
fn ruled_panels_with_a_bold_title_each_are_read_one_by_one() {
    is_panels("panels", true);
}

#[test]
fn shaded_panels_with_a_bold_title_each_are_read_one_by_one() {
    is_panels("panels", false);
}
