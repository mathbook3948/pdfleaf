use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Table;
use crate::layout::median;
use crate::layout::tables::Cell;
use crate::layout::tables::Segment;
use crate::layout::tables::joined;
use crate::text::Orientation;
use crate::text::Ruling;
use crate::work;

const MAX_RULES: usize = 256;
const MAX_FRAMES: usize = 32;
const SAME_EXTENT: f64 = 3.0;
pub(super) const EDGE_SLACK: f64 = 2.0;
const OVERLAP_SHARE: f64 = 0.5;
const GUTTER: f64 = 0.7;
const NEW_ROW_PITCH: f64 = 1.4;
const MIN_ROWS: usize = 2;
const MIN_COLUMNS: usize = 2;
const WORDY_CELL: usize = 5;
const MIN_WORDY_ROWS: usize = 3;
const MAX_CELL_LINES: usize = 8;
const MIN_SECTIONED: usize = 3;
const RULE_SLACK: f64 = 0.2;
const SIZE_SPREAD: f64 = 1.25;
const COLUMN_SHARE: (usize, usize) = (1, 2);
const ROW_AIR: f64 = 1.5;
const OPEN_EDGE: f64 = 3.0;
const FILL_SHARE: (usize, usize) = (1, 2);

/// Which frames a pass reads: those whose rules set three or more bands of text apart, which are
/// their rows, or those with fewer, whose rows the text must show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Framing {
    Sectioned,
    Bare,
}

pub(super) struct Frame {
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) rules: Vec<f64>,
}

fn same_extent(frame: &Frame, rule: &Segment) -> bool {
    (frame.from - rule.from).abs() <= SAME_EXTENT && (frame.to - rule.to).abs() <= SAME_EXTENT
}

pub(super) fn frames(horizontals: &[Segment]) -> Vec<Frame> {
    if horizontals.len() > MAX_RULES {
        return Vec::new();
    }
    let mut sorted: Vec<&Segment> = horizontals.iter().collect();
    sorted.sort_by(|a, b| b.at.total_cmp(&a.at));
    let mut open: Vec<Frame> = Vec::new();
    let mut done: Vec<Frame> = Vec::new();
    for rule in sorted {
        work::add(open.len() + 1);
        let matched = open.iter().position(|frame| same_extent(frame, rule));
        let mut at = 0;
        let mut slot = matched;
        while at < open.len() {
            let frame = &open[at];
            let overlap = rule.to.min(frame.to) - rule.from.max(frame.from);
            if Some(at) != slot && overlap >= OVERLAP_SHARE * (frame.to - frame.from) {
                done.push(open.remove(at));
                slot = slot.map(|slot| if slot > at { slot - 1 } else { slot });
            } else {
                at += 1;
            }
        }
        match slot {
            Some(slot) => open[slot].rules.push(rule.at),
            None => open.push(Frame {
                from: rule.from,
                to: rule.to,
                rules: vec![rule.at],
            }),
        }
    }
    done.extend(open);
    done.retain(|frame| frame.rules.len() >= 2);
    done.sort_by(|a, b| b.rules[0].total_cmp(&a.rules[0]));
    done.truncate(MAX_FRAMES);
    done
}

struct Piece {
    col: usize,
    line: Line,
}

fn spans_of(line: &Line) -> Vec<(usize, f64, f64)> {
    line.word_spans()
        .unwrap_or_else(|| vec![(0, line.rect.x0, line.rect.x1)])
}

fn columns_of(members: &[&Line], size: f64) -> Vec<(f64, f64)> {
    let mut words: Vec<(f64, f64)> = members
        .iter()
        .flat_map(|line| spans_of(line).into_iter().map(|(_, x0, x1)| (x0, x1)))
        .collect();
    work::add(words.len());
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut bands: Vec<(f64, f64)> = Vec::new();
    for (x0, x1) in words {
        match bands.last_mut() {
            Some(last) if x0 - last.1 < GUTTER * size => last.1 = last.1.max(x1),
            _ => bands.push((x0, x1)),
        }
    }
    bands
}

