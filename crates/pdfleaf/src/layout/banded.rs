use crate::layout::Line;
use crate::layout::Table;
use crate::layout::ruled;
use crate::layout::ruled::Frame;
use crate::layout::tables::Cell;
use crate::layout::tables::joined;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::work;

const MIN_BAND_EDGES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Row(usize),
    Band(usize),
}

fn lines_of(table: &Table) -> Option<Vec<(usize, usize, &Line)>> {
    let mut out = Vec::new();
    for cell in &table.cells {
        if cell.row_span != 1 || cell.col_span != 1 {
            return None;
        }
        out.extend(cell.lines.iter().map(|line| (cell.row, cell.col, line)));
    }
    Some(out)
}

fn inside(frame: &Frame, line: &Line) -> bool {
    let (top, bottom) = (frame.rules[0], frame.rules[frame.rules.len() - 1]);
    bottom < line.baseline && line.baseline <= top
}

fn reread(table: &Table, frame: &Frame) -> Option<Table> {
    if table.cols > u64::BITS as usize {
        return None;
    }
    let lines = lines_of(table)?;
    work::add(lines.len());
    let mut section_of_row: Vec<Option<usize>> = vec![None; table.rows];
    let mut outside: Vec<bool> = vec![false; table.rows];
    let mut filled: Vec<u64> = vec![0; table.rows];
    for (row, col, line) in &lines {
        if ruled::crosses_rule(frame, line) {
            return None;
        }
        filled[*row] |= 1 << *col;
        if !inside(frame, line) {
            outside[*row] = true;
            continue;
        }
        let section = ruled::section_of(frame, line.baseline);
        if section_of_row[*row].is_some_and(|seen| seen != section) {
            return None;
        }
        section_of_row[*row] = Some(section);
    }
    let held: Vec<bool> = section_of_row.iter().map(Option::is_some).collect();
    if held
        .iter()
        .zip(&outside)
        .any(|(held, outside)| *held && *outside)
    {
        return None;
    }
    let mut first_of: Vec<(usize, usize)> = Vec::new();
    for (row, section) in section_of_row.iter().enumerate() {
        let Some(section) = section else { continue };
        match first_of.last().filter(|(seen, _)| seen == section) {
            None => first_of.push((*section, row)),
            Some((_, first)) => {
                let (head, here) = (filled[*first], filled[row]);
                if here & !head != 0 || here == head {
                    return None;
                }
            }
        }
    }
    let mut placed: Vec<(Place, usize, &Line)> = lines
        .iter()
        .map(|(row, col, line)| {
            let place = match held[*row] {
                true => Place::Band(ruled::section_of(frame, line.baseline)),
                false => Place::Row(*row),
            };
            (place, *col, *line)
        })
        .collect();
    placed.sort_by(|a, b| b.2.baseline.total_cmp(&a.2.baseline).then(a.1.cmp(&b.1)));
    let mut rows: Vec<Vec<(Place, usize, &Line)>> = Vec::new();
    for entry in placed {
        match rows.last_mut() {
            Some(row) if row[0].0 == entry.0 => row.push(entry),
            _ => rows.push(vec![entry]),
        }
    }
    let mut cells = Vec::new();
    for (row, members) in rows.iter().enumerate() {
        let mut cols: Vec<usize> = members.iter().map(|(_, col, _)| *col).collect();
        cols.sort_unstable();
        cols.dedup();
        for col in cols {
            cells.push(Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
                lines: members
                    .iter()
                    .filter(|(_, at, _)| *at == col)
                    .map(|(_, _, line)| (*line).clone())
                    .collect(),
            });
        }
    }
    Some(Table {
        rect: table.rect,
        rows: rows.len(),
        cols: table.cols,
        cells,
    })
}

/// Reads the rows of tables again from the shaded rows the page stacks under them.
///
/// A table that lies within the width of three or more stacked bands, in `bands`, takes its
/// rows from them: the lines of the table that sit in one band, or in the gap between two, are
/// one row, whatever baselines they have. Its columns are kept. A table is left as it was when
/// a line crosses an edge of a band or a row of it sits partly over the bands.
pub(crate) fn reband(tables: Vec<Table>, bands: &[Ruling]) -> Vec<Table> {
    if bands.is_empty() {
        return tables;
    }
    let frames = ruled::frames(&joined(bands, Orientation::Horizontal));
    work::add_product(tables.len(), frames.len());
    tables
        .into_iter()
        .map(|table| {
            let rect = table.rect;
            let frame = frames.iter().find(|frame| {
                frame.rules.len() >= MIN_BAND_EDGES
                    && rect.x0 >= frame.from - ruled::EDGE_SLACK
                    && rect.x1 <= frame.to + ruled::EDGE_SLACK
                    && rect.y1 > frame.rules[frame.rules.len() - 1]
                    && rect.y0 < frame.rules[0]
            });
            frame
                .and_then(|frame| reread(&table, frame))
                .unwrap_or(table)
        })
        .collect()
}

#[cfg(test)]
#[path = "banded.test.rs"]
mod tests;
