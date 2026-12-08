use std::collections::HashSet;

use crate::layout::Line;
use crate::work;

const ROMAN_LETTERS: &str = "ivxlcdm";
const SENTENCE_ENDS: [char; 6] = ['.', ';', ':', '!', '?', '\u{3002}'];
const MAX_DEPTH: usize = 8;
const INDENT_STEP: f64 = 0.5;
const MAX_ROMAN: u32 = 39;
const MAX_NUMBER_DIGITS: usize = 3;
const BULLETS: [char; 17] = [
    '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{25AB}', '\u{25CF}', '\u{25CB}', '\u{25A0}', '\u{25A1}',
    '\u{2023}', '\u{2043}', '\u{2219}', '\u{00B7}', '\u{F0B7}', '\u{F0A7}', '\u{2013}', '-', '*',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Delimiter {
    Dot,
    Paren,
    Wrapped,
}

/// What an ordered marker says: its number, or its letter or roman numeral.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ordinal {
    delimiter: Delimiter,
    upper: bool,
    number: Option<u32>,
    letter: Option<u32>,
    roman: Option<u32>,
}

impl Ordinal {
    fn is_weak(&self) -> bool {
        match self.number {
            Some(number) => number < 10 && self.delimiter != Delimiter::Dot,
            None => true,
        }
    }

    fn first_value(&self) -> u32 {
        match (self.number, self.letter, self.roman) {
            (Some(number), _, _) => number,
            (None, Some(letter), None) if !is_roman_letter(letter) => letter,
            (None, None, Some(roman)) => roman,
            _ => 1,
        }
    }

    fn keys(&self) -> impl Iterator<Item = (Axis, u32)> + use<> {
        [
            (Axis::Number, self.number),
            (Axis::Letter, self.letter),
            (Axis::Roman, self.roman),
        ]
        .into_iter()
        .filter_map(|(axis, value)| Some((axis, value?)))
    }