fn column_of(bands: &[(f64, f64)], x0: f64, x1: f64) -> usize {
    let center = (x0 + x1) / 2.0;
    bands
        .partition_point(|band| band.1 < center)
        .min(bands.len() - 1)
}

fn pieces_of(line: &Line, bands: &[(f64, f64)]) -> Vec<Piece> {
    let spans = spans_of(line);
    work::add(spans.len());
    let cols: Vec<usize> = spans
        .iter()
        .map(|(_, x0, x1)| column_of(bands, *x0, *x1))
        .collect();
    let cuts: Vec<usize> = (1..cols.len())
        .filter(|at| cols[*at] != cols[*at - 1])
        .collect();
    if cuts.is_empty() || line.word_spans().is_none() {
        return vec![Piece {
            col: cols[0],
            line: line.clone(),
        }];
    }
    let mut firsts = vec![0];
    firsts.extend(&cuts);
    line.split_at_words(&spans, &cuts)
        .into_iter()
        .zip(firsts)
        .map(|(line, first)| Piece {
            col: cols[first],
            line,
        })
        .collect()
}

pub(super) fn crosses_rule(frame: &Frame, line: &Line) -> bool {
    let slack = RULE_SLACK * line.size;
    frame
        .rules
        .iter()
        .any(|rule| line.rect.y0 + slack < *rule && *rule < line.rect.y1 - slack)
}

pub(super) fn section_of(frame: &Frame, baseline: f64) -> usize {
    frame.rules.partition_point(|rule| *rule >= baseline)
}

struct Built {
    rows: Vec<Vec<Vec<Line>>>,
    cols: usize,
    bands: usize,
}

fn rows_of(frame: &Frame, members: &[&Line], framing: Framing) -> Option<Built> {
    let size = median(members.iter().map(|line| line.size));
    let bands = columns_of(members, size);
    if bands.len() < MIN_COLUMNS {
        return None;
    }
    let mut pieces: Vec<Piece> = members
        .iter()
        .flat_map(|line| pieces_of(line, &bands))
        .collect();
    pieces.sort_by(|a, b| {
        b.line
            .baseline
            .total_cmp(&a.line.baseline)
            .then(a.col.cmp(&b.col))
    });
    let mut sections: Vec<usize> = pieces
        .iter()
        .map(|piece| section_of(frame, piece.line.baseline))
        .collect();
    sections.dedup();
    if pieces.iter().any(|piece| crosses_rule(frame, &piece.line)) {
        return None;
    }
    let sectioned = sections.len() >= MIN_SECTIONED;
    if sectioned != (framing == Framing::Sectioned) || has_empty_band(frame, &sections, size) {
        return None;
    }
    let mut rows: Vec<Vec<Vec<Line>>> = Vec::new();
    let mut above: Option<(usize, f64)> = None;
    for piece in pieces {
        let section = section_of(frame, piece.line.baseline);
        let breaks = above.is_none_or(|(last, baseline)| {
            last != section
                || (!sectioned && baseline - piece.line.baseline > NEW_ROW_PITCH * piece.line.size)
        });
        if breaks {
            rows.push(vec![Vec::new(); bands.len()]);
        }
        above = Some((section, piece.line.baseline));
        if let Some(row) = rows.last_mut() {
            row[piece.col].push(piece.line);
        }
    }
    Some(Built {
        rows,
        cols: bands.len(),
        bands: sections.len(),
    })
}

fn has_empty_band(frame: &Frame, sections: &[usize], size: f64) -> bool {
    frame
        .rules
        .windows(2)
        .enumerate()
        .any(|(at, pair)| pair[0] - pair[1] > size * NEW_ROW_PITCH && !sections.contains(&(at + 1)))
}

fn head_differs(built: &Built) -> bool {
    let (head, body) = built.rows.split_at(1);
    let style = |line: &Line| {
        (
            line.font.bold,
            line.font.italic,
            line.font.name.clone(),
            line.size.to_bits(),
        )
    };
    let first = head.iter().flatten().flatten().next().map(style);
    first.is_some_and(|first| {
        head.iter()
            .flatten()
            .flatten()
            .all(|line| style(line) == first)
            && body
                .iter()
                .flatten()
                .flatten()
                .all(|line| style(line) != first)
    })
}

