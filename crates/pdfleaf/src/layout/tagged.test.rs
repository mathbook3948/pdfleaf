use super::*;
use crate::Document;
use crate::hostile::Spot;
use crate::hostile::spanning;
use crate::hostile::spot;
use crate::hostile::tagged_tables;
use crate::layout::uniform_runs;
use crate::text::CellId;
use crate::text::FontStyle;
use std::cell::RefCell;
use std::sync::Arc;

fn markdown(file: Vec<u8>) -> String {
    Document::from_bytes(file).unwrap().markdown(..).unwrap()
}

const DOWN: [f64; 6] = [0.0, 130.0, 150.0, 400.0, 420.0, 430.0];

fn at(col: usize, row: usize) -> (f64, f64) {
    (72.0 + 110.0 * col as f64, 700.0 - DOWN[row])
}

fn grid(words: &[&[&str]], kinds: &[&'static str]) -> Vec<Vec<Spot>> {
    words
        .iter()
        .enumerate()
        .map(|(row, cells)| {
            cells
                .iter()
                .enumerate()
                .map(|(col, text)| spot(kinds[row.min(kinds.len() - 1)], text, at(col, row)))
                .collect()
        })
        .collect()
}

const WORDS: [&[&str]; 3] = [
    &["Region", "Sales", "Share"],
    &["North", "120", "40"],
    &["South", "180", "60"],
];

fn untagged(rows: Vec<Vec<Spot>>) -> String {
    let content: String = rows
        .iter()
        .flatten()
        .map(|spot| {
            format!(
                "BT /F1 12 Tf {} {} Td ({}) Tj ET\n",
                spot.at.0, spot.at.1, spot.text
            )
        })
        .collect();
    markdown(crate::hostile::with_content(&content))
}

#[test]
fn an_unruled_table_the_tags_name_is_read_from_them() {
    let rows = grid(&WORDS, &["TH", "TD"]);
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(text.contains("| Region | Sales | Share |\n| --- | --- | --- |\n| North | 120 | 40 |\n| South | 180 | 60 |"), "{text}");
}

#[test]
fn the_same_words_without_tags_are_no_table() {
    let text = untagged(grid(&WORDS, &["TD"]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn cells_whose_tag_order_disagrees_with_the_page_leave_the_text_as_it_is() {
    let mut rows = grid(&WORDS, &["TH", "TD"]);
    rows[1].swap(0, 1);
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
    assert!(text.contains("North") && text.contains("120"), "{text}");
}

#[test]
fn rows_that_the_tags_put_in_the_wrong_order_leave_the_text_as_it_is() {
    let mut rows = grid(&WORDS, &["TH", "TD"]);
    rows.swap(1, 2);
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn a_table_head_is_the_header_row() {
    let rows = grid(&WORDS, &["TH", "TD"]);
    let text = markdown(tagged_tables(&[(rows, 1)]));
    assert!(
        text.contains("| Region | Sales | Share |\n| --- | --- | --- |\n| North |"),
        "{text}"
    );
}

#[test]
fn a_cell_that_spans_columns_covers_the_slots_beside_it() {
    let mut rows = grid(&WORDS, &["TH", "TD"]);
    rows[0] = vec![
        spot("TH", "Region", at(0, 0)),
        spanning(spot("TH", "Totals", at(1, 0)), "/ColSpan 2"),
    ];
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(
        text.contains(
            "<tr><th>Region</th><th colspan=\"2\">Totals</th></tr>\n\
             <tr><td>North</td><td>120</td><td>40</td></tr>"
        ),
        "{text}"
    );
}

#[test]
fn a_cell_that_spans_rows_pushes_the_cells_below_it_across() {
    let rows = vec![
        vec![
            spanning(spot("TD", "Team", at(0, 0)), "/RowSpan 2"),
            spot("TD", "Alpha", at(1, 0)),
            spot("TD", "1", at(2, 0)),
        ],
        vec![spot("TD", "Beta", at(1, 1)), spot("TD", "2", at(2, 1))],
    ];
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(
        text.contains(
            "<tr><th rowspan=\"2\">Team</th><th>Alpha</th><th>1</th></tr>\n\
             <tr><td>Beta</td><td>2</td></tr>"
        ),
        "{text}"
    );
}

#[test]
fn a_header_row_that_lacks_the_corner_cell_is_read_by_where_its_cells_stand() {
    let mut rows = grid(&WORDS, &["TD"]);
    rows[0].remove(0);
    for (col, cell) in rows[0].iter_mut().enumerate() {
        cell.at = at(col + 1, 0);
    }
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(
        text.contains("| | Sales | Share |\n| --- | --- | --- |\n| North | 120 | 40 |"),
        "{text}"
    );
}

#[test]
fn cells_that_stagger_down_the_page_instead_of_standing_in_columns_are_no_table() {
    let rows = vec![
        vec![
            spot("TD", "Alpha", (72.0, 700.0)),
            spot("TD", "Beta", (200.0, 700.0)),
        ],
        vec![
            spot("TD", "Gamma", (140.0, 570.0)),
            spot("TD", "Delta", (300.0, 570.0)),
        ],
    ];
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn a_grid_of_choices_that_all_open_like_list_items_is_no_table() {
    let rows = grid(
        &[
            &["(A) Paris", "(B) Rome", "(C) Bonn"],
            &["(D) Oslo", "(E) Riga", "(F) Kyiv"],
        ],
        &["TD"],
    );
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn one_row_of_two_cells_is_no_table() {
    let rows = vec![vec![
        spot("TD", "Left", at(0, 0)),
        spot("TD", "Right", at(1, 0)),
    ]];
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn two_cells_set_on_one_line_leave_their_table_as_text() {
    let mut rows = grid(&WORDS, &["TD"]);
    rows[1][1].at = (rows[1][0].at.0 + 40.0, rows[1][0].at.1);
    let text = markdown(tagged_tables(&[(rows, 0)]));
    assert!(!text.contains("| --- |"), "{text}");
}

#[test]
fn two_tables_on_a_page_are_read_apart() {
    let upper = grid(&WORDS, &["TH", "TD"]);
    let lower: Vec<Vec<Spot>> = grid(&WORDS, &["TH", "TD"])
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|mut cell| {
                    cell.at.1 -= 200.0;
                    cell.text = cell.text.to_lowercase();
                    cell
                })
                .collect()
        })
        .collect();
    let text = markdown(tagged_tables(&[(upper, 0), (lower, 0)]));
    assert!(text.contains("| Region | Sales | Share |"), "{text}");
    assert!(text.contains("| region | sales | share |"), "{text}");
}

fn cell(table: u32, row: u32, col: u32) -> TableCell {
    TableCell {
        table,
        row,
        col,
        row_span: 1,
        col_span: 1,
    }
}

thread_local! {
    static CELLS: RefCell<(Vec<TableCell>, HashMap<TableCell, u32>)> =
        RefCell::new((Vec::new(), HashMap::new()));
}

fn id_of(cell: TableCell) -> CellId {
    CELLS.with(|held| {
        let (cells, ids) = &mut *held.borrow_mut();
        let next = cells.len() as u32;
        let id = *ids.entry(cell).or_insert(next);
        if id == next {
            cells.push(cell);
        }
        CellId(id)
    })
}

fn cells_held() -> Vec<TableCell> {
    CELLS.with(|held| held.borrow().0.clone())
}

fn block_at(cell: TableCell, x0: f64, baseline: f64) -> TextBlock {
    let text = "a";
    let rect = Rect {
        x0,
        y0: baseline - 2.4,
        x1: x0 + 6.0,
        y1: baseline + 9.6,
    };
    let line = Line {
        text: text.to_string(),
        runs: uniform_runs(text, false),
        rect,
        baseline,
        size: 12.0,
        font: Arc::new(FontStyle::default()),
        first_word: 0.0,
        bullet: 0,
        splits_word: false,
        words: Vec::new(),
        annotation: false,
        tag: LineTag::Cell {
            table: cell.table,
            id: id_of(cell),
        },
        mono: None,
    };
    TextBlock {
        lines: vec![line],
        rect,
        tilted: false,
        direction: crate::text::Direction::Rightward,
        mirrored: false,
        figure: false,
        code: false,
        vertical: false,
        entry: None,
        right_margin: None,
        captions: false,
    }
}

fn counts(blocks: &[TextBlock]) -> HashMap<u32, usize> {
    let lines: Vec<Line> = blocks
        .iter()
        .flat_map(|block| block.lines.clone())
        .collect();
    count(&lines)
}

fn read(blocks: Vec<TextBlock>) -> (usize, Vec<Table>) {
    let held = counts(&blocks);
    let (kept, tables) = detect(blocks, &held, &cells_held());
    (kept.len(), tables)
}

fn small_table(table: u32, top: f64) -> Vec<TextBlock> {
    (0..2)
        .flat_map(|row| {
            (0..2).map(move |col| {
                let at = cell(table, row, col);
                block_at(at, 110.0 * f64::from(col), top - 20.0 * f64::from(row))
            })
        })
        .collect()
}

#[test]
fn a_table_of_cell_blocks_is_read_and_its_blocks_leave_the_page() {
    let (kept, tables) = read(small_table(0, 700.0));
    assert_eq!((kept, tables.len()), (0, 1));
    assert_eq!(
        (tables[0].rows, tables[0].cols, tables[0].cells.len()),
        (2, 2, 4)
    );
}

#[test]
fn a_block_of_other_text_among_the_cells_stays_a_block() {
    let mut blocks = small_table(0, 700.0);
    let mut other = block_at(cell(0, 0, 0), 300.0, 500.0);
    other.lines[0].tag = LineTag::Paragraph;
    blocks.insert(2, other);
    let (kept, tables) = read(blocks);
    assert_eq!((kept, tables.len()), (1, 1));
}

#[test]
fn a_block_that_mixes_a_cell_with_other_text_spoils_its_table() {
    let mut blocks = small_table(0, 700.0);
    let mut stray = blocks[3].lines[0].clone();
    stray.tag = LineTag::Paragraph;
    stray.baseline -= 14.0;
    stray.rect.y0 -= 14.0;
    stray.rect.y1 -= 14.0;
    blocks[3].lines.push(stray);
    let (kept, tables) = read(blocks);
    assert_eq!((kept, tables.len()), (4, 0));
}

#[test]
fn a_cell_whose_line_another_reader_took_spoils_its_table() {
    let blocks = small_table(0, 700.0);
    let held = counts(&blocks);
    let (kept, tables) = detect(blocks[1..].to_vec(), &held, &cells_held());
    assert_eq!((kept.len(), tables.len()), (3, 0));
}

#[test]
fn a_grid_with_more_empty_slots_than_filled_ones_is_no_table() {
    let mut blocks: Vec<TextBlock> = (0..40)
        .map(|col| block_at(cell(0, 0, col), 110.0 * f64::from(col), 700.0))
        .collect();
    for row in 1..40 {
        for col in 0..2 {
            let at = block_at(
                cell(0, row, col),
                110.0 * f64::from(col),
                700.0 - 20.0 * f64::from(row),
            );
            blocks.push(at);
        }
    }
    let (kept, tables) = read(blocks);
    assert_eq!((kept, tables.len()), (118, 0));
}

#[test]
fn spans_that_cover_more_slots_than_there_are_cells_are_no_table() {
    let blocks = small_table(0, 700.0);
    CELLS.with(|held| {
        for cell in &mut held.borrow_mut().0 {
            cell.row_span = 1_000_000;
            cell.col_span = 1_000_000;
        }
    });
    let (kept, tables) = read(blocks);
    assert_eq!((kept, tables.len()), (4, 0));
}

#[test]
fn right_to_left_rows_are_read_when_every_row_runs_that_way() {
    let blocks: Vec<TextBlock> = (0..2)
        .flat_map(|row| {
            (0..2).map(move |col| {
                let x0 = 110.0 * f64::from(1 - col);
                block_at(cell(0, row, col), x0, 700.0 - 20.0 * f64::from(row))
            })
        })
        .collect();
    let (_, tables) = read(blocks);
    assert_eq!(tables.len(), 1);
}

#[test]
fn rows_that_run_opposite_ways_are_no_table() {
    let mut blocks = small_table(0, 700.0);
    let first = blocks[2].lines[0].clone();
    let second = blocks[3].lines[0].clone();
    let swap = |line: &mut Line, from: &Line| {
        line.rect.x0 = from.rect.x0;
        line.rect.x1 = from.rect.x1;
    };
    swap(&mut blocks[2].lines[0], &second);
    swap(&mut blocks[3].lines[0], &first);
    let (kept, tables) = read(blocks);
    assert_eq!((kept, tables.len()), (4, 0));
}

fn work_to_read(blocks: Vec<TextBlock>) -> u64 {
    crate::work::measure(|| read(blocks)).1
}

fn assert_in_step(file: impl Fn(usize) -> Vec<TextBlock>) {
    let small = work_to_read(file(500));
    let large = work_to_read(file(2_000));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn reading_many_tables_costs_in_step_with_their_number() {
    assert_in_step(|count| {
        (0..count as u32)
            .flat_map(|table| small_table(table, 700.0))
            .collect()
    });
}

#[test]
fn reading_one_huge_row_over_many_tiny_rows_costs_in_step_with_the_cells() {
    assert_in_step(|count| {
        let mut blocks: Vec<TextBlock> = (0..count as u32)
            .map(|col| block_at(cell(0, 0, col), 110.0 * f64::from(col), 700.0))
            .collect();
        for row in 1..count as u32 {
            for col in 0..2 {
                let at = cell(0, row, col);
                blocks.push(block_at(at, 110.0 * f64::from(col), 700.0 - f64::from(row)));
            }
        }
        blocks
    });
}

#[test]
fn reading_cells_with_huge_spans_costs_in_step_with_the_cells() {
    assert_in_step(|count| {
        (0..count as u32)
            .map(|row| {
                let at = TableCell {
                    table: 0,
                    row,
                    col: 0,
                    row_span: u32::MAX,
                    col_span: u32::MAX,
                };
                block_at(at, 0.0, 700.0 - f64::from(row))
            })
            .collect()
    });
}
