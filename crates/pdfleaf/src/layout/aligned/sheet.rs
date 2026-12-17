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

const OWN_SPACES: f64 = 2.0;
const NO_COLUMN: usize = usize::MAX;

struct Word {
    x0: f64,
    x1: f64,
    chars: usize,
    figure: bool,
}

struct Cell {
    size: f64,
    apart: f64,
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
                chars: text.chars().count(),
                figure: is_number(text),
            })
            .collect(),
    )
}

fn apart_of(line: &Line, words: &[Word]) -> f64 {
    let own_space = match line.font.monospace {
        true => words
            .iter()
            .max_by_key(|word| word.chars)
            .map_or(0.0, |word| (word.x1 - word.x0) / word.chars as f64),
        false => 0.0,
    };
    (WORD_SPACE * line.size).max(OWN_SPACES * own_space)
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
                apart: 0.0,
                members: Vec::new(),
                words: Vec::new(),
            });
            cell.members.push(*index);
            match words_of(line) {
                Some(words) => {
                    cell.apart = cell.apart.max(apart_of(line, &words));
                    cell.words.extend(words);
                }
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
                    .all(|pair| pair[1].x0 - pair[0].x1 >= cell.apart)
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

struct Columns {
    pieces: Vec<(f64, f64)>,
    by_x0: Vec<(f64, usize)>,
    by_x1: Vec<(f64, usize)>,
    by_middle: Vec<(f64, usize)>,
}

fn sorted_by(pieces: &[(f64, f64)], key: impl Fn(&(f64, f64)) -> f64) -> Vec<(f64, usize)> {
    let mut keys: Vec<(f64, usize)> = pieces
        .iter()
        .enumerate()
        .map(|(at, p)| (key(p), at))
        .collect();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    keys
}

fn nearest(keys: &[(f64, usize)], at: f64) -> Option<(f64, usize)> {
    let above = keys.partition_point(|key| key.0 < at);
    let below = above.checked_sub(1).map(|index| keys[index]);
    [below, keys.get(above).copied()]
        .into_iter()
        .flatten()
        .map(|(key, column)| ((key - at).abs(), column))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

impl Columns {
    fn new(mut pieces: Vec<(f64, f64)>) -> Columns {
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        Columns {
            by_x0: sorted_by(&pieces, |p| p.0),
            by_x1: sorted_by(&pieces, |p| p.1),
            by_middle: sorted_by(&pieces, |p| (p.0 + p.1) / 2.0),
            pieces,
        }
    }

    fn nearest_to(&self, (x0, x1): (f64, f64)) -> usize {
        let within = match (self.by_x0.first(), self.by_x1.last()) {
            (Some(first), Some(last)) => x1 > first.0 && x0 < last.0,
            _ => false,
        };
        if !within {
            return NO_COLUMN;
        }
        [
            nearest(&self.by_x0, x0),
            nearest(&self.by_x1, x1),
            nearest(&self.by_middle, (x0 + x1) / 2.0),
        ]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(NO_COLUMN, |(_, column)| column)
    }
}

struct Unit {
    first: usize,
    last: usize,
    x0: f64,
    x1: f64,
}

fn place(units: &[Unit], columns: &Columns) -> Option<Vec<usize>> {
    let (at, mapped) = mapped_over(units, columns);
    mapped.windows(2).all(|pair| pair[0] < pair[1]).then(|| {
        (1..at.len())
            .filter(|unit| at[*unit] != NO_COLUMN || at[*unit - 1] != NO_COLUMN)
            .map(|unit| units[unit].first)
            .collect()
    })
}

fn mapped_over(units: &[Unit], columns: &Columns) -> (Vec<usize>, Vec<usize>) {
    let at: Vec<usize> = units
        .iter()
        .map(|unit| columns.nearest_to((unit.x0, unit.x1)))
        .collect();
    let mapped = at
        .iter()
        .copied()
        .filter(|column| *column != NO_COLUMN)
        .collect();
    (at, mapped)
}

fn own_space(line: &Line, spans: &[(usize, f64, f64)]) -> f64 {
    match line.font.monospace {
        true => line
            .text
            .split_whitespace()
            .zip(spans)
            .max_by_key(|(text, _)| text.chars().count())
            .map_or(0.0, |(text, (_, x0, x1))| {
                (x1 - x0) / text.chars().count() as f64
            }),
        false => spans
            .windows(2)
            .map(|pair| pair[1].1 - pair[0].2)
            .fold(WORD_SPACE * line.size, f64::min),
    }
}

fn phrases(line: &Line, spans: &[(usize, f64, f64)]) -> Vec<Unit> {
    let joins = own_space(line, spans) + SAME_EDGE * line.size;
    let mut units: Vec<Unit> = Vec::new();
    for (word, (_, x0, x1)) in spans.iter().enumerate() {
        match units.last_mut() {
            Some(unit) if x0 - unit.x1 <= joins => {
                unit.x1 = *x1;
                unit.last = word;
            }
            _ => units.push(Unit {
                first: word,
                last: word,
                x0: *x0,
                x1: *x1,
            }),
        }
    }
    units
}

fn cuts_over(line: &Line, columns: &Columns) -> Vec<usize> {
    let Some(spans) = line.word_spans() else {
        return Vec::new();
    };
    let cost = spans.len() * (columns.pieces.len().max(1).ilog2() as usize + 1);
    work::add(cost);
    let words: Vec<Unit> = spans
        .iter()
        .enumerate()
        .map(|(first, (_, x0, x1))| Unit {
            first,
            last: first,
            x0: *x0,
            x1: *x1,
        })
        .collect();
    place(&words, columns).unwrap_or_else(|| {
        work::add(cost);
        let units = phrases(line, &spans);
        match reaches_two(&units, &spans, columns) || has_hole(&units, columns) {
            true => Vec::new(),
            false => place(&units, columns).unwrap_or_default(),
        }
    })
}

fn reaches_two(units: &[Unit], spans: &[(usize, f64, f64)], columns: &Columns) -> bool {
    units.iter().any(|unit| {
        let mut reached = spans[unit.first..=unit.last]
            .iter()
            .map(|(_, x0, x1)| columns.nearest_to((*x0, *x1)))
            .filter(|column| *column != NO_COLUMN);
        reached
            .next()
            .is_some_and(|first| reached.any(|column| column != first))
    })
}

fn has_hole(units: &[Unit], columns: &Columns) -> bool {
    let (_, mapped) = mapped_over(units, columns);
    match (mapped.first(), mapped.last()) {
        (Some(first), Some(last)) => (first + 1..*last).any(|column| !mapped.contains(&column)),
        _ => false,
    }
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
    let columns = Columns::new(columns);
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
/// of them, at least as many rows as make a table, the edges of each figure line up from row to
/// row, and each gap between figures is at least as wide as a word space of the line. A word
/// space is the larger of half an em and, in a monospace font, twice the advance of a glyph,
/// because a gap there is a whole number of advances and the plain space is one of them, so
/// digit groups a space apart, such as a phone number or a date, are one cell while two blank
/// columns are a cut. A proportional font has no such measure that holds across fonts, since its
/// space is a fraction of an em that the layout does not know, so half an em stays the bound for
/// it. They agree on a column of text when a word starts at the same place in each row while the
/// word before it ends at a different place. A single row, or rows that differ in the number of
/// words, are never cut, and neither is a band in which a figures cell wraps onto two lines.
///
/// The other lines of the band are cut to match only when their words map one to one onto the
/// planned columns. Each word takes the column whose left edge, right edge, or centre is nearest
/// to its own, and a word that lies outside the span from the first column to the last, such as
/// a row label, takes none. The words map one to one when each column gets at most one word and
/// the words come in the order of the columns, so a header set at the left of a column of figures
/// set at the right is cut at the same places, while one whose words crowd a column or run out of
/// order is tried again with its words grouped into phrases, each phrase taking the column as one
/// word would, and stays whole when that fails too. Cuts fall between two words or phrases only
/// when one of them takes a column.
///
/// The phrases of a line, such as the label `Total sales`, are cut at the gaps wider than the
/// own word space of the line, give or take the tolerance that edges are held to. The own word
/// space is measured from the line itself, since no constant holds across fonts. In a monospace
/// font a gap is a whole number of advances and the plain space is one of them, so the advance
/// of a glyph, taken from the longest word as the cells do, is the space. In a proportional font
/// the narrowest gap on the line is the plain space, because no gap can be narrower than the
/// space between two words, while a gap between columns is that and more, but it is bounded by a
/// word space of half an em, since on a header of single-word labels some pair is always the
/// narrowest and is no space. Phrases are only tried when the words alone do not map, since a
/// header whose columns are all one gap apart has no narrowest gap that is a space. The line
/// stays whole when the words of one phrase reach into two planned columns, or when a planned
/// column between the first and the last that get a phrase gets none, because such a header is
/// doubtful and a line left whole is the safe failure.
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
