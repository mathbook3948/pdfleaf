use std::collections::HashMap;
use std::sync::Arc;

use crate::hash::Seeded;
use crate::layout::Inline;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::columns;
use crate::layout::fixed::evenly;
use crate::layout::kinsoku;
use crate::layout::median;
use crate::list::Kind;
use crate::list::Lane;
use crate::list::Marker;
use crate::text::CellId;
use crate::text::FontStyle;
use crate::text::TableCell;
use crate::text::Tag;
use crate::text::TextChar;
use crate::work;

const SAME_BASELINE: f64 = 0.4;
pub(super) const WORD_GAP: f64 = 0.15;
const LINE_BREAK_GAP: f64 = 1.5;
pub(crate) const MARKER_GAP: f64 = 4.0;
const MAX_MARKER_CHARS: usize = 8;
const COLUMN_TOLERANCE: f64 = 0.5;
const BACKSTEP: f64 = 0.5;
const SPACE: f64 = 0.25;
const SCRIPT_SIZE: f64 = 0.8;
const SCRIPT_RISE: f64 = 0.06;
const MAX_SCRIPT_SHIFT: f64 = 0.6;
const MAX_PAGE_NUMBER_CHARS: usize = 4;
const LEADER_DOTS: usize = 4;
const SET_APART: f64 = 2.0;
pub(in crate::layout) const WORD_SPACE: f64 = 0.5;
const MAX_COLUMNS: usize = 512;

/// The text of a line set in a monospace font at one advance, laid on the grid of its columns.
///
/// `x0` is where the first glyph that shows ink starts, `pitch` is the advance of every glyph,
/// and `text` holds the line from that glyph to the last that shows ink with one space for each
/// column that no glyph fills. `cells` is how many columns the text spans. `listed` is set when
/// the aligned-column pass found the line in a column of code, such as a column of comments, so
/// the listing pass takes its block for code without judging it again. `wraps` is set when the
/// fixed-width table pass found the line to carry on a cell of the row above, so the aligned-column
/// pass joins it to that row whatever the width of the rows before it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mono {
    pub(crate) x0: f64,
    pub(crate) pitch: f64,
    pub(crate) cells: usize,
    pub(crate) text: String,
    pub(crate) listed: bool,
    pub(crate) wraps: bool,
}

/// A run of glyphs on one baseline, read left to right.
///
/// `runs` cover `text` from end to end and say which stretches are bold, italic, raised,
/// lowered, or a link. `baseline` and `size` are those of the body glyphs, so raised and lowered
/// glyphs of a smaller size do not move them. `annotation` is set on a line of glyphs drawn from
/// annotation appearances, which a heading is never made of. `tag` is what the logical structure
/// of a tagged document makes of the glyphs of the line, or `LineTag::None` when it makes of
/// them no one thing. `mono` is set when every glyph that
/// shows ink is in a monospace font and all have the same advance.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct Line {
    pub(crate) text: String,
    pub(crate) runs: Vec<Run>,
    pub(crate) rect: Rect,
    pub(crate) baseline: f64,
    pub(crate) size: f64,
    pub(crate) font: Arc<FontStyle>,
    pub(crate) first_word: f64,
    pub(crate) bullet: usize,
    pub(crate) words: Vec<(f64, f64)>,
    /// Whether the line was broken inside a word of a script that sets spaces, such as Korean,
    /// so the line after it carries on that word with no space between them.
    pub(crate) splits_word: bool,
    pub(crate) annotation: bool,
    pub(crate) tag: LineTag,
    pub(crate) mono: Option<Box<Mono>>,
}

/// What the logical structure of a tagged document makes of the glyphs of a line.
///
/// `Cell` is a cell of the `table` the glyphs are all in, named by `id`, and `Cells` is the table
/// they are in when they are in two or more cells of it. `Bookmarked` is a heading that an entry
/// of the document outline points at. The other variants are those of `Tag`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LineTag {
    #[default]
    None,
    Heading(u8),
    Bookmarked(u8),
    Paragraph,
    Cell {
        table: u32,
        id: CellId,
    },
    Cells(u32),
}

impl LineTag {
    /// The tag of one glyph as a line of that glyph alone has it, with its cell looked up in
    /// `cells`.
    pub(crate) fn of(tag: Tag, cells: &[TableCell]) -> LineTag {
        match tag {
            Tag::None => LineTag::None,
            Tag::Heading(level) => LineTag::Heading(level),
            Tag::Paragraph => LineTag::Paragraph,
            Tag::Cell(id) => cells
                .get(id.0 as usize)
                .map_or(LineTag::None, |cell| LineTag::Cell {
                    table: cell.table,
                    id,
                }),
        }
    }

    /// What two parts of one line with these tags make of the line: the tag when they agree,
    /// `Cells` when they are two cells of one table, else `None`.
    pub(crate) fn join(self, other: LineTag) -> LineTag {
        match (self, other) {
            _ if self == other => self,
            (LineTag::Cell { table: a, .. }, LineTag::Cell { table: b, .. }) if a == b => {
                LineTag::Cells(a)
            }
            (LineTag::Cell { table, .. }, LineTag::Cells(held))
            | (LineTag::Cells(held), LineTag::Cell { table, .. })
                if table == held =>
            {
                LineTag::Cells(table)
            }
            _ => LineTag::None,
        }
    }

    /// The table the tag puts the glyphs in, if it is a cell or a mix of cells of one.
    pub(crate) fn table(self) -> Option<u32> {
        match self {
            LineTag::Cell { table, .. } | LineTag::Cells(table) => Some(table),
            _ => None,
        }
    }
}

