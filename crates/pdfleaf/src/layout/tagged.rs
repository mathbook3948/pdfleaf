use std::collections::HashMap;
use std::collections::HashSet;

use crate::layout::Line;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::tables::Cell;
use crate::list;
use crate::text::TableCell;
use crate::work;

const MIN_ROWS: usize = 2;
const MIN_ROW_CELLS: usize = 2;

fn has_ink(line: &Line) -> bool {
    !line.text.trim().is_empty()
}

/// How many lines of each table of the logical structure the lines of a page hold, by table.
pub(super) fn count(lines: &[Line]) -> HashMap<u32, usize> {
    work::add(lines.len());
    let mut held = HashMap::new();
    for line in lines.iter().filter(|line| has_ink(line)) {
        if let Some(table) = line.tag.table() {
            *held.entry(table).or_default() += 1;
        }
    }
    held
}

fn sole_table(block: &TextBlock) -> Option<u32> {
    let mut lines = block.lines.iter().filter(|line| has_ink(line));
    let LineTag::Cell { table, .. } = lines.next()?.tag else {
        return None;
    };
    lines
        .all(|line| matches!(line.tag, LineTag::Cell { table: other, .. } if other == table))
        .then_some(table)
}

/// Reads the tables the logical structure names out of the blocks of a page.
///
/// A table is read when every block that holds a line of it holds lines of it only, the page
/// holds no line of it that another reader took, and the cells pass `grid`. `held` is how many lines of each table the page had before any
/// reader took lines, and `cells` is where the cells the lines name are looked up. Whatever fails stays a block, as it would without tags.
pub(super) fn detect(
    blocks: Vec<TextBlock>,
    held: &HashMap<u32, usize>,
    cells: &[TableCell],
) -> (Vec<TextBlock>, Vec<Table>) {
    if held.is_empty() {
        return (blocks, Vec::new());
    }
    work::add(blocks.len());
    let mut refused: HashSet<u32> = HashSet::new();
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut owners: Vec<Option<u32>> = Vec::with_capacity(blocks.len());
    for block in &blocks {
        work::add(block.lines.len());
        let owner = sole_table(block).filter(|_| block.is_structural());
        if owner.is_none() {
            for line in block.lines.iter().filter(|line| has_ink(line)) {
                refused.extend(line.tag.table());
            }
        }
        if let Some(table) = owner {
            let lines = block.lines.iter().filter(|line| has_ink(line)).count();
            *seen.entry(table).or_default() += lines;
        }
        owners.push(owner);
    }
    let mut found_cells: HashMap<u32, Vec<(TableCell, &Line)>> = HashMap::new();
    for (block, owner) in blocks.iter().zip(&owners) {
        let Some(table) = owner.filter(|table| !refused.contains(table)) else {
            continue;
        };
        if seen.get(&table) != held.get(&table) {
            continue;
        }
        for line in &block.lines {
            if let LineTag::Cell { id, .. } = line.tag
                && has_ink(line)
                && let Some(cell) = cells.get(id.0 as usize)
            {
                found_cells.entry(table).or_default().push((*cell, line));
            }
        }
    }
    let mut found: HashMap<u32, Table> = HashMap::new();
    for (table, lines) in found_cells {
        if let Some(read) = grid(lines) {
            found.insert(table, read);
        }
    }
    if found.is_empty() {
        return (blocks, Vec::new());
    }
    let mut kept = Vec::with_capacity(blocks.len());
    for (block, owner) in blocks.into_iter().zip(owners) {
        if owner.is_none_or(|table| !found.contains_key(&table)) {
            kept.push(block);
        }
    }
    let mut tables: Vec<(u32, Table)> = found.into_iter().collect();
    tables.sort_by_key(|(table, _)| *table);
    (kept, tables.into_iter().map(|(_, table)| table).collect())
}

struct Placed<'a> {
    cell: TableCell,
    row: u64,
    col: u64,
    lines: Vec<&'a Line>,
    rect: Rect,
}

fn extent(lines: &[&Line]) -> Rect {
    lines
        .iter()
        .map(|line| line.rect)
        .reduce(Rect::union)
        .unwrap_or_default()
}

