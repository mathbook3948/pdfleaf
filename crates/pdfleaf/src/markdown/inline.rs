use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::Rendered;
use super::Slot;
use super::emphasis::settled;
use crate::escape::Edge;
use crate::escape::escape_with_ends;
use crate::escape::left_flanking;
use crate::escape::right_flanking;
use crate::layout::Inline;
use crate::layout::Run;
use crate::layout::Script;
use crate::punctuation::is_punctuation;
use crate::work;

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Emphasis {
        text: String,
        bold: bool,
        italic: bool,
        struck: bool,
    },
    Code {
        text: String,
        bold: bool,
        italic: bool,
    },
    Open,
    Close(Arc<str>),
    Script {
        text: String,
        raised: bool,
    },
    Note(usize),
}

/// The numbers the links of pages are labeled with, in the order each address is first used on a
/// page.
pub(crate) struct Links {
    first: usize,
    urls: Vec<Arc<str>>,
    labels: HashMap<Arc<str>, usize>,
}

impl Links {
    /// The numbers of a page, from `first`.
    pub(crate) fn new(first: usize) -> Links {
        Links {
            first,
            urls: Vec::new(),
            labels: HashMap::new(),
        }
    }

    pub(super) fn label(&mut self, url: &Arc<str>) -> usize {
        if let Some(label) = self.labels.get(url) {
            return *label;
        }
        let label = self.next_label();
        self.urls.push(Arc::clone(url));
        self.labels.insert(Arc::clone(url), label);
        label
    }

    /// The number the next page starts from.
    pub(crate) fn next_label(&self) -> usize {
        self.first + self.urls.len()
    }

    pub(super) fn write_definitions(&self, out: &mut String) {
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

pub(super) fn render_inline(inline: &Inline, emphasis: bool) -> Rendered {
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
        push_group(&mut tokens, &merged.text, &merged.runs[start..end]);
        start = end;
    }
    write_tokens(tokens, emphasis)
}

fn push_group(tokens: &mut Vec<Token>, text: &str, runs: &[Run]) {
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
    tokens.push(Token::Close(Arc::clone(link)));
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
                text: core.to_string(),
                raised: script == Script::Superscript,
            },
        });
        push_text(tokens, &piece[lead + core.len()..]);
        return;
    }
    if run.style.code && core.chars().any(char::is_alphabetic) {
        let lead = piece.len() - piece.trim_start().len();
        push_text(tokens, &piece[..lead]);
        match tokens.last_mut() {
            Some(Token::Code { text, bold, italic }) if lead == 0 => {
                text.push_str(core);
                *bold &= run.style.bold;
                *italic &= run.style.italic;
            }
            _ => tokens.push(Token::Code {
                text: core.to_string(),
                bold: run.style.bold,
                italic: run.style.italic,
            }),
        }
        push_text(tokens, &piece[lead + core.len()..]);
        return;
    }
    let (bold, italic, struck) = (run.style.bold, run.style.italic, run.style.struck);
    if !(bold || italic || struck) || !core.chars().any(char::is_alphanumeric) {
        push_text(tokens, piece);
        return;
    }
    let lead = piece.len() - piece.trim_start().len();
    push_text(tokens, &piece[..lead]);
    tokens.push(Token::Emphasis {
        text: core.to_string(),
        bold,
        italic,
        struck,
    });
    push_text(tokens, &piece[lead + core.len()..]);
}

fn write_tokens(tokens: Vec<Token>, flowing: bool) -> Rendered {
    let tokens = move_edges(tokens);
    let html = html_marks(&tokens);
    let mut pieces: Vec<(String, bool)> = Vec::with_capacity(tokens.len() * 2);
    let mut slots: Vec<(usize, Slot)> = Vec::new();
    let mut spans: Vec<(usize, String)> = Vec::new();
    for (token, html) in tokens.into_iter().zip(html) {
        match token {
            Token::Text(text) => pieces.push((text, false)),
            Token::Code { text, bold, italic } => {
                let (stand_in, span) = code_span(&text);
                let (open, close) = delimiters(html, bold, italic);
                pieces.push((open.to_string(), true));
                spans.push((pieces.len(), span));
                pieces.push((stand_in, true));
                pieces.push((close.to_string(), true));
            }
            Token::Open => pieces.push(("[".to_string(), true)),
            Token::Close(url) => {
                pieces.push(("][".to_string(), true));
                slots.push((pieces.len(), Slot::Link(url)));
                pieces.push(("]".to_string(), true));
            }
            Token::Script { text, raised } => {
                let tag = if raised { "sup" } else { "sub" };
                pieces.push((format!("<{tag}>"), true));
                pieces.push((text, false));
                pieces.push((format!("</{tag}>"), true));
            }
            Token::Note(label) => {
                pieces.push(("[^".to_string(), true));
                slots.push((pieces.len(), Slot::Note(label)));
                pieces.push(("]".to_string(), true));
            }
            Token::Emphasis {
                text,
                bold,
                italic,
                struck,
            } => {
                let (open, close) = delimiters(html, bold, italic);
                let (open, close) = match (struck, html) {
                    (false, _) => (open.to_string(), close.to_string()),
                    (true, false) => (format!("~~{open}"), format!("{close}~~")),
                    (true, true) => (format!("<del>{open}"), format!("{close}</del>")),
                };
                pieces.push((open, true));
                pieces.push((text, false));
                pieces.push((close, true));
            }
        }
    }
    let (text, ends) = escape_with_ends(
        pieces.iter().map(|(text, syntax)| (text.as_str(), *syntax)),
        flowing,
    );
    let (text, ends) = fill_spans(text, ends, &spans);
    let slots = slots
        .into_iter()
        .map(|(after, slot)| (after.checked_sub(1).map_or(0, |last| ends[last]), slot))
        .collect();
    Rendered { text, slots }
}

