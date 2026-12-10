use crate::layout::Line;
use crate::layout::aligned::is_wordy;
use crate::layout::aligned::runs_on;
use crate::work;

const MIN_FLOWS: usize = 2;
const SAME_SIZE: f64 = 1.08;

/// Whether the cells of a ruled or shaded grid are panels, each its own piece of prose with its
/// own title, and not the cells of a table.
///
/// A header names the columns or rows of a table from outside its cells, so a grid whose every
/// cell in the top row, or in the first column, is one short line is a table. Otherwise the grid
/// is panels when most of its cells are headed: a first line set apart by its size or weight
/// over lines that read as words. Wrapping alone makes no panels, for the cells of a table of
/// prose wrap too. A grid of a single row has no rows to pair, so there most of its cells
/// wrapping into paragraphs is enough, as in a boxed article of two columns.
pub(super) fn are_panels(cells: &[(usize, usize, &[Line])], rows: usize) -> bool {
    work::add(cells.iter().map(|(_, _, lines)| lines.len()).sum());
    let held: Vec<&(usize, usize, &[Line])> = cells
        .iter()
        .filter(|(_, _, lines)| !lines.is_empty())
        .collect();
    if names_from_outside(&held, |(row, _, _)| *row == 0)
        || names_from_outside(&held, |(_, col, _)| *col == 0)
    {
        return false;
    }
    let single_row = rows == 1;
    let panels = held
        .iter()
        .filter(|(_, _, lines)| is_headed(lines) || (single_row && wraps(lines)))
        .count();
    panels * 2 > held.len()
}

fn names_from_outside(
    held: &[&(usize, usize, &[Line])],
    on_edge: impl Fn(&(usize, usize, &[Line])) -> bool,
) -> bool {
    let mut edge = held.iter().filter(|cell| on_edge(cell)).peekable();
    edge.peek().is_some() && edge.all(|(_, _, lines)| lines.len() == 1)
}

fn wraps(lines: &[Line]) -> bool {
    let edge = lines
        .iter()
        .map(|line| line.rect.x1)
        .fold(f64::NEG_INFINITY, f64::max);
    lines
        .windows(2)
        .filter(|pair| runs_on(&pair[0], &pair[1], edge))
        .count()
        >= MIN_FLOWS
}

fn is_headed(lines: &[Line]) -> bool {
    let [head, body @ ..] = lines else {
        return false;
    };
    let size = body.iter().map(|line| line.size).fold(0.0, f64::max);
    let set_apart =
        head.size > SAME_SIZE * size || (head.font.bold && body.iter().all(|line| !line.font.bold));
    let words: Vec<&str> = body.iter().map(|line| line.text.as_str()).collect();
    !body.is_empty() && set_apart && is_wordy(&words.join(" "))
}

#[cfg(test)]
#[path = "panels.test.rs"]
mod tests;