impl Line {
    /// Whether the line is set in a monospace font on one grid, and is no bullet and no
    /// annotation, so it can be a line of a listing.
    pub(crate) fn typed(&self) -> bool {
        self.mono.is_some() && self.bullet == 0 && !self.annotation
    }

    /// About how many bytes the line holds.
    pub(crate) fn weight(&self) -> usize {
        std::mem::size_of::<Line>()
            + self.text.capacity()
            + self.runs.capacity() * std::mem::size_of::<Run>()
            + self.words.capacity() * std::mem::size_of::<(f64, f64)>()
            + self
                .mono
                .as_ref()
                .map_or(0, |mono| std::mem::size_of::<Mono>() + mono.text.capacity())
    }

    /// Lets go of the position of each word, which only lays the line out and is of no use to a
    /// line that has been laid out, and of the room the line was built in.
    pub(crate) fn slim(&mut self) {
        self.words = Vec::new();
        self.text.shrink_to_fit();
        self.runs.shrink_to_fit();
        if let Some(mono) = self.mono.as_mut() {
            mono.text.shrink_to_fit();
        }
    }

    /// The line without the bullet the layout put in front of it, or the line itself when it
    /// has none.
    pub(crate) fn without_bullet(mut self) -> Line {
        let lead = std::mem::take(&mut self.bullet);
        if lead == 0 {
            return self;
        }
        let mut rest = Inline::default();
        for run in &self.runs {
            let start = run.range.start.max(lead);
            if start < run.range.end {
                rest.push(&self.text[start..run.range.end], &run.style);
            }
        }
        let apart = self.text[..lead].trim_end().len() < lead;
        match apart && !self.words.is_empty() {
            true => {
                self.words.remove(0);
            }
            false => self.words.clear(),
        }
        self.text = rest.text;
        self.runs = rest.runs;
        self.mono = None;
        self
    }

    /// Where the text of a list item starts, which is the left edge of the first word after the
    /// marker, when the line opens with a marker set apart from its text and the position of each
    /// word is known.
    pub(crate) fn item_text_start(&self) -> Option<f64> {
        let marker = crate::list::Marker::parse(&self.text)?;
        let head = &self.text[..marker.len()];
        if !head.ends_with(char::is_whitespace) {
            return None;
        }
        self.words
            .get(head.split_whitespace().count())
            .map(|&(x0, _)| x0)
    }

    /// How far right this line would reach with a space and the first word of `next` set after it.
    pub(crate) fn reach_with_first_word_of(&self, next: &Line) -> f64 {
        self.reach_past_space() + next.first_word
    }

    /// How far right this line would reach with a space set after it.
    pub(crate) fn reach_past_space(&self) -> f64 {
        self.rect.x1 + SPACE * self.size
    }

    /// The words of the line with the x range of each, when they are known for every word.
    pub(crate) fn word_spans(&self) -> Option<Vec<(usize, f64, f64)>> {
        let mut spans = Vec::with_capacity(self.words.len());
        let mut at = 0;
        let mut words = self.words.iter();
        for word in self.text.split_whitespace() {
            let (x0, x1) = *words.next()?;
            at += self.text[at..].find(word)?;
            spans.push((at, x0, x1));
            at += word.len();
        }
        words.next().is_none().then_some(spans)
    }

    /// The line cut in pieces before each of the words `cuts` names, which rise from the second
    /// word on, given the `spans` that `word_spans` returned for it.
    pub(crate) fn split_at_words(&self, spans: &[(usize, f64, f64)], cuts: &[usize]) -> Vec<Line> {
        let inline = Inline {
            text: self.text.clone(),
            runs: self.runs.clone(),
        };
        let ends = cuts.iter().copied().chain([spans.len()]);
        let mut pieces = Vec::with_capacity(cuts.len() + 1);
        let mut first = 0;
        for end in ends {
            let from = if first == 0 { 0 } else { spans[first].0 };
            let to = spans.get(end).map_or(self.text.len(), |span| span.0);
            let text = inline.slice(from..to).collapsed();
            let mut rect = self.rect;
            if first > 0 {
                rect.x0 = spans[first].1;
            }
            if end < spans.len() {
                rect.x1 = spans[end - 1].2;
            }
            pieces.push(Line {
                text: text.text,
                runs: text.runs,
                rect,
                baseline: self.baseline,
                size: self.size,
                font: Arc::clone(&self.font),
                first_word: match first {
                    0 => self.first_word,
                    _ => spans[first].2 - spans[first].1,
                },
                bullet: if first == 0 { self.bullet } else { 0 },
                splits_word: false,
                words: self.words[first..end].to_vec(),
                annotation: self.annotation,
                tag: self.tag,
                mono: None,
            });
            first = end;
        }
        pieces
    }

    /// The line with `next`, which sits on the same baseline to its right, set after it.
    pub(crate) fn joined_with(&self, next: &Line) -> Line {
        let mut line = self.clone();
        line.join(next);
        line
    }

    /// Sets `next`, which sits on the same baseline to its right, after the line, in place, so a
    /// line that takes many pieces one after another copies each piece once.
    pub(crate) fn join(&mut self, next: &Line) {
        let mut text = Inline {
            text: std::mem::take(&mut self.text),
            runs: std::mem::take(&mut self.runs),
        };
        text.push_space();
        text.append(&next.text, &next.runs);
        self.text = text.text;
        self.runs = text.runs;
        self.rect = self.rect.union(next.rect);
        self.words.extend_from_slice(&next.words);
        self.annotation = self.annotation && next.annotation;
        self.tag = self.tag.join(next.tag);
        self.mono = None;
        self.splits_word = next.splits_word;
    }

