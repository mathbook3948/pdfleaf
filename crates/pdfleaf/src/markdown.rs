use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use crate::footnote;
use crate::layout::Block;
use crate::layout::Inline;
use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Run;
use crate::layout::Script;
use crate::layout::Table;
use crate::layout::TextBlock;
use crate::layout::join_inline;
use crate::list::Kind;
use crate::list::Marker;
use crate::list::Nesting;
use crate::punctuation::is_punctuation;
use crate::punctuation::is_space;
use crate::work;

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
    y: f64,
    size: f64,
    text: Inline,
}

/// The numbers a page's links and footnotes are labeled from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Labels {
    pub(crate) link: usize,
    pub(crate) note: usize,
}

impl Default for Labels {
    fn default() -> Labels {
        Labels { link: 1, note: 1 }
    }
}

/// Renders the blocks of a page, already in reading order, as Markdown.
///
/// Footnote bodies of the page leave the flow and come back as `[^n]: text` definitions after
/// the content, and the references that cite them as `[^n]`. Links render in reference style,
/// numbered in the order each address is first used, with their definitions after the
/// footnotes. Both kinds of label start from `labels`. Returns the Markdown and the labels the
/// next page starts from.
pub(crate) fn render_from(blocks: &[Block], page: Rect, labels: Labels) -> (String, Labels) {
    let mut links = Links::new(labels.link);
    let resolved = footnote::resolve(blocks, page, labels.note);
    let blocks: &[Block] = &resolved.blocks;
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
    let mut above: Option<f64> = None;
    for (index, item) in items.iter().enumerate() {
        let placed = match item {
            Markup::Item(item) => {
                if above.is_some_and(|y| item.y > y) {
                    nesting.end();
                }
                above = Some(item.y);
                Some(nesting.place(item.kind, item.x, item.size))
            }
            _ => {
                nesting.end();
                above = None;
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
                out.push_str(&escape_closing_hashes(&render_inline(
                    text, false, &mut links,
                )));
            }
            Markup::Paragraph(text) => {
                let rendered = render_inline(text, true, &mut links);
                out.push_str(&escape_line_start(&rendered, 3));
            }
            Markup::Item(item) => {
                if let Some(placed) = placed {
                    out.push_str(&" ".repeat(placed.indent));
                    out.push_str(&placed.label);
                }
                let rendered = render_inline(&item.text, true, &mut links);
                let dashes = if item.kind == Kind::Bullet { 2 } else { 3 };
                out.push_str(&escape_line_start(&rendered, dashes));
            }
            Markup::Table(rows) => out.push_str(&render_table(rows, &mut links)),
        }
    }
    if !out.is_empty() {
        out.push('\n');
        for (label, text) in &resolved.definitions {
            let text = without_uniform_emphasis(text);
            out.push_str(&format!(
                "\n[^{label}]: {}\n",
                render_inline(&text, true, &mut links)
            ));
        }
        links.write_definitions(&mut out);
    }
    let next_note = resolved
        .definitions
        .last()
        .map_or(labels.note, |(label, _)| label + 1);
    (
        out,
        Labels {
            link: links.next_label(),
            note: next_note,
        },
    )
}

#[cfg(test)]
pub(crate) fn render(blocks: &[Block]) -> String {
    render_from(blocks, Rect::default(), Labels::default()).0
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

fn render_table(rows: &[Vec<Inline>], links: &mut Links) -> String {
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
        let rendered: Vec<String> = cells.iter().map(|cell| escape_cell(cell, links)).collect();
        lines.push(row(&mut rendered.into_iter()));
        if index == 0 {
            lines.push(row(&mut (0..columns).map(|_| "---".to_string())));
        }
    }
    lines.join("\n")
}

