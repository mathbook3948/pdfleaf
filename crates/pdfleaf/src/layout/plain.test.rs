use super::*;

fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    super::detect(lines, &Leading::default())
}
use crate::layout::Mono;
use crate::layout::Rect;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use crate::work;
use std::sync::Arc;

const PITCH: f64 = 6.0;
const LEFT: f64 = 72.0;

fn typed(text: &str, baseline: f64) -> Line {
    let mut words = Vec::new();
    let mut start = None;
    for (at, char) in text.chars().chain([' ']).enumerate() {
        match (char == ' ', start) {
            (false, None) => start = Some(at),
            (true, Some(from)) => {
                words.push((LEFT + from as f64 * PITCH, LEFT + at as f64 * PITCH));
                start = None;
            }
            _ => {}
        }
    }
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cells = text.trim_end().chars().count();
    Line {
        mono: Some(Box::new(Mono {
            x0: LEFT,
            pitch: PITCH,
            cells,
            text: text.trim_end().into(),
            listed: false,
            wraps: false,
        })),
        annotation: false,
        tag: crate::layout::LineTag::None,
        runs: plain_runs(&flat),
        text: flat,
        rect: Rect {
            x0: LEFT,
            y0: baseline - 2.0,
            x1: LEFT + cells as f64 * PITCH,
            y1: baseline + 8.0,
        },
        baseline,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
        first_word: words.first().map_or(24.0, |word| word.1 - LEFT),
        bullet: 0,
        splits_word: false,
        words,
    }
}

fn page(rows: &[&str]) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(at, text)| typed(text, 700.0 - 12.0 * at as f64))
        .collect()
}

fn prose(text: &str, baseline: f64) -> Line {
    Line {
        mono: None,
        ..typed(text, baseline)
    }
}

const NUMBERS: [&str; 6] = [
    "Year   Q1     Q2     Q3",
    "1960  100    200    150",
    "1961  103    207    151",
    "1962  106    214    152",
    "1963  109    221    153",
    "1964  112    228    154",
];

fn grid(table: &Table) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new(); table.cols]; table.rows];
    for cell in &table.cells {
        rows[cell.row][cell.col] = cell
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }
    rows
}

#[test]
fn rows_of_figures_cut_by_blank_cells_are_a_table() {
    let (tables, _, left) = detect(page(&NUMBERS));
    assert!(left.is_empty(), "{left:?}");
    let [table] = tables.as_slice() else {
        panic!("{tables:?}");
    };
    let rows = grid(table);
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0], ["Year", "Q1", "Q2", "Q3"]);
    assert_eq!(rows[5], ["1964", "112", "228", "154"]);
}

#[test]
fn a_header_over_figures_set_flush_right_is_still_the_head_of_the_table() {
    let rows = [
        "Year  Q1    Q2",
        "1960    5   200",
        "1961   17   207",
        "1962  106   214",
        "1963  109   221",
    ];
    let (tables, _, left) = detect(page(&rows));
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(grid(&tables[0])[0], ["Year", "Q1", "Q2"]);
    assert_eq!(tables[0].rows, 5);
}

#[test]
fn a_title_and_a_note_around_the_rows_stay_text() {
    let mut rows = vec!["QUARTERLY FIGURES"];
    rows.extend(NUMBERS);
    rows.push("Source: the ledger");
    let (tables, _, left) = detect(page(&rows));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 6);
    let mut texts: Vec<&str> = left.iter().map(|line| line.text.as_str()).collect();
    texts.sort_unstable();
    assert_eq!(texts, ["QUARTERLY FIGURES", "Source: the ledger"]);
}

#[test]
fn a_single_space_between_words_is_no_column() {
    let rows = [
        "the rain came down on",
        "Harrow Street and the",
        "lamps were low and the",
        "hour was late and no",
        "one walked in the rain",
    ];
    let lines = page(&rows);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left, lines);
}

#[test]
fn a_column_of_one_cell_is_no_table() {
    let lines = page(&["apples", "bananas", "cherries", "dates", "figs"]);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left, lines);
}

#[test]
fn assignments_padded_to_a_column_are_code() {
    let lines = page(&[
        "RED      = 1",
        "GREEN    = 2",
        "BLUE     = 3",
        "BRIGHT   = 4",
        "LIMIT    = 100",
    ]);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(texts(&left), texts(&lines));
}

