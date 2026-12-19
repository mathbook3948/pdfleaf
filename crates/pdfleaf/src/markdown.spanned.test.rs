use super::Links;
use super::render_marked;
use super::tests::BODY;
use super::tests::block_of;
use super::tests::body;
use super::tests::linked;
use super::tests::page;
use super::tests::plain;
use super::tests::rich;
use super::tests::scripted;
use super::tests::styled;
use super::tests::table_of;
use crate::layout::Block;
use crate::layout::Cell;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Script;
use crate::layout::Style;
use crate::layout::Table;

fn cell(row: usize, col: usize, spans: (usize, usize), lines: Vec<Line>) -> Cell {
    Cell {
        row,
        col,
        row_span: spans.0,
        col_span: spans.1,
        lines,
    }
}

fn text(text: &str) -> Vec<Line> {
    vec![styled(text, 10.0, false)]
}

fn grid(rows: usize, cols: usize, cells: Vec<Cell>) -> Block {
    Block::Table(Table {
        rect: Rect::default(),
        rows,
        cols,
        cells,
    })
}

fn spanning() -> Block {
    grid(
        3,
        3,
        vec![
            cell(0, 0, (1, 2), text("Head")),
            cell(0, 2, (2, 1), text("Side")),
            cell(1, 0, (1, 1), text("a")),
            cell(1, 1, (1, 1), text("b")),
            cell(2, 0, (1, 1), text("c")),
            cell(2, 1, (1, 1), text("d")),
            cell(2, 2, (1, 1), text("e")),
        ],
    )
}

#[test]
fn a_table_with_spans_renders_as_html_with_each_span_once() {
    assert_eq!(
        page(vec![spanning()]),
        "<table>\n<tr><th colspan=\"2\">Head</th><th rowspan=\"2\">Side</th></tr>\n\
         <tr><td>a</td><td>b</td></tr>\n<tr><td>c</td><td>d</td><td>e</td></tr>\n</table>\n"
    );
}

fn bold(text: &str) -> Vec<Line> {
    vec![styled(text, 10.0, true)]
}

fn two_level(body: fn(&str) -> Vec<Line>) -> Block {
    two_level_under(bold("Area"), body)
}

fn two_level_under(corner: Vec<Line>, body: fn(&str) -> Vec<Line>) -> Block {
    grid(
        3,
        3,
        vec![
            cell(0, 0, (2, 1), corner),
            cell(0, 1, (1, 2), bold("Half")),
            cell(1, 1, (1, 1), bold("Count")),
            cell(1, 2, (1, 1), bold("Amount")),
            cell(2, 0, (1, 1), body("North")),
            cell(2, 1, (1, 1), body("12")),
            cell(2, 2, (1, 1), body("3,400")),
        ],
    )
}

#[test]
fn bold_rows_a_header_cell_spans_down_over_head_the_table() {
    assert_eq!(
        page(vec![two_level(text)]),
        "<table>\n<tr><th rowspan=\"2\">Area</th><th colspan=\"2\">Half</th></tr>\n\
         <tr><th>Count</th><th>Amount</th></tr>\n\
         <tr><td>North</td><td>12</td><td>3,400</td></tr>\n</table>\n"
    );
}

#[test]
fn rows_a_header_cell_spans_down_over_stay_body_rows_when_the_body_is_as_bold() {
    assert_eq!(
        page(vec![two_level(bold)]),
        "<table>\n<tr><th rowspan=\"2\">Area</th><th colspan=\"2\">Half</th></tr>\n\
         <tr><td>Count</td><td>Amount</td></tr>\n\
         <tr><td>North</td><td>12</td><td>3,400</td></tr>\n</table>\n"
    );
}

#[test]
fn an_empty_corner_over_a_two_level_header_leaves_the_header_rows_headed() {
    assert_eq!(
        page(vec![two_level_under(Vec::new(), text)]),
        "<table>\n<tr><th rowspan=\"2\"></th><th colspan=\"2\">Half</th></tr>\n\
         <tr><th>Count</th><th>Amount</th></tr>\n\
         <tr><td>North</td><td>12</td><td>3,400</td></tr>\n</table>\n"
    );
}

#[test]
fn an_empty_body_cell_is_no_evidence_for_a_two_level_header() {
    let mut table = two_level(bold);
    if let Block::Table(table) = &mut table {
        table.cells[4].lines.clear();
    }
    assert_eq!(
        page(vec![table]),
        "<table>\n<tr><th rowspan=\"2\">Area</th><th colspan=\"2\">Half</th></tr>\n\
         <tr><td>Count</td><td>Amount</td></tr>\n\
         <tr><td></td><td>12</td><td>3,400</td></tr>\n</table>\n"
    );
}

