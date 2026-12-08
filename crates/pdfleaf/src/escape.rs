use std::collections::HashSet;

use crate::punctuation::is_punctuation;
use crate::punctuation::is_space;
use crate::work;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Space,
    Punctuation,
    Word,
    Unknown,
}

impl Edge {
    pub(crate) fn of(char: Option<char>) -> Edge {
        match char {
            None => Edge::Space,
            Some(char) if is_space(char) => Edge::Space,
            Some(char) if is_punctuation(char) => Edge::Punctuation,
            Some(char) if char.is_alphanumeric() => Edge::Word,
            Some(_) => Edge::Unknown,
        }
    }

    pub(crate) fn is_space_or_punctuation(self) -> bool {
        matches!(self, Edge::Space | Edge::Punctuation)
    }
}

pub(crate) fn left_flanking(before: Edge, after: Edge) -> bool {
    if before == Edge::Unknown || after == Edge::Unknown {
        return false;
    }
    after != Edge::Space && (after != Edge::Punctuation || before.is_space_or_punctuation())
}

pub(crate) fn right_flanking(before: Edge, after: Edge) -> bool {
    if before == Edge::Unknown || after == Edge::Unknown {
        return false;
    }
    before != Edge::Space && (before != Edge::Punctuation || after.is_space_or_punctuation())
}

struct Cell {
    char: char,
    syntax: bool,
}

type Marks = Vec<bool>;

/// Writes pieces of one line as Markdown, escaping a character of a text piece only where CommonMark could read it as syntax there.
///
/// A piece is text with `false`, or markup the caller writes itself with `true`, such as a link bracket or
/// an emphasis marker. Text is judged in its place among the markup around it, and the line's ends count
/// as white space.
#[cfg(test)]
pub(crate) fn escape<'a>(pieces: impl IntoIterator<Item = (&'a str, bool)>) -> String {
    escape_with_ends(pieces).0
}

/// Writes pieces as `escape` does, and says where each piece ends in the text written, which is
/// where a backslash put before the next piece would come after.
pub(crate) fn escape_with_ends<'a>(
    pieces: impl IntoIterator<Item = (&'a str, bool)>,
) -> (String, Vec<usize>) {
    let mut cells: Vec<Cell> = Vec::new();
    let mut ends_in_cells: Vec<usize> = Vec::new();
    for (text, syntax) in pieces {
        cells.extend(text.chars().map(|char| Cell { char, syntax }));
        ends_in_cells.push(cells.len());
    }
    work::add(cells.len());
    let mut marks: Marks = vec![false; cells.len()];
    backslashes(&cells, &mut marks);
    delimiter_runs(&cells, &mut marks);
    thematic_break(&cells, &mut marks);
    backtick_runs(&cells, &mut marks);
    angle_brackets(&cells, &mut marks);
    ampersands(&cells, &mut marks);
    brackets(&cells, &mut marks);
    footnote_labels(&cells, &mut marks);
    tildes(&cells, &mut marks);
    let mut out = String::with_capacity(cells.len() + cells.len() / 8);
    let mut before: Vec<usize> = Vec::with_capacity(cells.len() + 1);
    for (cell, marked) in cells.iter().zip(marks) {
        before.push(out.len());
        if marked {
            out.push('\\');
        }
        out.push(cell.char);
    }
    before.push(out.len());
    let ends = ends_in_cells.into_iter().map(|end| before[end]).collect();
    (out, ends)
}

fn char_at(cells: &[Cell], index: usize) -> Option<char> {
    cells.get(index).map(|cell| cell.char)
}

fn is_literal(cells: &[Cell], index: usize, char: char) -> bool {
    cells
        .get(index)
        .is_some_and(|cell| !cell.syntax && cell.char == char)
}

fn backslashes(cells: &[Cell], marks: &mut Marks) {
    for (index, mark) in marks.iter_mut().enumerate() {
        *mark = is_literal(cells, index, '\\')
            && char_at(cells, index + 1).is_some_and(|next| next.is_ascii_punctuation());
    }
}

fn delimits(delimiter: char, before: Option<char>, after: Option<char>) -> bool {
    let (before, after) = (Edge::of(before), Edge::of(after));
    if before == Edge::Unknown || after == Edge::Unknown {
        return true;
    }
    let left = left_flanking(before, after);
    let right = right_flanking(before, after);
    if delimiter == '*' {
        return left || right;
    }
    left && (!right || before == Edge::Punctuation)
        || right && (!left || after == Edge::Punctuation)
}

