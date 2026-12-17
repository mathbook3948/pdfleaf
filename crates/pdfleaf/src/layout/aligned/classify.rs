use std::collections::HashMap;
use std::collections::HashSet;

use super::Grid;
use super::MAX_LINE_PITCH;
use super::MAX_WORDS_PER_CELL;
use super::MIN_COLUMNS;
use super::MIN_FLOWS;
use super::MIN_ROWS;
use super::reading::Item;
use super::reading::mark_entries;
use crate::layout::Line;
use crate::layout::blocks::Leading;
use crate::list;
use crate::sentence::ends_sentence;
use crate::work;

const MIN_CHOICES: usize = 3;
const MIN_BARE_ROWS: usize = 2;
const MIN_BARE_COLUMNS: usize = 2;
const MIN_UNEVEN_ROWS: usize = 3;
const MIN_FLOW_WORDS: usize = 3;
const MIN_RUN_WORDS: usize = 2;
const WORDY_SHARE: (usize, usize) = (3, 4);
const MAX_GUTTERS: usize = 1;
const FIGURES_SHARE: (usize, usize) = (1, 2);
const BREAK_SHARE: (usize, usize) = (1, 3);
const LEVEL_SHARE: (usize, usize) = (1, 3);
const MARKER_SHARE: (usize, usize) = (1, 2);
const STOP_SHARE: (usize, usize) = (1, 2);
const MAX_PAGE_CHARS: usize = 4;
const PAGE_SHARE: (usize, usize) = (1, 2);
const SKIP_SHARE: (usize, usize) = (1, 2);
const ENTRY_SHARE: (usize, usize) = (1, 2);
const ORDER_SHARE: (usize, usize) = (4, 5);

pub(in crate::layout) fn is_number(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let allowed = text.chars().all(|char| {
        char.is_ascii_digit() || "+-\u{2212}.,%$\u{20ac}\u{a3}\u{a5}\u{20a9} ".contains(char)
    });
    let marker = text
        .strip_suffix(['.', ')'])
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|char| char.is_ascii_digit()));
    digits > 0 && allowed && !marker
}

fn is_bare_enumeration(rows: &[&Vec<Vec<usize>>], counted: &[(u32, &str)]) -> bool {
    let filled = |row: &&Vec<Vec<usize>>| row.iter().filter(|cell| !cell.is_empty()).count();
    let width = rows.first().map_or(0, filled);
    if rows.len() < MIN_BARE_ROWS
        || width < MIN_BARE_COLUMNS
        || !rows.iter().all(|row| filled(row) == width)
    {
        return false;
    }
    let mut seen: HashSet<String> = HashSet::with_capacity(counted.len());
    counted.iter().zip(1..).all(|((value, rest), at)| {
        *value == at && rest.chars().any(char::is_alphabetic) && seen.insert(rest.to_lowercase())
    })
}

fn is_marker(text: &str) -> bool {
    let mut chars = text.chars();
    let single =
        matches!((chars.next(), chars.next()), (Some(only), None) if !only.is_alphanumeric());
    single || list::is_bare_marker(text)
}

fn starts_entry(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|char| char.is_uppercase() || char.is_numeric())
}

fn is_lettered(text: &str) -> bool {
    let (letters, marks) = text
        .chars()
        .filter(|char| !char.is_whitespace())
        .fold((0usize, 0usize), |(letters, marks), char| {
            (letters + usize::from(char.is_alphabetic()), marks + 1)
        });
    letters * WORDY_SHARE.1 >= marks * WORDY_SHARE.0
}

pub(in crate::layout) fn is_wordy(text: &str) -> bool {
    text.split_whitespace().count() >= MIN_FLOW_WORDS && is_lettered(text)
}

fn is_worded(text: &str) -> bool {
    text.split_whitespace().count() >= MIN_RUN_WORDS && is_lettered(text)
}

fn is_hyphenated(text: &str) -> bool {
    let mut chars = text.chars().rev();
    chars.next() == Some('-') && chars.next().is_some_and(char::is_alphabetic)
}

