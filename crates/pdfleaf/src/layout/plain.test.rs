use super::*;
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
        })),
        annotation: false,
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
    assert!(plan_for(&lines).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty());
    assert_eq!(left, lines);
}

#[test]
fn a_column_of_one_cell_is_no_table() {
    let lines = page(&["apples", "bananas", "cherries", "dates", "figs"]);
    assert!(plan_for(&lines).cuts.is_empty());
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
    assert!(plan_for(&lines).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left, lines);
}

#[test]
fn trailing_comments_in_a_column_are_code() {
    let lines = page(&[
        "total  count     # the sum",
        "name   value     # the label",
        "size   limit     # the cap",
        "wide   narrow    # the width",
    ]);
    assert!(plan_for(&lines).cuts.is_empty());
    let (tables, _, left) = detect(lines.clone());
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(left, lines);
}

#[test]
fn rows_with_a_semicolon_are_code() {
    let lines = page(&[
        "int  a   = 1;",
        "int  bb  = 2;",
        "int  ccc = 3;",
        "int  dd  = 4;",
    ]);
    assert!(plan_for(&lines).cuts.is_empty());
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
    assert!(plan_for(&lines).cuts.is_empty());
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
    let plan = plan_for(&lines);
    let done = cut_by(lines.clone(), &plan);
    assert!(done.cut.len() > lines.len());
    assert!(done.held.is_empty() && done.rules.is_empty());
    assert_eq!(restore(done.cut, done.originals), lines);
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
    assert!(plan_for(&lines).cuts.is_empty());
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
