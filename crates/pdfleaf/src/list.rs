const MAX_DEPTH: usize = 8;
const INDENT_STEP: f64 = 0.5;
const MAX_ROMAN: u32 = 39;
const MAX_NUMBER_DIGITS: usize = 3;
const BULLETS: [char; 17] = [
    '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{25AB}', '\u{25CF}', '\u{25CB}', '\u{25A0}', '\u{25A1}',
    '\u{2023}', '\u{2043}', '\u{2219}', '\u{00B7}', '\u{F0B7}', '\u{F0A7}', '\u{2013}', '-', '*',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    fn follows(&self, other: &Ordinal) -> bool {
        let next =
            |a: Option<u32>, b: Option<u32>| matches!((a, b), (Some(a), Some(b)) if a + 1 == b);
        self.delimiter == other.delimiter
            && self.upper == other.upper
            && (next(self.number, other.number)
                || next(self.letter, other.letter)
                || next(self.roman, other.roman))
    }

    fn first_value(&self) -> u32 {
        self.number.unwrap_or(1)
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

/// Says which markers are real list items. A candidate is its marker with the index of the
/// block it sits in. A marker that could start a sentence, such as a letter, a roman numeral, or
/// a single digit and a bracket, counts only when another such marker of the same style, one
/// step away, sits in the same stretch of neighbouring blocks.
pub(crate) fn confirmed(candidates: &[(usize, Marker)]) -> Vec<bool> {
    let mut start = 0;
    let mut keep = Vec::with_capacity(candidates.len());
    while start < candidates.len() {
        let mut end = start + 1;
        while end < candidates.len() && candidates[end].0 <= candidates[end - 1].0 + 1 {
            end += 1;
        }
        let run = &candidates[start..end];
        for (index, (_, marker)) in run.iter().enumerate() {
            let backed = match marker.kind {
                Kind::Ordered(this) if marker.is_weak() => {
                    run.iter().enumerate().any(|(other, (_, found))| {
                        other != index
                            && found.is_weak()
                            && matches!(found.kind, Kind::Ordered(that)
                                if this.follows(&that) || that.follows(&this))
                    })
                }
                _ => true,
            };
            keep.push(backed);
        }
        start = end;
    }
    keep
}

/// Whether a line that carries no marker wraps under the item whose first line starts at
/// `marker_x`, so that it belongs to the item and does not end the list.
pub(crate) fn wraps_under(marker_x: f64, size: f64, x: f64) -> bool {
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