fn reads_as_table(built: &Built) -> bool {
    if built.rows.len() < MIN_ROWS {
        return false;
    }
    let filled = |row: &Vec<Vec<Line>>| row.iter().filter(|cell| !cell.is_empty()).count();
    let head = &built.rows[0];
    let lettered = head
        .iter()
        .flatten()
        .any(|line| line.text.chars().any(char::is_alphabetic));
    if filled(head) * 2 < built.cols || filled(head) < MIN_COLUMNS || !lettered {
        return false;
    }
    let words = |cell: &Vec<Line>| {
        cell.iter()
            .map(|line| line.text.split_whitespace().count())
            .sum::<usize>()
    };
    let tall = built
        .rows
        .iter()
        .flatten()
        .any(|cell| cell.len() > MAX_CELL_LINES);
    let wordy_rows = built
        .rows
        .iter()
        .filter(|row| row.iter().filter(|cell| words(cell) >= WORDY_CELL).count() >= 2)
        .count();
    let regular = built.rows.windows(2).all(|pair| {
        let top = |row: &Vec<Vec<Line>>| {
            row.iter()
                .flatten()
                .map(|line| line.baseline)
                .reduce(f64::max)
                .unwrap_or(f64::NEG_INFINITY)
        };
        let lines = pair[0].iter().map(Vec::len).max().unwrap_or(0);
        let size = pair[1]
            .iter()
            .flatten()
            .map(|line| line.size)
            .fold(0.0, f64::max);
        top(&pair[0]) - top(&pair[1]) <= (lines + 1) as f64 * ROW_AIR * size
    });
    let cells = built.rows.len() * built.cols;
    let held = built
        .rows
        .iter()
        .flatten()
        .filter(|cell| !cell.is_empty())
        .count();
    let sizes = built.rows.iter().flatten().flatten().map(|line| line.size);
    let smallest = sizes.clone().fold(f64::INFINITY, f64::min);
    let largest = sizes.fold(0.0, f64::max);
    let one_size = largest <= SIZE_SPREAD * smallest;
    let set_apart = built.bands == 1 && !head_differs(built);
    let filled_rows = |col: usize| built.rows.iter().filter(|row| !row[col].is_empty()).count();
    let steady = built.bands == 1
        || (0..built.cols)
            .all(|col| filled_rows(col) * COLUMN_SHARE.1 >= built.rows.len() * COLUMN_SHARE.0);
    !tall
        && one_size
        && !set_apart
        && steady
        && regular
        && held * FILL_SHARE.1 >= cells * FILL_SHARE.0
        && !(wordy_rows >= MIN_WORDY_ROWS && wordy_rows * 2 >= built.rows.len())
}

fn table_of(built: Built) -> Table {
    let mut cells = Vec::new();
    let mut rect: Option<Rect> = None;
    let rows = built.rows.len();
    for (row, columns) in built.rows.into_iter().enumerate() {
        for (col, lines) in columns.into_iter().enumerate() {
            let lines: Vec<Line> = lines
                .into_iter()
                .map(Line::without_bullet)
                .filter(|line| !line.text.is_empty())
                .collect();
            if lines.is_empty() {
                continue;
            }
            for line in &lines {
                rect = Some(rect.map_or(line.rect, |rect| rect.union(line.rect)));
            }
            cells.push(Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
                lines,
            });
        }
    }
    Table {
        rect: rect.unwrap_or_default(),
        rows,
        cols: built.cols,
        cells,
    }
}

struct Page<'a> {
    lines: &'a [Line],
    order: Vec<usize>,
    taken: Vec<bool>,
}

