use crate::layout::Block;
use crate::layout::Line;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::join_lines;

/// How much larger than the body size a block must be to read as a heading.
pub(crate) const HEADING_RATIO: f64 = 1.1;
const MAX_HEADING_LEVEL: usize = 6;
const MAX_HEADING_LINES: usize = 3;
const MAX_HEADING_CHARS: usize = 200;
const MAX_BOLD_HEADING_CHARS: usize = 80;
const BULLETS: [char; 9] = [
    '\u{2022}', '\u{25CF}', '\u{25AA}', '\u{25E6}', '\u{2023}', '\u{2219}', '\u{00B7}', '-', '*',
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Markup {
    Heading(usize, String),
    Paragraph(String),
    Bullet(String, String),
    Table(Vec<Vec<String>>),
}

/// Renders blocks, already in reading order, as Markdown.
pub(crate) fn render(blocks: &[Block]) -> String {
    let levels = heading_levels(blocks);
    let mut items = Vec::new();
    for block in blocks {
        items.extend(block_markup(block, &levels));
    }
    let mut out = String::new();
    let mut previous: Option<&Markup> = None;
    for item in &items {
        if previous.is_some() {
            let tight = matches!(
                (previous, item),
                (Some(Markup::Bullet(before, _)), Markup::Bullet(marker, _))
                    if is_numbered(before) == is_numbered(marker)
            );
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        match item {
            Markup::Heading(level, text) => {
                out.push_str(&"#".repeat(*level));
                out.push(' ');
                out.push_str(&escape_inline(text));
            }
            Markup::Paragraph(text) => out.push_str(&escape_line_start(&escape_inline(text))),
            Markup::Bullet(marker, text) => {
                out.push_str(marker);
                out.push(' ');
                out.push_str(&escape_inline(text));
            }
            Markup::Table(rows) => out.push_str(&render_table(rows)),
        }
        previous = Some(item);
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

fn render_table(rows: &[Vec<String>]) -> String {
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
        let escaped = cells.iter().map(|cell| escape_cell(cell));
        lines.push(row(&mut escaped.into_iter()));
        if index == 0 {
            lines.push(row(&mut (0..columns).map(|_| "---".to_string())));
        }
    }
    lines.join("\n")
}

fn escape_cell(text: &str) -> String {
    escape_inline(text).replace('|', "\\|")
}

fn block_markup(block: &Block, levels: &HeadingLevels) -> Vec<Markup> {
    match block {
        Block::Text(block) => text_markup(block, levels),
        Block::Table(table) => table_markup(table),
    }
}

fn table_markup(table: &Table) -> Vec<Markup> {
    vec![Markup::Table(table.rows())]
}

fn text_markup(block: &TextBlock, levels: &HeadingLevels) -> Vec<Markup> {
    if let Some(level) = levels.level_of(block) {
        return vec![Markup::Heading(level, join_lines(&block.lines))];
    }
    let mut items = Vec::new();
    let mut pending: Vec<&Line> = Vec::new();
    let mut marker: Option<String> = None;
    for line in &block.lines {
        if let Some((found, _)) = list_marker(&line.text) {
            flush(&mut items, &mut pending, marker.take());
            marker = Some(found);
        }
        pending.push(line);
    }
    flush(&mut items, &mut pending, marker);
    items
}

fn flush(items: &mut Vec<Markup>, pending: &mut Vec<&Line>, marker: Option<String>) {
    if pending.is_empty() {
        return;
    }
    let text = join_lines(pending.iter().copied());
    pending.clear();
    match marker {
        Some(marker) => {
            let rest = list_marker(&text).map(|(_, rest)| rest).unwrap_or_default();
            items.push(Markup::Bullet(marker, rest));
        }
        None => items.push(Markup::Paragraph(text)),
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

fn list_marker(text: &str) -> Option<(String, String)> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if BULLETS.contains(&first) {
        let rest = chars.as_str();
        if rest.starts_with(' ') {
            return Some(("-".to_string(), rest.trim_start().to_string()));
        }
        return None;
    }
    let (head, rest) = text.split_once(' ')?;
    let number = head.strip_suffix('.').or_else(|| head.strip_suffix(')'))?;
    let is_number =
        !number.is_empty() && number.len() <= 3 && number.chars().all(|char| char.is_ascii_digit());
    is_number.then(|| (format!("{number}."), rest.trim_start().to_string()))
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

fn is_numbered(marker: &str) -> bool {
    marker != "-"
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