#[test]
fn trailing_comments_in_a_column_are_code() {
    let lines = page(&[
        "total  count     # the sum",
        "name   value     # the label",
        "size   limit     # the cap",
        "wide   narrow    # the width",
    ]);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(texts(&left), texts(&lines));
}

#[test]
fn rows_with_a_semicolon_are_code() {
    let lines = page(&[
        "int  a   = 1;",
        "int  bb  = 2;",
        "int  ccc = 3;",
        "int  dd  = 4;",
    ]);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left, lines);
}

#[test]
fn only_a_few_gapped_rows_among_prose_lines_are_no_table() {
    let lines = page(&[
        "Dear Mr Perkins,",
        "Date:   12 May",
        "Thank you for your letter of the fourth",
        "Ref:    AB 12",
        "we have looked into the matter and can",
        "Yours   sincerely",
        "confirm that the order was shipped",
    ]);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left, lines);
}

#[test]
fn a_page_with_prose_in_another_font_is_left_to_the_gaps_between_words() {
    let mut lines = page(&NUMBERS);
    lines.push(prose("A long paragraph set in a proportional font", 500.0));
    lines.push(prose("which carries on over a second line of text", 488.0));
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left.len(), lines.len());
}

#[test]
fn a_block_that_no_table_takes_in_is_whole_again() {
    let lines = page(&NUMBERS);
    let plan = plan_for(&lines, &Leading::default());
    let done = cut_by(lines.clone(), &plan);
    assert!(done.cut.len() > lines.len());
    assert!(done.held.is_empty() && done.rules.is_empty());
    assert_eq!(
        restore(
            done.cut,
            done.originals,
            &done.held,
            &plan.blocks,
            &Leading::default()
        ),
        lines
    );
}

#[test]
fn a_dashed_rule_under_the_header_of_a_report_is_no_row_and_no_break() {
    let rows = [
        "Year   Q1     Q2     Q3",
        "----   ----   ----   ----",
        "1960  100    200    150",
        "1961  103    207    151",
        "1962  106    214    152",
        "1963  109    221    153",
    ];
    let (tables, _, left) = detect(page(&rows));
    assert!(left.is_empty(), "{left:?}");
    let [table] = tables.as_slice() else {
        panic!("{tables:?}");
    };
    let grid = grid(table);
    assert_eq!(grid.len(), 5);
    assert_eq!(grid[0], ["Year", "Q1", "Q2", "Q3"]);
    assert_eq!(grid[1], ["1960", "100", "200", "150"]);
}

#[test]
fn rules_above_and_below_a_report_and_one_that_crosses_every_column_are_dropped() {
    let rows = [
        "==========================",
        "Year   Q1     Q2     Q3",
        "--------------------------",
        "1960  100    200    150",
        "1961  103    207    151",
        "1962  106    214    152",
        "--------------------------",
        "1963  109    221    153",
    ];
    let (tables, _, left) = detect(page(&rows));
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(grid(&tables[0]).len(), 5);
}

#[test]
fn a_rule_in_a_block_that_is_no_table_stays_text() {
    let lines = page(&[
        "a long title",
        "------------",
        "and a few words",
        "more words here",
    ]);
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left, lines);
}

#[test]
fn a_prose_row_slipped_into_the_last_column_of_a_table_block_is_no_table() {
    let rows = [
        "Year   Q1     Q2     Q3",
        "1960  100    200    150",
        "1961  103    207    151",
        "                    est. from the ledger",
        "1962  106    214    152",
        "1963  109    221    153",
        "1964  112    228    154",
    ];
    let lines = page(&rows);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left, lines);
}

#[test]
fn a_wrapped_cell_inside_its_column_does_not_stop_the_block_being_cut() {
    let rows = [
        "Name        Qty    Note",
        "apples        3    fresh",
        "bananas       5    ripe and",
        "                   sweet",
        "cherries      7    dark",
        "dates         9    dry",
    ];
    let (tables, _, left) = detect(page(&rows));
    assert!(left.is_empty(), "{left:?}");
    let [table] = tables.as_slice() else {
        panic!("{tables:?}");
    };
    let rows = grid(table);
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[2], ["bananas", "5", "ripe and sweet"]);
    assert_eq!(rows[4], ["dates", "9", "dry"]);
}