    /// Whether the line closes with a page number, as an entry of a table of contents does: a
    /// short number set apart from the text before it, by leader dots or by a gap at least twice
    /// the widest of the other gaps between words of the line, and of a word space, which a
    /// justified line stretches.
    pub(crate) fn ends_in_page_number(&self) -> bool {
        self.ends_in_cell(true)
    }

    /// Whether the line closes with a cell set apart from the text before it as a page number
    /// is, which may be any short token, such as the arrow that points at the box of a form.
    pub(crate) fn ends_in_set_apart_cell(&self) -> bool {
        self.ends_in_cell(false)
    }

    fn ends_in_cell(&self, numeral_only: bool) -> bool {
        let text = self.text.trim_end();
        let Some(number) = text.rsplit(char::is_whitespace).next() else {
            return false;
        };
        let numeral = !number.is_empty()
            && number.chars().count() <= MAX_PAGE_NUMBER_CHARS
            && (!numeral_only
                || number.chars().all(|char| char.is_ascii_digit())
                || crate::list::roman_value(number).is_some());
        if !numeral {
            return false;
        }
        let before = text[..text.len() - number.len()].trim_end();
        let mut dots = 0;
        for char in before.chars().rev().filter(|char| !char.is_whitespace()) {
            match char {
                '.' => dots += 1,
                '\u{2026}' => dots += LEADER_DOTS,
                _ => break,
            }
        }
        if dots >= LEADER_DOTS {
            return true;
        }
        self.last_gap_set_apart()
    }

    /// Whether the line closes with a part of any length set apart from the words before it by a
    /// gap at least twice the widest of the other gaps, as the course code at the far end of a
    /// running header is.
    pub(crate) fn ends_in_set_apart_part(&self) -> bool {
        self.last_gap_set_apart()
    }

    fn last_gap_set_apart(&self) -> bool {
        if self.words.len() != self.text.split_whitespace().count() {
            return false;
        }
        let gaps: Vec<f64> = self
            .words
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].1)
            .collect();
        let Some((last, others)) = gaps.split_last() else {
            return false;
        };
        let widest = others
            .iter()
            .copied()
            .fold(WORD_SPACE * self.size, f64::max);
        *last >= SET_APART * widest
    }

    /// Whether the first word of `next` would not have fit after this line within `edge`, so
    /// that `next` starts a line only because the text wrapped.
    pub(crate) fn is_full_before(&self, next: &Line, edge: f64) -> bool {
        self.reach_with_first_word_of(next) > edge
    }

    /// Whether the first word of `next` would not have fit after this line within `edge`, where
    /// unspaced script breaks after any character, so that a line that starts with one has a
    /// first word one character wide, wider by the characters that the line breaking rules for
    /// East Asian text would pull down with it.
    pub(crate) fn is_full_before_any_character(&self, next: &Line, edge: f64) -> bool {
        let word = if next
            .text
            .starts_with(|char: char| char.is_ascii_alphanumeric())
        {
            next.first_word
        } else {
            (1 + kinsoku::pulled(&next.text)) as f64 * next.size
        };
        self.rect.x1 + SPACE * self.size + word > edge
    }
}

#[derive(Debug)]
struct Builder<'a> {
    chars: &'a [TextChar],
    cells: &'a [TableCell],
    spaces: &'a Spaces,
}

#[derive(Debug)]
struct Spaces(HashMap<Arc<FontStyle>, f64, Seeded>);

impl Default for Spaces {
    fn default() -> Self {
        Spaces(HashMap::with_hasher(Seeded::new()))
    }
}

pub(super) fn continues(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    let shift = (next.origin_y - last.origin_y).abs();
    let same_baseline = shift <= SAME_BASELINE * size
        || is_script_shift(last, next, shift)
        || attached(last, next)
        || columns::abreast(last, next);
    same_baseline && spaced_on(last, next)
}

fn resumes(anchor: &TextChar, last: &TextChar, next: &TextChar) -> bool {
    let size = anchor.size.max(next.size).max(1.0);
    (next.origin_y - anchor.origin_y).abs() <= SAME_BASELINE * size && spaced_on(last, next)
}

fn spaced_on(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    let gap = next.x0 - last.x1;
    !next.apart
        && last.annotation == next.annotation
        && gap >= -BACKSTEP * size
        && gap <= LINE_BREAK_GAP * size
}

pub(super) fn glued(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    let solid = |char: &TextChar| {
        !char.vertical
            && char.text.chars().any(|piece| !piece.is_whitespace())
            && !char.text.starts_with(' ')
            && !char.text.ends_with(' ')
    };
    solid(last) && solid(next) && continues(last, next) && next.x0 - last.x1 <= WORD_GAP * size
}

fn follows_marker(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    let gap = next.x0 - last.x1;
    (next.origin_y - last.origin_y).abs() <= SAME_BASELINE * size
        && gap >= -BACKSTEP * size
        && gap <= MARKER_GAP * size
}

fn on_baseline(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    (next.origin_y - last.origin_y).abs() <= SAME_BASELINE * size
}