/// Whether `below` carries on the sentence of `above`, one line pitch under it, within a block of
/// text that reaches no further right than `edge`.
pub(in crate::layout) fn runs_on(above: &Line, below: &Line, edge: f64) -> bool {
    above.baseline - below.baseline <= MAX_LINE_PITCH * above.size.max(below.size)
        && (is_hyphenated(&above.text) || leads_on(above, below, edge))
}

pub(super) fn leads_on(above: &Line, below: &Line, edge: f64) -> bool {
    is_worded(&above.text)
        && (ends_sentence(&above.text) || !starts_entry(&below.text))
        && above.is_full_before(below, edge)
}

#[derive(Default)]
struct Flow {
    pairs: usize,
    flows: usize,
    stops: usize,
    breaks: usize,
    digits: usize,
    marks: usize,
}

impl Flow {
    fn is_stacked(&self) -> bool {
        self.breaks >= MIN_FLOWS && !self.is_figures()
    }

    fn is_figures(&self) -> bool {
        self.marks > 0 && self.digits * FIGURES_SHARE.1 >= self.marks * FIGURES_SHARE.0
    }

    fn is_prose(&self) -> bool {
        self.flows >= MIN_FLOWS
            && self.breaks * BREAK_SHARE.1 <= self.pairs * BREAK_SHARE.0
            && self.stops * STOP_SHARE.1 <= self.pairs * STOP_SHARE.0
    }
}

fn flow_of(
    column: &[&Line],
    cells: impl Iterator<Item = (usize, usize)>,
    leading: &Leading,
) -> Flow {
    work::add(column.len());
    let edge = column
        .iter()
        .map(|line| line.rect.x1)
        .fold(f64::NEG_INFINITY, f64::max);
    let widest = column
        .iter()
        .map(|line| line.rect.width())
        .fold(0.0, f64::max);
    let mut flow = Flow::default();
    for line in column {
        for char in line.text.chars().filter(|char| !char.is_whitespace()) {
            flow.marks += 1;
            flow.digits += usize::from(char.is_numeric());
        }
    }
    let mut previous: Option<&Line> = None;
    for (first, last) in cells {
        let (first, last) = (column[first], column[last]);
        if let Some(above) = previous {
            let pitch = above.baseline - first.baseline;
            if pitch > 0.0 && pitch <= leading.limit(above) * above.size.max(first.size) {
                flow.pairs += 1;
                let stops = ends_sentence(&above.text);
                let leads = leads_on(above, first, edge);
                let full = first.rect.width() * 2.0 >= widest;
                flow.stops += usize::from(stops);
                flow.flows += usize::from(leads && full);
                flow.breaks += usize::from(!stops && !leads);
            }
        }
        previous = Some(last);
    }
    flow
}

/// Whether `column`, lines one under the other from the top, flow into each other as the lines
/// of a column of prose do.
pub(in crate::layout) fn is_prose_column(column: &[&Line], leading: &Leading) -> bool {
    flow_of(column, (0..column.len()).map(|at| (at, at)), leading).is_prose()
}