#[test]
fn a_cell_wrapped_in_the_first_body_row_and_one_wrapped_mid_table_are_one_cell_each() {
    for rows in [
        [
            "Name      Role",
            "Ada       Engineer and",
            "          team lead",
            "Grace     Admiral",
            "Linus     Maintainer",
        ],
        [
            "Name      Role",
            "Ada       Engineer",
            "Grace     Admiral and",
            "          fleet lead",
            "Linus     Maintainer",
        ],
    ] {
        let (tables, _, left) = detect(page(&rows));
        assert!(left.is_empty(), "{left:?}");
        let [table] = tables.as_slice() else {
            panic!("{tables:?}");
        };
        let found = grid(table);
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(
            found
                .iter()
                .any(|row| row[1].contains(" lead") && row[1].contains(" and ")),
            "{found:?}"
        );
    }
}

#[test]
fn blocks_split_where_the_step_passes_two_of_the_usual_steps() {
    let mut lines = page(&NUMBERS);
    lines.extend(
        NUMBERS
            .iter()
            .enumerate()
            .map(|(at, text)| typed(text, 400.0 - 12.0 * at as f64)),
    );
    let (tables, _, left) = detect(lines);
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(tables.len(), 2);
}

#[test]
fn a_blank_line_between_rows_of_one_table_keeps_the_block() {
    let mut lines: Vec<Line> = NUMBERS
        .iter()
        .enumerate()
        .map(|(at, text)| typed(text, 700.0 - 12.0 * at as f64))
        .collect();
    lines.push(typed("1965  115    235    155", 700.0 - 12.0 * 7.0));
    let (tables, _, left) = detect(lines);
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows, 7);
}

fn separate_tables(count: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    for block in 0..count {
        let top = 100_000.0 - 400.0 * block as f64;
        lines.push(typed("A TITLE", top));
        for (at, text) in NUMBERS.iter().enumerate() {
            lines.push(typed(text, top - 12.0 * (at + 1) as f64));
        }
        lines.push(typed("a note", top - 12.0 * 7.0));
    }
    lines
}

#[test]
fn many_blocks_cost_in_step_with_their_number() {
    let (found, small) = work::measure(|| detect(separate_tables(500)));
    let (grown, large) = work::measure(|| detect(separate_tables(2_000)));
    assert_eq!(found.0.len(), 500);
    assert_eq!(grown.0.len(), 2_000);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

const LEFT_COLUMN: [&str; 8] = [
    "The council met on Monday to",
    "discuss the new road. Members",
    "agreed that the plan should go",
    "to the public before any work",
    "starts, and that the cost should",
    "be shared by the two towns that",
    "will use it most. A vote is set",
    "for next month.",
];

const RIGHT_COLUMN: [&str; 8] = [
    "In other news the library will",
    "open late on Fridays from June.",
    "The head librarian said the change",
    "follows many requests from people",
    "who work during the day and could",
    "not visit before. Volunteers are",
    "still needed for the summer.",
    "",
];

fn columns(left: &[&str], right: &[&str]) -> Vec<Line> {
    let rows: Vec<String> = left
        .iter()
        .zip(right)
        .map(|(left, right)| format!("{left:<36}{right}"))
        .collect();
    page(&rows.iter().map(String::as_str).collect::<Vec<_>>())
}

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn two_columns_of_typed_prose_are_cut_at_their_channel() {
    let (tables, _, left) = detect(columns(&LEFT_COLUMN, &RIGHT_COLUMN));
    assert!(tables.is_empty(), "{tables:?}");
    let mut expected: Vec<&str> = LEFT_COLUMN.to_vec();
    expected.extend(RIGHT_COLUMN.iter().filter(|text| !text.is_empty()));
    let mut found = texts(&left);
    found.sort_unstable();
    expected.sort_unstable();
    assert_eq!(found, expected);
    let gutter = LEFT + 36.0 * PITCH - PITCH;
    for line in &left {
        let right = line.rect.x0 > gutter;
        assert!(right || line.rect.x1 <= gutter, "{line:?}");
    }
}

#[test]
fn a_column_that_runs_out_early_leaves_the_other_to_run_on() {
    let (tables, _, left) = detect(columns(&LEFT_COLUMN[..5], &RIGHT_COLUMN[..5]));
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left.len(), 10);
    let mut lines = columns(&LEFT_COLUMN, &RIGHT_COLUMN);
    lines.truncate(7);
    lines.push(typed(
        &format!("{:<36}{}", "", RIGHT_COLUMN[6]),
        700.0 - 12.0 * 7.0,
    ));
    let (_, _, left) = detect(lines);
    assert_eq!(left.len(), 15);
}

