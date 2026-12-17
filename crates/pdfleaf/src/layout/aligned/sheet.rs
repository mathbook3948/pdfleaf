use std::collections::HashMap;

use super::MIN_ROWS;
use super::Page;
use super::Run;
use super::SAME_EDGE;
use super::band_of;
use super::is_number;
use super::recut;
use crate::layout::Line;
use crate::layout::lines::WORD_SPACE;
use crate::work;

struct Word {
    x0: f64,
    x1: f64,
    figure: bool,
}

struct Cell {
    size: f64,
    members: Vec<usize>,
    words: Vec<Word>,
}

impl Cell {
    fn is_figures(&self) -> bool {
        self.words.iter().all(|word| word.figure)
    }
}

struct Plan {
    words: usize,
    cuts: Vec<usize>,
    pieces: Vec<(f64, f64)>,
    figures: bool,
}

impl Plan {
    fn applies(&self, cell: &Cell) -> bool {
        match self.figures {
            true => cell.is_figures(),
            false => cell.members.len() == 1 && cell.words.len() == self.words,
        }
    }
}

fn words_of(line: &Line) -> Option<Vec<Word>> {
    let spans = line.word_spans()?;
    Some(
        line.text
            .split_whitespace()
            .zip(spans)
            .map(|(text, (_, x0, x1))| Word {
                x0,
                x1,
                figure: is_number(text),
            })
            .collect(),
    )
}

fn cells_by_band(run: &Run, lines: &[Line]) -> Vec<Vec<Cell>> {
    let mut bands: Vec<Vec<Cell>> = run.bands.iter().map(|_| Vec::new()).collect();
    for entry in run.entries.iter().filter(|entry| entry.is_row) {
        let mut here: Vec<Option<Cell>> = run.bands.iter().map(|_| None).collect();
        for index in &entry.members {
            work::add(1);
            let line = &lines[*index];
            let Some(band) = band_of(&run.bands, line) else {
                continue;
            };
            let cell = here[band].get_or_insert(Cell {
                size: entry.size,
                members: Vec::new(),
                words: Vec::new(),
            });
            cell.members.push(*index);
            match words_of(line) {
                Some(words) => cell.words.extend(words),
                None => cell.size = f64::NAN,
            }
        }
        for (band, cell) in here.into_iter().enumerate() {
            bands[band].extend(cell.filter(|cell| !cell.size.is_nan()));
        }
    }
    bands
}

fn spread(cells: &[&Cell], edge: impl Fn(&Word) -> f64, word: usize) -> f64 {
    let (low, high) = cells
        .iter()
        .map(|cell| edge(&cell.words[word]))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        });
    high - low
}

fn extents(cells: &[&Cell], cuts: &[usize], count: usize) -> Vec<(f64, f64)> {
    let starts = std::iter::once(0).chain(cuts.iter().copied());
    let ends = cuts.iter().copied().chain([count]);
    starts
        .zip(ends)
        .map(|(from, to)| {
            cells
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), cell| {
                    (
                        low.min(cell.words[from].x0),
                        high.max(cell.words[to - 1].x1),
                    )
                })
        })
        .collect()
}

fn figure_plan(cells: &[Cell]) -> Option<Plan> {
    let figures: Vec<&Cell> = cells.iter().filter(|cell| cell.is_figures()).collect();
    let count = figures.first()?.words.len();
    let size = figures.iter().map(|cell| cell.size).fold(0.0, f64::max);
    let steady = count >= 2
        && figures.len() >= MIN_ROWS
        && figures.iter().all(|cell| {
            cell.words.len() == count
                && cell
                    .words
                    .windows(2)
                    .all(|pair| pair[1].x0 - pair[0].x1 >= WORD_SPACE * cell.size)
        });
    let lined_up = steady
        && (0..count).all(|word| {
            spread(&figures, |word| word.x1, word) <= SAME_EDGE * size
                || spread(&figures, |word| word.x0, word) <= SAME_EDGE * size
        });
    let cuts: Vec<usize> = (1..count).collect();
    lined_up.then(|| Plan {
        words: count,
        pieces: extents(&figures, &cuts, count),
        cuts,
        figures: true,
    })
}