fn delimiters(html: bool, bold: bool, italic: bool) -> (&'static str, &'static str) {
    match (html, bold, italic) {
        (_, false, false) => ("", ""),
        (false, true, true) => ("***", "***"),
        (false, true, false) => ("**", "**"),
        (false, false, _) => ("*", "*"),
        (true, true, true) => ("<strong><em>", "</em></strong>"),
        (true, true, false) => ("<strong>", "</strong>"),
        (true, false, _) => ("<em>", "</em>"),
    }
}

fn code_span(text: &str) -> (String, String) {
    let mut lengths: Vec<usize> = Vec::new();
    let mut run = 0;
    for char in text.chars().chain(std::iter::once(' ')) {
        match char == '`' {
            true => run += 1,
            false => {
                if run > 0 && !lengths.contains(&run) {
                    lengths.push(run);
                }
                run = 0;
            }
        }
    }
    let fence = "`".repeat(lengths.iter().max().map_or(1, |longest| longest + 1));
    let content = match text.starts_with('`') || text.ends_with('`') {
        true => format!(" {text} "),
        false => text.to_string(),
    };
    let mut stand_in = fence.clone();
    for length in lengths {
        stand_in.push(' ');
        stand_in.push_str(&"`".repeat(length));
    }
    stand_in.push(' ');
    stand_in.push_str(&fence);
    (stand_in, format!("{fence}{content}{fence}"))
}

fn fill_spans(text: String, ends: Vec<usize>, spans: &[(usize, String)]) -> (String, Vec<usize>) {
    if spans.is_empty() {
        return (text, ends);
    }
    let mut out =
        String::with_capacity(text.len() + spans.iter().map(|span| span.1.len()).sum::<usize>());
    let mut shifted = Vec::with_capacity(ends.len());
    let mut copied = 0;
    let mut added: isize = 0;
    let mut next = spans.iter().peekable();
    for (index, end) in ends.iter().enumerate() {
        if let Some((_, span)) = next.next_if(|span| span.0 == index) {
            let start = index.checked_sub(1).map_or(0, |before| ends[before]);
            out.push_str(&text[copied..start]);
            out.push_str(span);
            copied = *end;
            added += span.len() as isize - (*end - start) as isize;
        }
        shifted.push(end.saturating_add_signed(added));
    }
    out.push_str(&text[copied..]);
    (out, shifted)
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
        let Token::Emphasis {
            text,
            bold,
            italic,
            struck,
        } = token
        else {
            out.push(token);
            continue;
        };
        let touches = |neighbor: Option<&Token>| neighbor.is_some_and(is_emphasized);
        if touches(out.last()) || touches(tokens.peek()) {
            out.push(Token::Emphasis {
                text,
                bold,
                italic,
                struck,
            });
            continue;
        }
        let before = out.last().and_then(last_char);
        let after = tokens.peek().and_then(first_char);
        let parts: Vec<char> = text.chars().collect();
        let mut head = 0;
        let mut tail = parts.len();
        let mut open_ok = opens(before, text.chars().next());
        if !open_ok {
            let moved = parts
                .iter()
                .take_while(|char| is_punctuation(**char))
                .count();
            let inside = parts.get(moved).copied();
            let outside = moved.checked_sub(1).map(|last| parts[last]);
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
                .take_while(|char| is_punctuation(**char))
                .count();
            let inside = (parts.len() - moved).checked_sub(1).map(|last| parts[last]);
            let outside = parts.get(parts.len() - moved).copied();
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
                Some(Token::Text(previous)) => previous.extend(&parts[..head]),
                _ => out.push(Token::Text(parts[..head].iter().collect())),
            }
        }
        out.push(Token::Emphasis {
            text: parts[head..tail].iter().collect(),
            bold,
            italic,
            struck,
        });
        carry = parts[tail..].iter().collect();
    }
    if !carry.is_empty() {
        out.push(Token::Text(carry));
    }
    out
}

fn is_emphasized(token: &Token) -> bool {
    match token {
        Token::Emphasis { .. } => true,
        Token::Code { bold, italic, .. } => *bold || *italic,
        _ => false,
    }
}

fn html_marks(tokens: &[Token]) -> Vec<bool> {
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| {
            let (inside_first, inside_last) = match token {
                Token::Emphasis { text, .. } => (text.chars().next(), text.chars().next_back()),
                Token::Code { .. } if is_emphasized(token) => (Some('`'), Some('`')),
                _ => return false,
            };
            let before = index.checked_sub(1).map(|before| &tokens[before]);
            let after = tokens.get(index + 1);
            let touches = |neighbor: Option<&Token>| neighbor.is_some_and(is_emphasized);
            if touches(before) || touches(after) {
                return true;
            }
            let outside_before = Edge::of(before.and_then(last_char));
            let outside_after = Edge::of(after.and_then(first_char));
            !(left_flanking(outside_before, Edge::of(inside_first))
                && right_flanking(Edge::of(inside_last), outside_after))
        })
        .collect()
}

fn first_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next(),
        Token::Code { .. } => Some('`'),
        Token::Open | Token::Note(_) => Some('['),
        Token::Close(_) => Some(']'),
        Token::Script { .. } => Some('<'),
        Token::Emphasis { .. } => None,
    }
}

fn last_char(token: &Token) -> Option<char> {
    match token {
        Token::Text(text) => text.chars().next_back(),
        Token::Code { .. } => Some('`'),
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