fn is_far_text(last: &TextChar, next: &TextChar) -> bool {
    let size = last.size.max(next.size).max(1.0);
    on_baseline(last, next) && next.x0 - last.x1 > MARKER_GAP * size
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sort {
    Bullet(char),
    Ordered,
}

fn sort_of(text: &str) -> Option<Sort> {
    let text = text.trim();
    if !crate::list::is_marker_alone(text) {
        return None;
    }
    match crate::list::Marker::parse(&format!("{text} "))?.kind() {
        Kind::Bullet => text.chars().next().map(Sort::Bullet),
        Kind::Ordered(_) => Some(Sort::Ordered),
    }
}

#[derive(Debug, Default)]
struct Head {
    text: String,
    glyphs: usize,
    x0: f64,
    y: f64,
    size: f64,
}

impl Head {
    fn clear(&mut self) {
        self.text.clear();
        self.glyphs = 0;
    }

    fn push(&mut self, char: &TextChar) {
        if self.glyphs == 0 {
            self.x0 = char.x0;
            self.y = char.origin_y;
            self.size = char.size;
        }
        self.x0 = self.x0.min(char.x0);
        if self.glyphs <= MAX_MARKER_CHARS {
            self.text.push_str(&char.text);
        }
        self.glyphs += 1;
    }

    fn sort(&self) -> Option<Sort> {
        if self.glyphs > MAX_MARKER_CHARS {
            return None;
        }
        sort_of(&self.text)
    }

    fn counted(&self) -> Vec<(Lane, u32)> {
        if self.glyphs > MAX_MARKER_CHARS || self.sort() != Some(Sort::Ordered) {
            return Vec::new();
        }
        match Marker::parse(&format!("{} ", self.text.trim())) {
            Some(marker) if !marker.is_bare() => marker.lanes().collect(),
            _ => Vec::new(),
        }
    }

    fn stands_alone(&self, before: Option<&TextChar>) -> bool {
        before.is_none_or(|before| {
            (before.origin_y - self.y).abs() > SAME_BASELINE * self.size.max(before.size).max(1.0)
        })
    }

    fn mark(&self, led: bool) -> Option<(Sort, f64, f64)> {
        let punctuated = self.text.chars().any(|char| !char.is_alphanumeric());
        self.sort()
            .filter(|_| !led || punctuated)
            .map(|sort| (sort, self.x0, self.size))
    }
}

/// The markers that stand alone on a line of a page, such as a bullet or `(2)`, or open one,
/// with where each starts. A marker is joined to the text set after it up to four ems away. It
/// is joined to text set farther off in one of two cases. Another marker of its kind may start
/// in the same column, standing alone or opening a line with its text a word space after it when
/// it holds a mark that is not a letter or digit. Or it may be a numbered marker alone on its
/// baseline, such as `(2)`, whose column holds the marker for the number one above or one below
/// it, that has text far from it too, starting in the column where the text of this one starts,
/// so that markers and texts are two columns that count up row by row. Both rows must end with
/// that text, with no third part set far from it on the line, or the line is a table row. A
/// lone one is left as the line it is.
///
/// A column is a run of starts chained by gaps of at most half an em of the larger of the two
/// neighbours, so a lookup names the column of a start by binary search and then finds the
/// marker one above or below by binary search, in time logarithmic in the markers held.
#[derive(Debug, Default)]
pub(crate) struct Siblings {
    marks: Vec<(Sort, f64, f64)>,
    counted: Vec<(Lane, u32, u32, u32)>,
    marker_columns: Columns,
    text_columns: Columns,
    spaces: Spaces,
}

#[derive(Debug)]
struct Counted {
    lane: Lane,
    value: u32,
    x0: f64,
    text_x: f64,
    reach: f64,
    tabled: bool,
}

#[derive(Debug, Default)]
struct Columns {
    starts: Vec<(f64, u32)>,
}

fn search_cost(len: usize) -> usize {
    (usize::BITS - len.leading_zeros()) as usize + 1
}

impl Columns {
    fn chain(mut starts: Vec<(f64, f64)>) -> Columns {
        work::add(starts.len() * search_cost(starts.len()));
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut column = 0;
        let mut previous: Option<(f64, f64)> = None;
        let starts = starts
            .into_iter()
            .map(|(x, reach)| {
                if previous.is_some_and(|(before, near)| x - before > near.max(reach)) {
                    column += 1;
                }
                previous = Some((x, reach));
                (x, column)
            })
            .collect();
        Columns { starts }
    }

    fn column_of(&self, x: f64, reach: f64) -> Option<u32> {
        work::add(search_cost(self.starts.len()));
        let above = self.starts.partition_point(|start| start.0 < x);
        let below = above.checked_sub(1).map(|index| self.starts[index]);
        let above = self.starts.get(above).copied();
        [below, above]
            .into_iter()
            .flatten()
            .map(|(start, column)| ((start - x).abs(), column))
            .filter(|(gap, _)| *gap <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, column)| column)
    }
}

impl Siblings {
    /// The markers that stand alone on a line of `chars` or open one, taken in the order of the
    /// content stream.
    pub(crate) fn of(chars: &[TextChar]) -> Siblings {
        work::add(chars.len());
        let mut marks = Vec::new();
        let mut counted: Vec<Counted> = Vec::new();
        let mut pending = 0..0;
        let mut head = Head::default();
        let mut led = false;
        let mut last: Option<&TextChar> = None;
        let mut before: Option<&TextChar> = None;
        for char in chars {
            match last {
                Some(last) if !continues(last, char) => {
                    marks.extend(head.mark(led));
                    if is_far_text(last, char) {
                        for record in &mut counted[pending.clone()] {
                            record.tabled = true;
                        }
                    }
                    if is_far_text(last, char) || !on_baseline(last, char) {
                        pending = counted.len()..counted.len();
                    }
                    if !led && is_far_text(last, char) && head.stands_alone(before) {
                        counted.extend(head.counted().into_iter().map(|(lane, value)| Counted {
                            lane,
                            value,
                            x0: head.x0,
                            text_x: char.x0,
                            reach: COLUMN_TOLERANCE * head.size.max(1.0),
                            tabled: false,
                        }));
                        pending.end = counted.len();
                    }
                    head.clear();
                    led = false;
                    before = Some(last);
                }
                Some(last) if !glued(last, char) && head.glyphs > 0 => led = true,
                _ => {}
            }
            if !led {
                head.push(char);
            }
            last = Some(char);
        }
        marks.extend(head.mark(led));
        marks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        counted.retain(|record| !record.tabled);
        let marker_columns = Columns::chain(
            counted
                .iter()
                .map(|record| (record.x0, record.reach))
                .collect(),
        );
        let text_columns = Columns::chain(
            counted
                .iter()
                .map(|record| (record.text_x, record.reach))
                .collect(),
        );
        work::add(counted.len() * search_cost(counted.len()) * 2);
        let mut counted: Vec<_> = counted
            .iter()
            .filter_map(|record| {
                Some((
                    record.lane,
                    record.value,
                    marker_columns.column_of(record.x0, record.reach)?,
                    text_columns.column_of(record.text_x, record.reach)?,
                ))
            })
            .collect();
        counted.sort_unstable();
        counted.dedup();
        Siblings {
            marks,
            counted,
            marker_columns,
            text_columns,
            spaces: narrowest_spaces(chars),
        }
    }

