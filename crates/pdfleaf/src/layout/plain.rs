use crate::layout::Line;
use crate::layout::Mono;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::aligned;
use crate::layout::blocks::Leading;
use crate::layout::code::CODE_ONLY;
use crate::layout::code::ON_GRID;
use crate::layout::code::SAME_PITCH;
use crate::layout::code::SAME_ROW;
use crate::layout::code::has_prose;
use crate::layout::tables::Panels;
use crate::layout::tables::Table;
use crate::work;
use std::ops::Range;

const MIN_GAP: usize = 2;
const MIN_ROWS: usize = 3;
const MIN_COLUMNS: usize = 2;
const BLANK_LINES: f64 = 2.0;
const OPERATORS: &str = "=#/:<>|\\;*~@";
const RULE: &str = "-=_";

struct Row {
    lines: Vec<usize>,
    baseline: f64,
    size: f64,
}

struct Word {
    from: usize,
    to: usize,
    lead: char,
    doubled: bool,
    bare: bool,
    rule: bool,
}

struct Cut {
    block: usize,
    line: usize,
    words: Vec<usize>,
    extents: Vec<(f64, f64)>,
    rule: Option<char>,
    wraps: bool,
}

#[derive(Clone, Copy, Default)]
enum Slot {
    #[default]
    Kept,
    Apart(usize),
    Rule(f64, f64),
    Listed,
}

struct Edges {
    starts: Vec<f64>,
    slack: f64,
}

#[derive(Default)]
struct Plan {
    cuts: Vec<Cut>,
    slots: Vec<Slot>,
    blocks: Vec<Edges>,
    listed: bool,
}

enum Verdict {
    Table(Range<usize>),
    Code,
}

enum Planned {
    Table(Found),
    Code(Vec<usize>),
}

struct Found {
    cuts: Vec<Cut>,
    edges: Edges,
    apart: Vec<usize>,
    rules: Vec<usize>,
    band: (f64, f64),
}

struct Original {
    line: Line,
    pieces: usize,
    block: usize,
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

fn reach(run: &[Row]) -> f64 {
    let mut steps: Vec<f64> = run
        .windows(2)
        .map(|pair| pair[0].baseline - pair[1].baseline)
        .collect();
    work::add(steps.len());
    steps.sort_unstable_by(f64::total_cmp);
    steps
        .get(steps.len() / 2)
        .map_or(0.0, |step| (BLANK_LINES + ON_GRID) * step)
}

fn blocks_of<'a>(rows: &'a [Row], lines: &[Line]) -> Vec<&'a [Row]> {
    let typed = |row: &Row| row.lines.iter().all(|&at| lines[at].typed());
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < rows.len() {
        if !typed(&rows[at]) {
            at += 1;
            continue;
        }
        let run = &rows[at..at + rows[at..].iter().take_while(|row| typed(row)).count()];
        at += run.len();
        let reach = reach(run);
        let apart = |above: &Row, row: &Row, pitch: f64| {
            above.baseline - row.baseline > reach
                || row
                    .lines
                    .iter()
                    .any(|&at| (pitch_of(&lines[at]) - pitch).abs() > SAME_PITCH * pitch)
        };
        let mut start = 0;
        for end in 1..=run.len() {
            let pitch = pitch_of(&lines[run[start].lines[0]]);
            if end == run.len() || apart(&run[end - 1], &run[end], pitch) {
                blocks.push(&run[start..end]);
                start = end;
            }
        }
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
            let word = line.text[start..].split_whitespace().next()?;
            let lead = word.chars().next()?;
            let (doubled, bare) = shape_of(word);
            let rule = word.chars().all(|char| RULE.contains(char));
            words.push(Word {
                from,
                to,
                lead,
                doubled,
                bare,
                rule,
            });
        }
        found.push(words);
    }
    Some(found)
}

fn shape_of(word: &str) -> (bool, bool) {
    let mut chars = word.chars();
    let lead = chars.next();
    let doubled = lead.is_some_and(|lead| !lead.is_alphanumeric() && chars.next() == Some(lead));
    (
        doubled,
        doubled && word.chars().all(|char| Some(char) == lead),
    )
}