    fn style(&self) -> (Delimiter, bool) {
        (self.delimiter, self.upper)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Axis {
    Number,
    Letter,
    Roman,
}

fn is_roman_letter(letter: u32) -> bool {
    char::from_u32(u32::from('a') + letter - 1).is_some_and(|char| ROMAN_LETTERS.contains(char))
}

pub(crate) fn is_bare_marker(text: &str) -> bool {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => BULLETS.contains(&only),
        _ => !text.contains(' ') && ordinal(text).is_some(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bullet,
    Ordered(Ordinal),
}

/// The marker that opens a list item, and how many bytes of the line it takes with the space
/// after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Marker {
    kind: Kind,
    len: usize,
}

impl Marker {
    /// The marker the text starts with, if it starts with one.
    pub(crate) fn parse(text: &str) -> Option<Marker> {
        let first = text.chars().next()?;
        let (kind, rest) = if BULLETS.contains(&first) {
            let rest = &text[first.len_utf8()..];
            rest.starts_with(' ').then_some((Kind::Bullet, rest))?
        } else {
            let (head, rest) = text.split_once(' ')?;
            (Kind::Ordered(ordinal(head)?), rest)
        };
        Some(Marker {
            kind,
            len: text.len() - rest.trim_start().len(),
        })
    }

    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    fn is_weak(&self) -> bool {
        matches!(self.kind, Kind::Ordered(ordinal) if ordinal.is_weak())
    }
}

fn ordinal(token: &str) -> Option<Ordinal> {
    let (inner, delimiter) = if let Some(inner) = token
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    {
        (inner, Delimiter::Wrapped)
    } else if let Some(inner) = token.strip_suffix('.') {
        (inner, Delimiter::Dot)
    } else {
        (token.strip_suffix(')')?, Delimiter::Paren)
    };
    let mut ordinal = Ordinal {
        delimiter,
        upper: inner.starts_with(|char: char| char.is_ascii_uppercase()),
        number: None,
        letter: None,
        roman: None,
    };
    if !inner.is_empty()
        && inner.len() <= MAX_NUMBER_DIGITS
        && inner.chars().all(|char| char.is_ascii_digit())
    {
        ordinal.number = inner.parse().ok();
        return Some(ordinal);
    }
    let mut chars = inner.chars();
    if let (Some(only), None) = (chars.next(), chars.next())
        && only.is_ascii_alphabetic()
    {
        ordinal.letter = Some(u32::from(only.to_ascii_lowercase()) - u32::from('a') + 1);
    }
    ordinal.roman = roman_value(inner);
    (ordinal.letter.is_some() || ordinal.roman.is_some()).then_some(ordinal)
}

fn roman_value(text: &str) -> Option<u32> {
    let lower = text.to_ascii_lowercase();
    let cased = text == lower || text == text.to_ascii_uppercase();
    (cased && !text.is_empty())
        .then(|| (1..=MAX_ROMAN).find(|value| roman_numeral(*value) == lower))
        .flatten()
}

fn roman_numeral(mut value: u32) -> String {
    let mut out = String::new();
    for (size, numeral) in [(10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
        while value >= size {
            out.push_str(numeral);
            value -= size;
        }
    }
    out
}

type Seen = HashSet<((Delimiter, bool), Axis, u32)>;

fn confirm(candidates: &[(usize, Marker)]) -> (Vec<bool>, usize) {
    let mut start = 0;
    let mut lookups = 0;
    let mut keep = Vec::with_capacity(candidates.len());
    while start < candidates.len() {
        let mut end = start + 1;
        while end < candidates.len() && candidates[end].0 <= candidates[end - 1].0 + 1 {
            end += 1;
        }
        let run = &candidates[start..end];
        let seen: Seen = run
            .iter()
            .filter_map(|(_, marker)| match marker.kind {
                Kind::Ordered(ordinal) if marker.is_weak() => Some(ordinal),
                _ => None,
            })
            .flat_map(|ordinal| {
                ordinal
                    .keys()
                    .map(move |(axis, value)| (ordinal.style(), axis, value))
            })
            .collect();
        for (_, marker) in run {
            keep.push(match marker.kind {
                Kind::Ordered(this) if marker.is_weak() => this.keys().any(|(axis, value)| {
                    [value.checked_sub(1), value.checked_add(1)]
                        .into_iter()
                        .flatten()
                        .any(|near| {
                            lookups += 1;
                            seen.contains(&(this.style(), axis, near))
                        })
                }),
                _ => true,
            });
        }
        start = end;
    }
    work::add(candidates.len() + lookups);
    (keep, lookups)
}

/// Says which markers are real list items. A candidate is its marker with the index of the
/// block it sits in. A marker that could start a sentence, such as a letter, a roman numeral, or
/// a single digit and a bracket, counts only when another such marker of the same style, one
/// step away, sits in the same stretch of neighbouring blocks. Each stretch is indexed once, and
/// a marker looks up only its two neighbours.
pub(crate) fn confirmed(candidates: &[(usize, Marker)]) -> Vec<bool> {
    confirm(candidates).0
}

/// Whether `line` carries on the line above, because that line was full, so that the first word of `line` would not have fit after it within `edge`. A
/// line that starts left of the one above by a wrap's margin, or that follows a marker with
/// nothing after it, starts something new.
pub(crate) fn runs_on(above: &Line, line: &Line, edge: f64) -> bool {
    above.is_full_before(line, edge)
        && line.rect.x0 >= above.rect.x0 - INDENT_STEP * line.size
        && !is_bare_marker(above.text.trim())
}

/// Whether the numbered marker `next`, at `next_x`, is the sibling of the numbered marker `open`
/// that sits at `open_x`: the same position within a wrap's margin, the same style, and the
/// number after it. Only a number can say so, because a letter or a roman numeral would also
/// match the initials of two names.
pub(crate) fn follows(open: &Marker, open_x: f64, next: &Marker, next_x: f64, size: f64) -> bool {
    match (open.kind, next.kind) {
        (Kind::Ordered(open), Kind::Ordered(next)) => {
            open.style() == next.style()
                && open
                    .number
                    .is_some_and(|value| next.number == value.checked_add(1))
                && (next_x - open_x).abs() <= INDENT_STEP * size
        }
        _ => false,
    }
}

/// Whether `line` is the middle of a sentence that began above, so that a marker at its start
/// is not the start of an item. A line above that ends a sentence leaves `line` free to start
/// one.
pub(crate) fn continues_sentence(above: &Line, line: &Line, edge: f64) -> bool {
    runs_on(above, line, edge) && !above.text.trim_end().ends_with(SENTENCE_ENDS)
}

/// Whether a line that carries no marker belongs to the item that opens with the `first` line,
/// so that it does not end the list. A line indented past the marker wraps under it. A line at
/// the marker's own position, with no hanging indent, belongs to it only when the line above
/// was full, and never when the item before it was a single full line, since a list of such items
/// does not wrap flush. A line clearly left of the marker never joins.
pub(crate) fn joins_item(
    first: &Line,
    above: &Line,
    line: &Line,
    edge: f64,
    after_single_line: bool,
) -> bool {
    wraps_under(first.rect.x0, first.size, line.rect.x0)
        || (!after_single_line
            && line.rect.x0 >= first.rect.x0 - INDENT_STEP * first.size
            && runs_on(above, line, edge))
}

fn wraps_under(marker_x: f64, size: f64, x: f64) -> bool {
    x > marker_x + INDENT_STEP * size
}

#[derive(Debug)]
struct Level {
    x: f64,
    indent: usize,
    label_width: usize,
    numbered: Option<bool>,
    next: u32,
}

/// Where a list item sits: how far it is indented, its marker, and whether it follows the item
/// before it without a blank line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) indent: usize,
    pub(crate) label: String,
    pub(crate) tight: bool,
}

/// The open levels of the list that the items so far build.
#[derive(Debug, Default)]
pub(crate) struct Nesting {
    levels: Vec<Level>,
}

impl Nesting {
    /// Closes every level, as when a paragraph or a heading ends the list.
    pub(crate) fn end(&mut self) {
        self.levels.clear();
    }

    /// Puts the next item of the run, whose marker sits at `x` in text of size `size`, at the
    /// level that its position names.
    pub(crate) fn place(&mut self, kind: Kind, x: f64, size: f64) -> Placed {
        work::add(1);
        let margin = INDENT_STEP * size;
        let first = self.levels.is_empty();
        if first {
            self.levels.push(Level::at(x, 0));
        }
        let mut opened = first;
        if let Some(top) = self.levels.last()
            && !first
            && x > top.x + margin
        {
            if self.levels.len() < MAX_DEPTH {
                let indent = top.indent + top.label_width;
                self.levels.push(Level::at(x, indent));
                opened = true;
            }
        } else if !first {
            while self.levels.len() > 1 && self.levels.last().is_some_and(|top| x < top.x - margin)
            {
                self.levels.pop();
                work::add(1);
            }
        }
        let depth = self.levels.len() - 1;
        let level = &mut self.levels[depth];
        let numbered = matches!(kind, Kind::Ordered(_));
        let same_list = level.numbered == Some(numbered);
        if !same_list {
            level.numbered = Some(numbered);
            level.next = match kind {
                Kind::Ordered(ordinal) => ordinal.first_value(),
                Kind::Bullet => 1,
            };
        }
        let label = match kind {
            Kind::Bullet => "- ".to_string(),
            Kind::Ordered(_) => {
                let label = format!("{}. ", level.next);
                level.next += 1;
                label
            }
        };
        level.label_width = label.len();
        Placed {
            indent: level.indent,
            label,
            tight: !first && (opened || same_list),
        }
    }
}

impl Level {
    fn at(x: f64, indent: usize) -> Level {
        Level {
            x,
            indent,
            label_width: 0,
            numbered: None,
            next: 1,
        }
    }
}

#[cfg(test)]
#[path = "list.test.rs"]
mod tests;
