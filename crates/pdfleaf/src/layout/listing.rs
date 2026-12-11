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

struct Code {
    monospace: bool,
    styled: bool,
    gap: f64,
    lettered: bool,
    x0: f64,
    x1: f64,
}

struct Line {
    number: Run,
    code: Option<Code>,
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
    let mut at = run.first;
    let mut number = Run {
        first: run.first,
        end: run.first,
        x0: chars[run.first].x0,
        x1: chars[run.first].x1,
        baseline: chars[run.first].origin_y,
        size: chars[run.first].size,
        number: None,
        leaders: false,
    };
    while at < run.end {
        let char = &chars[at];
        let glued_on = at == run.first || glued(&chars[at - 1], char);
        let Some(digit) = digits(char).filter(|_| glued_on) else {
            break;
        };
        count += char.text.len();
        value = value * 10_i64.pow(char.text.len() as u32) + digit;
        number.x1 = number.x1.max(char.x1);
        at += 1;
    }
    let padded = count > 1 && chars[run.first].text.starts_with('0');
    if at == run.first || count > MAX_DIGITS || padded {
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

fn code_after(chars: &[TextChar], number: &Run, code: &Run, from: usize) -> Option<Code> {
    let start = (from..code.end).find(|&at| chars[at].text.chars().any(|c| !c.is_whitespace()))?;
    let first = &chars[start];
    let last = &chars[number.end - 1];
    let gap = first.x0 - last.x1;
    let styled = *first.font != *last.font || (first.size - last.size).abs() > 0.1 * first.size;
    if code.leaders || gap <= 0.0 {
        return None;
    }
    work::add(code.end - start);
    Some(Code {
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

fn lines(chars: &[TextChar], runs: &[Run]) -> Vec<Line> {
    let mut found = Vec::new();
    for row in rows(runs) {
        let first = &runs[row[0]];
        let Some((number, after)) = leading_number(chars, first) else {
            continue;
        };
        let code = match (after < first.end, row.get(1)) {
            (true, _) => code_after(chars, &number, first, after),
            (false, Some(&next)) => code_after(chars, &number, &runs[next], runs[next].first),
            (false, None) => None,
        };
        let separate = after == first.end || code.is_some();
        if separate {
            found.push(Line { number, code });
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
