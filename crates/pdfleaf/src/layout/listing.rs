use crate::layout::aligned::MIN_FLOW_WIDTH;
use crate::layout::lines::glued;
use crate::layout::margin::MAX_DIGITS;
use crate::layout::margin::MIN_NUMBERS;
use crate::layout::margin::Run;
use crate::layout::margin::SAME_BASELINE;
use crate::layout::margin::chains;
use crate::layout::margin::horizontal;
use crate::layout::margin::rules_between;
use crate::layout::margin::runs;
use crate::text::Ruling;
use crate::text::TextChar;
use crate::work;

const SEPARATION: f64 = 0.7;
const TOLERANCE: f64 = 0.5;
const EVEN_PITCH: f64 = 0.05;
const COLUMN_GAP: f64 = 0.9;
const HEADER_REACH: f64 = 2.0;

type Gap = (f64, f64);

struct Code {
    monospace: bool,
    styled: bool,
    gap: f64,
    lettered: bool,
    x0: f64,
    x1: f64,
    size: f64,
    gaps: Vec<Gap>,
}

struct Line {
    number: Run,
    code: Option<Code>,
    header: Vec<Gap>,
}

fn blank(char: &TextChar) -> bool {
    char.text.chars().all(char::is_whitespace)
}

fn digits(char: &TextChar) -> Option<i64> {
    let text = char.text.as_ref();
    (!text.is_empty() && text.len() <= MAX_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn leading_number(chars: &[TextChar], run: &Run) -> Option<(Run, usize)> {
    let mut value = 0;
    let mut count = 0;
    let start = (run.first..run.end).find(|&at| !blank(&chars[at]))?;
    let mut at = start;
    let mut number = Run {
        first: run.first,
        end: start,
        x0: chars[start].x0,
        x1: chars[start].x1,
        baseline: chars[start].origin_y,
        size: chars[start].size,
        number: None,
        leaders: false,
    };
    while at < run.end {
        let char = &chars[at];
        let glued_on = at == start || glued(&chars[at - 1], char);
        let Some(digit) = digits(char).filter(|_| glued_on) else {
            break;
        };
        count += char.text.len();
        value = value * 10_i64.pow(char.text.len() as u32) + digit;
        number.x1 = number.x1.max(char.x1);
        at += 1;
    }
    let padded = count > 1 && chars[start].text.starts_with('0');
    if at == start || count > MAX_DIGITS || padded {
        return None;
    }
    number.end = at;
    number.number = Some(value);
    Some((number, at))
}

fn even_pitch(glyphs: &[TextChar]) -> bool {
    let mut widths = glyphs
        .iter()
        .filter(|char| char.text.chars().any(|piece| !piece.is_whitespace()))
        .map(|char| (char.x1 - char.x0, char.size));
    let Some((first, size)) = widths.next() else {
        return false;
    };
    widths.all(|(width, _)| (width - first).abs() <= EVEN_PITCH * size)
}

fn gaps_of(chars: &[TextChar], spans: &[(usize, usize)], size: f64) -> Vec<Gap> {
    let mut found = Vec::new();
    let mut edge: Option<f64> = None;
    for &(from, to) in spans {
        work::add(to - from);
        for char in chars[from..to].iter().filter(|char| !blank(char)) {
            if let Some(before) = edge.filter(|before| char.x0 - before >= COLUMN_GAP * size) {
                found.push((before, char.x0));
            }
            edge = Some(edge.map_or(char.x1, |before| before.max(char.x1)));
        }
    }
    found
}

fn code_after(
    chars: &[TextChar],
    number: &Run,
    code: &Run,
    from: usize,
    rest: &[&Run],
) -> Option<Code> {
    let start = (from..code.end).find(|&at| !blank(&chars[at]))?;
    let first = &chars[start];
    let last = &chars[number.end - 1];
    let gap = first.x0 - last.x1;
    let styled = *first.font != *last.font || (first.size - last.size).abs() > 0.1 * first.size;
    if code.leaders || gap <= 0.0 {
        return None;
    }
    work::add(code.end - start);
    let mut spans = vec![(start, code.end)];
    spans.extend(rest.iter().map(|run| (run.first, run.end)));
    Some(Code {
        size: first.size,
        gaps: gaps_of(chars, &spans, first.size),
        styled,
        gap: gap / first.size,
        monospace: first.font.monospace && even_pitch(&chars[start..code.end]),
        lettered: chars[start..code.end]
            .iter()
            .any(|char| char.text.chars().any(char::is_alphabetic)),
        x0: first.x0,
        x1: chars[start..code.end]
            .iter()
            .fold(first.x1, |edge, char| edge.max(char.x1)),
    })
}

fn rows(runs: &[Run]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..runs.len()).collect();
    order.sort_by(|&a, &b| {
        runs[b]
            .baseline
            .total_cmp(&runs[a].baseline)
            .then(runs[a].x0.total_cmp(&runs[b].x0))
    });
    work::add(runs.len());
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for at in order {
        let run = &runs[at];
        match rows.last_mut() {
            Some(row)
                if (runs[row[0]].baseline - run.baseline).abs()
                    <= SAME_BASELINE * run.size.max(runs[row[0]].size) =>
            {
                row.push(at)
            }
            _ => rows.push(vec![at]),
        }
    }
    for row in &mut rows {
        row.sort_by(|&a, &b| runs[a].x0.total_cmp(&runs[b].x0));
    }
    rows
}

fn among_prose(chars: &[TextChar], runs: &[Run]) -> bool {
    runs.iter().any(|run| {
        run.x1 - run.x0 >= MIN_FLOW_WIDTH * run.size && !chars[run.end - 1].font.monospace
    })
}

fn header_gaps(chars: &[TextChar], runs: &[Run], row: &[usize], below: &Run) -> Vec<Gap> {
    let above = &runs[row[0]];
    let near = below.baseline - above.baseline <= 0.0
        && above.baseline - below.baseline <= HEADER_REACH * below.size;
    if !near || leading_number(chars, above).is_some() || !chars[above.end - 1].font.monospace {
        return Vec::new();
    }
    let spans: Vec<(usize, usize)> = row
        .iter()
        .map(|&run| (runs[run].first, runs[run].end))
        .collect();
    gaps_of(chars, &spans, above.size)
}

fn lines(chars: &[TextChar], runs: &[Run]) -> Vec<Line> {
    let mut found = Vec::new();
    let rows = rows(runs);
    for (at, row) in rows.iter().enumerate() {
        let first = &runs[row[0]];
        let Some((number, after)) = leading_number(chars, first) else {
            continue;
        };
        let rest =
            |from: usize| -> Vec<&Run> { row[from..].iter().map(|&run| &runs[run]).collect() };
        let code = match (after < first.end, row.get(1)) {
            (true, _) => code_after(chars, &number, first, after, &rest(1)),
            (false, Some(&next)) => {
                code_after(chars, &number, &runs[next], runs[next].first, &rest(2))
            }
            (false, None) => None,
        };
        let separate = after == first.end || code.is_some();
        if separate {
            let header = at
                .checked_sub(1)
                .map(|above| header_gaps(chars, runs, &rows[above], &number))
                .unwrap_or_default();
            found.push(Line {
                number,
                code,
                header,
            });
        }
    }
    found
}

fn clusters(lines: &[Line], edge: impl Fn(&Run) -> f64) -> Vec<Vec<&Line>> {
    let mut sorted: Vec<&Line> = lines.iter().collect();
    sorted.sort_by(|a, b| edge(&a.number).total_cmp(&edge(&b.number)));
    work::add(sorted.len());
    let mut groups: Vec<Vec<&Line>> = Vec::new();
    for line in sorted {
        match groups.last_mut() {
            Some(group)
                if edge(&line.number) - edge(&group[group.len() - 1].number)
                    <= TOLERANCE * line.number.size =>
            {
                group.push(line)
            }
            _ => groups.push(vec![line]),
        }
    }
    groups
}

fn channels(coded: &[&Code]) -> Vec<Gap> {
    let mut edges: Vec<(f64, i64)> = coded
        .iter()
        .flat_map(|code| code.gaps.iter())
        .flat_map(|&(from, to)| [(from, 1), (to, -1)])
        .collect();
    work::add(edges.len());
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let width = COLUMN_GAP * coded.first().map_or(0.0, |code| code.size);
    let mut found = Vec::new();
    let mut depth = 0;
    let mut open: Option<f64> = None;
    for (at, step) in edges {
        depth += step;
        let held = depth as usize * 2 > coded.len();
        match (open, held) {
            (None, true) => open = Some(at),
            (Some(from), false) => {
                open = None;
                if at - from >= width {
                    found.push((from, at));
                }
            }
            _ => {}
        }
    }
    found
}

fn tabular(members: &[&Line]) -> bool {
    let coded: Vec<&Code> = members
        .iter()
        .filter_map(|line| line.code.as_ref())
        .collect();
    let columns = channels(&coded);
    let titled = members.first().is_some_and(|line| {
        line.header.iter().any(|&(from, to)| {
            columns
                .iter()
                .any(|&(left, right)| from < right && left < to)
        })
    });
    columns.len() >= 2 || (!columns.is_empty() && titled)
}

fn counts_code(members: &[&Line], among_prose: bool) -> bool {
    let coded: Vec<&Code> = members
        .iter()
        .filter_map(|line| line.code.as_ref())
        .collect();
    let share = |wanted: &dyn Fn(&Code) -> bool| {
        coded.iter().filter(|code| wanted(code)).count() * 2 >= coded.len()
    };
    let gutter = coded.iter().all(|code| code.gap >= SEPARATION);
    coded.len() * 2 >= members.len()
        && share(&|code| code.monospace)
        && share(&|code| code.lettered)
        && (among_prose || share(&|code| code.styled))
        && (gutter || share(&|code| code.styled))
}

/// Leaves out the numbers that count the lines of a code listing, set inside its extent.
///
/// A line starts with a number when its first glyphs are digits, at most four of them, followed
/// by the text of the line across a gap wider than a word space, or in another font or size. A
/// run of such lines is a listing with line numbers when at least three of them, down the page,
/// rise by one fixed step, share an edge, lie as many line pitches apart as the step, and, for at
/// least half of them, the text after the number starts in a monospace font and for at least half
/// holds a letter. No horizontal ruling that spans the number and a stretch of the text beside it
/// may run between at least half of the lines, since that is a ruled table. A line that closes
/// leader dots does not count. Numbers of a prose list, which is not monospace, numbers that do
/// not count on by a fixed step, and the first column of a table of numbers stay.
pub(crate) fn drop_numbers(chars: &mut Vec<TextChar>, rulings: &[Ruling]) {
    work::add(chars.len());
    let runs = runs(chars);
    let prose = among_prose(chars, &runs);
    let lines = lines(chars, &runs);
    if lines.len() < MIN_NUMBERS {
        return;
    }
    let rules = horizontal(rulings);
    let mut doomed = vec![false; chars.len()];
    let mut dropped = false;
    let by_left = clusters(&lines, |run| run.x0);
    let by_right = clusters(&lines, |run| run.x1);
    for group in by_left.into_iter().chain(by_right) {
        if group.len() < MIN_NUMBERS {
            continue;
        }
        let mut column: Vec<&Line> = group;
        column.sort_by(|a, b| {
            b.number
                .baseline
                .total_cmp(&a.number.baseline)
                .then(a.number.x0.total_cmp(&b.number.x0))
        });
        let numbers: Vec<&Run> = column.iter().map(|line| &line.number).collect();
        for (from, to) in chains(&numbers) {
            let members = &column[from..to];
            let coded = members.iter().filter_map(|line| line.code.as_ref());
            let left = coded.clone().fold(f64::MAX, |edge, code| edge.min(code.x0));
            let right = coded.fold(f64::MIN, |edge, code| edge.max(code.x1));
            if counts_code(members, prose)
                && !tabular(members)
                && !rules_between(&numbers[from..to], &rules, (left, right))
            {
                for line in members {
                    doomed[line.number.first..line.number.end].fill(true);
                }
                dropped = true;
            }
        }
    }
    if dropped {
        let mut at = 0;
        chars.retain(|_| {
            at += 1;
            !doomed[at - 1]
        });
    }
}

#[cfg(test)]
#[path = "listing.test.rs"]
mod tests;