    fn joins(&self, head: &Head) -> bool {
        let Some(sort) = head.sort() else {
            return false;
        };
        let reach = COLUMN_TOLERANCE * head.size.max(1.0);
        let start = self
            .marks
            .partition_point(|mark| mark.0 < sort || (mark.0 == sort && mark.1 < head.x0 - reach));
        self.marks[start..]
            .iter()
            .take_while(|mark| mark.0 == sort && mark.1 <= head.x0 + reach)
            .nth(1)
            .is_some()
    }

    fn holds(&self, key: (Lane, u32, u32, u32)) -> bool {
        work::add(search_cost(self.counted.len()));
        self.counted.binary_search(&key).is_ok()
    }

    fn joins_far(&self, head: &Head, before: Option<&TextChar>, next: &TextChar) -> bool {
        if self.counted.is_empty() || !head.stands_alone(before) {
            return false;
        }
        let reach = COLUMN_TOLERANCE * head.size.max(1.0);
        let (Some(marker), Some(text)) = (
            self.marker_columns.column_of(head.x0, reach),
            self.text_columns.column_of(next.x0, reach),
        ) else {
            return false;
        };
        head.counted().into_iter().any(|(lane, value)| {
            self.holds((lane, value, marker, text))
                && [value.checked_sub(1), value.checked_add(1)]
                    .into_iter()
                    .flatten()
                    .any(|near| self.holds((lane, near, marker, text)))
        })
    }
}

fn has_text(char: &TextChar) -> bool {
    char.text.chars().any(|char| !char.is_whitespace())
}

/// Counts the lines `build` would make of the glyphs pushed to it, without building them.
#[derive(Debug)]
pub(crate) struct LineCount<'a> {
    siblings: &'a Siblings,
    last: Option<&'a TextChar>,
    before: Option<&'a TextChar>,
    finished: usize,
    has_text: bool,
    head: Head,
}

impl<'a> LineCount<'a> {
    /// A count that joins the markers `siblings` names, as `build_with` does.
    pub(crate) fn new(siblings: &'a Siblings) -> LineCount<'a> {
        LineCount {
            siblings,
            last: None,
            before: None,
            finished: 0,
            has_text: false,
            head: Head::default(),
        }
    }

    /// Follows `build_with` for the next glyph of the content stream.
    pub(crate) fn push(&mut self, next: &'a TextChar) {
        let breaks = self.last.is_some_and(|last| {
            !continues(last, next)
                && !(follows_marker(last, next) && self.siblings.joins(&self.head))
                && !(is_far_text(last, next)
                    && self.siblings.joins_far(&self.head, self.before, next))
        });
        if breaks {
            self.before = self.last;
            self.finished += usize::from(self.has_text);
            self.has_text = false;
            self.head.clear();
        }
        self.head.push(next);
        self.last = Some(next);
        self.has_text |= has_text(next);
    }

    /// The lines of the glyphs pushed so far, counting the one still open.
    pub(crate) fn lines(&self) -> usize {
        self.finished + usize::from(self.has_text)
    }
}

impl Builder<'_> {
    fn body(&self) -> Body {
        let dominant = dominant_size(self.chars);
        let floor = SCRIPT_SIZE * dominant;
        let any_large = self.chars.iter().any(|char| char.size > floor);
        let in_body = |char: &&TextChar| !any_large || char.size > floor;
        Body {
            baseline: median(self.chars.iter().filter(in_body).map(|char| char.origin_y)),
            size: median(self.chars.iter().filter(in_body).map(|char| char.size)),
            floor,
        }
    }