impl Grid<'_> {
    fn column_flow(&self, col: usize, lines: &[Line]) -> Flow {
        let mut column: Vec<&Line> = Vec::new();
        let mut cells: Vec<(usize, usize)> = Vec::new();
        for cell in self.cells.iter().map(|row| &row[col]) {
            if !cell.is_empty() {
                cells.push((column.len(), column.len() + cell.len() - 1));
                column.extend(cell.iter().map(|index| &lines[*index]));
            }
        }
        work::add(self.cells.len());
        flow_of(&column, cells.into_iter(), self.leading)
    }

    fn reads_as_prose(&self, lines: &[Line]) -> bool {
        let mut prose = false;
        let mut gutters: Vec<usize> = Vec::new();
        for col in 0..self.cols {
            let flow = self.column_flow(col, lines);
            if flow.is_prose() {
                prose = true;
            } else if flow.is_figures() {
                gutters.push(col);
            } else if flow.is_stacked() {
                return false;
            }
        }
        if !prose || gutters.len() > MAX_GUTTERS {
            return false;
        }
        work::add(self.cells.len() * self.cols);
        let level = self
            .cells
            .iter()
            .filter(|row| {
                row.iter()
                    .enumerate()
                    .all(|(col, cell)| !cell.is_empty() || gutters.contains(&col))
            })
            .count();
        level * LEVEL_SHARE.1 >= self.cells.len() * LEVEL_SHARE.0
    }

    fn is_uneven(&self) -> bool {
        work::add(self.cells.len() * self.cols);
        let uneven = self
            .cells
            .iter()
            .filter(|row| {
                let mut counts = row.iter().filter(|cell| !cell.is_empty()).map(Vec::len);
                counts
                    .next()
                    .is_some_and(|first| counts.any(|count| count != first))
            })
            .count();
        uneven >= MIN_UNEVEN_ROWS
    }

    fn has_marker_column(&self, lines: &[Line]) -> bool {
        (0..self.cols).any(|col| {
            let cells = self
                .cells
                .iter()
                .map(|row| &row[col])
                .filter(|cell| !cell.is_empty());
            let (filled, markers) = cells.fold((0usize, 0usize), |(filled, markers), cell| {
                let marked = match cell.as_slice() {
                    [index] => is_marker(&lines[*index].text),
                    _ => false,
                };
                (filled + 1, markers + usize::from(marked))
            });
            markers >= MIN_ROWS && markers * MARKER_SHARE.1 > filled * MARKER_SHARE.0
        })
    }

    fn has_short_column(&self, lines: &[Line]) -> bool {
        (0..self.cols).any(|col| {
            let column = self
                .cells
                .iter()
                .map(|row| &row[col])
                .filter(|cell| !cell.is_empty());
            let (cells, words) = column.fold((0usize, 0usize), |(cells, words), cell| {
                let count = cell
                    .iter()
                    .map(|index| lines[*index].text.split_whitespace().count())
                    .sum::<usize>();
                (cells + 1, words + count)
            });
            cells >= MIN_ROWS && words as f64 / cells as f64 <= MAX_WORDS_PER_CELL
        })
    }

    pub(super) fn is_choices(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        let mut rows = self.cells.iter().peekable();
        while let Some(row) = rows.peek() {
            match row.iter().filter(|cell| !cell.is_empty()).count() {
                1 if row
                    .iter()
                    .flatten()
                    .next()
                    .is_some_and(|index| list::Marker::parse(&lines[*index].text).is_none())
                    && rows.len() > 1 =>
                {
                    rows.next();
                }
                _ => break,
            }
        }
        let rows: Vec<&Vec<Vec<usize>>> = rows.collect();
        let mut counted: Vec<(u32, &str)> = Vec::new();
        let mut marked = false;
        for cell in rows
            .iter()
            .flat_map(|row| row.iter().filter(|cell| !cell.is_empty()))
        {
            let text = lines[cell[0]].text.as_str();
            match list::Marker::parse(text) {
                Some(marker) if !marker.is_bare() => marked = true,
                Some(_) => return false,
                None => match list::bare_number(text) {
                    Some(number) => counted.push(number),
                    None => return false,
                },
            }
        }
        if !counted.is_empty() {
            return !marked && is_bare_enumeration(&rows, &counted);
        }
        let mut live: Vec<(list::Lane, u32)> = Vec::new();
        let mut spent: Vec<list::Lane> = Vec::new();
        let mut count = 0_u32;
        for row in rows {
            for (at, cell) in row.iter().filter(|cell| !cell.is_empty()).enumerate() {
                let lanes: Vec<(list::Lane, u32)> = match list::Marker::parse(&lines[cell[0]].text)
                {
                    Some(marker) if !marker.is_bare() => marker.lanes().collect(),
                    _ => return false,
                };
                if count == 0 {
                    live = lanes;
                } else {
                    let next = count;
                    let kept: Vec<(list::Lane, u32)> = live
                        .iter()
                        .copied()
                        .filter(|&(lane, first)| {
                            first
                                .checked_add(next)
                                .is_some_and(|value| lanes.contains(&(lane, value)))
                        })
                        .collect();
                    if !kept.is_empty() {
                        live = kept;
                    } else if at == 0 && count as usize >= MIN_CHOICES {
                        spent.extend(live.iter().map(|&(lane, _)| lane));
                        live = lanes
                            .into_iter()
                            .filter(|(lane, _)| !spent.contains(lane))
                            .collect();
                        count = 0;
                    } else {
                        return false;
                    }
                }
                if live.is_empty() {
                    return false;
                }
                count += 1;
            }
        }
        count as usize >= MIN_CHOICES
    }

    fn repeats_a_row_shape(&self) -> bool {
        work::add(self.cells.len() * self.cols);
        let mut shapes: HashMap<Vec<bool>, usize> = HashMap::new();
        for row in &self.cells {
            *shapes
                .entry(row.iter().map(|cell| !cell.is_empty()).collect())
                .or_default() += 1;
        }
        shapes.values().any(|count| *count >= MIN_ROWS)
    }

    pub(super) fn is_table(&self, lines: &[Line]) -> bool {
        if self.aligned < MIN_ROWS
            || !self.repeats_a_row_shape()
            || self.cols < MIN_COLUMNS
            || (self.cols == MIN_COLUMNS && self.has_marker_column(lines))
            || self.reads_as_prose(lines)
        {
            return false;
        }
        let text = |cell: &Vec<usize>| {
            cell.iter()
                .map(|index| lines[*index].text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let filled = self.cells.iter().flatten().filter(|cell| !cell.is_empty());
        let (cells, words) = filled.fold((0usize, 0usize), |(cells, words), cell| {
            (cells + 1, words + text(cell).split_whitespace().count())
        });
        if cells == 0 {
            return false;
        }
        if words as f64 / cells as f64 <= MAX_WORDS_PER_CELL {
            return true;
        }
        if self.is_uneven() && (self.set_apart || self.has_short_column(lines)) {
            return true;
        }
        (0..self.cols).any(|col| {
            let column: Vec<String> = self
                .cells
                .iter()
                .map(|row| text(&row[col]))
                .filter(|text| !text.is_empty())
                .collect();
            let numbers = column.iter().filter(|text| is_number(text)).count();
            numbers * 2 > column.len()
        })
    }
}

pub(super) fn page_number(text: &str) -> Option<(bool, u32)> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_PAGE_CHARS {
        return None;
    }
    if text.chars().all(|char| char.is_ascii_digit()) {
        return text.parse().ok().map(|value| (false, value));
    }
    list::roman_value(text).map(|value| (true, value))
}