fn opener(lead: char, doubled: bool, bare: bool, more: bool) -> Option<char> {
    (OPERATORS.contains(lead) || (doubled && (more || !bare))).then_some(lead)
}

fn opens_tail(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let Some(word) = words.next() else {
        return false;
    };
    let (doubled, bare) = shape_of(word);
    word.chars()
        .next()
        .is_some_and(|lead| opener(lead, doubled, bare, words.next().is_some()).is_some())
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

fn ruled(words: &[Vec<Word>]) -> bool {
    let mut all = words.iter().flatten().peekable();
    all.peek().is_some() && all.all(|word| word.rule)
}

fn channels_of(rows: &[&[Vec<Word>]]) -> Vec<(usize, usize)> {
    let width = rows
        .iter()
        .flat_map(|row| row.iter())
        .flatten()
        .map(|word| word.to)
        .max()
        .unwrap_or(0);
    let mut inked = vec![false; width];
    for word in rows.iter().flat_map(|row| row.iter()).flatten() {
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

fn cells_of(row: &[Vec<Word>], channels: &[(usize, usize)]) -> Vec<(usize, Option<char>)> {
    let words: Vec<&Word> = row.iter().flatten().collect();
    let mut cells: Vec<(usize, Option<char>)> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let cell = cell_of(word, channels);
        if cells.last().map(|last| last.0) != Some(cell) {
            let more = words
                .get(at + 1)
                .is_some_and(|next| cell_of(next, channels) == cell);
            cells.push((cell, opener(word.lead, word.doubled, word.bare, more)));
        }
    }
    cells
}

fn breaks(words: &[Word], channels: &[(usize, usize)]) -> Vec<usize> {
    (1..words.len())
        .filter(|&word| cell_of(&words[word], channels) != cell_of(&words[word - 1], channels))
        .collect()
}

fn tabled(
    rows: &[&[Vec<Word>]],
    owned: usize,
    channels: &[(usize, usize)],
    flows: impl Fn(usize, Range<usize>) -> bool,
) -> Option<Verdict> {
    let cells: Vec<Vec<(usize, Option<char>)>> =
        rows.iter().map(|row| cells_of(row, channels)).collect();
    let cut = |at: usize| {
        let mut seen: Vec<usize> = cells[at].iter().map(|cell| cell.0).collect();
        seen.sort_unstable();
        seen.dedup();
        seen.len() >= 2
    };
    let cuts: Vec<bool> = (0..rows.len()).map(|at| at < owned && cut(at)).collect();
    let first = cuts.iter().position(|&cut| cut)?;
    let mut last = cuts.iter().rposition(|&cut| cut)? + 1;
    if cuts[first..last].iter().filter(|&&cut| cut).count() < MIN_ROWS {
        return None;
    }

    let mut extents = vec![(usize::MAX, 0usize); channels.len() + 1];
    for at in (first..last).filter(|&at| cuts[at]) {
        for word in rows[at].iter().flatten() {
            let extent = &mut extents[cell_of(word, channels)];
            *extent = (extent.0.min(word.from), extent.1.max(word.to));
        }
    }
    let continues = |at: usize, strict: bool| {
        let [(cell, _)] = cells[at].as_slice() else {
            return false;
        };
        let (Some(next), Some(above)) = (
            rows[at].iter().flatten().next(),
            rows[at - 1]
                .iter()
                .flatten()
                .rfind(|word| cell_of(word, channels) == *cell),
        ) else {
            return false;
        };
        (!strict || above.to + 1 + (next.to - next.from) > extents[*cell].1)
            && rows[at]
                .iter()
                .flatten()
                .all(|word| extents[*cell].0 <= word.from && word.to <= extents[*cell].1)
    };
    while last < rows.len() && continues(last, true) {
        last += 1;
    }
    if !(first + 1..last).all(|at| cuts[at] || continues(at, false)) {
        return None;
    }
    let mut columns: Vec<Vec<Option<char>>> = vec![Vec::new(); channels.len() + 1];
    for at in (first..last).filter(|&at| cuts[at]) {
        for &(cell, opener) in &cells[at] {
            columns[cell].push(opener);
        }
    }
    let code = columns.iter().enumerate().any(|(cell, openers)| {
        openers.len() >= MIN_ROWS
            && openers[0].is_some()
            && openers.iter().all(|&o| o == openers[0])
            && !(0..columns.len()).any(|other| other != cell && flows(other, first..last))
    });
    Some(match code {
        true => Verdict::Code,
        false => Verdict::Table(first..last),
    })
}

fn plan_of(block: &[Row], lines: &[Line], leading: &Leading) -> Option<Planned> {
    let pitch = pitch_of(&lines[block[0].lines[0]]);
    let origin = block
        .iter()
        .flat_map(|row| &row.lines)
        .filter_map(|&at| lines[at].mono.as_ref())
        .map(|mono| mono.x0)
        .fold(f64::INFINITY, f64::min);
    if pitch <= 0.0 || !origin.is_finite() {
        return None;
    }
    let all = block
        .iter()
        .map(|row| words_of(row, lines, origin, pitch))
        .collect::<Option<Vec<_>>>()?;
    let rule: Vec<bool> = all.iter().map(|words| ruled(words)).collect();
    let gaps: Vec<bool> = all
        .iter()
        .zip(&rule)
        .map(|(words, &rule)| !rule && gapped(words))
        .collect();
    let lead = gaps.iter().take_while(|&&gap| !gap).count();
    let tail = gaps[lead..].iter().rev().take_while(|&&gap| !gap).count();
    let body: Vec<usize> = (lead..all.len() - tail).filter(|&at| !rule[at]).collect();
    if body.len() < MIN_ROWS {
        return None;
    }
    let words: Vec<&[Vec<Word>]> = body.iter().map(|&at| all[at].as_slice()).collect();
    let channels = channels_of(&words);
    let owned = body.len();
    let trailing = (all.len() - tail..all.len()).take_while(|&at| !rule[at]);
    let body: Vec<usize> = body.into_iter().chain(trailing).collect();
    let words: Vec<&[Vec<Word>]> = body.iter().map(|&at| all[at].as_slice()).collect();
    if channels.is_empty() {
        return None;
    }
    let members = || {
        body.iter()
            .take(owned)
            .flat_map(|&at| &block[at].lines)
            .map(|&at| &lines[at])
    };
    if members().any(|line| {
        line.text.contains(|char| CODE_ONLY.contains(char)) || line.text.starts_with("$ ")
    }) {
        return None;
    }
    let flows = |cell: usize, range: Range<usize>| {
        let mut column: Vec<Line> = Vec::new();
        for at in range {
            for (&line, row) in block[body[at]].lines.iter().zip(words[at]) {
                let (Some(spans), false) = (lines[line].word_spans(), row.is_empty()) else {
                    continue;
                };
                let found = breaks(row, &channels);
                let starts = std::iter::once(0).chain(found.iter().copied());
                let pieces = lines[line].split_at_words(&spans, &found);
                column.extend(
                    starts
                        .zip(pieces)
                        .filter(|&(word, _)| cell_of(&row[word], &channels) == cell)
                        .map(|(_, piece)| piece),
                );
            }
        }
        column.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
        let column: Vec<&Line> = column.iter().collect();
        !column.is_empty() && matches!(reads_as(&column, leading), Reading::Flows)
    };
    let kept = match tabled(&words, owned, &channels, flows)? {
        Verdict::Table(kept) => kept,
        Verdict::Code => {
            return Some(Planned::Code(
                body.iter()
                    .flat_map(|&at| block[at].lines.clone())
                    .collect(),
            ));
        }
    };
    let (top, bottom) = (body[kept.start], body[kept.end - 1]);
    let first = words[kept.clone()]
        .iter()
        .flat_map(|row| row.iter().flatten())
        .map(|word| word.from)
        .min()
        .unwrap_or(0);
    let end = words[kept.clone()]
        .iter()
        .flat_map(|row| row.iter().flatten())
        .map(|word| word.to)
        .max()
        .unwrap_or(first);
    let extent = |cell: usize| {
        let from = match cell {
            0 => first,
            _ => channels[cell - 1].1,
        };
        let to = channels.get(cell).map_or(end, |channel| channel.0);
        (origin + from as f64 * pitch, origin + to as f64 * pitch)
    };
    let columns = channels.len() + 1;
    let reach = |cell: usize| {
        let from = match cell {
            0 => 0,
            _ => channels[cell - 1].1,
        };
        (
            from,
            channels.get(cell).map_or(usize::MAX, |channel| channel.0),
        )
    };
    let one_cell = |at: usize| {
        let mut cells = all[at]
            .iter()
            .flatten()
            .map(|word| cell_of(word, &channels));
        cells
            .next()
            .is_some_and(|first| cells.all(|cell| cell == first))
    };
    let mut cuts = Vec::new();
    for at in top..=bottom {
        let single = one_cell(at);
        for (&line, words) in block[at].lines.iter().zip(&all[at]) {
            if rule[at] {
                let mut extents = Vec::new();
                for (from, to) in (0..columns).map(reach) {
                    let lo = words.iter().map(|word| word.from.max(from)).min();
                    let hi = words.iter().map(|word| word.to.min(to)).max();
                    let covered = words
                        .iter()
                        .any(|word| word.from.max(from) < word.to.min(to));
                    if let (true, Some(lo), Some(hi)) = (covered, lo, hi) {
                        extents.push((origin + lo as f64 * pitch, origin + hi as f64 * pitch));
                    }
                }
                if let (false, Some(first)) = (extents.is_empty(), words.first()) {
                    cuts.push(Cut {
                        block: 0,
                        line,
                        words: Vec::new(),
                        extents,
                        rule: Some(first.lead),
                        wraps: false,
                    });
                }
                continue;
            }
            let found = breaks(words, &channels);
            if found.is_empty() {
                if let (true, Some(first)) = (single, words.first()) {
                    cuts.push(Cut {
                        block: 0,
                        line,
                        words: Vec::new(),
                        extents: vec![extent(cell_of(first, &channels))],
                        rule: None,
                        wraps: at > top,
                    });
                }
                continue;
            }
            let starts = std::iter::once(0).chain(found.iter().copied());
            let extents = starts
                .map(|word| extent(cell_of(&words[word], &channels)))
                .collect();
            cuts.push(Cut {
                block: 0,
                line,
                words: found,
                extents,
                rule: None,
                wraps: false,
            });
        }
    }
    let lines_at = |at: usize| block[at].lines.iter().copied();
    let apart = (0..all.len())
        .filter(|&at| !rule[at] && !(top..=bottom).contains(&at))
        .flat_map(lines_at)
        .collect();
    let rules = (0..all.len())
        .filter(|&at| rule[at] && !(top..=bottom).contains(&at))
        .flat_map(lines_at)
        .collect();
    let band = (block[block.len() - 1].baseline, block[0].baseline);
    let edges = Edges {
        starts: channels
            .iter()
            .map(|&(_, end)| origin + end as f64 * pitch)
            .collect(),
        slack: pitch / 2.0,
    };
    Some(Planned::Table(Found {
        cuts,
        edges,
        apart,
        rules,
        band,
    }))
}

fn owner(line: &Line, order: &[usize], originals: &[Original]) -> Option<usize> {
    let at = order.partition_point(|&at| {
        let above = &originals[at].line;
        above
            .baseline
            .total_cmp(&line.baseline)
            .then(above.rect.x0.total_cmp(&(line.rect.x0 + f64::EPSILON)))
            .is_le()
    });
    let found = *order[..at].last()?;
    let whole = &originals[found].line;
    (line.baseline == whole.baseline
        && line.rect.x0 >= whole.rect.x0 - f64::EPSILON
        && line.rect.x1 <= whole.rect.x1 + f64::EPSILON)
        .then_some(found)
}

enum Reading {
    Flows,
    Fails,
    Short,
}

fn reads_as(column: &[&Line], leading: &Leading) -> Reading {
    if column.len() > MIN_ROWS {
        return match aligned::is_prose_column(column, leading) {
            true => Reading::Flows,
            false => Reading::Fails,
        };
    }
    let above = &column[..column.len().saturating_sub(1)];
    if column.iter().any(|line| opens_tail(&line.text)) {
        Reading::Fails
    } else if !above.is_empty() && above.iter().all(|line| aligned::is_wordy(&line.text)) {
        Reading::Flows
    } else {
        Reading::Short
    }
}

fn column_at(edges: &Edges, line: &Line) -> usize {
    edges
        .starts
        .partition_point(|&start| start - edges.slack <= line.rect.x0)
}

fn in_prose(
    pieces: &[Vec<Line>],
    originals: &[Original],
    held: &[(usize, Line)],
    blocks: &[Edges],
    leading: &Leading,
) -> Vec<bool> {
    let mut columns: Vec<Vec<Vec<&Line>>> = blocks
        .iter()
        .map(|edges| vec![Vec::new(); edges.starts.len() + 1])
        .collect();
    for (original, lines) in originals.iter().zip(pieces) {
        let edges = &blocks[original.block];
        for line in lines {
            columns[original.block][column_at(edges, line)].push(line);
        }
    }
    for (block, line) in held {
        let edges = &blocks[*block];
        let at = column_at(edges, line);
        if edges
            .starts
            .get(at)
            .is_none_or(|&start| line.rect.x1 <= start)
        {
            columns[*block][at].push(line);
        }
    }
    columns
        .into_iter()
        .map(|block| {
            let mut columns = 0;
            let mut flowing = 0;
            let mut failing = 0;
            for mut column in block.into_iter().filter(|column| !column.is_empty()) {
                work::add(column.len());
                column.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
                columns += 1;
                match reads_as(&column, leading) {
                    Reading::Flows => flowing += 1,
                    Reading::Fails => failing += 1,
                    Reading::Short => {}
                }
            }
            columns >= MIN_COLUMNS && flowing >= 1 && failing == 0
        })
        .collect()
}

fn restore(
    left: Vec<Line>,
    originals: Vec<Original>,
    held: &[(usize, Line)],
    blocks: &[Edges],
    leading: &Leading,
) -> Vec<Line> {
    work::add(left.len() + originals.len());
    let mut order: Vec<usize> = (0..originals.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        let (a, b) = (&originals[a].line, &originals[b].line);
        a.baseline
            .total_cmp(&b.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    let mut pieces: Vec<Vec<Line>> = originals.iter().map(|_| Vec::new()).collect();
    let mut places: Vec<Result<Line, usize>> = Vec::with_capacity(left.len());
    for line in left {
        match owner(&line, &order, &originals) {
            Some(at) => {
                if pieces[at].is_empty() {
                    places.push(Err(at));
                }
                pieces[at].push(line);
            }
            None => places.push(Ok(line)),
        }
    }
    let prose = in_prose(&pieces, &originals, held, blocks, leading);
    let mut wholes: Vec<Option<Original>> = originals.into_iter().map(Some).collect();
    places
        .into_iter()
        .flat_map(|place| {
            let at = match place {
                Ok(line) => return vec![line],
                Err(at) => at,
            };
            let Some(original) = wholes[at].take() else {
                return Vec::new();
            };
            let taken = std::mem::take(&mut pieces[at]);
            match (taken.len() == original.pieces, prose[original.block]) {
                (true, true) => taken,
                (true, false) => vec![original.line],
                (false, _) => taken
                    .into_iter()
                    .reduce(|line, next| line.joined_with(&next))
                    .or(Some(original.line))
                    .into_iter()
                    .collect(),
            }
        })
        .collect()
}

fn plan_for(lines: &[Line], leading: &Leading) -> Plan {
    let rows = rows_of(lines);
    let mut plan = Plan {
        cuts: Vec::new(),
        slots: vec![Slot::Kept; lines.len()],
        blocks: Vec::new(),
        listed: false,
    };
    for block in blocks_of(&rows, lines) {
        work::add(block.len());
        let found = match plan_of(block, lines, leading) {
            Some(Planned::Table(found)) => found,
            Some(Planned::Code(listed)) => {
                plan.listed = true;
                for at in listed {
                    plan.slots[at] = Slot::Listed;
                }
                continue;
            }
            None => continue,
        };
        let id = plan.blocks.len();
        plan.blocks.push(found.edges);
        plan.cuts
            .extend(found.cuts.into_iter().map(|cut| Cut { block: id, ..cut }));
        for at in found.apart {
            plan.slots[at] = Slot::Apart(id);
        }
        for at in found.rules {
            plan.slots[at] = Slot::Rule(found.band.0, found.band.1);
        }
    }
    plan.cuts.sort_unstable_by_key(|cut| cut.line);
    plan
}

fn rule_piece(line: &Line, sign: char, x0: f64, x1: f64) -> Line {
    let cells = (x1 - x0) / pitch_of(line).max(f64::MIN_POSITIVE);
    let text: String = std::iter::repeat_n(sign, cells.round().max(1.0) as usize).collect();
    let runs = line.runs.first().map(|run| Run {
        range: 0..text.len(),
        style: run.style.clone(),
    });
    Line {
        runs: runs.into_iter().collect(),
        text,
        rect: Rect {
            x0,
            x1,
            ..line.rect
        },
        words: vec![(x0, x1)],
        mono: None,
        ..line.clone()
    }
}

fn drop_rules(tables: &mut [Table]) {
    for table in tables {
        let mut dashed = vec![false; table.rows];
        let mut plain = vec![false; table.rows];
        for cell in &table.cells {
            let rule = cell.row_span == 1
                && cell
                    .lines
                    .iter()
                    .all(|line| line.text.chars().all(|char| RULE.contains(char)));
            let sign = cell.lines.iter().any(|line| !line.text.is_empty());
            for row in cell.row..(cell.row + cell.row_span).min(table.rows) {
                dashed[row] |= rule && sign;
                plain[row] |= !rule;
            }
        }
        let gone: Vec<bool> = dashed.iter().zip(&plain).map(|(&d, &p)| d && !p).collect();
        let count = gone.iter().filter(|&&gone| gone).count();
        if count == 0 || count == table.rows {
            continue;
        }
        let before: Vec<usize> = gone
            .iter()
            .scan(0, |seen, &gone| {
                let at = *seen;
                *seen += usize::from(gone);
                Some(at)
            })
            .collect();
        table.cells.retain(|cell| !gone[cell.row]);
        for cell in &mut table.cells {
            cell.row -= before[cell.row];
        }
        table.rows -= count;
    }
}

struct Cutting {
    cut: Vec<Line>,
    held: Vec<(usize, Line)>,
    rules: Vec<(Line, (f64, f64))>,
    originals: Vec<Original>,
}

fn cut_by(lines: Vec<Line>, plan: &Plan) -> Cutting {
    work::add(lines.len());
    let mut done = Cutting {
        cut: Vec::with_capacity(lines.len() + plan.cuts.len()),
        held: Vec::new(),
        rules: Vec::new(),
        originals: Vec::with_capacity(plan.cuts.len()),
    };
    let mut next = plan.cuts.iter().peekable();
    for (at, line) in lines.into_iter().enumerate() {
        match plan.slots[at] {
            Slot::Apart(block) => {
                done.held.push((block, line));
                continue;
            }
            Slot::Rule(low, high) => {
                done.rules.push((line, (low, high)));
                continue;
            }
            Slot::Listed => {
                let mut line = line;
                if let Some(mono) = line.mono.as_mut() {
                    mono.listed = true;
                }
                done.cut.push(line);
                continue;
            }
            Slot::Kept => {}
        }
        let Some(cut_at) = next.next_if(|cut| cut.line == at) else {
            done.cut.push(line);
            continue;
        };
        let pieces = match cut_at.rule {
            Some(sign) => cut_at
                .extents
                .iter()
                .map(|&(x0, x1)| rule_piece(&line, sign, x0, x1))
                .collect(),
            None => {
                let Some(spans) = line.word_spans() else {
                    done.cut.push(line);
                    continue;
                };
                let pitch = line.mono.as_ref().map(|mono| mono.pitch);
                let mut pieces = line.split_at_words(&spans, &cut_at.words);
                if let (Some(piece), Some(&(_, x0, x1))) = (pieces.first_mut(), spans.first())
                    && x0 > piece.rect.x0
                {
                    piece.rect.x0 = x0;
                    piece.first_word = x1 - x0;
                }
                for (piece, (x0, x1)) in pieces.iter_mut().zip(&cut_at.extents) {
                    if aligned::is_number(&piece.text) {
                        piece.rect.x0 = *x0;
                        piece.rect.x1 = *x1;
                    }
                }
                if let (true, Some(pitch), Some(piece)) = (cut_at.wraps, pitch, pieces.first_mut())
                {
                    piece.mono = Some(Box::new(Mono {
                        x0: piece.rect.x0,
                        pitch,
                        cells: piece.text.chars().count(),
                        text: piece.text.clone(),
                        listed: false,
                        wraps: true,
                    }));
                }
                pieces
            }
        };
        done.originals.push(Original {
            pieces: pieces.len(),
            block: cut_at.block,
            line,
        });
        done.cut.extend(pieces);
    }
    done
}

fn loose_rules(rules: Vec<(Line, (f64, f64))>, tables: &[Table]) -> Vec<Line> {
    work::add(rules.len() + tables.len());
    let mut by_bottom: Vec<(f64, f64)> = tables
        .iter()
        .map(|table| (table.rect.y0, table.rect.y1))
        .collect();
    by_bottom.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut top = f64::NEG_INFINITY;
    let reach: Vec<f64> = by_bottom
        .iter()
        .map(|&(_, y1)| {
            top = top.max(y1);
            top
        })
        .collect();
    rules
        .into_iter()
        .filter(|(_, (low, high))| {
            let below = by_bottom.partition_point(|&(y0, _)| y0 <= *high);
            !(below > 0 && reach[below - 1] >= *low)
        })
        .map(|(line, _)| line)
        .collect()
}

/// Finds the tables of a page typed in a fixed font, which have no gap between their words to
/// find them by, and returns the tables and the lines that belong to none of them.
///
/// On the grid of a fixed font every character takes one cell, so a column of a table is the
/// cells that are blank on every row of the block of lines it sits in, two or more in a row,
/// which a single space of a sentence is not. A block of lines that run one under the other,
/// three rows or more, is a table when such a channel cuts every row between its first and its
/// last cut row in two or more cells, except a row that carries on a cell of the row above
/// inside the extent of that column, and when none of its lines holds a semicolon, a brace or a
/// backtick and no column of it opens with the same equals sign, colon, comment mark or other
/// sign that opens the tail of a line of code on every row. A row made only of dashes, equals
/// signs or underscores is a rule, which no channel reckons with and no table keeps. A block
/// lies between the rows where the step to the next row passes two of its usual steps, and its
/// rows that no channel cuts at either end are a title and a note. Its lines are cut at the
/// channels and read as the lines of any page whose words stand apart, and a line of such a
/// block that no table takes in is whole again. A page with prose in another font is left to
/// the gaps between its words.
pub(crate) fn detect(lines: Vec<Line>, leading: &Leading) -> (Vec<Table>, Vec<Panels>, Vec<Line>) {
    if !lines.iter().any(Line::typed) || has_prose(&lines) {
        return aligned::detect(lines, leading);
    }
    let plan = plan_for(&lines, leading);
    if plan.cuts.is_empty() && !plan.listed {
        return aligned::detect(lines, leading);
    }
    let done = cut_by(lines, &plan);
    let (mut tables, panels, left) = aligned::detect(done.cut, leading);
    drop_rules(&mut tables);
    let left = restore(left, done.originals, &done.held, &plan.blocks, leading)
        .into_iter()
        .chain(done.held.into_iter().map(|(_, line)| line))
        .chain(loose_rules(done.rules, &tables))
        .collect();
    (tables, panels, left)
}

#[cfg(test)]
#[path = "plain.test.rs"]
mod tests;
