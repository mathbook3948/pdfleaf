use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::aligned;
use crate::layout::code::CODE_ONLY;
use crate::layout::code::MAX_STEP;
use crate::layout::code::ON_GRID;
use crate::layout::code::SAME_PITCH;
use crate::layout::code::SAME_ROW;
use crate::layout::code::has_prose;
use crate::layout::tables::Panels;
use crate::layout::tables::Table;
use crate::work;

const MIN_GAP: usize = 2;
const MIN_ROWS: usize = 3;
const COVER: (usize, usize) = (3, 4);
const OPERATOR_SHARE: (usize, usize) = (1, 3);
const OPERATORS: &str = "=#/:<>|\\;*~@";

struct Row {
    lines: Vec<usize>,
    baseline: f64,
    size: f64,
}

struct Word {
    from: usize,
    to: usize,
    lead: char,
}

struct Cut {
    line: usize,
    words: Vec<usize>,
    extents: Vec<(f64, f64)>,
}

#[derive(Default)]
struct Plan {
    cuts: Vec<Cut>,
    apart: Vec<usize>,
}

struct Original {
    line: Line,
    rect: Rect,
    pieces: usize,
}

fn rows_of(lines: &[Line]) -> Vec<Row> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| {
        lines[b]
            .baseline
            .total_cmp(&lines[a].baseline)
            .then(lines[a].rect.x0.total_cmp(&lines[b].rect.x0))
    });
    work::add(lines.len());
    let mut rows: Vec<Row> = Vec::new();
    for at in order {
        let line = &lines[at];
        match rows.last_mut() {
            Some(row)
                if (row.baseline - line.baseline).abs() <= SAME_ROW * line.size.max(row.size) =>
            {
                row.lines.push(at);
                row.size = row.size.max(line.size);
            }
            _ => rows.push(Row {
                lines: vec![at],
                baseline: line.baseline,
                size: line.size,
            }),
        }
    }
    rows
}

fn pitch_of(line: &Line) -> f64 {
    line.mono.as_ref().map_or(0.0, |mono| mono.pitch)
}

fn blocks_of<'a>(rows: &'a [Row], lines: &[Line]) -> Vec<&'a [Row]> {
    let typed = |row: &Row| row.lines.iter().all(|&at| lines[at].typed());
    let apart = |above: &Row, row: &Row, pitch: f64| {
        let size = above.size.max(row.size).max(1.0);
        above.baseline - row.baseline > MAX_STEP * size
            || row
                .lines
                .iter()
                .any(|&at| (pitch_of(&lines[at]) - pitch).abs() > SAME_PITCH * pitch)
    };
    let mut blocks = Vec::new();
    let mut start = 0;
    for at in 0..=rows.len() {
        let ends = match rows.get(at) {
            None => true,
            Some(row) if !typed(row) => true,
            Some(row) => {
                at > start && apart(&rows[at - 1], row, pitch_of(&lines[rows[start].lines[0]]))
            }
        };
        if !ends {
            continue;
        }
        if at > start {
            blocks.push(&rows[start..at]);
        }
        start = match rows.get(at) {
            Some(row) if !typed(row) => at + 1,
            _ => at,
        };
    }
    blocks
}

fn words_of(row: &Row, lines: &[Line], origin: f64, pitch: f64) -> Option<Vec<Vec<Word>>> {
    let cell = |x: f64| {
        let at = (x - origin) / pitch;
        ((at - at.round()).abs() <= ON_GRID && at > -ON_GRID).then(|| at.round() as usize)
    };
    let mut found = Vec::with_capacity(row.lines.len());
    for &index in &row.lines {
        let line = &lines[index];
        let spans = line.word_spans()?;
        let mut words = Vec::with_capacity(spans.len());
        for (start, x0, x1) in spans {
            let (from, to) = (cell(x0)?, cell(x1)?);
            if to <= from {
                return None;
            }
            let lead = line.text[start..].chars().next()?;
            words.push(Word { from, to, lead });
        }
        found.push(words);
    }
    Some(found)
}

fn gapped(words: &[Vec<Word>]) -> bool {
    let mut spans: Vec<(usize, usize)> = words
        .iter()
        .flatten()
        .map(|word| (word.from, word.to))
        .collect();
    spans.sort_unstable();
    spans
        .windows(2)
        .any(|pair| pair[1].0 >= pair[0].1 + MIN_GAP)
}