fn delimiter_runs(cells: &[Cell], marks: &mut Marks) {
    let mut index = 0;
    while index < cells.len() {
        let delimiter = cells[index].char;
        if delimiter != '*' && delimiter != '_' {
            index += 1;
            continue;
        }
        let end = index
            + cells[index..]
                .iter()
                .take_while(|cell| cell.char == delimiter)
                .count();
        let own_markup = cells[index..end].iter().any(|cell| cell.syntax);
        let before = index
            .checked_sub(1)
            .and_then(|before| char_at(cells, before));
        if own_markup || delimits(delimiter, before, char_at(cells, end)) {
            for at in index..end {
                marks[at] |= !cells[at].syntax;
            }
        }
        index = end;
    }
}

fn thematic_break(cells: &[Cell], marks: &mut Marks) {
    let Some(mark) = cells.iter().find(|cell| !matches!(cell.char, ' ' | '\t')) else {
        return;
    };
    let mark = mark.char;
    let only_mark = cells
        .iter()
        .all(|cell| !cell.syntax && (cell.char == mark || matches!(cell.char, ' ' | '\t')));
    if matches!(mark, '*' | '_')
        && only_mark
        && cells.iter().filter(|cell| cell.char == mark).count() >= 3
    {
        for (cell, marked) in cells.iter().zip(marks.iter_mut()) {
            *marked |= cell.char == mark;
        }
    }
}

fn text_start(cells: &[Cell]) -> usize {
    cells
        .iter()
        .position(|cell| cell.syntax || !matches!(cell.char, ' ' | '\t'))
        .unwrap_or(cells.len())
}

fn backtick_runs(cells: &[Cell], marks: &mut Marks) {
    let first = text_start(cells);
    let mut seen: HashSet<usize> = HashSet::new();
    let mut end = cells.len();
    while end > 0 {
        if !is_literal(cells, end - 1, '`') {
            end -= 1;
            continue;
        }
        let length = cells[..end]
            .iter()
            .rev()
            .take_while(|cell| !cell.syntax && cell.char == '`')
            .count();
        let fence = length >= 3 && end - length == first;
        if seen.contains(&length) || fence {
            for mark in &mut marks[end - length..end] {
                *mark = true;
            }
            seen.insert(1);
        } else {
            seen.insert(length);
        }
        end -= length;
    }
}

fn is_email_local(char: char) -> bool {
    char.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(char)
}

fn starts_markup(cells: &[Cell], after: usize) -> bool {
    let Some(first) = char_at(cells, after) else {
        return false;
    };
    if first.is_ascii_alphabetic() || matches!(first, '/' | '!' | '?') {
        return true;
    }
    let mut at = after;
    while char_at(cells, at).is_some_and(is_email_local) {
        at += 1;
    }
    work::add(at - after);
    at > after && char_at(cells, at) == Some('@')
}

fn angle_brackets(cells: &[Cell], marks: &mut Marks) {
    let last_close = cells.iter().rposition(|cell| cell.char == '>');
    let mut starts_line = true;
    for (index, cell) in cells.iter().enumerate() {
        if !cell.syntax && cell.char == '<' {
            let before_close = last_close.is_some_and(|last| index < last);
            let block_html = starts_line
                && char_at(cells, index + 1).is_some_and(|next| {
                    next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?')
                });
            if block_html || before_close && starts_markup(cells, index + 1) {
                marks[index] = true;
            }
        }
        starts_line &= !cell.syntax && matches!(cell.char, ' ' | '\t');
    }
}

fn ampersands(cells: &[Cell], marks: &mut Marks) {
    for (index, mark) in marks.iter_mut().enumerate() {
        if !is_literal(cells, index, '&') {
            continue;
        }
        let mut at = index + 1;
        if char_at(cells, at) == Some('#') {
            at += 1;
        }
        let name = at;
        while char_at(cells, at).is_some_and(|char| char.is_ascii_alphanumeric()) {
            at += 1;
        }
        work::add(at - name);
        if at > name && char_at(cells, at) == Some(';') {
            *mark = true;
        }
    }
}

struct Tildes {
    start: usize,
    end: usize,
    opens: bool,
    closes: bool,
}

fn tilde_runs(cells: &[Cell]) -> Vec<Tildes> {
    let mut runs = Vec::new();
    let mut index = 0;
    while index < cells.len() {
        if !is_literal(cells, index, '~') {
            index += 1;
            continue;
        }
        let end = index
            + cells[index..]
                .iter()
                .take_while(|cell| !cell.syntax && cell.char == '~')
                .count();
        let before = index
            .checked_sub(1)
            .and_then(|before| char_at(cells, before));
        let (before, after) = (Edge::of(before), Edge::of(char_at(cells, end)));
        let unknown = before == Edge::Unknown || after == Edge::Unknown;
        runs.push(Tildes {
            start: index,
            end,
            opens: unknown || left_flanking(before, after),
            closes: unknown || right_flanking(before, after),
        });
        index = end;
    }
    runs
}

