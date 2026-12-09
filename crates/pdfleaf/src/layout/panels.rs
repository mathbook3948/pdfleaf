use crate::layout::Line;
use crate::layout::aligned::is_wordy;
use crate::layout::aligned::runs_on;
use crate::work;

const MIN_FLOWS: usize = 2;
const SAME_SIZE: f64 = 1.08;

/// Whether the cells of a ruled or shaded grid are panels, each its own piece of prose, and
/// not the cells of a table.
///
/// A cell is prose when its lines wrap into a paragraph, at least two line breaks that fall
/// where the text ran out of room, or when a first line set apart by its size or weight heads
/// body text that reads as words. A column of a table carries short data, so the grid is a table
/// as soon as one of its columns holds more cells that are not prose than cells that are. A grid
/// whose columns all lean to prose is panels only when prose is most of its cells.
pub(super) fn are_panels(cells: &[(usize, &[Line])], cols: usize) -> bool {
    let mut prose = vec![0usize; cols];
    let mut short = vec![0usize; cols];
    for (col, lines) in cells {
        work::add(lines.len());
        if lines.is_empty() {
            continue;
        }
        if is_prose(lines) {
            prose[*col] += 1;
        } else {
            short[*col] += 1;
        }
    }
    let (prose_cells, short_cells) = (prose.iter().sum::<usize>(), short.iter().sum::<usize>());
    prose_cells > short_cells
        && prose
            .iter()
            .zip(&short)
            .all(|(prose, short)| short <= prose)
}

fn is_prose(lines: &[Line]) -> bool {
    wraps(lines) || is_headed(lines)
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