fn channels_of(rows: &[Vec<Vec<Word>>]) -> Vec<(usize, usize)> {
    let width = rows
        .iter()
        .flatten()
        .flatten()
        .map(|word| word.to)
        .max()
        .unwrap_or(0);
    let mut inked = vec![false; width];
    for word in rows.iter().flatten().flatten() {
        inked[word.from..word.to].fill(true);
    }
    let Some(first) = inked.iter().position(|&on| on) else {
        return Vec::new();
    };
    let mut channels = Vec::new();
    let mut at = first;
    while at < width {
        if inked[at] {
            at += 1;
            continue;
        }
        let end = inked[at..].iter().position(|&on| on).map(|run| at + run);
        match end {
            Some(end) if end - at >= MIN_GAP => channels.push((at, end)),
            _ => {}
        }
        at = end.unwrap_or(width);
    }
    channels
}

fn cell_of(word: &Word, channels: &[(usize, usize)]) -> usize {
    channels.partition_point(|&(_, end)| end <= word.from)
}

fn table_like(rows: &[Vec<Vec<Word>>], channels: &[(usize, usize)], lines: &[&Line]) -> bool {
    if lines.iter().any(|line| {
        line.text.contains(|char| CODE_ONLY.contains(char)) || line.text.starts_with("$ ")
    }) {
        return false;
    }
    let (mut multi, mut led) = (0usize, 0usize);
    for row in rows {
        let mut cells: Vec<usize> = Vec::new();
        for word in row.iter().flatten() {
            let cell = cell_of(word, channels);
            if cells.last() != Some(&cell) {
                cells.push(cell);
                led += usize::from(OPERATORS.contains(word.lead));
            }
        }
        cells.sort_unstable();
        cells.dedup();
        multi += usize::from(cells.len() >= 2);
    }
    multi >= MIN_ROWS
        && multi * COVER.1 >= rows.len() * COVER.0
        && led * OPERATOR_SHARE.1 < multi * OPERATOR_SHARE.0
}

fn plan_of(block: &[Row], lines: &[Line]) -> Plan {
    let pitch = pitch_of(&lines[block[0].lines[0]]);
    let origin = block
        .iter()
        .flat_map(|row| &row.lines)
        .filter_map(|&at| lines[at].mono.as_ref())
        .map(|mono| mono.x0)
        .fold(f64::INFINITY, f64::min);
    if pitch <= 0.0 || !origin.is_finite() {
        return Plan::default();
    }
    let Some(all) = block
        .iter()
        .map(|row| words_of(row, lines, origin, pitch))
        .collect::<Option<Vec<_>>>()
    else {
        return Plan::default();
    };
    let lead = all.iter().take_while(|words| !gapped(words)).count();
    let tail = all[lead..]
        .iter()
        .rev()
        .take_while(|words| !gapped(words))
        .count();
    let core = lead..all.len() - tail;
    if core.len() < MIN_ROWS {
        return Plan::default();
    }
    let channels = channels_of(&all[core.clone()]);
    let members: Vec<&Line> = block[core.clone()]
        .iter()
        .flat_map(|row| row.lines.iter().map(|&at| &lines[at]))
        .collect();
    if channels.is_empty() || !table_like(&all[core.clone()], &channels, &members) {
        return Plan::default();
    }
    let first = all[core.clone()]
        .iter()
        .flatten()
        .flatten()
        .map(|word| word.from)
        .min()
        .unwrap_or(0);
    let last = channels.last().map_or(first, |channel| channel.1);
    let end = all[core.clone()]
        .iter()
        .flatten()
        .flatten()
        .map(|word| word.to)
        .max()
        .unwrap_or(last);
    let extent = |cell: usize| {
        let from = match cell {
            0 => first,
            _ => channels[cell - 1].1,
        };
        let to = channels.get(cell).map_or(end, |channel| channel.0);
        (origin + from as f64 * pitch, origin + to as f64 * pitch)
    };
    let mut cuts = Vec::new();
    for (row, words) in block[core.clone()].iter().zip(&all[core.clone()]) {
        for (&at, words) in row.lines.iter().zip(words) {
            let found: Vec<usize> = (1..words.len())
                .filter(|&word| {
                    cell_of(&words[word], &channels) != cell_of(&words[word - 1], &channels)
                })
                .collect();
            if found.is_empty() {
                continue;
            }
            let starts = std::iter::once(0).chain(found.iter().copied());
            let extents = starts
                .map(|word| extent(cell_of(&words[word], &channels)))
                .collect();
            cuts.push(Cut {
                line: at,
                words: found,
                extents,
            });
        }
    }
    let apart = block[..core.start]
        .iter()
        .chain(&block[core.end..])
        .flat_map(|row| row.lines.iter().copied())
        .collect();
    Plan { cuts, apart }
}