impl Grid<'_> {
    pub(super) fn reads_as_contents(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        if self.cols < MIN_COLUMNS {
            return false;
        }
        let last = self.cols - 1;
        let mut pages: Vec<(bool, u32)> = Vec::new();
        for row in &self.cells {
            for index in &row[last] {
                match page_number(&lines[*index].text) {
                    Some(page) => pages.push(page),
                    None => return false,
                }
            }
        }
        let titled = self.cells.iter().all(|row| {
            row[..last]
                .iter()
                .flatten()
                .any(|index| lines[*index].text.chars().any(char::is_alphabetic))
        });
        let runs_back = pages
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[1].1 < pair[0].1);
        let steps = pages
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0)
            .count();
        let skips = pages
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0 && pair[1].1 > pair[0].1 + 1)
            .count();
        titled
            && pages.len() >= MIN_ROWS
            && pages.len() * PAGE_SHARE.1 >= self.cells.len() * PAGE_SHARE.0
            && !runs_back
            && skips * SKIP_SHARE.1 >= steps * SKIP_SHARE.0
    }
}

pub(super) fn is_reference(token: &str) -> bool {
    let token = token.trim_end_matches(',');
    let number = ["ff", "f", "n"]
        .iter()
        .find_map(|suffix| token.strip_suffix(suffix))
        .unwrap_or(token);
    number.starts_with(|char: char| char.is_ascii_digit())
        && number
            .chars()
            .all(|char| char.is_ascii_digit() || matches!(char, '-' | '\u{2013}' | '\u{2014}'))
}