    fn finish(self) -> Option<Line> {
        work::add(self.chars.len());
        let first = self.chars.first()?;
        let body = self.body();
        let scripts = scripts_of(self.chars, &body);
        let mut rect = rect_of(first);
        let mut text = Inline {
            text: String::with_capacity(self.chars.iter().map(|char| char.text.len()).sum()),
            runs: Vec::new(),
        };
        let tracking = tracking(self.chars);
        let mut previous: Option<&TextChar> = None;
        let mut word_end: Option<f64> = None;
        let mut words: Vec<(f64, f64)> = Vec::new();
        let mut open: Option<(f64, f64)> = None;
        for (char, &script) in self.chars.iter().zip(&scripts) {
            if let Some(previous) = previous {
                let gap = char.x0 - previous.x1 - tracking.of(previous, char);
                let threshold = WORD_GAP * previous.size.max(char.size);
                let spaced = text.text.ends_with(' ') || char.text.starts_with(' ');
                let seam = changes_script(previous, char)
                    && [previous, char]
                        .iter()
                        .filter_map(|glyph| self.spaces.0.get(&glyph.font))
                        .copied()
                        .reduce(f64::min)
                        .is_some_and(|space| gap < space * char.size);
                if gap > threshold && !spaced && !seam {
                    text.push_space();
                }
            }
            if word_end.is_none() {
                let started = !text.text.trim().is_empty();
                let breaks = text.text.ends_with(' ') || char.text.starts_with(' ');
                if started && (breaks || char.text.chars().any(is_unspaced)) {
                    word_end = previous.map(|previous| previous.x1);
                } else if !started && char.text.chars().any(is_unspaced) {
                    word_end = Some(char.x1);
                }
            }
            if text.text.ends_with(' ') {
                words.extend(open.take());
            }
            for piece in char.text.chars() {
                if piece.is_whitespace() {
                    words.extend(open.take());
                } else {
                    open = Some(open.map_or((char.x0, char.x1), |(x0, _)| (x0, char.x1)));
                }
            }
            text.push_as(
                &char.text,
                (char.font.bold, char.font.italic, char.fixed, char.struck),
                script,
                char.link.as_ref(),
            );
            rect = rect.union(rect_of(char));
            previous = Some(char);
        }
        words.extend(open.take());
        let trimmed = text.collapsed();
        if trimmed.text.is_empty() {
            return None;
        }
        let font = dominant_font(self.chars);
        let bullet = match first.is_bullet() {
            true => trimmed.text.len() - trimmed.text[first.text.len()..].trim_start().len(),
            false => 0,
        };
        Some(Line {
            text: trimmed.text,
            runs: trimmed.runs,
            rect,
            baseline: body.baseline,
            size: body.size,
            font,
            first_word: word_end.unwrap_or(rect.x1) - rect.x0,
            bullet,
            splits_word: false,
            words,
            annotation: first.annotation,
            tag: tag_of(self.chars, self.cells),
            mono: mono_of(self.chars),
        })
    }
}

fn tag_of(chars: &[TextChar], cells: &[TableCell]) -> LineTag {
    let mut inked = chars.iter().filter(|char| !char.text.trim().is_empty());
    let Some(first) = inked.next() else {
        return LineTag::None;
    };
    inked.fold(LineTag::of(first.tag, cells), |tag, char| {
        tag.join(LineTag::of(char.tag, cells))
    })
}

fn mono_of(chars: &[TextChar]) -> Option<Box<Mono>> {
    let start = chars.iter().position(has_text)?;
    let first = &chars[start];
    let pitch = first.x1 - first.x0;
    if !pitch.is_finite() || pitch <= 0.0 {
        return None;
    }
    let even = |char: &TextChar| {
        char.font.monospace
            && !char.vertical
            && char.link.is_none()
            && evenly(char.x1 - char.x0, pitch, char.size.max(first.size))
    };
    if !chars[start..]
        .iter()
        .filter(|char| has_text(char))
        .all(even)
    {
        return None;
    }
    let mut text = String::new();
    let mut cell = 0;
    let mut kept = (0, 0);
    for char in &chars[start..] {
        let column = ((char.x0 - first.x0) / pitch).round();
        if column.is_finite() && column > cell as f64 {
            let column = (column as usize).min(MAX_COLUMNS);
            text.extend(std::iter::repeat_n(' ', column.saturating_sub(cell)));
            cell = cell.max(column);
        }
        match has_text(char) {
            true => {
                text.extend(char.text.chars().filter(|piece| !piece.is_control()));
                kept = (text.len(), cell + 1);
            }
            false => text.push(' '),
        }
        cell += 1;
    }
    text.truncate(kept.0);
    Some(Box::new(Mono {
        x0: first.x0,
        pitch,
        cells: kept.1,
        text,
        listed: false,
        wraps: false,
    }))
}

struct Body {
    baseline: f64,
    size: f64,
    floor: f64,
}

fn attached(last: &TextChar, next: &TextChar) -> bool {
    let (small, large) = if half_points(last.size) < half_points(next.size) {
        (last, next)
    } else {
        (next, last)
    };
    let gap = next.x0 - last.x1;
    half_points(small.size) < half_points(large.size)
        && (large.y0..=large.y1).contains(&small.origin_y)
        && (small.y1 > large.y1 || small.y0 < large.y0)
        && (-BACKSTEP * small.size..=WORD_GAP * small.size).contains(&gap)
}

fn half_points(size: f64) -> f64 {
    (size * 2.0).round()
}

fn is_script_shift(last: &TextChar, next: &TextChar, shift: f64) -> bool {
    let (small, large) = if last.size < next.size {
        (last.size, next.size)
    } else {
        (next.size, last.size)
    };
    small <= SCRIPT_SIZE * large && shift <= MAX_SCRIPT_SHIFT * large
}

fn dominant_size(chars: &[TextChar]) -> f64 {
    let mut weights: Vec<(f64, usize)> = Vec::new();
    for char in chars.iter().filter(|char| char.size.is_finite()) {
        let size = (char.size * 2.0).round() / 2.0;
        let weight = char.text.chars().count();
        match weights.iter_mut().find(|(seen, _)| *seen == size) {
            Some((_, total)) => *total += weight,
            None => weights.push((size, weight)),
        }
    }
    weights
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)))
        .map_or(0.0, |(size, _)| size)
}