impl Page<'_> {
    fn between(&self, frame: &Frame, top: f64, bottom: f64) -> Vec<usize> {
        let first = self
            .order
            .partition_point(|at| self.lines[*at].baseline >= top);
        let last = self
            .order
            .partition_point(|at| self.lines[*at].baseline > bottom);
        work::add(last.saturating_sub(first));
        self.order[first..last.max(first)]
            .iter()
            .copied()
            .filter(|at| {
                let rect = self.lines[*at].rect;
                !self.taken[*at]
                    && rect.x0 >= frame.from - EDGE_SLACK
                    && rect.x1 <= frame.to + EDGE_SLACK
            })
            .collect()
    }

    fn read(&self, frame: &Frame, inside: &[usize], framing: Framing) -> Option<Built> {
        let members: Vec<&Line> = inside.iter().map(|at| &self.lines[*at]).collect();
        rows_of(frame, &members, framing).filter(reads_as_table)
    }
}

fn is_full(built: &Built, row: &[Vec<Line>]) -> bool {
    let filled = row.iter().filter(|cell| !cell.is_empty()).count();
    filled >= MIN_COLUMNS && filled * 2 >= built.cols
}

fn band_height(frame: &Frame) -> f64 {
    median(frame.rules.windows(2).map(|pair| pair[0] - pair[1]))
}

fn read_frame(page: &Page, frame: &Frame, framing: Framing) -> Option<(Built, Vec<usize>)> {
    let (top, bottom) = (frame.rules[0], frame.rules[frame.rules.len() - 1]);
    let inside = page.between(frame, top, bottom);
    let plain = page.read(frame, &inside, framing)?;
    {
        let sizes = inside.iter().map(|at| page.lines[*at].size);
        let height = band_height(frame).min(OPEN_EDGE * median(sizes));
        let above = page.between(frame, top + height, top);
        let below = page.between(frame, bottom, bottom - height);
        if !above.is_empty() || !below.is_empty() {
            let mut rules = frame.rules.clone();
            if !above.is_empty() {
                rules.insert(0, top + height);
            }
            if !below.is_empty() {
                rules.push(bottom - height);
            }
            let wide = Frame {
                from: frame.from,
                to: frame.to,
                rules,
            };
            let all: Vec<usize> = above.iter().chain(&inside).chain(&below).copied().collect();
            if let Some(built) = page.read(&wide, &all, framing) {
                let head = built.rows.first().is_some_and(|row| is_full(&built, row));
                let foot = built.rows.last().is_some_and(|row| is_full(&built, row));
                if (above.is_empty() || head) && (below.is_empty() || foot) {
                    return Some((built, all));
                }
            }
        }
    }
    Some((plain, inside))
}

fn holds_table(frame: &Frame, held: &[Rect]) -> bool {
    let (top, bottom) = (frame.rules[0], frame.rules[frame.rules.len() - 1]);
    held.iter()
        .any(|rect| rect.x1 > frame.from && rect.x0 < frame.to && rect.y1 > bottom && rect.y0 < top)
}

/// Finds the tables that horizontal rulings alone frame, such as a top rule, a rule under the
/// header, and a bottom rule, and takes their lines out of `lines`.
///
/// A frame that already holds one of the `held` tables is left alone. Returns the tables, and
/// the lines that belong to none of them in their original order.
pub(crate) fn detect(
    rulings: &[Ruling],
    lines: Vec<Line>,
    framing: Framing,
    held: &[Rect],
) -> (Vec<Table>, Vec<Line>) {
    let frames = frames(&joined(rulings, Orientation::Horizontal));
    if frames.is_empty() {
        return (Vec::new(), lines);
    }
    work::add(lines.len());
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|a, b| lines[*b].baseline.total_cmp(&lines[*a].baseline));
    let mut page = Page {
        taken: vec![false; lines.len()],
        order,
        lines: &lines,
    };
    let mut tables = Vec::new();
    for frame in frames.iter().filter(|frame| !holds_table(frame, held)) {
        if let Some((built, members)) = read_frame(&page, frame, framing) {
            for at in members {
                page.taken[at] = true;
            }
            tables.push(table_of(built));
        }
    }
    let taken = page.taken;
    let rest = lines
        .into_iter()
        .zip(taken)
        .filter_map(|(line, taken)| (!taken).then_some(line))
        .collect();
    (tables, rest)
}

#[cfg(test)]
#[path = "ruled.test.rs"]
mod tests;