fn text_plan(cells: &[Cell]) -> Option<Plan> {
    let wide: Vec<&Cell> = cells.iter().filter(|cell| cell.words.len() >= 2).collect();
    let count = wide.first()?.words.len();
    let size = wide.iter().map(|cell| cell.size).fold(0.0, f64::max);
    let steady = wide.len() >= MIN_ROWS
        && wide
            .iter()
            .all(|cell| cell.words.len() == count && cell.members.len() == 1);
    let tolerance = SAME_EDGE * size;
    let gap = |word: usize| {
        let gaps: Vec<f64> = wide
            .iter()
            .map(|cell| cell.words[word].x0 - cell.words[word - 1].x1)
            .collect();
        let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        gaps.iter().copied().fold(f64::NEG_INFINITY, f64::max) - low
    };
    let cuts: Vec<usize> = match steady {
        true => (1..count)
            .filter(|word| {
                spread(&wide, |word| word.x0, *word) <= tolerance && gap(*word) > tolerance
            })
            .collect(),
        false => Vec::new(),
    };
    (!cuts.is_empty()).then(|| Plan {
        words: count,
        pieces: extents(&wide, &cuts, count),
        cuts,
        figures: false,
    })
}

fn column_of(word: (f64, f64), columns: &[(f64, f64)]) -> Option<usize> {
    let mut over = columns
        .iter()
        .enumerate()
        .filter(|(_, (x0, x1))| word.0 < *x1 && word.1 > *x0)
        .map(|(at, _)| at);
    match (over.next(), over.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

fn cuts_over(line: &Line, columns: &[(f64, f64)]) -> Vec<usize> {
    let Some(spans) = line.word_spans() else {
        return Vec::new();
    };
    work::add(spans.len() * columns.len());
    let over: Vec<Option<usize>> = spans
        .iter()
        .map(|(_, x0, x1)| column_of((*x0, *x1), columns))
        .collect();
    (1..over.len())
        .filter(|word| over[*word] != over[*word - 1])
        .collect()
}

fn cuts_of(run: &Run, lines: &[Line]) -> HashMap<usize, Vec<usize>> {
    let mut cuts: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut columns: Vec<(f64, f64)> = Vec::new();
    for cells in cells_by_band(run, lines) {
        let Some(plan) = figure_plan(&cells).or_else(|| text_plan(&cells)) else {
            continue;
        };
        columns.extend(&plan.pieces);
        for cell in cells.iter().filter(|cell| plan.applies(cell)) {
            for index in &cell.members {
                let words = lines[*index].text.split_whitespace().count();
                let at = match plan.figures {
                    true => (1..words).collect(),
                    false => plan.cuts.clone(),
                };
                cuts.insert(*index, at);
            }
        }
    }
    if cuts.is_empty() {
        return cuts;
    }
    columns.sort_by(|a, b| a.0.total_cmp(&b.0));
    let others: Vec<usize> = run
        .entries
        .iter()
        .filter(|entry| entry.is_row)
        .flat_map(|entry| &entry.members)
        .copied()
        .filter(|index| !cuts.contains_key(index))
        .collect();
    for index in others {
        let at = cuts_over(&lines[index], &columns);
        if !at.is_empty() {
            cuts.insert(index, at);
        }
    }
    cuts
}

/// Cuts the cells that hold several words into one line for each column the rows of the table
/// agree on, and sets the rows again on the columns that make.
///
/// The rows agree on a column of figures when the cells that hold figures only all hold as many
/// of them, at least as many rows as make a table, and the edges of each figure line up from row
/// to row. They agree on a column of text when a word starts at the same place in each row while
/// the word before it ends at a different place. A single row, or rows that differ in the number
/// of words, are never cut.
pub(super) fn split_columns<'a>(page: &mut Page, run: &Run<'a>) -> Option<Run<'a>> {
    let cuts = cuts_of(run, &page.lines);
    let mut changed = false;
    let mut cut: Vec<Option<Vec<Line>>> = Vec::with_capacity(run.entries.len());
    for entry in &run.entries {
        work::add(entry.members.len());
        let mut pieces: Vec<Line> = Vec::with_capacity(entry.members.len());
        for index in &entry.members {
            let line = &page.lines[*index];
            match (cuts.get(index), line.word_spans()) {
                (Some(at), Some(spans)) if !at.is_empty() => {
                    pieces.extend(line.split_at_words(&spans, at));
                }
                _ => pieces.push(line.clone()),
            }
        }
        let differs = pieces.len() != entry.members.len();
        changed |= differs;
        cut.push(differs.then_some(pieces));
    }
    changed.then(|| recut(page, run, cut, None)).flatten()
}

#[cfg(test)]
#[path = "sheet.test.rs"]
mod tests;