fn scripts_of(chars: &[TextChar], body: &Body) -> Vec<Script> {
    let set: Vec<Script> = chars.iter().map(|char| script_of(char, body)).collect();
    let mut scripts = set.clone();
    let solid = |at: usize| {
        set[at] == Script::Normal && chars[at].text.chars().any(|piece| !piece.is_whitespace())
    };
    let touch = |left: &TextChar, right: &TextChar| {
        let size = left.size.max(right.size);
        (-BACKSTEP * size..=WORD_GAP * size).contains(&(right.x0 - left.x1))
    };
    let mut start = 0;
    while start < chars.len() {
        let shift = shift_of(&chars[start], body).filter(|_| solid(start));
        let Some(shift) = shift else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        while end < chars.len() && solid(end) && shift_of(&chars[end], body) == Some(shift) {
            end += 1;
        }
        let after_body = start
            .checked_sub(1)
            .is_some_and(|before| solid(before) && shift_of(&chars[before], body).is_none())
            && touch(&chars[start - 1], &chars[start]);
        let before_body = end < chars.len()
            && solid(end)
            && shift_of(&chars[end], body).is_none()
            && touch(&chars[end - 1], &chars[end]);
        if after_body || before_body {
            scripts[start..end].fill(shift);
        }
        start = end;
    }
    scripts
}

fn shift_of(char: &TextChar, body: &Body) -> Option<Script> {
    let rise = char.origin_y - body.baseline;
    if half_points(char.size) >= half_points(body.size) || rise.abs() < SCRIPT_RISE * body.size {
        None
    } else if rise > 0.0 {
        Some(Script::Superscript)
    } else {
        Some(Script::Subscript)
    }
}

fn script_of(char: &TextChar, body: &Body) -> Script {
    let rise = char.origin_y - body.baseline;
    if char.size > body.floor || rise.abs() < SCRIPT_RISE * body.size {
        Script::Normal
    } else if rise > 0.0 {
        Script::Superscript
    } else {
        Script::Subscript
    }
}

struct Tracking<'a>(HashMap<(&'a FontStyle, u64), f64, Seeded>);

impl Tracking<'_> {
    fn of(&self, before: &TextChar, after: &TextChar) -> f64 {
        if !same_face(before, after) {
            return 0.0;
        }
        self.0.get(&face(before)).map_or(0.0, |gap| gap.max(0.0))
    }
}

fn face(char: &TextChar) -> (&FontStyle, u64) {
    (&char.font, char.size.to_bits())
}

fn same_face(a: &TextChar, b: &TextChar) -> bool {
    a.font == b.font && a.size == b.size
}

fn tracking(chars: &[TextChar]) -> Tracking<'_> {
    let mut tracking = Tracking(HashMap::with_hasher(Seeded::new()));
    let blank = |char: &TextChar| char.text.chars().all(char::is_whitespace);
    if !chars.iter().any(blank) {
        return tracking;
    }
    work::add(chars.len());
    let mut spaced: HashMap<(&FontStyle, u64), Vec<f64>, Seeded> =
        HashMap::with_hasher(Seeded::new());
    for (index, space) in chars.iter().enumerate() {
        if !blank(space) {
            continue;
        }
        let before = index
            .checked_sub(1)
            .map(|at| &chars[at])
            .filter(|before| same_face(before, space) && !blank(before))
            .map(|before| space.x0 - before.x1);
        let after = chars
            .get(index + 1)
            .filter(|after| same_face(space, after) && !blank(after))
            .map(|after| after.x0 - space.x1);
        let gap = match (before, after) {
            (Some(before), Some(after)) => before.min(after),
            (Some(gap), None) | (None, Some(gap)) => gap,
            (None, None) => continue,
        };
        spaced.entry(face(space)).or_default().push(gap);
    }
    tracking
        .0
        .extend(spaced.into_iter().map(|(face, mut gaps)| {
            let middle = gaps.len() / 2;
            let (_, typical, _) = gaps.select_nth_unstable_by(middle, f64::total_cmp);
            (face, *typical)
        }));
    tracking
}

fn narrowest_spaces(chars: &[TextChar]) -> Spaces {
    let mut spaces = Spaces::default();
    let drawn = chars
        .iter()
        .filter(|char| matches!(&*char.text, " " | "\u{a0}"))
        .filter(|char| char.x1 > char.x0 && char.size > 0.0);
    for char in drawn {
        let width = (char.x1 - char.x0) / char.size;
        spaces
            .0
            .entry(char.font.clone())
            .and_modify(|narrowest: &mut f64| *narrowest = narrowest.min(width))
            .or_insert(width);
    }
    spaces
}

fn is_wide(char: char) -> bool {
    is_unspaced(char)
        || matches!(char, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7af}')
}

fn changes_script(last: &TextChar, next: &TextChar) -> bool {
    let (Some(end), Some(start)) = (last.text.chars().next_back(), next.text.chars().next()) else {
        return false;
    };
    is_word_char(end) && is_word_char(start) && is_wide(end) != is_wide(start)
}

fn is_word_char(char: char) -> bool {
    char.is_alphabetic() || char.is_ascii_digit()
}

fn is_unspaced(char: char) -> bool {
    matches!(
        char,
        '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}'
    )
}

fn rect_of(char: &TextChar) -> Rect {
    Rect {
        x0: char.x0,
        y0: char.y0,
        x1: char.x1,
        y1: char.y1,
    }
}

fn dominant_font(chars: &[TextChar]) -> Arc<FontStyle> {
    let mut counts: Vec<(&Arc<FontStyle>, usize)> = Vec::new();
    let mut slots: HashMap<&FontStyle, usize, Seeded> = HashMap::with_hasher(Seeded::new());
    let mut latest = 0;
    for char in chars {
        work::add(1);
        let weight = char.text.chars().count();
        if counts
            .get(latest)
            .is_some_and(|(font, _)| Arc::ptr_eq(font, &char.font))
        {
            counts[latest].1 += weight;
            continue;
        }
        latest = match slots.get(&*char.font) {
            Some(slot) => *slot,
            None => {
                slots.insert(&char.font, counts.len());
                counts.push((&char.font, 0));
                counts.len() - 1
            }
        };
        counts[latest].1 += weight;
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(font, _)| font.clone())
        .unwrap_or_default()
}