fn escape_cell(cell: &Inline, links: &mut Links) -> String {
    render_inline(cell, false, links).replace('|', "\\|")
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
        work::add(text.lines.len());
        let edge = |line: &Line| text.rect.x1.max(line.rect.x1);
        let mut open: Option<(Marker, f64)> = None;
        for (line_at, line) in text.lines.iter().enumerate() {
            if let Some(marker) = Marker::parse(&line.text) {
                let sibling = open.is_some_and(|(open, x)| {
                    crate::list::follows(&open, x, &marker, line.rect.x0, line.size)
                });
                let mid_sentence = marker.kind() != Kind::Bullet
                    && !sibling
                    && line_at > 0
                    && crate::list::continues_sentence(&text.lines[line_at - 1], line, edge(line));
                if mid_sentence {
                    continue;
                }
                open = Some((marker, line.rect.x0));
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
    work::add(block.lines.len());
    let mut open: Option<(Marker, &Line, bool)> = None;
    let mut above: Option<&Line> = None;
    for (line, marker) in block.lines.iter().zip(markers) {
        if let Some(marker) = marker {
            let alone = open.is_some()
                && pending.len() == 1
                && above.is_some_and(|above| {
                    above.is_full_before(line, block.rect.x1.max(line.rect.x1))
                });
            flush(&mut items, &mut pending, open.take());
            open = Some((*marker, line, alone));
        } else if let Some((_, first, alone)) = open
            && !above.is_some_and(|above| {
                let edge = block.rect.x1.max(line.rect.x1);
                crate::list::joins_item(first, above, line, edge, alone)
            })
        {
            flush(&mut items, &mut pending, open.take());
        }
        pending.push(line);
        above = Some(line);
    }
    flush(&mut items, &mut pending, open);
    items
}

fn flush(items: &mut Vec<Markup>, pending: &mut Vec<&Line>, open: Option<(Marker, &Line, bool)>) {
    if pending.is_empty() {
        return;
    }
    let text = join_inline(pending.iter().copied());
    pending.clear();
    match open {
        Some((marker, first, _)) => items.push(Markup::Item(Item {
            kind: marker.kind(),
            x: first.rect.x0,
            y: first.baseline,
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
        if before.script == after.script
            && matches!(before.script, Script::Superscript | Script::Subscript)
        {
            style.script = before.script;
        }
        if before.link == after.link {
            style.link = before.link;
        }
    }
    runs
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Emphasis {
        text: String,
        bold: bool,
        italic: bool,
    },
    Open,
    Close(usize),
    Script {
        text: String,
        raised: bool,
    },
    Note(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Space,
    Punctuation,
    Word,
    Unknown,
}

impl Edge {
    fn of(char: Option<char>) -> Edge {
        match char {
            None => Edge::Space,
            Some(char) if is_space(char) => Edge::Space,
            Some(char) if is_punctuation(char) => Edge::Punctuation,
            Some(char) if char.is_alphanumeric() => Edge::Word,
            Some(_) => Edge::Unknown,
        }
    }

    fn is_space_or_punctuation(self) -> bool {
        matches!(self, Edge::Space | Edge::Punctuation)
    }
}

struct Links {
    first: usize,
    urls: Vec<Arc<str>>,
    labels: HashMap<Arc<str>, usize>,
}

impl Links {
    fn new(first: usize) -> Links {
        Links {
            first,
            urls: Vec::new(),
            labels: HashMap::new(),
        }
    }

    fn label(&mut self, url: &Arc<str>) -> usize {
        if let Some(label) = self.labels.get(url) {
            return *label;
        }
        let label = self.next_label();
        self.urls.push(Arc::clone(url));
        self.labels.insert(Arc::clone(url), label);
        label
    }

    fn next_label(&self) -> usize {
        self.first + self.urls.len()
    }

    fn write_definitions(&self, out: &mut String) {
        if self.urls.is_empty() {
            return;
        }
        out.push('\n');
        for (offset, url) in self.urls.iter().enumerate() {
            out.push_str(&format!(
                "[{}]: {}\n",
                self.first + offset,
                destination(url)
            ));
        }
    }
}

fn render_inline(inline: &Inline, emphasis: bool, links: &mut Links) -> String {
    work::add(inline.runs.len() + inline.text.len());
    let mut merged = Inline::default();
    merged.append(&inline.text, &settled(inline, emphasis));
    let mut tokens = Vec::new();
    let mut start = 0;
    while start < merged.runs.len() {
        let link = &merged.runs[start].style.link;
        let end = merged.runs[start..]
            .iter()
            .position(|run| run.style.link != *link)
            .map_or(merged.runs.len(), |length| start + length);
        push_group(&mut tokens, &merged.text, &merged.runs[start..end], links);
        start = end;
    }
    write_tokens(tokens)
}

fn push_group(tokens: &mut Vec<Token>, text: &str, runs: &[Run], links: &mut Links) {
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
        return;
    };
    let Some(link) = &first.style.link else {
        for run in runs {
            push_piece(tokens, text, run, &run.range);
        }
        return;
    };
    let whole = &text[first.range.start..last.range.end];
    let lead = whole.len() - whole.trim_start().len();
    let core = whole.trim();
    if core.is_empty() {
        push_text(tokens, whole);
        return;
    }
    let core_start = first.range.start + lead;
    let core_end = core_start + core.len();
    push_text(tokens, &whole[..lead]);
    tokens.push(Token::Open);
    for run in runs {
        let range = run.range.start.max(core_start)..run.range.end.min(core_end);
        if range.start < range.end {
            push_piece(tokens, text, run, &range);
        }
    }
    tokens.push(Token::Close(links.label(link)));
    push_text(tokens, &whole[lead + core.len()..]);
}

fn push_text(tokens: &mut Vec<Token>, text: &str) {
    if !text.is_empty() {
        tokens.push(Token::Text(text.to_string()));
    }
}

fn push_piece(tokens: &mut Vec<Token>, text: &str, run: &Run, range: &Range<usize>) {
    let piece = &text[range.clone()];
    let core = piece.trim();
    if run.style.script != Script::Normal && !core.is_empty() {
        let lead = piece.len() - piece.trim_start().len();
        push_text(tokens, &piece[..lead]);
        tokens.push(match run.style.script {
            Script::Note(label) => Token::Note(label),
            script => Token::Script {
                text: escape_inline(core),
                raised: script == Script::Superscript,
            },
        });
        push_text(tokens, &piece[lead + core.len()..]);
        return;
    }
    let (bold, italic) = (run.style.bold, run.style.italic);
    if !(bold || italic) || !core.chars().any(char::is_alphanumeric) {
        push_text(tokens, &escape_inline(piece));
        return;
    }
    let lead = piece.len() - piece.trim_start().len();
    push_text(tokens, &piece[..lead]);
    tokens.push(Token::Emphasis {
        text: escape_inline(core),
        bold,
        italic,
    });
    push_text(tokens, &piece[lead + core.len()..]);
}

fn write_tokens(tokens: Vec<Token>) -> String {
    let tokens = move_edges(tokens);
    let html = html_marks(&tokens);
    let mut out = String::new();
    for (token, html) in tokens.iter().zip(html) {
        match token {
            Token::Text(text) => out.push_str(text),
            Token::Open => {
                if out.ends_with('!') {
                    out.pop();
                    out.push_str("\\!");
                }
                out.push('[');
            }
            Token::Close(label) => out.push_str(&format!("][{label}]")),
            Token::Script { text, raised } => {
                let tag = if *raised { "sup" } else { "sub" };
                out.push_str(&format!("<{tag}>{text}</{tag}>"));
            }
            Token::Note(label) => out.push_str(&format!("[^{label}]")),
            Token::Emphasis { text, bold, italic } => {
                let (open, close) = match (html, bold, italic) {
                    (false, true, true) => ("***", "***"),
                    (false, true, false) => ("**", "**"),
                    (false, false, _) => ("*", "*"),
                    (true, true, true) => ("<strong><em>", "</em></strong>"),
                    (true, true, false) => ("<strong>", "</strong>"),
                    (true, false, _) => ("<em>", "</em>"),
                };
                out.push_str(open);
                out.push_str(text);
                out.push_str(close);
            }
        }
    }
    out
}

fn units(text: &str) -> Vec<&str> {
    let mut units = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices();
    while let Some((index, char)) = chars.next() {
        let mut end = index + char.len_utf8();
        if char == '\\'
            && let Some((next, escaped)) = chars.next()
        {
            end = next + escaped.len_utf8();
        }
        units.push(&text[start..end]);
        start = end;
    }
    units
}

fn is_punctuation_unit(unit: &str) -> bool {
    unit.chars().next().is_some_and(is_punctuation)
}

fn opens(before: Option<char>, inside: Option<char>) -> bool {
    left_flanking(Edge::of(before), Edge::of(inside))
}

fn closes(inside: Option<char>, after: Option<char>) -> bool {
    right_flanking(Edge::of(inside), Edge::of(after))
}

fn move_edges(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut carry = String::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        if !carry.is_empty() {
            match token {
                Token::Text(text) => {
                    out.push(Token::Text(std::mem::take(&mut carry) + &text));
                    continue;
                }
                _ => out.push(Token::Text(std::mem::take(&mut carry))),
            }
        }
        let Token::Emphasis { text, bold, italic } = token else {
            out.push(token);
            continue;
        };
        let touches = |neighbor: Option<&Token>| matches!(neighbor, Some(Token::Emphasis { .. }));
        if touches(out.last()) || touches(tokens.peek()) {
            out.push(Token::Emphasis { text, bold, italic });
            continue;
        }
        let before = out.last().and_then(last_char);
        let after = tokens.peek().and_then(first_char);
        let parts = units(&text);
        let mut head = 0;
        let mut tail = parts.len();
        let mut open_ok = opens(before, text.chars().next());
        if !open_ok {
            let moved = parts
                .iter()
                .take_while(|unit| is_punctuation_unit(unit))
                .count();
            let inside = parts.get(moved).and_then(|unit| unit.chars().next());
            let outside = moved
                .checked_sub(1)
                .and_then(|last| parts[last].chars().next_back());
            if moved > 0 && opens(outside, inside) {
                head = moved;
                open_ok = true;
            }
        }
        let mut close_ok = closes(text.chars().next_back(), after);
        if !close_ok {
            let moved = parts[head..]
                .iter()
                .rev()
                .take_while(|unit| is_punctuation_unit(unit))
                .count();
            let inside = (parts.len() - moved)
                .checked_sub(1)
                .and_then(|last| parts[last].chars().next_back());
            let outside = parts
                .get(parts.len() - moved)
                .and_then(|unit| unit.chars().next());
            if moved > 0 && closes(inside, outside) {
                tail = parts.len() - moved;
                close_ok = true;
            }
        }
        if !(open_ok && close_ok) {
            head = 0;
            tail = parts.len();
        }
        if head > 0 {
            match out.last_mut() {
                Some(Token::Text(previous)) => previous.push_str(&parts[..head].concat()),
                _ => out.push(Token::Text(parts[..head].concat())),
            }
        }
        out.push(Token::Emphasis {
            text: parts[head..tail].concat(),
            bold,
            italic,
        });
        carry = parts[tail..].concat();
    }
    if !carry.is_empty() {
        out.push(Token::Text(carry));
    }
    out
}

fn html_marks(tokens: &[Token]) -> Vec<bool> {
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| {
            let Token::Emphasis { text, .. } = token else {
                return false;
            };
            let before = index.checked_sub(1).map(|before| &tokens[before]);
            let after = tokens.get(index + 1);
            let touches =
                |neighbor: Option<&Token>| matches!(neighbor, Some(Token::Emphasis { .. }));
            if touches(before) || touches(after) {
                return true;
            }
            let outside_before = Edge::of(before.and_then(last_char));
            let outside_after = Edge::of(after.and_then(first_char));
            let inside_first = Edge::of(text.chars().next());
            let inside_last = Edge::of(text.chars().next_back());
            !(left_flanking(outside_before, inside_first)
                && right_flanking(inside_last, outside_after))
        })
        .collect()
}

fn left_flanking(before: Edge, after: Edge) -> bool {
    if before == Edge::Unknown || after == Edge::Unknown {
        return false;
    }
    after != Edge::Space && (after != Edge::Punctuation || before.is_space_or_punctuation())
}

fn right_flanking(before: Edge, after: Edge) -> bool {
    if before == Edge::Unknown || after == Edge::Unknown {
        return false;
    }
    before != Edge::Space && (before != Edge::Punctuation || after.is_space_or_punctuation())
}

fn first_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next(),
        Token::Open | Token::Note(_) => Some('['),
        Token::Close(_) => Some(']'),
        Token::Script { .. } => Some('<'),
        Token::Emphasis { .. } => None,
    }
}

fn last_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next_back(),
        Token::Open => Some('['),
        Token::Close(_) | Token::Note(_) => Some(']'),
        Token::Script { .. } => Some('>'),
        Token::Emphasis { .. } => None,
    }
}