fn restore(mut left: Vec<Line>, originals: Vec<Original>) -> Vec<Line> {
    work::add_product(left.len(), originals.len());
    for original in originals {
        let inside = |line: &Line| {
            line.baseline == original.line.baseline
                && line.rect.x0 >= original.rect.x0 - f64::EPSILON
                && line.rect.x1 <= original.rect.x1 + f64::EPSILON
        };
        let found: Vec<usize> = (0..left.len()).filter(|&at| inside(&left[at])).collect();
        let Some(&first) = found.first() else {
            continue;
        };
        let whole = found.len() == original.pieces;
        let mut taken = found
            .iter()
            .rev()
            .map(|&at| left.remove(at))
            .collect::<Vec<_>>();
        taken.reverse();
        let line = match whole {
            true => original.line,
            false => taken
                .into_iter()
                .reduce(|line, next| line.joined_with(&next))
                .unwrap_or(original.line),
        };
        left.insert(first, line);
    }
    left
}

fn plan_for(lines: &[Line]) -> Plan {
    let rows = rows_of(lines);
    let mut plan = Plan::default();
    for block in blocks_of(&rows, lines) {
        work::add(block.len());
        let found = plan_of(block, lines);
        plan.cuts.extend(found.cuts);
        plan.apart.extend(found.apart);
    }
    plan.cuts.sort_unstable_by_key(|cut| cut.line);
    plan
}

fn cut_by(lines: Vec<Line>, plan: &Plan) -> (Vec<Line>, Vec<Line>, Vec<Original>) {
    let mut originals = Vec::with_capacity(plan.cuts.len());
    let mut held: Vec<Line> = Vec::new();
    let mut cut: Vec<Line> = Vec::with_capacity(lines.len() + plan.cuts.len());
    let mut next = plan.cuts.iter().peekable();
    for (at, line) in lines.into_iter().enumerate() {
        if plan.apart.contains(&at) {
            held.push(line);
            continue;
        }
        let Some(cut_at) = next.next_if(|cut| cut.line == at) else {
            cut.push(line);
            continue;
        };
        let Some(spans) = line.word_spans() else {
            cut.push(line);
            continue;
        };
        let mut pieces = line.split_at_words(&spans, &cut_at.words);
        for (piece, (x0, x1)) in pieces.iter_mut().zip(&cut_at.extents) {
            if aligned::is_number(&piece.text) {
                piece.rect.x0 = *x0;
                piece.rect.x1 = *x1;
            }
        }
        originals.push(Original {
            rect: line.rect,
            pieces: pieces.len(),
            line,
        });
        cut.extend(pieces);
    }
    (cut, held, originals)
}

/// Finds the tables of a page typed in a fixed font, which have no gap between their words to
/// find them by, and returns the tables and the lines that belong to none of them.
///
/// On the grid of a fixed font every character takes one cell, so a column of a table is the
/// cells that are blank on every row of the block of lines it sits in, two or more in a row,
/// which a single space of a sentence is not. A block of lines that run one under the other,
/// three rows or more, whose first and last rows may be a title or a note, is a table when
/// such a channel cuts at least three quarters of its rows in two or more cells, none of its
/// lines holds a semicolon, a brace or a backtick, and no column of it opens with an equals
/// sign, a colon, a comment mark or another sign that opens the tail of a line of code. Its
/// lines are cut at the channels and read as the lines of any page whose words stand apart,
/// and a line of such a block that no table takes in is whole again. A page with prose in
/// another font is left to the gaps between its words.
pub(crate) fn detect(lines: Vec<Line>) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    if !lines.iter().any(Line::typed) || has_prose(&lines) {
        return aligned::detect(lines);
    }
    let plan = plan_for(&lines);
    if plan.cuts.is_empty() {
        return aligned::detect(lines);
    }
    let (cut, held, originals) = cut_by(lines, &plan);
    let (tables, panels, left) = aligned::detect(cut);
    let left = restore(left, originals).into_iter().chain(held).collect();
    (tables, panels, left)
}

#[cfg(test)]
#[path = "plain.test.rs"]
mod tests;