fn tildes(cells: &[Cell], marks: &mut Marks) {
    let runs = tilde_runs(cells);
    let first_open = runs.iter().position(|run| run.opens);
    let last_close = runs.iter().rposition(|run| run.closes);
    for (at, run) in runs.iter().enumerate() {
        let pairs_after = run.opens && last_close.is_some_and(|last| last > at);
        let pairs_before = run.closes && first_open.is_some_and(|first| first < at);
        let is_emphasis = |at: Option<usize>| {
            at.and_then(|at| cells.get(at))
                .is_some_and(|cell| matches!(cell.char, '*' | '_'))
        };
        let beside_emphasis = run.opens && is_emphasis(Some(run.end))
            || run.closes && is_emphasis(run.start.checked_sub(1));
        if pairs_after || pairs_before || beside_emphasis {
            for mark in &mut marks[run.start..run.end] {
                *mark = true;
            }
        }
    }
}

fn footnote_labels(cells: &[Cell], marks: &mut Marks) {
    let Some(last_close) = cells.iter().rposition(|cell| cell.char == ']') else {
        return;
    };
    for index in 1..last_close {
        let open = &cells[index - 1];
        if open.char == '[' && is_literal(cells, index, '^') {
            let at = if open.syntax { index } else { index - 1 };
            marks[at] = true;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Empty,
    Digits,
    Trailing,
    Other,
}

impl Label {
    fn after(self, char: char) -> Label {
        match (self, char) {
            (Label::Empty, ' ' | '\t') => Label::Empty,
            (Label::Empty, '1'..='9') | (Label::Digits, '0'..='9') => Label::Digits,
            (Label::Digits | Label::Trailing, ' ' | '\t') => Label::Trailing,
            _ => Label::Other,
        }
    }

    fn is_number(self) -> bool {
        matches!(self, Label::Digits | Label::Trailing)
    }
}

struct Opener {
    index: usize,
    syntax: bool,
    starts_line: bool,
    label: Label,
    length: usize,
    first: Option<char>,
}

fn could_link(cells: &[Cell], opener: &Opener, close: usize) -> bool {
    let next = char_at(cells, close + 1);
    let task_box = opener.length == 1 && matches!(opener.first, Some(' ' | 'x' | 'X'));
    next == Some('(')
        || opener.label.is_number()
        || (opener.starts_line && (next == Some(':') || task_box))
        || char_at(cells, opener.index + 1) == Some('^')
}

fn brackets(cells: &[Cell], marks: &mut Marks) {
    let mut stack: Vec<Opener> = Vec::new();
    let mut starts_line = true;
    for (index, cell) in cells.iter().enumerate() {
        match cell.char {
            '[' => {
                if let Some(top) = stack.last_mut() {
                    top.label = Label::Other;
                    top.length += 1;
                }
                stack.push(Opener {
                    index,
                    syntax: cell.syntax,
                    starts_line,
                    label: Label::Empty,
                    length: 0,
                    first: None,
                });
            }
            ']' if cell.syntax => {
                while let Some(top) = stack.pop() {
                    work::add(1);
                    if top.syntax {
                        break;
                    }
                    marks[top.index] = true;
                }
            }
            ']' => match stack.last() {
                None => {}
                Some(top) if top.syntax => {
                    marks[index] = true;
                    if let Some(top) = stack.last_mut() {
                        top.label = Label::Other;
                        top.length += 1;
                    }
                }
                Some(_) => {
                    if let Some(opener) = stack.pop()
                        && could_link(cells, &opener, index)
                    {
                        marks[opener.index] = true;
                        marks[index] = true;
                    }
                }
            },
            char => {
                if let Some(top) = stack.last_mut() {
                    top.label = if cell.syntax {
                        Label::Other
                    } else {
                        top.label.after(char)
                    };
                    top.first = top.first.or(Some(char));
                    top.length += 1;
                }
            }
        }
        starts_line &= !cell.syntax && matches!(cell.char, ' ' | '\t');
        if cell.char == '!'
            && !cell.syntax
            && cells
                .get(index + 1)
                .is_some_and(|next| next.syntax && next.char == '[')
        {
            marks[index] = true;
        }
    }
}

#[cfg(test)]
#[path = "escape.test.rs"]
mod tests;
