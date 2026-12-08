use super::*;

const SOURCES_TEXT: &str = "[[source]]\nname = \"alpha\"\nurl = \"https://example.org/alpha\"\ncommit = \"0123456789abcdef0123456789abcdef01234567\"\npath = \"tests/pdfs\"\nlicense = \"MIT\"\nprovenance = \"Written for the project.\"\n";

fn row(source: &str, path: &str, outcome: &str) -> Row {
    Row {
        source: source.into(),
        path: path.into(),
        outcome: outcome.into(),
        pages: 1,
        bytes: 10,
        milliseconds: 3,
    }
}

#[test]
fn parses_a_source() {
    let sources = parse_sources(SOURCES_TEXT).unwrap();

    assert_eq!(
        sources,
        vec![Source {
            name: "alpha".into(),
            url: "https://example.org/alpha".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            path: "tests/pdfs".into(),
            license: "MIT".into(),
            provenance: "Written for the project.".into(),
        }]
    );
}

#[test]
fn rejects_a_source_that_could_escape_or_inject() {
    for (from, to) in [
        ("tests/pdfs", "../pdfs"),
        ("tests/pdfs", "/pdfs"),
        (
            "0123456789abcdef0123456789abcdef01234567",
            "--upload-pack=x",
        ),
        ("https://example.org/alpha", "ssh://example.org/alpha"),
        ("alpha", "../alpha"),
    ] {
        let text = SOURCES_TEXT.replace(from, to);
        assert!(parse_sources(&text).is_err(), "{to}");
    }
}

#[test]
fn rejects_a_missing_unknown_or_repeated_field() {
    assert!(parse_sources(&SOURCES_TEXT.replace("license = \"MIT\"\n", "")).is_err());
    assert!(parse_sources(&format!("{SOURCES_TEXT}extra = \"x\"\n")).is_err());
    assert!(parse_sources(&format!("{SOURCES_TEXT}name = \"beta\"\n")).is_err());
    assert!(parse_sources(&format!("{SOURCES_TEXT}{SOURCES_TEXT}")).is_err());
    assert!(parse_sources("name = \"alpha\"\n").is_err());
}

#[test]
fn the_committed_sources_parse() {
    let text = include_str!("../../../corpus/sources.toml");

    assert_eq!(parse_sources(text).unwrap().len(), 3);
}

#[test]
fn the_expectations_hold_sorted_source_path_and_outcome() {
    let rows = vec![row("b", "z.pdf", "ok"), row("a", "y.pdf", "Damaged")];

    assert_eq!(expected_text(&rows), "a\ty.pdf\tDamaged\nb\tz.pdf\tok\n");
}

#[test]
fn the_report_has_a_header_and_every_column() {
    assert_eq!(
        report_text(&[row("a", "x.pdf", "ok")]),
        "source\tpath\toutcome\tpages\tbytes\tms\na\tx.pdf\tok\t1\t10\t3\n"
    );
}

#[test]
fn matching_outcomes_have_no_differences() {
    let rows = vec![row("a", "x.pdf", "ok"), row("a", "y.pdf", "Damaged")];

    assert!(differences(&expected_text(&rows), &rows).is_empty());
}

#[test]
fn changed_new_and_missing_files_are_each_reported() {
    let expected = "a\tx.pdf\tok\na\tgone.pdf\tok\na\ty.pdf\tok\n";
    let rows = vec![
        row("a", "x.pdf", "Damaged"),
        row("a", "y.pdf", "ok"),
        row("a", "z.pdf", "ok"),
    ];

    assert_eq!(
        differences(expected, &rows),
        vec![
            "changed: a/x.pdf: expected ok, got Damaged".to_owned(),
            "new: a/z.pdf: got ok".to_owned(),
            "missing: a/gone.pdf: expected ok".to_owned(),
        ]
    );
}

#[test]
fn options_are_parsed_and_unknown_ones_refused() {
    let args: Vec<String> = [
        "--update",
        "--dir",
        "d",
        "--report",
        "r.tsv",
        "--timeout",
        "5",
    ]
    .iter()
    .map(|arg| (*arg).to_owned())
    .collect();

    assert_eq!(
        parse_options(&args).unwrap(),
        Options {
            dir: Some(PathBuf::from("d")),
            report: Some(PathBuf::from("r.tsv")),
            timeout: Duration::from_secs(5),
            update: true,
        }
    );
    assert!(parse_options(&["--nope".to_owned()]).is_err());
    assert!(parse_options(&["--dir".to_owned()]).is_err());
}

#[test]
fn a_count_that_differs_from_the_expected_rows_fails_and_names_the_files() {
    let expected = "a\tx.pdf\tok\na\ty.pdf\tok\n";
    let rows = vec![row("a", "x.pdf", "ok")];

    assert_eq!(
        differences(expected, &rows),
        vec![
            "count: read 1 PDFs but corpus/expected.tsv has 2 rows".to_owned(),
            "missing: a/y.pdf: expected ok".to_owned(),
        ]
    );
    assert_eq!(
        differences(
            "a\tx.pdf\tok\n",
            &[row("a", "x.pdf", "ok"), row("a", "z.pdf", "ok")]
        ),
        vec![
            "count: read 2 PDFs but corpus/expected.tsv has 1 rows".to_owned(),
            "new: a/z.pdf: got ok".to_owned(),
        ]
    );
}

#[test]
fn reading_no_pdf_fails_even_when_nothing_is_expected() {
    assert_eq!(
        differences("", &[]),
        vec!["count: no PDF was read".to_owned()]
    );
}