fn destination(url: &str) -> String {
    let mut cleaned = String::with_capacity(url.len());
    for (index, char) in url.char_indices() {
        let unsafe_char = matches!(char, '<' | '>' | '\\')
            || (char.is_control() || char.is_whitespace()) && char != ' ';
        if unsafe_char {
            let mut buffer = [0; 4];
            for byte in char.encode_utf8(&mut buffer).bytes() {
                cleaned.push_str(&format!("%{byte:02X}"));
            }
        } else {
            if char == '&' && starts_entity(&url[index + 1..]) {
                cleaned.push('\\');
            }
            cleaned.push(char);
        }
    }
    if cleaned.contains([' ', '(', ')']) {
        format!("<{cleaned}>")
    } else {
        cleaned
    }
}

fn starts_entity(after_ampersand: &str) -> bool {
    let name = after_ampersand.strip_prefix('#').unwrap_or(after_ampersand);
    name.find(|char: char| !char.is_ascii_alphanumeric())
        .is_some_and(|end| end > 0 && name[end..].starts_with(';'))
}

fn escape_inline(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for (index, char) in text.char_indices() {
        let entity = char == '&' && starts_entity(&text[index + 1..]);
        if matches!(char, '\\' | '*' | '_' | '`' | '<' | '[' | ']') || entity {
            escaped.push('\\');
        }
        escaped.push(char);
    }
    escaped
}