fn grid(lines: Vec<(TableCell, &Line)>) -> Option<Table> {
    work::add(lines.len());
    let mut by_cell: HashMap<TableCell, Vec<&Line>> = HashMap::new();
    for (cell, line) in lines {
        by_cell.entry(cell).or_default().push(line);
    }
    let mut cells: Vec<(TableCell, Vec<&Line>)> = by_cell.into_iter().collect();
    cells.sort_by_key(|(cell, _)| (cell.row, cell.col));
    let count = cells.len();
    work::add(count);
    if cells.iter().all(|(_, lines)| opens_like_an_item(lines)) {
        return None;
    }
    if cells.windows(2).any(|pair| {
        let (a, b) = (pair[0].0, pair[1].0);
        (a.row, a.col) == (b.row, b.col)
    }) {
        return None;
    }
    let mut wide_rows = 0;
    let mut run = 0;
    let mut last_row = None;
    for (cell, _) in &cells {
        if last_row != Some(cell.row) {
            wide_rows += usize::from(run >= MIN_ROW_CELLS);
            run = 0;
            last_row = Some(cell.row);
        }
        run += 1;
    }
    wide_rows += usize::from(run >= MIN_ROW_CELLS);
    if wide_rows < MIN_ROWS {
        return None;
    }
    let covered = cells.iter().fold(0_u64, |total, (cell, _)| {
        let area = u64::from(cell.row_span) * u64::from(cell.col_span);
        total.saturating_add(area - 1)
    });
    if covered > count as u64 {
        return None;
    }
    let mut occupied: HashSet<(u64, u64)> = HashSet::new();
    let mut placed: Vec<Placed> = Vec::with_capacity(count);
    let mut shift = 0;
    let mut in_row = None;
    for (cell, lines) in cells {
        if in_row != Some(cell.row) {
            in_row = Some(cell.row);
            shift = 0;
        }
        let row = u64::from(cell.row);
        let mut col = u64::from(cell.col) + shift;
        while occupied.contains(&(row, col)) {
            work::add(1);
            col += 1;
            shift += 1;
        }
        for below in 0..u64::from(cell.row_span) {
            for right in 0..u64::from(cell.col_span) {
                work::add(1);
                if below + right > 0 {
                    occupied.insert((row + below, col + right));
                }
            }
        }
        let rect = extent(&lines);
        placed.push(Placed {
            cell,
            row,
            col,
            lines,
            rect,
        });
    }
    if !in_reading_order(&placed) {
        return None;
    }
    if !aligned(&placed) {
        let plain = placed
            .iter()
            .all(|cell| cell.cell.row_span == 1 && cell.cell.col_span == 1);
        if !plain || !under_bands(&mut placed) {
            return None;
        }
    }
    let rows = used(placed.iter().map(|cell| cell.row));
    let cols = used(placed.iter().map(|cell| cell.col));
    if (rows.len() as u64).saturating_mul(cols.len() as u64) > 2 * count as u64 {
        return None;
    }
    let rect = placed
        .iter()
        .map(|cell| cell.rect)
        .reduce(Rect::union)
        .unwrap_or_default();
    let spanned = |used: &[u64], at: u64, span: u32| {
        let first = used.partition_point(|value| *value < at);
        let end = used.partition_point(|value| *value < at + u64::from(span));
        (first, (end - first).max(1))
    };
    let cells = placed
        .into_iter()
        .map(|cell| {
            let (row, row_span) = spanned(&rows, cell.row, cell.cell.row_span);
            let (col, col_span) = spanned(&cols, cell.col, cell.cell.col_span);
            Cell {
                row,
                col,
                row_span,
                col_span,
                lines: cell.lines.into_iter().cloned().collect(),
            }
        })
        .collect();
    Some(Table {
        rect,
        rows: rows.len(),
        cols: cols.len(),
        cells,
    })
}

fn used(values: impl Iterator<Item = u64>) -> Vec<u64> {
    let mut used: Vec<u64> = values.collect();
    used.sort_unstable();
    used.dedup();
    used
}

fn center(rect: &Rect) -> f64 {
    (rect.x0 + rect.x1) / 2.0
}

fn in_reading_order(placed: &[Placed]) -> bool {
    work::add(placed.len());
    let mut direction: Option<bool> = None;
    let mut band: Option<(f64, f64)> = None;
    for row in placed.chunk_by(|a, b| a.row == b.row) {
        for pair in row.windows(2) {
            let (a, b) = (center(&pair[0].rect), center(&pair[1].rect));
            let rightward = b > a;
            if a == b || *direction.get_or_insert(rightward) != rightward {
                return false;
            }
        }
        let mut single = row.iter().filter(|cell| cell.cell.row_span == 1);
        let Some(first) = single.next() else {
            continue;
        };
        let (top, bottom) = single.fold((first.rect.y1, first.rect.y0), |(top, bottom), cell| {
            (top.max(cell.rect.y1), bottom.min(cell.rect.y0))
        });
        if let Some((above_top, above_bottom)) = band
            && !(top < above_top && bottom < above_bottom)
        {
            return false;
        }
        band = Some((top, bottom));
    }
    true
}

fn aligned(placed: &[Placed]) -> bool {
    work::add(placed.len());
    let mut edges: HashMap<u64, (f64, f64)> = HashMap::new();
    for cell in placed.iter().filter(|cell| cell.cell.col_span == 1) {
        let (left, right) = edges
            .entry(cell.col)
            .or_insert((f64::NEG_INFINITY, f64::INFINITY));
        *left = left.max(cell.rect.x0);
        *right = right.min(cell.rect.x1);
    }
    edges.values().all(|(left, right)| left < right)
}

fn under_bands(placed: &mut [Placed]) -> bool {
    work::add(placed.len());
    let mut spans: Vec<(f64, f64)> = placed
        .iter()
        .map(|cell| (cell.rect.x0, cell.rect.x1))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut bands: Vec<(f64, f64)> = Vec::new();
    for (left, right) in spans {
        match bands.last_mut() {
            Some(band) if left < band.1 => band.1 = band.1.max(right),
            _ => bands.push((left, right)),
        }
    }
    let mut sizes = vec![0_usize; bands.len()];
    for cell in placed.iter_mut() {
        let middle = center(&cell.rect);
        let band = bands.partition_point(|band| band.1 < middle);
        cell.col = band as u64;
        if let Some(size) = sizes.get_mut(band) {
            *size += 1;
        }
    }
    sizes.iter().all(|size| *size >= MIN_ROWS)
        && placed
            .chunk_by(|a, b| a.row == b.row)
            .all(|row| row.windows(2).all(|pair| pair[0].col < pair[1].col))
}

fn opens_like_an_item(lines: &[&Line]) -> bool {
    lines.first().is_some_and(|line| {
        list::Marker::parse(&line.text).is_some_and(|marker| !marker.is_bare())
            || list::bare_number(&line.text).is_some()
    })
}

#[cfg(test)]
#[path = "tagged.test.rs"]
mod tests;