/// Joins glyphs into lines in the order the content stream shows them, starting a new line
/// whenever a glyph leaves the baseline, steps back, or jumps far ahead.
#[cfg(test)]
pub(crate) fn build(chars: &[TextChar]) -> Vec<Line> {
    let siblings = Siblings::of(chars);
    build_with(chars, &siblings, &[])
}

/// Joins glyphs into lines as `build` does, with the markers that stand alone on the page
/// taken from `siblings` instead of from `chars`, and the cells the glyphs name looked up in
/// `cells`.
pub(crate) fn build_with(
    chars: &[TextChar],
    siblings: &Siblings,
    cells: &[TableCell],
) -> Vec<Line> {
    work::add(chars.len());
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut head = Head::default();
    let mut anchor: Option<usize> = None;
    for at in 1..=chars.len() {
        if at < chars.len() {
            head.push(&chars[at - 1]);
        }
        let breaks = at == chars.len()
            || (!continues(&chars[at - 1], &chars[at])
                && !anchor
                    .is_some_and(|anchor| resumes(&chars[anchor], &chars[at - 1], &chars[at]))
                && !spans_space(&chars[start..], at - start)
                && !(follows_marker(&chars[at - 1], &chars[at]) && siblings.joins(&head))
                && !(is_far_text(&chars[at - 1], &chars[at])
                    && siblings.joins_far(
                        &head,
                        start.checked_sub(1).map(|at| &chars[at]),
                        &chars[at],
                    )));
        if breaks {
            lines.extend(
                Builder {
                    chars: &chars[start..at],
                    cells,
                    spaces: &siblings.spaces,
                }
                .finish(),
            );
            start = at;
            head.clear();
            anchor = None;
        } else {
            anchor = anchored(chars, at, anchor);
        }
    }
    lines
}

fn anchored(chars: &[TextChar], at: usize, anchor: Option<usize>) -> Option<usize> {
    let (last, next) = (&chars[at - 1], &chars[at]);
    if half_points(next.size) < half_points(last.size) && attached(last, next) {
        Some(at - 1)
    } else {
        anchor.filter(|&anchor| half_points(next.size) < half_points(chars[anchor].size))
    }
}

fn spans_space(chars: &[TextChar], at: usize) -> bool {
    let blank = |char: &TextChar| char.text.chars().all(char::is_whitespace);
    let across = |before: usize, after: usize| {
        chars
            .get(after)
            .is_some_and(|next| continues(&chars[before], next))
    };
    (blank(&chars[at]) && across(at - 1, at + 1))
        || (at >= 2 && blank(&chars[at - 1]) && across(at - 2, at))
}

/// Joins lines into one text with a space between them, a word hyphenated across two lines
/// joined without the hyphen, a range that ends a line in a dash joined to its upper bound without
/// a space, two lines of a script written without spaces joined without
/// one, a Korean word broken across two lines joined without one, and keeps the style of every
/// stretch. A space between two lines takes the style of
/// the line before it.
pub(crate) fn join_inline<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Inline {
    let mut joined = Inline::default();
    let mut split = false;
    for line in lines {
        work::add(line.runs.len() + 1);
        let carries = split
            && line
                .text
                .chars()
                .next()
                .is_some_and(super::wrapped::is_hangul);
        match carries {
            true => joined.append(&line.text, &line.runs),
            false => join_onto(&mut joined, &line.text, &line.runs),
        }
        split = line.splits_word;
    }
    joined
}

/// Adds the text of the next line, in the styles `runs` give it, to the end of `joined`: after a
/// space, or straight on where a word was hyphenated across the break, a range was left open,
/// or both sides are a script that sets no spaces.
pub(crate) fn join_onto(joined: &mut Inline, text: &str, runs: &[Run]) {
    let code = joined.runs.last().is_some_and(|run| run.style.code);
    match joint_of(&joined.text, text, code) {
        Joint::Hyphen => {
            joined.pop();
        }
        Joint::Space => joined.push_space(),
        Joint::Tight => {}
    }
    joined.append(text, runs);
}

/// How the text of a line joins the text above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joint {
    /// The word was hyphenated across the break, and the hyphen goes.
    Hyphen,
    /// Straight on, as a range left open or two scripts that set no spaces are.
    Tight,
    /// After a space.
    Space,
}

/// How `below` joins `above`, whose last run is code when `code` is set.
pub(crate) fn joint_of(above: &str, below: &str, code: bool) -> Joint {
    let hyphenated = above.ends_with('-')
        && above
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|char| char.is_alphabetic())
        && below.chars().next().is_some_and(|char| char.is_lowercase())
        && !code;
    let unspaced = above.chars().next_back().is_some_and(is_unspaced)
        && below.chars().next().is_some_and(is_unspaced);
    if hyphenated {
        Joint::Hyphen
    } else if above.is_empty() || unspaced || is_range_open(above, below) {
        Joint::Tight
    } else {
        Joint::Space
    }
}

fn is_range_open(above: &str, below: &str) -> bool {
    let Some(head) = above.strip_suffix(['-', '\u{2013}']) else {
        return false;
    };
    let digits = |text: &str| text.chars().take_while(char::is_ascii_digit).count();
    let lower = head.chars().rev().take_while(char::is_ascii_digit).count();
    let upper = digits(below);
    if lower == 0 || upper == 0 {
        return false;
    }
    let opens_item = crate::list::Marker::parse(below).is_some();
    let descends = || {
        let low: u64 = head[head.len() - lower..].parse().unwrap_or(0);
        let high: u64 = below[..upper].parse().unwrap_or(u64::MAX);
        high < low
    };
    !(opens_item && descends())
}

#[cfg(test)]
#[path = "lines.test.rs"]
mod tests;
