use std::sync::Arc;

use super::Rendered;
use super::Slot;
use super::settled;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::Table;
use crate::layout::join_inline;
use crate::text::links::has_allowed_scheme;
use crate::work;

/// A table with spanning cells, each cell once with the grid slot it starts at and the rows and
/// columns it covers.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spanned {
    rows: usize,
    cols: usize,
    cells: Vec<Placed>,
}

#[derive(Clone, Debug, PartialEq)]
struct Placed {
    row: usize,
    col: usize,
    row_span: usize,
    col_span: usize,
    text: Inline,
}

#[derive(Clone, Copy)]
enum Slotted {
    Free,
    Covered,
    Starts(usize),
}

impl Spanned {
    /// The table as a grid every cell lies inside and no two cells share a slot. A span reaching
    /// past the grid stops at its edge, a cell that starts outside the grid is left out, and a
    /// cell that meets a slot another cell holds adds its lines to that cell.
    pub(super) fn of(table: &Table) -> Spanned {
        let (rows, cols) = (table.rows, table.cols);
        let mut owners: Vec<Option<usize>> = vec![None; rows * cols];
        let mut cells: Vec<Placed> = Vec::new();
        let mut lines: Vec<Vec<&Line>> = Vec::new();
        for cell in table
            .cells
            .iter()
            .filter(|cell| cell.row < rows && cell.col < cols)
        {
            let row_span = cell.row_span.clamp(1, rows - cell.row);
            let col_span = cell.col_span.clamp(1, cols - cell.col);
            let held = (cell.row..cell.row + row_span)
                .flat_map(|row| owners[row * cols + cell.col..][..col_span].iter())
                .find_map(|owner| *owner);
            let index = held.unwrap_or(cells.len());
            if held.is_none() {
                for row in cell.row..cell.row + row_span {
                    owners[row * cols + cell.col..][..col_span].fill(Some(index));
                }
                cells.push(Placed {
                    row: cell.row,
                    col: cell.col,
                    row_span,
                    col_span,
                    text: Inline::default(),
                });
                lines.push(Vec::new());
            }
            lines[index].extend(&cell.lines);
        }
        for (placed, lines) in cells.iter_mut().zip(lines) {
            placed.text = join_inline(lines);
        }
        Spanned { rows, cols, cells }
    }

    pub(super) fn render(&self) -> Rendered {
        work::add(self.rows * self.cols + self.cells.len());
        let mut grid = vec![Slotted::Free; self.rows * self.cols];
        for (index, cell) in self.cells.iter().enumerate() {
            for row in cell.row..cell.row + cell.row_span {
                grid[row * self.cols + cell.col..][..cell.col_span].fill(Slotted::Covered);
            }
            grid[cell.row * self.cols + cell.col] = Slotted::Starts(index);
        }
        let mut out = Rendered::default();
        out.push_str("<table>");
        for (row, slots) in grid.chunks(self.cols.max(1)).enumerate() {
            let tag = if row == 0 { "th" } else { "td" };
            out.push_str("\n<tr>");
            for slot in slots {
                match slot {
                    Slotted::Covered => {}
                    Slotted::Free => out.push_str(&format!("<{tag}></{tag}>")),
                    Slotted::Starts(index) => self.cells[*index].render(tag, &mut out),
                }
            }
            out.push_str("</tr>");
        }
        out.push_str("\n</table>");
        out
    }
}

impl Placed {
    fn render(&self, tag: &str, out: &mut Rendered) {
        out.push_str(&format!("<{tag}"));
        for (name, span) in [("rowspan", self.row_span), ("colspan", self.col_span)] {
            if span > 1 {
                out.push_str(&format!(" {name}=\"{span}\""));
            }
        }
        out.push('>');
        out.append(inline_html(&self.text));
        out.push_str(&format!("</{tag}>"));
    }
}

fn inline_html(cell: &Inline) -> Rendered {
    work::add(cell.runs.len() + cell.text.len());
    let mut merged = Inline::default();
    merged.append(&cell.text, &settled(cell, false));
    let mut out = Rendered::default();
    let mut start = 0;
    while start < merged.runs.len() {
        let link = &merged.runs[start].style.link;
        let length = merged.runs[start..]
            .iter()
            .take_while(|run| run.style.link == *link)
            .count();
        let group = &merged.runs[start..start + length];
        match link {
            Some(url) => anchor(&mut out, &merged.text, group, url),
            None => {
                for run in group {
                    piece(&mut out, &merged.text[run.range.clone()], run);
                }
            }
        }
        start += length;
    }
    out
}

fn anchor(out: &mut Rendered, text: &str, group: &[Run], url: &Arc<str>) {
    let (Some(first), Some(last)) = (group.first(), group.last()) else {
        return;
    };
    if !has_allowed_scheme(url) {
        for run in group {
            piece(out, &text[run.range.clone()], run);
        }
        return;
    }
    let whole = &text[first.range.start..last.range.end];
    let core = whole.trim();
    if core.is_empty() {
        escape_into(out, whole);
        return;
    }
    let core_start = first.range.start + whole.len() - whole.trim_start().len();
    let core_end = core_start + core.len();
    escape_into(out, &text[first.range.start..core_start]);
    out.push_str("<a href=\"");
    escape_url(out, url);
    out.push_str("\">");
    for run in group {
        let range = run.range.start.max(core_start)..run.range.end.min(core_end);
        if range.start < range.end {
            piece(out, &text[range], run);
        }
    }
    out.push_str("</a>");
    escape_into(out, &text[core_end..last.range.end]);
}

fn piece(out: &mut Rendered, text: &str, run: &Run) {
    let style = &run.style;
    let core = text.trim();
    let lead = text.len() - text.trim_start().len();
    let tag = match style.script {
        Script::Normal if style.code && core.chars().any(char::is_alphabetic) => "code",
        Script::Normal => "",
        Script::Superscript | Script::Note(_) => "sup",
        Script::Subscript => "sub",
    };
    if tag.is_empty() || core.is_empty() {
        escape_into(out, text);
        return;
    }
    escape_into(out, &text[..lead]);
    out.push_str(&format!("<{tag}>"));
    match style.script {
        Script::Note(label) => {
            out.push_str("<a href=\"#note-");
            out.slot(Slot::Cited(label));
            out.push_str("\">");
            out.slot(Slot::Cited(label));
            out.push_str("</a>");
        }
        _ => escape_into(out, core),
    }
    out.push_str(&format!("</{tag}>"));
    escape_into(out, &text[lead + core.len()..]);
}

fn escape_into(out: &mut Rendered, text: &str) {
    for char in text.chars() {
        match char {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\r' => out.push(' '),
            char => out.push(char),
        }
    }
}

fn escape_url(out: &mut Rendered, url: &str) {
    for char in url.chars() {
        if (char.is_control() || char.is_whitespace()) && char != ' ' {
            let mut buffer = [0; 4];
            for byte in char.encode_utf8(&mut buffer).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            escape_into(out, char.encode_utf8(&mut [0; 4]));
        }
    }
}
