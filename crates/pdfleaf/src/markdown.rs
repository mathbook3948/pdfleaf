use std::ops::Range;

use crate::layout::Block;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Run;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::join_inline;
use crate::list::Kind;
use crate::list::Marker;
use crate::list::Nesting;

/// How much larger than the body size a block must be to read as a heading.
pub(crate) const HEADING_RATIO: f64 = 1.1;
const MAX_HEADING_LEVEL: usize = 6;
const MAX_HEADING_LINES: usize = 3;
const MAX_HEADING_CHARS: usize = 200;
const MAX_BOLD_HEADING_CHARS: usize = 80;
#[derive(Clone, Debug, PartialEq)]
enum Markup {
    Heading(usize, Inline),
    Paragraph(Inline),
    Item(Item),
    Table(Vec<Vec<Inline>>),
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    kind: Kind,
    x: f64,
    size: f64,
    text: Inline,
}

/// Renders blocks, already in reading order, as Markdown.
pub(crate) fn render(blocks: &[Block]) -> String {
    let levels = heading_levels(blocks);
    let mut markers = list_markers(blocks, &levels).into_iter();
    let mut items = Vec::new();
    for block in blocks {
        items.extend(block_markup(
            block,
            &levels,
            &markers.next().unwrap_or_default(),
        ));
    }
    let mut out = String::new();
    let mut nesting = Nesting::default();
    for (index, item) in items.iter().enumerate() {
        let placed = match item {
            Markup::Item(item) => Some(nesting.place(item.kind, item.x, item.size)),
            _ => {
                nesting.end();
                None
            }
        };
        if index > 0 {
            let tight = placed.as_ref().is_some_and(|placed| placed.tight);
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        match item {
            Markup::Heading(level, text) => {
                out.push_str(&"#".repeat(*level));
                out.push(' ');
                out.push_str(&render_inline(text, false));
            }
            Markup::Paragraph(text) => {
                out.push_str(&escape_line_start(&render_inline(text, true)));
            }
            Markup::Item(item) => {
                if let Some(placed) = placed {
                    out.push_str(&" ".repeat(placed.indent));
                    out.push_str(&placed.label);
                }
                out.push_str(&render_inline(&item.text, true));
            }
            Markup::Table(rows) => out.push_str(&render_table(rows)),
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The size that covers the most characters of a page, table text included.
pub(crate) fn body_size(blocks: &[Block]) -> f64 {
    let mut weights: Vec<(f64, usize)> = Vec::new();
    for line in blocks.iter().flat_map(Block::lines) {
        let size = (line.size * 2.0).round() / 2.0;
        let weight = line.text.chars().count();
        match weights.iter_mut().find(|(seen, _)| *seen == size) {
            Some((_, total)) => *total += weight,
            None => weights.push((size, weight)),
        }
    }
    weights
        .into_iter()
        .max_by_key(|(_, weight)| *weight)
        .map(|(size, _)| size)
        .unwrap_or(0.0)
}

fn render_table(rows: &[Vec<Inline>]) -> String {
    let columns = rows.first().map_or(0, Vec::len);
    let row = |cells: &mut dyn Iterator<Item = String>| {
        let cells: Vec<String> = cells
            .map(|cell| {
                if cell.is_empty() {
                    " ".to_string()
                } else {
                    format!(" {cell} ")
                }
            })
            .collect();
        format!("|{}|", cells.join("|"))
    };
    let mut lines: Vec<String> = Vec::with_capacity(rows.len() + 1);
    for (index, cells) in rows.iter().enumerate() {
        let rendered = cells.iter().map(escape_cell);
        lines.push(row(&mut rendered.into_iter()));
        if index == 0 {
            lines.push(row(&mut (0..columns).map(|_| "---".to_string())));
        }
    }
    lines.join("\n")
}

fn escape_cell(cell: &Inline) -> String {
    render_inline(cell, false).replace('|', "\\|")
}

fn block_markup(block: &Block, levels: &HeadingLevels, markers: &[Option<Marker>]) -> Vec<Markup> {
    match block {
        Block::Text(block) => text_markup(block, levels, markers),
        Block::Table(table) => table_markup(table),
    }
}

fn table_markup(table: &Table) -> Vec<Markup> {
    vec![Markup::Table(table.rows())]
}

fn list_markers(blocks: &[Block], levels: &HeadingLevels) -> Vec<Vec<Option<Marker>>> {
    let mut markers: Vec<Vec<Option<Marker>>> = blocks
        .iter()
        .map(|block| vec![None; block.as_text().map_or(0, |text| text.lines.len())])
        .collect();
    let mut places = Vec::new();
    let mut candidates = Vec::new();
    for (at, block) in blocks.iter().enumerate() {
        let Some(text) = block
            .as_text()
            .filter(|text| levels.level_of(text).is_none())
        else {
            continue;
        };
        for (line_at, line) in text.lines.iter().enumerate() {
            if let Some(marker) = Marker::parse(&line.text) {
                places.push((at, line_at));
                candidates.push((at, marker));
            }
        }
    }
    let keep = crate::list::confirmed(&candidates);
    for (((at, line_at), (_, marker)), keep) in places.into_iter().zip(candidates).zip(keep) {
        if keep {
            markers[at][line_at] = Some(marker);
        }
    }
    markers
}

fn text_markup(
    block: &TextBlock,
    levels: &HeadingLevels,
    markers: &[Option<Marker>],
) -> Vec<Markup> {
    if let Some(level) = levels.level_of(block) {
        return vec![Markup::Heading(level, join_inline(&block.lines))];
    }
    let mut items = Vec::new();
    let mut pending: Vec<&Line> = Vec::new();
    let mut open: Option<(Marker, &Line)> = None;
    for (line, marker) in block.lines.iter().zip(markers) {
        if let Some(marker) = marker {
            flush(&mut items, &mut pending, open.take());
            open = Some((*marker, line));
        } else if let Some((_, first)) = open
            && !crate::list::wraps_under(first.rect.x0, first.size, line.rect.x0)
        {
            flush(&mut items, &mut pending, open.take());
        }
        pending.push(line);
    }
    flush(&mut items, &mut pending, open);
    items
}

fn flush(items: &mut Vec<Markup>, pending: &mut Vec<&Line>, open: Option<(Marker, &Line)>) {
    if pending.is_empty() {
        return;
    }
    let text = join_inline(pending.iter().copied());
    pending.clear();
    match open {
        Some((marker, first)) => items.push(Markup::Item(Item {
            kind: marker.kind(),
            x: first.rect.x0,
            size: first.size,
            text: without_uniform_emphasis(&text.slice_from(marker.len())),
        })),
        None => items.push(Markup::Paragraph(without_uniform_emphasis(&text))),
    }
}

#[derive(Debug, Default)]
struct HeadingLevels {
    body: f64,
    by_size: Vec<f64>,
    bold_level: Option<usize>,
}

impl HeadingLevels {
    fn level_of(&self, block: &TextBlock) -> Option<usize> {
        let shape = heading_shape_against(block, self.body)?;
        match shape {
            HeadingShape::Larger(size) => {
                let rank = self.by_size.iter().position(|seen| *seen == size)?;
                Some((rank + 1).min(MAX_HEADING_LEVEL))
            }
            HeadingShape::Bold => self.bold_level,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum HeadingShape {
    Larger(f64),
    Bold,
}

fn heading_levels(blocks: &[Block]) -> HeadingLevels {
    let body = body_size(blocks);
    if body <= 0.0 {
        return HeadingLevels::default();
    }
    let mut by_size: Vec<f64> = Vec::new();
    let mut has_bold = false;
    for block in blocks.iter().filter_map(Block::as_text) {
        match heading_shape_against(block, body) {
            Some(HeadingShape::Larger(size)) => {
                if !by_size.contains(&size) {
                    by_size.push(size);
                }
            }
            Some(HeadingShape::Bold) => has_bold = true,
            None => {}
        }
    }
    by_size.sort_by(|a, b| b.total_cmp(a));
    let bold_level = has_bold.then(|| (by_size.len() + 1).min(MAX_HEADING_LEVEL));
    HeadingLevels {
        body,
        by_size,
        bold_level,
    }
}

fn rounded_size(block: &TextBlock) -> f64 {
    let size = crate::layout::median(block.lines.iter().map(|line| line.size));
    (size * 2.0).round() / 2.0
}

fn heading_shape_against(block: &TextBlock, body: f64) -> Option<HeadingShape> {
    let text_len: usize = block
        .lines
        .iter()
        .map(|line| line.text.chars().count())
        .sum();
    if block.lines.len() > MAX_HEADING_LINES || text_len > MAX_HEADING_CHARS {
        return None;
    }
    if body <= 0.0 {
        return None;
    }
    let ends_a_sentence = block
        .lines
        .last()
        .is_some_and(|line| line.text.ends_with(['.', ',', ';']));
    if ends_a_sentence {
        return None;
    }
    let size = rounded_size(block);
    if size / body >= HEADING_RATIO {
        return Some(HeadingShape::Larger(size));
    }
    let bold = block.lines.iter().all(|line| line.font.bold);
    let single = block.lines.len() == 1;
    (bold && single && text_len <= MAX_BOLD_HEADING_CHARS && size >= body)
        .then_some(HeadingShape::Bold)
}

fn starts_like_a_numbered_item(text: &str) -> bool {
    let Some((head, _)) = text.split_once(' ') else {
        return false;
    };
    let Some(number) = head.strip_suffix('.').or_else(|| head.strip_suffix(')')) else {
        return false;
    };
    !number.is_empty() && number.chars().all(|char| char.is_ascii_digit())
}

fn without_uniform_emphasis(inline: &Inline) -> Inline {
    let words: Vec<&Run> = inline
        .runs
        .iter()
        .filter(|run| !inline.text[run.range.clone()].trim().is_empty())
        .collect();
    let all_bold = !words.is_empty() && words.iter().all(|run| run.style.bold);
    let all_italic = !words.is_empty() && words.iter().all(|run| run.style.italic);
    let runs: Vec<Run> = inline
        .runs
        .iter()
        .map(|run| {
            let mut run = run.clone();
            run.style.bold &= !all_bold;
            run.style.italic &= !all_italic;
            run
        })
        .collect();
    let mut plain = Inline::default();
    plain.append(&inline.text, &runs);
    plain
}

fn settled(inline: &Inline, emphasis: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = inline.runs.clone();
    for run in &mut runs {
        if !emphasis {
            run.style.bold = false;
            run.style.italic = false;
        }
    }
    for index in 1..runs.len().saturating_sub(1) {
        if !inline.text[runs[index].range.clone()].trim().is_empty() {
            continue;
        }
        let (before, after) = (runs[index - 1].style.clone(), runs[index + 1].style.clone());
        let style = &mut runs[index].style;
        if before.bold == after.bold {
            style.bold = before.bold;
        }
        if before.italic == after.italic {
            style.italic = before.italic;
        }
        if before.link == after.link {
            style.link = before.link;
        }
    }
    runs
}

fn render_inline(inline: &Inline, emphasis: bool) -> String {
    let mut merged = Inline::default();
    merged.append(&inline.text, &settled(inline, emphasis));
    let mut out = String::with_capacity(merged.text.len());
    let mut start = 0;
    while start < merged.runs.len() {
        let link = &merged.runs[start].style.link;
        let end = merged.runs[start..]
            .iter()
            .position(|run| run.style.link != *link)
            .map_or(merged.runs.len(), |length| start + length);
        out.push_str(&render_group(&merged.text, &merged.runs[start..end]));
        start = end;
    }
    out
}

fn render_group(text: &str, runs: &[Run]) -> String {
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
        return String::new();
    };
    let Some(link) = &first.style.link else {
        return runs
            .iter()
            .map(|run| render_piece(text, run, &run.range))
            .collect();
    };
    let whole = &text[first.range.start..last.range.end];
    let lead = whole.len() - whole.trim_start().len();
    let core = whole.trim();
    if core.is_empty() {
        return whole.to_string();
    }
    let core_start = first.range.start + lead;
    let core_end = core_start + core.len();
    let inner: String = runs
        .iter()
        .filter_map(|run| {
            let range = run.range.start.max(core_start)..run.range.end.min(core_end);
            (range.start < range.end).then(|| render_piece(text, run, &range))
        })
        .collect();
    format!(
        "{}[{inner}]({}){}",
        &whole[..lead],
        destination(link),
        &whole[lead + core.len()..]
    )
}

fn render_piece(text: &str, run: &Run, range: &Range<usize>) -> String {
    let piece = &text[range.clone()];
    let core = piece.trim();
    let marks = match (run.style.bold, run.style.italic) {
        (true, true) => "***",
        (true, false) => "**",
        (false, true) => "*",
        (false, false) => "",
    };
    if marks.is_empty() || !core.chars().any(char::is_alphanumeric) {
        return escape_inline(piece);
    }
    let lead = piece.len() - piece.trim_start().len();
    format!(
        "{}{marks}{}{marks}{}",
        &piece[..lead],
        escape_inline(core),
        &piece[lead + core.len()..]
    )
}

fn destination(url: &str) -> String {
    let mut cleaned = String::with_capacity(url.len());
    for char in url.chars() {
        let unsafe_char = matches!(char, '<' | '>' | '\\')
            || (char.is_control() || char.is_whitespace()) && char != ' ';
        if unsafe_char {
            let mut buffer = [0; 4];
            for byte in char.encode_utf8(&mut buffer).bytes() {
                cleaned.push_str(&format!("%{byte:02X}"));
            }
        } else {
            cleaned.push(char);
        }
    }
    if cleaned.contains([' ', '(', ')']) {
        format!("<{cleaned}>")
    } else {
        cleaned
    }
}

fn escape_inline(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for char in text.chars() {
        if matches!(char, '\\' | '*' | '`' | '<' | '[' | ']') {
            escaped.push('\\');
        }
        escaped.push(char);
    }
    escaped
}

fn escape_line_start(text: &str) -> String {
    let numbered = starts_like_a_numbered_item(text);
    if numbered && let Some(position) = text.find(['.', ')']) {
        let (number, rest) = text.split_at(position);
        return format!("{number}\\{rest}");
    }
    let starts_structure =
        text.starts_with(['#', '>', '|', '=']) || text.starts_with("- ") || text.starts_with("+ ");
    if starts_structure {
        format!("\\{text}")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;