#[test]
fn a_table_whose_cells_span_nothing_stays_a_github_table() {
    let cells = vec![
        cell(0, 0, (1, 1), text("a")),
        cell(0, 1, (1, 1), text("b")),
        cell(1, 0, (1, 1), text("c")),
        cell(1, 1, (1, 1), text("d")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        page(vec![table_of(&[&["a", "b"], &["c", "d"]])])
    );
    assert_eq!(
        page(vec![table_of(&[&["a", "b"], &["c", "d"]])]),
        "| a | b |\n| --- | --- |\n| c | d |\n"
    );
}

#[test]
fn a_grid_slot_no_cell_holds_is_an_empty_cell() {
    let cells = vec![
        cell(0, 0, (1, 2), text("Head")),
        cell(1, 1, (1, 1), text("b")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">Head</th></tr>\n<tr><td></td><td>b</td></tr>\n</table>\n"
    );
}

#[test]
fn hostile_cell_text_is_inert_in_a_table_with_spans() {
    let hostile = "<script>alert(\"x\")</script> & a|b \\ *c* [d](e) `f`";
    let cells = vec![
        cell(0, 0, (1, 2), text(hostile)),
        cell(1, 0, (1, 1), text("x")),
        cell(1, 1, (1, 1), text("&amp; &#35;")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; \
         a|b \\ *c* [d](e) `f`</th></tr>\n<tr><td>x</td><td>&amp;amp; &amp;#35;</td></tr>\n\
         </table>\n"
    );
}

#[test]
fn a_line_break_in_a_cell_never_makes_a_blank_line() {
    let cells = vec![
        cell(0, 0, (1, 2), text("a\n\nb\r\n\r\nc")),
        cell(1, 0, (1, 1), text("x")),
        cell(1, 1, (1, 1), text("y")),
    ];
    let rendered = page(vec![grid(2, 2, cells)]);
    assert!(rendered.starts_with("<table>\n<tr><th colspan=\"2\">a  b    c</th></tr>"));
    assert!(!rendered.trim_end().contains("\n\n"));
}

#[test]
fn a_link_in_a_cell_with_spans_is_an_anchor_with_an_escaped_address() {
    let line = rich(&[
        plain("see "),
        linked(" site ", "https://a.test/?q=\"1\"&r=<2>"),
        plain("."),
    ]);
    let cells = vec![
        cell(0, 0, (1, 2), vec![line]),
        cell(1, 0, (1, 1), text("x")),
        cell(1, 1, (1, 1), text("y")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">see  <a href=\"https://a.test/?q=&quot;1&quot;&amp;r=\
         &lt;2&gt;\">site</a> .</th></tr>\n<tr><td>x</td><td>y</td></tr>\n</table>\n"
    );
}

fn citing_table(label: usize) -> Block {
    let cited = vec![scripted(&[
        ("Head", Script::Normal),
        ("1", Script::Note(label)),
    ])];
    grid(
        2,
        2,
        vec![
            cell(0, 0, (1, 2), cited),
            cell(1, 0, (1, 1), text("a")),
            cell(1, 1, (1, 1), text("b")),
        ],
    )
}

fn citing_prose(label: usize) -> Block {
    block_of(vec![scripted(&[
        ("A claim", Script::Normal),
        ("1", Script::Note(label)),
        (" with more words after it", Script::Normal),
    ])])
}

fn written(blocks: &[Block], labels: &[usize], first_note: usize) -> String {
    let definitions: Vec<(usize, Inline)> = labels
        .iter()
        .map(|label| {
            let mut note = Inline::default();
            note.push(&format!("Note {label}."), &Style::default());
            (*label, note)
        })
        .collect();
    let levels = vec![None; blocks.len()];
    let (rendered, _, _) = render_marked(blocks, &levels, &definitions);
    let mut out = String::new();
    rendered.write(&[], &mut out, first_note, &mut Links::new(1), &[]);
    out
}

const TABLE: &str = "<table>\n<tr><th colspan=\"2\">Head<sup><a href=\"#note-1\">1</a></sup>\
                     </th></tr>\n<tr><td>a</td><td>b</td></tr>\n</table>";

#[test]
fn a_note_cited_only_in_a_table_with_spans_is_an_anchored_paragraph() {
    let out = written(&[body(), citing_table(0)], &[0], 1);
    assert_eq!(
        out,
        format!("{BODY}\n\n{TABLE}\n\n<a id=\"note-1\"></a><sup>1</sup> Note 0.\n")
    );
}

#[test]
fn a_note_cited_in_a_table_with_spans_and_in_prose_keeps_its_definition() {
    let out = written(&[body(), citing_prose(0), citing_table(0)], &[0], 1);
    assert_eq!(
        out,
        format!(
            "{BODY}\n\nA claim[^1] with more words after it\n\n{TABLE}\n\n\
             [^1]: <a id=\"note-1\"></a>Note 0.\n"
        )
    );
}

#[test]
fn a_page_mixes_notes_cited_in_prose_and_in_a_table_with_spans() {
    let out = written(&[body(), citing_prose(0), citing_table(1)], &[0, 1], 1);
    assert!(out.contains("A claim[^1] with"));
    assert!(out.contains("<a href=\"#note-2\">2</a>"));
    assert!(out.ends_with("\n[^1]: Note 0.\n\n<a id=\"note-2\"></a><sup>2</sup> Note 1.\n"));
}

#[test]
fn a_table_note_is_labeled_from_the_notes_of_the_pages_before_it() {
    let out = written(&[body(), citing_table(0)], &[0], 4);
    assert!(out.contains("<a href=\"#note-4\">4</a>"));
    assert!(out.ends_with("<a id=\"note-4\"></a><sup>4</sup> Note 0.\n"));
}

#[test]
fn a_span_past_the_grid_stops_at_its_edge() {
    let cells = vec![
        cell(0, 1, (1, 5), text("Wide")),
        cell(0, 0, (9, 1), text("Tall")),
        cell(1, 1, (1, 1), text("b")),
    ];
    assert_eq!(
        page(vec![grid(2, 3, cells)]),
        "<table>\n<tr><th rowspan=\"2\">Tall</th><th colspan=\"2\">Wide</th></tr>\n\
         <tr><td>b</td><td></td></tr>\n</table>\n"
    );
}

#[test]
fn a_cell_outside_the_grid_is_left_out() {
    let cells = vec![
        cell(0, 0, (1, 2), text("Head")),
        cell(0, 5, (1, 1), text("away")),
        cell(7, 0, (1, 1), text("below")),
    ];
    assert_eq!(
        page(vec![grid(1, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">Head</th></tr>\n</table>\n"
    );
}

#[test]
fn a_cell_that_starts_on_a_covered_slot_joins_the_cell_that_covers_it() {
    let cells = vec![
        cell(0, 0, (1, 2), text("Head")),
        cell(0, 1, (1, 1), text("inner")),
        cell(1, 0, (1, 1), text("a")),
        cell(1, 1, (1, 1), text("b")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">Head inner</th></tr>\n\
         <tr><td>a</td><td>b</td></tr>\n</table>\n"
    );
}

#[test]
fn a_cell_whose_span_runs_into_another_cell_joins_it() {
    let cells = vec![
        cell(0, 1, (1, 1), text("b")),
        cell(0, 0, (1, 2), text("a")),
        cell(1, 0, (1, 1), text("c")),
        cell(1, 1, (1, 1), text("d")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "| | b a |\n| --- | --- |\n| c | d |\n"
    );
}

#[test]
fn a_link_to_an_unlisted_scheme_in_a_table_with_spans_is_plain_text() {
    let line = rich(&[
        linked("click", "javascript:alert(1)"),
        plain(" and "),
        linked("go", "https://e.test/"),
    ]);
    let cells = vec![
        cell(0, 0, (1, 2), vec![line]),
        cell(1, 0, (1, 1), text("x")),
        cell(1, 1, (1, 1), text("y")),
    ];
    assert_eq!(
        page(vec![grid(2, 2, cells)]),
        "<table>\n<tr><th colspan=\"2\">click and <a href=\"https://e.test/\">go</a></th></tr>\n\
         <tr><td>x</td><td>y</td></tr>\n</table>\n"
    );
}

#[test]
fn a_cell_outside_the_grid_is_left_out_of_a_table_without_spans() {
    let cells = vec![
        cell(0, 0, (1, 1), text("a")),
        cell(0, 1, (1, 1), text("b")),
        cell(0, 5, (1, 1), text("away")),
        cell(7, 0, (1, 1), text("below")),
    ];
    assert_eq!(page(vec![grid(1, 2, cells)]), "| a | b |\n| --- | --- |\n");
}

#[test]
fn a_table_without_columns_renders_without_panicking() {
    let cells = vec![cell(0, 0, (1, 1), text("a"))];
    page(vec![grid(1, 0, cells)]);
}

#[test]
fn two_cells_on_one_slot_of_a_table_without_spans_share_it() {
    let cells = vec![
        cell(0, 0, (1, 1), text("a")),
        cell(0, 0, (1, 1), text("more")),
        cell(0, 1, (1, 1), text("b")),
    ];
    assert_eq!(
        page(vec![grid(1, 2, cells)]),
        "| a more | b |\n| --- | --- |\n"
    );
}

#[test]
fn a_span_that_only_runs_past_the_grid_keeps_a_github_table() {
    let cells = vec![cell(0, 0, (1, 1), text("a")), cell(0, 1, (3, 4), text("b"))];
    assert_eq!(page(vec![grid(1, 2, cells)]), "| a | b |\n| --- | --- |\n");
}