pub(super) fn is_closed(text: &str) -> bool {
    text.trim_end().ends_with(':')
        || text.split_whitespace().next_back().is_some_and(|last| {
            is_reference(last) && !last.ends_with([',', '-', '\u{2013}', '\u{2014}'])
        })
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reference {
    Entry,
    Only,
    Other,
}

pub(super) fn reference_kind(text: &str) -> Reference {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let Some(last) = tokens.last() else {
        return Reference::Other;
    };
    if !is_reference(last) {
        return Reference::Other;
    }
    let mut start = tokens.len() - 1;
    while start > 0 && tokens[start - 1].ends_with(',') && is_reference(tokens[start - 1]) {
        start -= 1;
    }
    if start == 0 {
        return Reference::Only;
    }
    let titled = tokens[start - 1].ends_with(',')
        && tokens[..start]
            .iter()
            .any(|token| token.chars().any(char::is_alphabetic));
    match titled {
        true => Reference::Entry,
        false => Reference::Other,
    }
}

impl Grid<'_> {
    pub(super) fn is_kept(&self, lines: &[Line]) -> bool {
        self.is_table(lines) || self.reads_as_index(lines)
    }

    fn has_header_row(&self, lines: &[Line]) -> bool {
        self.cells.first().is_some_and(|row| {
            row.iter().all(|cell| {
                !cell.is_empty()
                    && cell
                        .iter()
                        .all(|index| reference_kind(&lines[*index].text) == Reference::Other)
            })
        })
    }

    fn items(&self, lines: &[Line]) -> Vec<Vec<Item>> {
        let columns: Vec<Vec<&Line>> = (0..self.cols)
            .map(|col| {
                let mut column: Vec<&Line> = self
                    .cells
                    .iter()
                    .flat_map(|row| &row[col])
                    .map(|index| &lines[*index])
                    .collect();
                work::add(column.len());
                column.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
                column
            })
            .collect();
        let marks = mark_entries(&columns);
        columns
            .iter()
            .zip(&marks)
            .map(|(column, marks)| {
                let mut heads: Vec<(usize, Option<char>, String)> = Vec::new();
                for (line, mark) in column.iter().zip(marks) {
                    match (mark.starts, heads.last_mut()) {
                        (false, Some((_, _, text))) => {
                            text.push(' ');
                            text.push_str(&line.text);
                        }
                        _ => heads.push((
                            mark.rank,
                            line.text.chars().find(|char| char.is_alphabetic()),
                            line.text.clone(),
                        )),
                    }
                }
                heads
                    .into_iter()
                    .map(|(rank, initial, text)| Item {
                        rank,
                        initial,
                        kind: reference_kind(&text),
                    })
                    .collect()
            })
            .collect()
    }

    pub(super) fn reads_as_index(&self, lines: &[Line]) -> bool {
        work::add(self.cells.len() * self.cols);
        if self.cols < MIN_COLUMNS {
            return false;
        }
        let columns = self.items(lines);
        let flush = columns
            .iter()
            .all(|column| column.first().is_some_and(|item| item.rank == 0));
        if flush && self.has_header_row(lines) {
            return false;
        }
        let letters: Vec<char> = columns
            .iter()
            .flatten()
            .filter(|item| item.rank == 0 && item.kind == Reference::Entry)
            .filter_map(|item| item.initial)
            .flat_map(char::to_lowercase)
            .collect();
        work::add(letters.len());
        let pairs = letters.len().saturating_sub(1);
        let rising = letters.windows(2).filter(|pair| pair[0] <= pair[1]).count();
        rising * ORDER_SHARE.1 >= pairs * ORDER_SHARE.0
            && columns.iter().all(|column| {
                let entries = column.iter().filter(|item| item.kind == Reference::Entry);
                let others = column
                    .iter()
                    .filter(|item| item.rank == 0 && item.kind == Reference::Other);
                let (entries, others) = (entries.count(), others.count());
                entries >= MIN_ROWS && entries * ENTRY_SHARE.1 >= (entries + others) * ENTRY_SHARE.0
            })
    }
}
