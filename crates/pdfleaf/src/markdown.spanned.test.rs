use super::tests::linked;
use super::tests::page;
use super::tests::plain;
use super::tests::rich;
use super::tests::styled;
use super::tests::table_of;
use crate::layout::Block;
use crate::layout::Cell;
use crate::layout::Line;
use crate::layout::Rect;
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