#[test]
fn a_listing_with_aligned_trailing_comments_stays_whole() {
    let rows = [
        "total = 0            -- the sum so far of all the items we have seen",
        "for i in items       -- every item in turn as they come in from the list",
        "  total += i         -- add it to the sum that we keep for the whole run",
        "  count += 1         -- keep a count of them in step with that sum above",
        "return total         -- show the answer to the caller of this routine now",
    ];
    let lines = page(&rows);
    assert!(plan_for(&lines, &Leading::default()).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(texts(&left), texts(&lines));
}

fn padded(left: &[&str], right: &[&str]) -> Vec<Line> {
    let mut right = right.to_vec();
    right.resize(left.len(), "");
    columns(left, &right)
}

fn cut_apart(lines: Vec<Line>, count: usize) {
    let (tables, _, left) = detect(lines);
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left.len(), count, "{:?}", texts(&left));
    let gutter = LEFT + 36.0 * PITCH - PITCH;
    for line in &left {
        let right = line.rect.x0 > gutter;
        assert!(right || line.rect.x1 <= gutter, "{line:?}");
    }
}

#[test]
fn a_short_column_beside_a_long_one_is_cut_apart() {
    let weather = [
        "Weather: sunny, light wind",
        "from the west in the",
        "afternoon.",
    ];
    cut_apart(padded(&LEFT_COLUMN, &weather), 11);
}

#[test]
fn two_columns_of_three_lines_are_cut_apart() {
    let left = [
        "The council met on Monday to",
        "discuss the new road. Members",
        "agreed that the plan shoul",
    ];
    let right = [
        "In other news the library will",
        "open late on Fridays from",
        "June. The head librarian sai",
    ];
    cut_apart(columns(&left, &right), 6);
}

#[test]
fn a_short_column_that_opens_with_operators_keeps_the_block_whole() {
    let notes = ["# the sum so far", "# every item", "# add it"];
    let lines = padded(&LEFT_COLUMN, &notes);
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(texts(&left), texts(&lines));
}

#[test]
fn a_label_column_beside_a_sentence_keeps_the_block_whole() {
    let labels = ["Name:", "Address:", "Reason for visit:", "Signed:"];
    let reason = [
        "I would like to visit the archive",
        "to read the parish records for the",
        "years before the fire, which I",
        "understand are kept in the store.",
    ];
    let lines = columns(&labels, &reason);
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left, lines);
}

#[test]
fn a_listing_with_short_double_dash_comments_is_no_table() {
    let rows = [
        "local x = 1          -- start",
        "local y = x + 2      -- add two",
        "for i = 1, 10 do     -- loop",
        "  y = y * i          -- scale",
        "end                  -- done",
    ];
    let lines = page(&rows);
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(texts(&left), texts(&lines));
}

fn marked(lines: &[Line]) -> Vec<bool> {
    lines
        .iter()
        .map(|line| line.mono.as_ref().is_some_and(|mono| mono.listed))
        .collect()
}

#[test]
fn a_column_of_comment_marks_marks_its_lines_as_code() {
    for mark in ["--", "#", "//"] {
        let rows: Vec<String> = [
            "local x = 1",
            "local y = x + 2",
            "for i = 1, 10 do",
            "  y = y * i",
            "end",
        ]
        .iter()
        .zip(["start", "add two", "loop", "scale", "done"])
        .map(|(code, note)| format!("{code:<21}{mark} {note}"))
        .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let (tables, _, left) = detect(page(&rows));
        assert!(tables.is_empty(), "{mark}: {tables:?}");
        assert_eq!(marked(&left), vec![true; 5], "{mark}");
    }
}

