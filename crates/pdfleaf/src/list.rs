use std::collections::HashMap;

use crate::layout::Line;
use crate::layout::MAX_LINE_PITCH;
use crate::roman;
use crate::work;

const SENTENCE_ENDS: [char; 6] = ['.', ';', ':', '!', '?', '\u{3002}'];
const MAX_DEPTH: usize = 8;
pub(crate) const INDENT_STEP: f64 = 0.5;
const MAX_POSITIONS: usize = 16;
const MAX_ROMAN: u32 = 39;
const MAX_BRIDGE_BLOCKS: usize = 6;
const MIN_BODY_LINES: usize = 2;
const MAX_NUMBER_DIGITS: usize = 3;
const MAX_CJK_NUMERAL_CHARS: usize = 3;
const MAX_TIGHT_TOKEN_CHARS: usize = 6;
const MAX_BARE_DIGITS: usize = 3;
const OPENERS: [char; 2] = ['(', '\u{FF08}'];
const PARENS: [char; 2] = [')', '\u{FF09}'];
const SQUARE_OPENERS: [char; 2] = ['[', '\u{FF3B}'];
const SQUARE_CLOSERS: [char; 2] = [']', '\u{FF3D}'];
const DOTS: [char; 2] = ['.', '\u{FF0E}'];
const COMMA: char = '\u{3001}';
const SPACES: [char; 2] = [' ', '\u{3000}'];
const PLAIN_CHARS: [char; 3] = ['-', '*', '\u{2013}'];
const SOFT_BULLETS: [char; 9] = [
    '\u{30FB}', '\u{25C6}', '\u{25C7}', '\u{203B}', '\u{25CE}', '\u{25CF}', '\u{25CB}', '\u{25A0}',
    '\u{25A1}',
];
const HANGUL_LETTERS: &str = "\u{AC00}\u{B098}\u{B2E4}\u{B77C}\u{B9C8}\u{BC14}\u{C0AC}\u{C544}\u{C790}\u{CC28}\u{CE74}\u{D0C0}\u{D30C}\u{D558}";
const BULLETS: [char; 23] = [
    '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{25AB}', '\u{25CF}', '\u{25CB}', '\u{25A0}', '\u{25A1}',
    '\u{2023}', '\u{2043}', '\u{2219}', '\u{00B7}', '\u{F0B7}', '\u{F0A7}', '\u{F0D8}', '\u{F0FC}',
    '\u{F06C}', '\u{F06E}', '\u{F071}', '\u{F0A8}', '\u{2013}', '-', '*',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Delimiter {
    Dot,
    Paren,
    Wrapped,
    Squared,
    Comma,
    Circled,
    Bare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Script {
    Ascii,
    Fullwidth,
    Circled,
    Numeral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Face {
    Lower,
    Upper,
    Cjk,
    Hangul,
    Outline(u8),
}

/// What an ordered marker says: its number, or its letter or roman numeral.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ordinal {
    delimiter: Delimiter,
    face: Face,
    script: Script,
    guarded: bool,
    number: Option<u32>,
    letter: Option<u32>,
    roman: Option<u32>,
}

impl Ordinal {
    fn is_weak(&self) -> bool {
        self.guarded
            || match self.number {
                Some(number) => number < 10 && self.delimiter != Delimiter::Dot,
                None => true,
            }
    }

    fn arabic(&self) -> Option<u32> {
        self.number.filter(|_| {
            !matches!(self.face, Face::Cjk | Face::Outline(_))
                && self.script != Script::Circled
                && self.delimiter != Delimiter::Squared
        })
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

    fn style(&self) -> (Delimiter, Face) {
        (self.delimiter, self.face)
    }

    fn family(&self) -> Family {
        Family {
            delimiter: self.delimiter,
            face: self.face,
            script: self.script,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Family {
    delimiter: Delimiter,
    face: Face,
    script: Script,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Axis {
    Number,
    Letter,
    Roman,
}

pub(crate) fn is_bare_marker(text: &str) -> bool {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => {
            BULLETS.contains(&only) || SOFT_BULLETS.contains(&only) || ordinal(text).is_some()
        }
        _ => !text.contains(SPACES) && ordinal(text).is_some(),
    }
}

/// Whether `text` is a list marker and nothing else, such as a bullet or `1.`, that a page
/// would also print as a plain character in a cell or a line, so that the hyphen, the asterisk,
/// and the en dash are left out.
pub(crate) fn is_marker_alone(text: &str) -> bool {
    let text = text.trim();
    !text.starts_with(PLAIN_CHARS) && is_bare_marker(text)
}

/// Whether `text`, the text of one glyph, is a list marker by itself, with the hyphen, the
/// asterisk, and the en dash included.
pub(crate) fn is_marker_glyph(text: &str) -> bool {
    is_bare_marker(text.trim())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bullet,
    Ordered(Ordinal),
}

impl Kind {
    /// Whether the item is an entry of a Markdown ordered list, which only a number written in
    /// digits can be. An item marked by a letter, a roman numeral, a CJK numeral, a circled
    /// number, or a number in square brackets is a bullet item that keeps its marker in its
    /// text, as Markdown has no list that would write that marker.
    pub(crate) fn is_numbered(self) -> bool {
        matches!(self, Kind::Ordered(ordinal) if ordinal.arabic().is_some())
    }
}

/// The marker that opens a list item, and how many bytes of the line it takes with the space
/// after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Marker {
    kind: Kind,
    glyph: Option<char>,
    len: usize,
}

impl Marker {
    /// The marker the text starts with, if it starts with one.
    pub(crate) fn parse(text: &str) -> Option<Marker> {
        let (kind, glyph, rest) = match bullet(text) {
            Some((glyph, rest)) => (Kind::Bullet, glyph, rest),
            None => {
                let (ordinal, rest) = ordered(text)?;
                (Kind::Ordered(ordinal), None, rest)
            }
        };
        Some(Marker {
            kind,
            glyph,
            len: text.len() - rest.trim_start().len(),
        })
    }

    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    /// Whether the marker opens a numbered sequence, as `1.`, `a)`, or `1.1.` do.
    pub(crate) fn opens(&self) -> bool {
        matches!(self.kind, Kind::Ordered(ordinal) if ordinal.keys().any(|(_, value)| value == 1))
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// How many bytes of the line the list item drops when it is written: the marker, unless the
    /// marker is one that Markdown cannot write, which stays in the text.
    pub(crate) fn dropped(&self) -> usize {
        match self.kind {
            Kind::Ordered(_) if !self.kind.is_numbered() => 0,
            _ => self.len(),
        }
    }

    fn is_weak(&self) -> bool {
        matches!(self.kind, Kind::Ordered(ordinal) if ordinal.is_weak())
    }

    /// Whether the marker is a number or a numeral with no dot, paren, or wrapping, which a table
    /// cell holds as a plain value as often as it counts an item.
    pub(crate) fn is_bare(&self) -> bool {
        matches!(self.kind, Kind::Ordered(ordinal) if ordinal.delimiter == Delimiter::Bare)
    }

    /// The numbered sequences the marker could belong to, each as the lane it counts in and its
    /// value there. A letter that is also a roman numeral sits in two lanes.
    pub(crate) fn lanes(&self) -> impl Iterator<Item = (Lane, u32)> + use<> {
        let ordinal = match self.kind {
            Kind::Ordered(ordinal) => Some(ordinal),
            Kind::Bullet => None,
        };
        ordinal.into_iter().flat_map(|ordinal| {
            let style = ordinal.style();
            ordinal
                .keys()
                .map(move |(axis, value)| (Lane((style, axis)), value))
        })
    }
}

/// A run of markers that count together: one wrapping, case, and kind of number or letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Lane(((Delimiter, Face), Axis));

impl Lane {
    const BARE: Lane = Lane(((Delimiter::Bare, Face::Lower), Axis::Number));
}

/// The number in digits that opens `text`, and the text after the space that follows it. The
/// text must hold a letter and the number at most three digits, so that a price, a year, or a
/// figure beside a unit is no number that counts.
pub(crate) fn bare_number(text: &str) -> Option<(u32, &str)> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let (number, rest) = text.split_at(digits);
    let rest = rest.strip_prefix(SPACES)?.trim_start();
    if digits == 0 || digits > MAX_BARE_DIGITS || !rest.chars().any(char::is_alphabetic) {
        return None;
    }
    Some((number.parse().ok()?, rest))
}

/// Every numbered sequence the start of `text` could belong to, a number in digits that
/// [`bare_number`] reads included.
pub(crate) fn counted_lanes(text: &str) -> impl Iterator<Item = (Lane, u32)> + use<> {
    let bare = bare_number(text).map(|(value, _)| (Lane::BARE, value));
    Marker::parse(text)
        .into_iter()
        .flat_map(|marker| marker.lanes())
        .chain(bare)
}

fn bullet(text: &str) -> Option<(Option<char>, &str)> {
    let first = text.chars().next()?;
    let rest = &text[first.len_utf8()..];
    if BULLETS.contains(&first) && rest.starts_with(SPACES) {
        return Some((None, rest));
    }
    let after = rest.trim_start();
    (SOFT_BULLETS.contains(&first) && !after.is_empty() && !after.starts_with(first))
        .then_some((Some(first), rest))
}

fn ordered(text: &str) -> Option<(Ordinal, &str)> {
    if let Some((head, rest)) = text.split_once(SPACES)
        && let Some(ordinal) = ordinal(head)
    {
        return Some((ordinal, rest));
    }
    tight(text)
}

fn tight(text: &str) -> Option<(Ordinal, &str)> {
    let first = text.chars().next()?;
    let end = if circled(first).is_some() {
        first.len_utf8()
    } else {
        let (at, closer) = text
            .char_indices()
            .take(MAX_TIGHT_TOKEN_CHARS)
            .find(|(_, char)| is_closer(*char))?;
        at + closer.len_utf8()
    };
    let (token, rest) = text.split_at(end);
    let next = rest.chars().next()?;
    if token.is_ascii()
        || next.is_whitespace()
        || is_closer(next)
        || is_digit(next)
        || cjk_digit(next).is_some()
        || circled(next).is_some()
    {
        return None;
    }
    Some((ordinal(token)?, rest))
}

fn is_closer(char: char) -> bool {
    DOTS.contains(&char) || PARENS.contains(&char) || char == COMMA
}

fn is_digit(char: char) -> bool {
    narrow(char).is_ascii_digit()
}

fn narrow(char: char) -> char {
    match char {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(char) - 0xFEE0).unwrap_or(char),
        other => other,
    }
}

fn is_fullwidth_alphanumeric(char: char) -> bool {
    matches!(char, '\u{FF10}'..='\u{FF19}' | '\u{FF21}'..='\u{FF3A}' | '\u{FF41}'..='\u{FF5A}')
}

fn circled(char: char) -> Option<(u32, Delimiter)> {
    let at = |start: char, delimiter, base: u32| {
        let offset = u32::from(char).checked_sub(u32::from(start))?;
        Some((offset + base, delimiter))
    };
    match char {
        '\u{2460}'..='\u{2473}' => at('\u{2460}', Delimiter::Circled, 1),
        '\u{2474}'..='\u{2487}' => at('\u{2474}', Delimiter::Wrapped, 1),
        '\u{2488}'..='\u{249B}' => at('\u{2488}', Delimiter::Dot, 1),
        '\u{3251}'..='\u{325F}' => at('\u{3251}', Delimiter::Circled, 21),
        '\u{32B1}'..='\u{32BF}' => at('\u{32B1}', Delimiter::Circled, 36),
        _ => None,
    }
}

fn numeral(char: char) -> Option<(u32, Face)> {
    let (start, face) = match char {
        '\u{2160}'..='\u{216B}' => ('\u{2160}', Face::Upper),
        '\u{2170}'..='\u{217B}' => ('\u{2170}', Face::Lower),
        _ => return None,
    };
    Some((u32::from(char) - u32::from(start) + 1, face))
}

fn cjk_digit(char: char) -> Option<u32> {
    "\u{4E00}\u{4E8C}\u{4E09}\u{56DB}\u{4E94}\u{516D}\u{4E03}\u{516B}\u{4E5D}"
        .chars()
        .position(|digit| digit == char)
        .and_then(|at| u32::try_from(at + 1).ok())
}

fn cjk_value(text: &str) -> Option<u32> {
    const TEN: char = '\u{5341}';
    let chars: Vec<char> = text.chars().take(MAX_CJK_NUMERAL_CHARS + 1).collect();
    match chars.as_slice() {
        [TEN] => Some(10),
        [TEN, ones] => Some(10 + cjk_digit(*ones)?),
        [tens, TEN] => Some(10 * cjk_digit(*tens)?),
        [tens, TEN, ones] => Some(10 * cjk_digit(*tens)? + cjk_digit(*ones)?),
        [only] => cjk_digit(*only),
        _ => None,
    }
}

fn outline(inner: &str) -> Option<Ordinal> {
    let parts: Vec<&str> = inner.split('.').collect();
    let numbered = |part: &&str| {
        !part.is_empty()
            && part.len() <= MAX_NUMBER_DIGITS
            && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if parts.len() < 2 || !parts.iter().all(numbered) {
        return None;
    }
    Some(Ordinal {
        delimiter: Delimiter::Dot,
        face: Face::Outline(u8::try_from(parts.len()).ok()?),
        script: Script::Ascii,
        guarded: true,
        number: parts.last()?.parse().ok(),
        letter: None,
        roman: None,
    })
}

fn ordinal(token: &str) -> Option<Ordinal> {
    let mut chars = token.chars();
    if let (Some(only), None) = (chars.next(), chars.next())
        && let Some((number, delimiter)) = circled(only)
    {
        return Some(Ordinal {
            delimiter,
            face: Face::Lower,
            script: Script::Circled,
            guarded: delimiter == Delimiter::Circled,
            number: Some(number),
            letter: None,
            roman: None,
        });
    }
    let (inner, delimiter) = if let Some(inner) = token
        .strip_prefix(OPENERS)
        .and_then(|rest| rest.strip_suffix(PARENS))
    {
        (inner, Delimiter::Wrapped)
    } else if let Some(inner) = token
        .strip_prefix(SQUARE_OPENERS)
        .and_then(|rest| rest.strip_suffix(SQUARE_CLOSERS))
    {
        (inner, Delimiter::Squared)
    } else if let Some(inner) = token.strip_suffix(DOTS) {
        (inner, Delimiter::Dot)
    } else if let Some(inner) = token.strip_suffix(COMMA) {
        (inner, Delimiter::Comma)
    } else if let Some(inner) = token.strip_suffix(PARENS) {
        (inner, Delimiter::Paren)
    } else if token.chars().all(is_fullwidth_alphanumeric) || is_numeral_char(token) {
        (token, Delimiter::Bare)
    } else {
        return None;
    };
    if delimiter == Delimiter::Dot
        && let Some(ordinal) = outline(inner)
    {
        return Some(ordinal);
    }
    let script = if inner.chars().any(is_fullwidth_alphanumeric) {
        Script::Fullwidth
    } else if inner.chars().any(|char| numeral(char).is_some()) {
        Script::Numeral
    } else {
        Script::Ascii
    };
    let inner: String = inner.chars().map(narrow).collect();
    let mut ordinal = Ordinal {
        script,
        delimiter,
        face: if inner.starts_with(|char: char| char.is_ascii_uppercase()) {
            Face::Upper
        } else {
            Face::Lower
        },
        guarded: delimiter == Delimiter::Bare,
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
    if delimiter == Delimiter::Squared {
        return None;
    }
    if let Some(value) = cjk_value(&inner) {
        ordinal.number = Some(value);
        ordinal.face = Face::Cjk;
        ordinal.guarded = true;
        return Some(ordinal);
    }
    let mut chars = inner.chars();
    let single = match (chars.next(), chars.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    };
    if let Some((value, face)) = single.and_then(numeral) {
        ordinal.roman = Some(value);
        ordinal.face = face;
        return Some(ordinal);
    }
    if let Some(at) =
        single.and_then(|only| HANGUL_LETTERS.chars().position(|letter| letter == only))
    {
        ordinal.letter = u32::try_from(at + 1).ok();
        ordinal.face = Face::Hangul;
        return Some(ordinal);
    }
    if let Some(only) = single
        && only.is_ascii_alphabetic()
    {
        ordinal.letter = Some(u32::from(only.to_ascii_lowercase()) - u32::from('a') + 1);
    }
    if delimiter != Delimiter::Bare || ordinal.letter.is_some() {
        ordinal.roman = roman_value(&inner);
    }
    (ordinal.letter.is_some() || ordinal.roman.is_some()).then_some(ordinal)
}

fn is_numeral_char(token: &str) -> bool {
    let mut chars = token.chars();
    chars.next().and_then(numeral).is_some() && chars.next().is_none()
}

/// The value of `text` as a roman numeral, in one case, up to the largest a list counts.
pub(crate) fn roman_value(text: &str) -> Option<u32> {
    roman::value(text)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|&value| value <= MAX_ROMAN)
}

type Track = (((Delimiter, Face), Axis), usize);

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
        let mut sequences: HashMap<((Delimiter, Face), Axis), Vec<u32>> = HashMap::new();
        let mut places: Vec<Vec<Track>> = Vec::with_capacity(run.len());
        for (_, marker) in run {
            let mut here = Vec::new();
            if let Kind::Ordered(ordinal) = marker.kind
                && marker.is_weak()
            {
                for (axis, value) in ordinal.keys() {
                    let sequence = sequences.entry((ordinal.style(), axis)).or_default();
                    here.push(((ordinal.style(), axis), sequence.len()));
                    sequence.push(value);
                }
            }
            places.push(here);
        }
        let mut glyphs: HashMap<char, usize> = HashMap::new();
        for glyph in run.iter().filter_map(|(_, marker)| marker.glyph) {
            *glyphs.entry(glyph).or_default() += 1;
        }
        lookups += glyphs.len();
        for ((_, marker), here) in run.iter().zip(&places) {
            if let Some(glyph) = marker.glyph {
                keep.push(glyphs.get(&glyph).is_some_and(|count| *count > 1));
                continue;
            }
            keep.push(match marker.kind {
                Kind::Ordered(_) if marker.is_weak() => here.iter().any(|(key, at)| {
                    let sequence = &sequences[key];
                    let value = sequence[*at];
                    lookups += 2;
                    let before = at.checked_sub(1).map(|prior| sequence[prior]);
                    let after = sequence.get(at + 1).copied();
                    before.is_some_and(|prior| prior.checked_add(1) == Some(value))
                        || after.is_some_and(|next| value.checked_add(1) == Some(next))
                }),
                _ => true,
            });
        }
        start = end;
    }
    work::add(candidates.len() + lookups);
    (keep, lookups)
}

/// Where a candidate marker sits on the page: how far its line is indented, the size of the
/// line, the left edge of its block, how many lines its block has, how many headings and tables
/// came before its block, which end a list, and whether the line after it in its block, if any,
/// starts no further left than the marker, as the lines of an item hang under its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub(crate) x: f64,
    pub(crate) size: f64,
    pub(crate) margin: f64,
    pub(crate) lines: usize,
    pub(crate) structure: usize,
    pub(crate) hangs: bool,
    pub(crate) pressed: bool,
}

impl Spot {
    fn is_flush(&self) -> bool {
        self.x - self.margin <= INDENT_STEP * self.size
    }
}

/// Says which markers are real list items. A candidate is its marker with the index of the
/// block it sits in. A marker that could start a sentence, such as a letter, a roman numeral, or
/// a single digit and a bracket, counts only when another such marker of the same style, one
/// step away, sits in the same stretch of neighbouring blocks. Each stretch is indexed once, and
/// a marker looks up only its two neighbours. Such a marker also counts when the marker of its
/// style with the number after it sits at the same indent within a few blocks, with no heading
/// or table between them, the first of the two stands alone, and both open a block of more than
/// one line and sit at its left edge, so an item whose body runs over several paragraphs still
/// has its sequence found while a one line subsection title and a paragraph that starts with an
/// indent do not. A marker that opens its sequence, such as `a)` or `i.`, also counts when it sits
/// further in than the marker kept just before it, in the same or the next block, with the line
/// after it not coming back left of it, as the only item of a nested list does, and such items
/// nest one under another the same way. A marker looks up only the last marker of its style and the
/// marker before it, and `spots` has one entry for each candidate.
pub(crate) fn confirmed(candidates: &[(usize, Marker)], spots: &[Spot]) -> Vec<bool> {
    let mut keep = confirm(candidates).0;
    let apart = keep.clone();
    let mut last: HashMap<((Delimiter, Face), Axis), (usize, u32)> = HashMap::new();
    for (at, (block, marker)) in candidates.iter().enumerate() {
        let Kind::Ordered(ordinal) = marker.kind else {
            continue;
        };
        if !marker.is_weak() {
            continue;
        }
        for (axis, value) in ordinal.keys() {
            let key = (ordinal.style(), axis);
            if let Some(&(prior, prior_value)) = last.get(&key) {
                let (before, here) = (spots[prior], spots[at]);
                let near = block - candidates[prior].0 <= MAX_BRIDGE_BLOCKS;
                let aligned = (here.x - before.x).abs() <= INDENT_STEP * here.size;
                if !apart[prior]
                    && before.lines >= MIN_BODY_LINES
                    && here.lines >= MIN_BODY_LINES
                    && before.is_flush()
                    && here.is_flush()
                    && prior_value.checked_add(1) == Some(value)
                    && near
                    && aligned
                    && before.structure == here.structure
                {
                    keep[prior] = true;
                    keep[at] = true;
                }
            }
            last.insert(key, (at, value));
        }
    }
    for at in 1..candidates.len() {
        let (block, marker) = &candidates[at];
        let Kind::Ordered(ordinal) = marker.kind else {
            continue;
        };
        let (before, here) = (spots[at - 1], spots[at]);
        let first = ordinal.keys().any(|(_, value)| value == 1);
        let nested = here.x - before.x > INDENT_STEP * here.size;
        if !keep[at]
            && keep[at - 1]
            && first
            && nested
            && here.hangs
            && !here.pressed
            && block - candidates[at - 1].0 <= 1
            && before.structure == here.structure
        {
            keep[at] = true;
        }
    }
    work::add(candidates.len() * 3);
    keep
}

/// Whether `line` carries on the line above, because that line was full, so that the first word
/// of `line` would not have fit after it within `edge`. A line that follows a marker with nothing
/// after it starts something new.
pub(crate) fn fills(above: &Line, line: &Line, edge: f64) -> bool {
    above.is_full_before(line, edge) && !is_bare_marker(above.text.trim())
}

/// Whether `line` carries on the line above as `fills` says, and does not start left of it by a
/// wrap's margin, which starts something new.
pub(crate) fn runs_on(above: &Line, line: &Line, edge: f64) -> bool {
    fills(above, line, edge) && line.rect.x0 >= above.rect.x0 - INDENT_STEP * line.size
}

/// Whether the numbered marker `next`, at `next_x`, is the sibling of the numbered marker `open`
/// that sits at `open_x`: the same position within a wrap's margin, the same style, and the
/// number after it. Only a number can say so, because a letter or a roman numeral would also
/// match the initials of two names.
pub(crate) fn follows(open: &Marker, open_x: f64, next: &Marker, next_x: f64, size: f64) -> bool {
    follows_kind(open.kind, open_x, next.kind, next_x, size)
}

fn follows_kind(open: Kind, open_x: f64, next: Kind, next_x: f64, size: f64) -> bool {
    match (open, next) {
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

/// Whether an item of kind `next` at `next_x` is the next sibling of an item of kind `open` at
/// `open_x`: a bullet beside a bullet at the same position, or the number after a number as
/// `follows` says. A bullet and a number are never siblings.
pub(crate) fn is_sibling(open: Kind, open_x: f64, next: Kind, next_x: f64, size: f64) -> bool {
    match (open, next) {
        (Kind::Bullet, Kind::Bullet) => (next_x - open_x).abs() <= INDENT_STEP * size,
        _ => follows_kind(open, open_x, next, next_x, size),
    }
}

/// Whether `line` is the middle of a sentence that began above, so that a marker at its start
/// is not the start of an item. A line above that ends a sentence leaves `line` free to start
/// one.
pub(crate) fn continues_sentence(above: &Line, line: &Line, edge: f64) -> bool {
    runs_on(above, line, edge) && !ends_sentence(&above.text)
}

/// Whether `text` ends a sentence.
pub(crate) fn ends_sentence(text: &str) -> bool {
    text.trim_end().ends_with(SENTENCE_ENDS)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Bullet,
    Marked(Family),
    Numbered(Family),
}

#[derive(Debug)]
struct Level {
    xs: Vec<f64>,
    text: Option<f64>,
    bottom: f64,
    indent: usize,
    label_width: usize,
    shape: Option<Shape>,
    parenthesis: bool,
    star: bool,
    next: u32,
    expected: Option<u32>,
}

/// Where a list item sits: how far it is indented, its marker, and whether it follows the item
/// before it without a blank line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) indent: usize,
    pub(crate) label: String,
    pub(crate) tight: bool,
}

/// Where a list item lies on the page: the left edge of its marker, where its text starts, the
/// baselines of its first and last lines, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spread {
    pub(crate) x: f64,
    pub(crate) text: Option<f64>,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
    pub(crate) size: f64,
}

/// Where a paragraph lies on the page: the left edge of its lines, the baseline of its first
/// line, how many lines it has, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flow {
    pub(crate) x: f64,
    pub(crate) top: f64,
    pub(crate) lines: usize,
    pub(crate) size: f64,
}

/// The open levels of the list that the items so far build.
#[derive(Debug, Default)]
pub(crate) struct Nesting {
    levels: Vec<Level>,
    last: Option<(f64, f64)>,
}

impl Nesting {
    /// Closes every level, as when a paragraph or a heading ends the list.
    pub(crate) fn end(&mut self) {
        self.levels.clear();
        self.last = None;
    }

    /// Where a paragraph lying at `flow` goes on an open item: the indent of the text of the
    /// deepest open item whose text starts where the lines of the paragraph start. That start must
    /// lie right of `body`, the left edge of the last paragraph that was no part of a list, or,
    /// before any, right of the list's outermost marker, so the paragraphs after a list whose
    /// markers hang left of the body stay out of it. A paragraph of one line must also sit within
    /// a line pitch under the item, as a wrapped tail does, since a lone indented line set apart
    /// is as likely a paragraph of its own, unless `then`, the kind and marker position of the
    /// item that comes next after paragraphs alone, carries on that item's list at its level. The
    /// levels nested under that item close, and the list stays open for the items after the
    /// paragraph.
    pub(crate) fn inside(
        &mut self,
        flow: Flow,
        body: Option<f64>,
        then: Option<(Kind, f64)>,
    ) -> Option<usize> {
        let margin = INDENT_STEP * flow.size;
        let floor = body.or_else(|| self.levels.first().map(Level::left))?;
        let at = self.levels.iter().rposition(|level| {
            work::add(1);
            let resumed = then.is_some_and(|(kind, x)| {
                let (shape, number) = shape_of(kind);
                level.matches(x, margin) && level.continues_as(shape, number)
            });
            level.text.is_some_and(|text| {
                (text - flow.x).abs() <= margin
                    && text > floor + margin
                    && (flow.lines > 1
                        || resumed
                        || level.bottom - flow.top <= MAX_LINE_PITCH * flow.size)
            })
        })?;
        self.levels.truncate(at + 1);
        let level = &self.levels[at];
        Some(level.indent + level.label_width)
    }

    /// Where a block quote lying at `flow`, between two items of the list, goes on an open item:
    /// the indent of the text of the deepest open item whose text starts left of the lines of the
    /// quote by more than an indent step, since a quote is set in from the text it sits in. The
    /// levels nested under that item close, and the list stays open for the items after it.
    pub(crate) fn holds(&mut self, flow: Flow) -> Option<usize> {
        let margin = INDENT_STEP * flow.size;
        let at = self.levels.iter().rposition(|level| {
            work::add(1);
            level.text.is_some_and(|text| flow.x - text > margin)
        })?;
        self.levels.truncate(at + 1);
        let level = &self.levels[at];
        Some(level.indent + level.label_width)
    }

    /// Puts the next item of the run, whose marker sits at `x` on the baseline `y` in text of
    /// size `size`, at the level that its position names. An item to the right of the item
    /// before it on the same baseline is its sibling, whatever its `x`, since items set side by
    /// side in a row are not nested in each other, and its `x` becomes another marker position
    /// of that level, so a later item at any of them is a sibling too. Any other item nests when it
    /// sits right of the first position of the level and pops when it sits left of the leftmost.
    /// An item above the one before it, on the page,
    /// starts a new column and closes the levels.
    pub(crate) fn place(&mut self, kind: Kind, spread: Spread) -> Placed {
        let Spread {
            x,
            text,
            top: y,
            bottom,
            size,
        } = spread;
        work::add(1);
        let margin = INDENT_STEP * size;
        let beside = self
            .last
            .is_some_and(|(last_x, last_y)| x > last_x && (y - last_y).abs() <= margin);
        if self.last.is_some_and(|(_, last_y)| y - last_y > margin) {
            self.end();
        }
        self.last = Some((x, y));
        let first = self.levels.is_empty();
        if first {
            self.levels.push(Level::at(x, 0));
        }
        let mut opened = first;
        if beside {
            if let Some(top) = self.levels.last_mut() {
                top.record(x, margin);
            }
        } else if !first {
            let Some(top) = self.levels.last() else {
                unreachable!("a list that is not new has a level");
            };
            if !top.matches(x, margin) {
                if x > top.xs[0] + margin {
                    if self.levels.len() < MAX_DEPTH {
                        let indent = top.indent + top.label_width;
                        self.levels.push(Level::at(x, indent));
                        opened = true;
                    }
                } else {
                    while self.levels.len() > 1
                        && self
                            .levels
                            .last()
                            .is_some_and(|top| x < top.left() - margin)
                    {
                        self.levels.pop();
                        work::add(1);
                    }
                }
            }
        }
        let Some(level) = self.levels.last_mut() else {
            unreachable!("a placed item has a level");
        };
        let (shape, number) = shape_of(kind);
        let same_list = level.continues_as(shape, number);
        if !same_list {
            level.parenthesis = matches!(
                (level.shape, shape),
                (Some(Shape::Numbered(_)), Shape::Numbered(_))
            ) && !level.parenthesis;
            level.star = number.is_none()
                && level
                    .shape
                    .is_some_and(|before| !matches!(before, Shape::Numbered(_)))
                && !level.star;
            level.shape = Some(shape);
            level.next = number.unwrap_or(1);
        }
        if let Some(number) = number {
            level.expected = Some(number.saturating_add(1));
        }
        let mut interrupts = true;
        let label = if number.is_some() {
            let closer = if level.parenthesis { ')' } else { '.' };
            interrupts = level.next == 1;
            let label = format!("{}{closer} ", level.next);
            level.next += 1;
            label
        } else {
            if level.star { "* " } else { "- " }.to_string()
        };
        level.label_width = label.len();
        level.text = text;
        level.bottom = bottom;
        Placed {
            indent: level.indent,
            label,
            tight: !first && (opened && interrupts || same_list),
        }
    }
}

fn shape_of(kind: Kind) -> (Shape, Option<u32>) {
    let number = match kind {
        Kind::Ordered(ordinal) => ordinal.arabic(),
        Kind::Bullet => None,
    };
    let shape = match (kind, number) {
        (Kind::Ordered(ordinal), Some(_)) => Shape::Numbered(ordinal.family()),
        (Kind::Ordered(ordinal), None) => Shape::Marked(ordinal.family()),
        (Kind::Bullet, _) => Shape::Bullet,
    };
    (shape, number)
}

impl Level {
    fn continues_as(&self, shape: Shape, number: Option<u32>) -> bool {
        self.shape == Some(shape) && number.is_none_or(|number| self.expected == Some(number))
    }

    fn at(x: f64, indent: usize) -> Level {
        Level {
            xs: vec![x],
            text: None,
            bottom: f64::NAN,
            indent,
            label_width: 0,
            shape: None,
            parenthesis: false,
            star: false,
            next: 1,
            expected: None,
        }
    }

    fn left(&self) -> f64 {
        self.xs.iter().copied().fold(f64::INFINITY, f64::min)
    }

    fn matches(&self, x: f64, margin: f64) -> bool {
        self.xs.iter().any(|level_x| (x - level_x).abs() <= margin)
    }

    fn record(&mut self, x: f64, margin: f64) {
        if self.xs.len() < MAX_POSITIONS && !self.matches(x, margin) {
            self.xs.push(x);
        }
    }
}

#[cfg(test)]
#[path = "list.test.rs"]
mod tests;