fn escape_line_start(text: &str, thematic_dashes: usize) -> String {
    let text = text.trim_start_matches([' ', '\t']);
    match structure_at_start(text, thematic_dashes) {
        Some(at) => format!("{}\\{}", &text[..at], &text[at..]),
        None => text.to_string(),
    }
}

fn structure_at_start(text: &str, thematic_dashes: usize) -> Option<usize> {
    let first = text.chars().next()?;
    let blank_after = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    match first {
        '#' | '>' | '|' | '=' => Some(0),
        '+' => blank_after(&text[1..]).then_some(0),
        '-' => {
            let thematic = text.chars().all(|char| matches!(char, '-' | ' ' | '\t'))
                && text.matches('-').count() >= thematic_dashes;
            (blank_after(&text[1..]) || thematic).then_some(0)
        }
        '~' => text.starts_with("~~~").then_some(0),
        '0'..='9' => {
            let digits = text.bytes().take_while(u8::is_ascii_digit).count();
            let rest = &text[digits..];
            (digits <= 9 && rest.starts_with(['.', ')']) && blank_after(&rest[1..]))
                .then_some(digits)
        }
        _ => None,
    }
}

fn escape_closing_hashes(text: &str) -> String {
    let body = text.trim_end_matches([' ', '\t']);
    let hashes = body.len() - body.trim_end_matches('#').len();
    let start = body.len() - hashes;
    let closes = hashes > 0 && (start == 0 || body[..start].ends_with([' ', '\t']));
    if closes {
        format!("{}\\{}", &text[..start], &text[start..])
    } else {
        text.to_string()
    }
}

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;

#[cfg(test)]
#[path = "markdown.literal.test.rs"]
mod literal;