#[test]
fn a_page_of_plain_text_is_not_marked_as_code() {
    let rows = [
        "Dear Sir, I write to ask",
        "if the road is to open",
        "before the first of June,",
        "since we plan to travel",
        "then with the whole family",
    ];
    let (tables, _, left) = detect(page(&rows));
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(marked(&left), vec![false; 5]);
}

#[test]
fn a_column_of_negative_figures_is_still_a_table() {
    let rows = [
        "Year   Change   Total",
        "1960      -5      100",
        "1961     -12       88",
        "1962      -7       81",
        "1963     -20       61",
    ];
    let (tables, _, _) = detect(page(&rows));
    assert_eq!(tables.len(), 1);
    assert_eq!(grid(&tables[0])[2], ["1961", "-12", "88"]);
}

#[test]
fn a_column_of_dash_placeholders_is_still_a_table() {
    for dash in ["-", "--"] {
        let rows = [
            "Year   Extra   Total".to_string(),
            format!("1960     {dash}      100"),
            format!("1961     {dash}       88"),
            format!("1962     {dash}       81"),
            format!("1963     {dash}       61"),
        ];
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let (tables, _, _) = detect(page(&rows));
        assert_eq!(tables.len(), 1, "{dash}");
        assert_eq!(grid(&tables[0])[1], ["1960", dash, "100"]);
    }
}

fn many_columns(count: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    for block in 0..count {
        let top = 100_000.0 - 400.0 * block as f64;
        for (at, line) in columns(&LEFT_COLUMN, &RIGHT_COLUMN).into_iter().enumerate() {
            lines.push(Line {
                baseline: top - 12.0 * at as f64,
                ..line
            });
        }
    }
    lines
}

#[test]
fn many_blocks_of_columns_cost_in_step_with_their_number() {
    let (found, small) = work::measure(|| detect(many_columns(250)));
    let (grown, large) = work::measure(|| detect(many_columns(1_000)));
    assert_eq!(found.2.len(), 250 * 15);
    assert_eq!(grown.2.len(), 1_000 * 15);
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

const DEFINITIONS: [&str; 6] = [
    "Name      The applicant should give the full legal name as it appears",
    "          on the passport, with no initials.",
    "Address   The current home address, where letters will be sent during",
    "          the review.",
    "Phone     A number where the office may reach you in the working day,",
    "          with the area code.",
];

#[test]
fn the_last_wrapped_line_of_a_table_stays_in_its_row() {
    let (tables, _, left) = detect(page(&DEFINITIONS));
    assert!(left.is_empty(), "{left:?}");
    let [table] = tables.as_slice() else {
        panic!("{tables:?}");
    };
    let rows = grid(table);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[2],
        [
            "Phone",
            "A number where the office may reach you in the working day, with the area code."
        ]
    );
}

#[test]
fn a_note_that_would_have_fit_on_the_line_above_is_not_its_wrap() {
    let mut rows = DEFINITIONS[..4].to_vec();
    rows.extend([
        "Reason    State why the visit is needed and which records are to be",
        "          read.",
        "Phone     A number.",
        "          Note: all fields are required.",
    ]);
    let (tables, _, left) = detect(page(&rows));
    assert_eq!(tables.len(), 1, "{left:?}");
    assert_eq!(tables[0].rows, 4);
    let texts: Vec<&str> = left.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["Note: all fields are required."]);
}

#[test]
fn a_note_under_a_table_that_starts_at_its_left_edge_stays_text() {
    let mut rows = DEFINITIONS.to_vec();
    rows.push("Call early.");
    let (tables, _, left) = detect(page(&rows));
    assert_eq!(tables[0].rows, 3);
    let texts: Vec<&str> = left.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["Call early."]);
}

#[test]
fn a_note_under_a_table_that_spans_its_columns_stays_text() {
    let mut rows = DEFINITIONS.to_vec();
    rows.push("Phone is optional, so leave it blank when you have none to give.");
    let (tables, _, left) = detect(page(&rows));
    assert_eq!(tables[0].rows, 3);
    assert_eq!(left.len(), 1, "{left:?}");
}

#[test]
fn a_title_over_a_table_stays_text() {
    let mut rows = vec!["Contact details for the visit"];
    rows.extend(DEFINITIONS);
    let (tables, _, left) = detect(page(&rows));
    assert_eq!(tables[0].rows, 3);
    let texts: Vec<&str> = left.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["Contact details for the visit"]);
}
