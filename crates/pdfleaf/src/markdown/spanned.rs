use std::sync::Arc;

use super::Rendered;
use super::Slot;
use super::emphasis::settled;
use crate::layout::Inline;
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
    /// The table as a grid every cell lies inside and no two cells share a slot, by the rules
    /// of [`Table::placements`].
    pub(super) fn of(table: &Table) -> Spanned {
        let cells = table
            .placements()
            .into_iter()
            .map(|placement| Placed {
                row: placement.row,
                col: placement.col,
                row_span: placement.row_span,
                col_span: placement.col_span,
                text: join_inline(placement.lines),
            })
            .collect();
        Spanned {
            rows: table.rows,
            cols: table.cols,
            cells,
        }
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
        let head = self.head_rows();
        let mut out = Rendered::default();
        out.push_str("<table>");
        for (row, slots) in grid.chunks(self.cols.max(1)).enumerate() {
            let tag = if row < head { "th" } else { "td" };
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

impl Spanned {
    fn head_rows(&self) -> usize {
        let reach = self
            .cells
            .iter()
            .filter(|cell| cell.row == 0)
            .map(|cell| cell.row_span)
            .max()
            .unwrap_or(1)
            .min(self.rows);
        let bold = |head: bool| {
            self.cells
                .iter()
                .filter(move |cell| (cell.row < reach) == head)
                .filter_map(|cell| cell.is_bold())
        };
        let mut heads = bold(true).peekable();
        let headed = heads.peek().is_some() && heads.all(|bold| bold);
        if reach > 1 && headed && bold(false).any(|bold| !bold) {
            reach
        } else {
            1
        }
    }
}

impl Placed {
    fn is_bold(&self) -> Option<bool> {
        let text = &self.text;
        let mut inked = text
            .runs
            .iter()
            .filter(|run| !text.text[run.range.clone()].trim().is_empty())
            .peekable();
        inked.peek()?;
        Some(inked.all(|run| run.style.bold))
    }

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
