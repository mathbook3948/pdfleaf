use super::tests::body;
use super::tests::heading_of;
use super::tests::lines_block;
use super::tests::table_of;
use super::tests::text_block;
use super::*;
use crate::layout::Style;

const SEED: u64 = 0x9e37_79b9_7f4a_7c15;
const RANDOM_CASES: usize = 3000;
const EMPHASIS_CASES: usize = 400;

const PIECES: &[&str] = &[
    "!",
    "\"",
    "#",
    "$",
    "%",
    "&",
    "'",
    "(",
    ")",
    "*",
    "+",
    ",",
    "-",
    ".",
    "/",
    ":",
    ";",
    "<",
    "=",
    ">",
    "?",
    "@",
    "[",
    "\\",
    "]",
    "^",
    "_",
    "`",
    "{",
    "|",
    "}",
    "~",
    "a",
    "b",
    "Z",
    "x1",
    "7",
    "9",
    " ",
    " ",
    "\u{a0}",
    "\u{3000}",
    "\u{2003}",
    "\t",
    "\u{300c}",
    "\u{300d}",
    "\u{3001}",
    "\u{3002}",
    "\u{201c}",
    "\u{201d}",
    "\u{2018}",
    "\u{2019}",
    "\u{ab}",
    "\u{bb}",
    "\u{a9}",
    "\u{20ac}",
    "\u{2192}",
    "\u{e9}",
    "\u{4e2d}",
    "\u{6587}",
    "\u{200b}",
    "&amp;",
    "&#35;",
    "&#x41;",
    "&copy",
    "1.",
    "1)",
    "- ",
    "# ",
    "```",
    "~~~",
    "~~",
    "~a~",
    "a~b",
    "***",
    "___",
    "===",
    "---",
    "<http://x.y>",
    "[a]: b",
    "\\\\",
    "www.x.test",
    "![a](b)",
    "<b>",
    "\\*",
    "C#",
    "##",
    "#b79",
    "#######",
    "####### a",
    "#\ta",
    "[24]",
    "[1]",
    "[ 7 ]",
    "[07]",
    "[a b]",
    "[x]",
    "[ ]",
    "[^1]",
    "[^24]",
    "[^a]",
    "[^01]",
    "[a][24]",
    "[24][]",
    "[[a]]",
    "[a](b)",
    "[a][b]",
    "] [",
    "js_Array_set",
    "snake_case_name",
    "_a_",
    "*a*",
    "a*b*c",
    "(*)",
    "a < b",
    "x<=y",
    "<1@x.y>",
    "<a b>",
    "a<b>c",
    "</b>",
    "<!-- x",
    "`a`",
    "a`b`",
    "``a``",
    "a ` b",
    "&lt",
    "&#x;",
    "\\_",
];

const NEIGHBORS: &[&str] = &[
    "", " ", "a", "\u{300c}", "\u{3002}", "\u{201c}", "\u{a0}", "(", ")", "*", "\u{200b}",
];

struct Rng(u64);

impl Rng {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

fn generated() -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for first in PIECES {
        texts.push((*first).to_string());
        for second in PIECES {
            texts.push(format!("{first}{second}"));
        }
    }
    let mut rng = Rng(SEED);
    for _ in 0..RANDOM_CASES {
        let count = 1 + rng.below(8);
        texts.push(
            (0..count)
                .map(|_| PIECES[rng.below(PIECES.len())])
                .collect(),
        );
    }
    let mut seen = std::collections::HashSet::new();
    texts
        .into_iter()
        .map(|text| text.trim_matches([' ', '\t']).to_string())
        .filter(|text| !text.is_empty() && seen.insert(text.clone()))
        .collect()
}

fn entity_follows(rest: &str) -> bool {
    let counted = |digits: &str, radix: u32, limit: usize| {
        let count = digits
            .chars()
            .take_while(|char| char.is_digit(radix))
            .count();
        (1..=limit).contains(&count) && digits[count..].starts_with(';')
    };
    if let Some(hex) = rest.strip_prefix("#x").or_else(|| rest.strip_prefix("#X")) {
        return counted(hex, 16, 6);
    }
    if let Some(decimal) = rest.strip_prefix('#') {
        return counted(decimal, 10, 7);
    }
    let end = rest
        .find(|char: char| !char.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    rest.starts_with(|char: char| char.is_ascii_alphabetic()) && rest[end..].starts_with(';')
}

const SYNTAX_OPEN: char = '\u{E001}';
const SYNTAX_CLOSE: char = '\u{E002}';
const SYNTAX_MARK: char = '\u{E003}';

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Punctuation,
    Word,
}

fn class_of(char: Option<char>) -> Class {
    match char {
        None => Class::Space,
        Some(char) if crate::punctuation::is_space(char) => Class::Space,
        Some(char)
            if crate::punctuation::is_punctuation(char)
                || ('\u{E000}'..='\u{E0FF}').contains(&char) =>
        {
            Class::Punctuation
        }
        Some(_) => Class::Word,
    }
}

fn decode(rendered: &str) -> Vec<(char, bool)> {
    let mut cells = Vec::new();
    let mut chars = rendered.chars().peekable();
    while let Some(char) = chars.next() {
        match chars.peek() {
            Some(next) if char == '\\' && next.is_ascii_punctuation() => {
                cells.push((*next, true));
                chars.next();
            }
            _ => cells.push((char, false)),
        }
    }
    cells
}

fn is_label_number(inside: &[(char, bool)]) -> bool {
    let text: String = inside.iter().map(|(char, _)| *char).collect();
    let text = text.trim_matches([' ', '\t']);
    text.starts_with(|char: char| ('1'..='9').contains(&char))
        && text.chars().all(|char| char.is_ascii_digit())
}

fn bracket_pair_reads_as_syntax(cells: &[(char, bool)], open: usize, close: usize) -> bool {
    let next = cells.get(close + 1).map(|cell| cell.0);
    let starts_line = cells[..open]
        .iter()
        .all(|cell| matches!(cell.0, ' ' | '\t') && !cell.1);
    let inside = &cells[open + 1..close];
    next == Some('(')
        || is_label_number(inside)
        || inside.first().is_some_and(|cell| cell.0 == '^')
        || starts_line && (next == Some(':') || matches!(inside, [(' ' | 'x' | 'X', _)]))
}

fn literal(rendered: &str) -> Option<String> {
    let cells = decode(rendered);
    let chars: Vec<char> = cells.iter().map(|cell| cell.0).collect();
    let closes = |from: usize| {
        cells[from..]
            .iter()
            .any(|cell| !cell.1 && matches!(cell.0, ']' | SYNTAX_CLOSE))
    };
    for at in 1..cells.len() {
        let opens = matches!(cells[at - 1], ('[', false) | (SYNTAX_OPEN, _));
        if opens && cells[at] == ('^', false) && closes(at) {
            return None;
        }
    }
    let mut brackets: Vec<usize> = Vec::new();
    let mut backtick_runs: Vec<(usize, bool)> = Vec::new();
    let mut tilde_runs: Vec<(bool, bool)> = Vec::new();
    let mut emphasis_runs: Vec<(char, bool, bool)> = Vec::new();
    let mut beside_emphasis = false;
    let mut markup = crate::html::Markup::new(&chars);
    let mut index = 0;
    while index < cells.len() {
        let (char, escaped) = cells[index];
        if escaped {
            if char == '`' {
                backtick_runs.push((1, true));
            }
            index += 1;
            continue;
        }
        let run = cells[index..]
            .iter()
            .take_while(|cell| cell.0 == char && !cell.1)
            .count();
        let before = index.checked_sub(1).map(|before| chars[before]);
        let after = chars.get(index + run).copied();
        match char {
            '*' | '_' => {
                let (left, right) = (
                    class_of(after) != Class::Space
                        && (class_of(after) != Class::Punctuation
                            || class_of(before) != Class::Word),
                    class_of(before) != Class::Space
                        && (class_of(before) != Class::Punctuation
                            || class_of(after) != Class::Word),
                );
                let (opens, closes) = if char == '*' {
                    (left, right)
                } else {
                    (
                        left && (!right || class_of(before) == Class::Punctuation),
                        right && (!left || class_of(after) == Class::Punctuation),
                    )
                };
                emphasis_runs.push((char, opens, closes));
            }
            '`' => backtick_runs.push((run, false)),
            '~' => {
                let emphasis = |char: Option<char>| matches!(char, Some('*' | '_'));
                let (emphasis_before, emphasis_after) = (emphasis(before), emphasis(after));
                let (before, after) = (class_of(before), class_of(after));
                let opens =
                    after != Class::Space && (after != Class::Punctuation || before != Class::Word);
                let closes = before != Class::Space
                    && (before != Class::Punctuation || after != Class::Word);
                beside_emphasis |= opens && emphasis_after || closes && emphasis_before;
                tilde_runs.push((opens, closes));
            }
            '<' => {
                let starts_line = cells[..index]
                    .iter()
                    .all(|cell| matches!(cell.0, ' ' | '\t') && !cell.1);
                if markup.starts_inline(index) || starts_line && markup.starts_block(index) {
                    return None;
                }
            }
            '&' => {
                let rest: String = chars[index + 1..].iter().collect();
                if entity_follows(&rest) {
                    return None;
                }
            }
            '!' => {
                if after == Some(SYNTAX_OPEN) {
                    return None;
                }
            }
            SYNTAX_OPEN => brackets.push(index),
            SYNTAX_CLOSE => {
                if brackets
                    .pop()
                    .is_some_and(|open| chars[open] != SYNTAX_OPEN)
                {
                    return None;
                }
            }
            '[' => brackets.push(index),
            ']' => match brackets.last().copied() {
                None => {}
                Some(open) if chars[open] == SYNTAX_OPEN => return None,
                Some(open) => {
                    brackets.pop();
                    if bracket_pair_reads_as_syntax(&cells, open, index) {
                        return None;
                    }
                }
            },
            _ => {}
        }
        index += if matches!(
            char,
            '[' | ']' | '<' | '!' | '&' | SYNTAX_OPEN | SYNTAX_CLOSE
        ) {
            1
        } else {
            run
        };
    }
    for (position, (delimiter, opens, _)) in emphasis_runs.iter().enumerate() {
        let closes_later = emphasis_runs[position + 1..]
            .iter()
            .any(|(other, _, closes)| other == delimiter && *closes);
        if *opens && closes_later {
            return None;
        }
    }
    if beside_emphasis && tilde_runs.len() > 1 {
        return None;
    }
    for (position, (opens, _)) in tilde_runs.iter().enumerate() {
        if *opens && tilde_runs[position + 1..].iter().any(|(_, closes)| *closes) {
            return None;
        }
    }
    for (position, (length, escaped)) in backtick_runs.iter().enumerate() {
        if !escaped
            && backtick_runs[position + 1..]
                .iter()
                .any(|(other, _)| other == length)
        {
            return None;
        }
    }
    Some(
        chars
            .iter()
            .filter(|char| !('\u{E000}'..='\u{E0FF}').contains(char))
            .collect(),
    )
}

fn unescaped(rendered: &str, wanted: char) -> Vec<usize> {
    let mut found = Vec::new();
    let mut chars = rendered.char_indices();
    while let Some((index, char)) = chars.next() {
        if char == '\\' {
            chars.next();
        } else if char == wanted {
            found.push(index);
        }
    }
    found
}

fn blank_after(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with([' ', '\t'])
}

fn thematic(line: &str) -> bool {
    let line = line.trim_start_matches(' ');
    ['*', '-', '_'].into_iter().any(|mark| {
        let only = line
            .chars()
            .all(|char| char == mark || char == ' ' || char == '\t');
        only && line.matches(mark).count() >= 3
    })
}

fn block_start(line: &str) -> Option<&'static str> {
    if line.starts_with("    ") || line.starts_with('\t') {
        return Some("indented code");
    }
    let line = line.trim_start_matches(' ');
    if line.starts_with('>') {
        return Some("block quote");
    }
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) && blank_after(&line[hashes..]) {
        return Some("heading");
    }
    if thematic(line) {
        return Some("thematic break");
    }
    if line.starts_with(['-', '+', '*']) && blank_after(&line[1..]) {
        return Some("bullet");
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits)
        && line[digits..].starts_with(['.', ')'])
        && blank_after(&line[digits + 1..])
    {
        return Some("ordered item");
    }
    if line.starts_with("```") || line.starts_with("~~~") {
        return Some("fence");
    }
    None
}

fn closing_sequence(content: &str) -> bool {
    let body = content.trim_end_matches([' ', '\t']);
    let hashes = body.len() - body.trim_end_matches('#').len();
    hashes > 0 && (hashes == body.len() || body[..body.len() - hashes].ends_with([' ', '\t']))
}

fn without_page_body(rendered: &str) -> String {
    let skip = format!("{BODY_TEXT}\n\n{BODY_TEXT}\n\n");
    rendered.strip_prefix(&skip).unwrap_or(rendered).to_string()
}

const BODY_TEXT: &str =
    "Plain running text that is long enough to be the body of the page and not a title.";

fn page_of(blocks: Vec<Block>) -> String {
    let mut all = vec![body(), body()];
    all.extend(blocks);
    without_page_body(&render(&all))
}

fn is_list_start(text: &str) -> bool {
    crate::list::Marker::parse(text).is_some()
}

#[test]
fn a_paragraph_comes_out_as_its_own_text() {
    for text in generated().iter().filter(|text| !is_list_start(text)) {
        let rendered = page_of(vec![text_block(text, 10.0)]);
        let line = rendered.strip_suffix('\n').unwrap();
        assert_eq!(block_start(line), None, "{text:?} gave {line:?}");
        assert_eq!(
            literal(line).as_deref(),
            Some(text.as_str()),
            "{text:?} gave {line:?}"
        );
    }
}

fn escape_positions(rendered: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut chars = rendered.char_indices();
    while let Some((index, char)) = chars.next() {
        if char == '\\'
            && chars
                .next()
                .is_some_and(|(_, next)| next.is_ascii_punctuation())
        {
            found.push(index);
        }
    }
    found
}

#[test]
fn an_escape_that_no_other_escape_pairs_with_is_needed() {
    let mut checked = 0;
    for text in generated().iter().filter(|text| !is_list_start(text)) {
        let rendered = page_of(vec![text_block(text, 10.0)]);
        let line = rendered.strip_suffix('\n').unwrap();
        for at in escape_positions(line) {
            let escaped = line[at + 1..].chars().next().unwrap();
            let bare = format!("{}{}", &line[..at], &line[at + 1..]);
            if matches!(escaped, '\\' | '*' | '_' | '~' | '`' | '[' | ']') {
                continue;
            }
            let reads_as_text =
                block_start(&bare).is_none() && literal(&bare).as_deref() == Some(text.as_str());
            assert!(
                !reads_as_text,
                "{text:?} gave {line:?}, which needs no escape at {at}"
            );
            checked += 1;
        }
    }
    assert!(checked > 300, "{checked}");
}

#[test]
fn a_hash_that_cannot_start_a_heading_is_left_as_it_is() {
    let texts: Vec<String> = generated()
        .into_iter()
        .filter(|text| text.starts_with('#') && block_start(text).is_none())
        .collect();
    assert!(texts.iter().any(|text| text == "#b79"));
    assert!(texts.iter().any(|text| text == "#######"));
    for text in &texts {
        let rendered = page_of(vec![text_block(text, 10.0)]);
        assert!(rendered.starts_with('#'), "{text:?} gave {rendered:?}");
    }
}

#[test]
fn a_hash_that_starts_a_heading_is_escaped() {
    for text in ["#", "# a", "###### a", "#\ta", "  # a"] {
        let rendered = page_of(vec![text_block(text, 10.0)]);
        assert!(rendered.starts_with("\\#"), "{text:?} gave {rendered:?}");
    }
}

#[test]
fn a_heading_comes_out_as_its_own_text() {
    for text in generated()
        .iter()
        .filter(|text| !text.ends_with(['.', ',', ';']))
    {
        let rendered = heading_of(text);
        let line = rendered.lines().next().unwrap();
        let content = line
            .strip_prefix("# ")
            .unwrap_or_else(|| panic!("{text:?}: {line:?}"));
        assert!(!closing_sequence(content), "{text:?} gave {line:?}");
        assert_eq!(
            literal(content).as_deref(),
            Some(text.as_str()),
            "{text:?} gave {line:?}"
        );
    }
}

#[test]
fn a_list_item_comes_out_as_its_own_text() {
    for text in generated()
        .iter()
        .filter(|text| !text.starts_with(char::is_whitespace))
    {
        let rendered = page_of(vec![lines_block(&[&format!("\u{2022} {text}")])]);
        let line = rendered.strip_suffix('\n').unwrap();
        let content = line.strip_prefix("- ").unwrap();
        assert!(!thematic(line), "{text:?} gave {line:?}");
        assert_eq!(block_start(content), None, "{text:?} gave {line:?}");
        assert_eq!(
            literal(content).as_deref(),
            Some(text.as_str()),
            "{text:?} gave {line:?}"
        );
    }
}

#[test]
fn a_table_cell_comes_out_as_its_own_text_inside_its_row() {
    for text in generated() {
        let rendered = render(&[body(), table_of(&[&["h"], &[&text]])]);
        let row = rendered.lines().nth(4).unwrap();
        let cell = row
            .strip_prefix("| ")
            .and_then(|row| row.strip_suffix(" |"))
            .unwrap();
        assert!(unescaped(cell, '|').is_empty(), "{text:?} gave {row:?}");
        assert_eq!(
            literal(cell).as_deref(),
            Some(text.as_str()),
            "{text:?} gave {row:?}"
        );
    }
}

fn link_around(before: &str, text: &str, after: &str) -> String {
    let mut inline = Inline::default();
    inline.push(before, &Style::default());
    inline.push(
        text,
        &Style {
            link: Some(Arc::from("https://a.test/")),
            ..Style::default()
        },
    );
    inline.push(after, &Style::default());
    let rendered = render_inline(&inline, true);
    let mut text = rendered.text;
    for (at, slot) in rendered.slots.iter().rev() {
        if matches!(slot, Slot::Link(_)) {
            text.insert(*at, '1');
        }
    }
    text
}

#[test]
fn link_text_comes_out_as_its_own_text() {
    for text in generated().iter().filter(|text| !text.trim().is_empty()) {
        for (before, after) in [("a ", " b"), ("!", ""), ("", "(c)")] {
            let rendered = link_around(before, text, after);
            let open = rendered.find('[').unwrap();
            let close = rendered.rfind("][1]").unwrap();
            let marked = format!(
                "{}{SYNTAX_OPEN}{}{SYNTAX_CLOSE}{}",
                &rendered[..open],
                &rendered[open + 1..close],
                &rendered[close + "][1]".len()..]
            );
            let expected = format!("{before}{text}{after}");
            assert_eq!(
                literal(&marked).as_deref(),
                Some(expected.as_str()),
                "{text:?} gave {rendered:?}"
            );
        }
    }
}

fn markers(rendered: &str) -> Option<(String, Vec<(usize, usize)>)> {
    let mut plain = String::new();
    let mut runs = Vec::new();
    let tags = rendered.contains("<strong>") || rendered.contains("<em>");
    let mut at = 0;
    while at < rendered.len() {
        let rest = &rendered[at..];
        let tag = ["<strong>", "</strong>", "<em>", "</em>"]
            .into_iter()
            .find(|tag| rest.starts_with(tag));
        if let Some(tag) = tag {
            plain.push(SYNTAX_MARK);
            at += tag.len();
        } else if let Some(escaped) = rest.strip_prefix('\\') {
            let next = escaped.chars().next();
            let width = 1 + if next.is_some_and(|next| next.is_ascii_punctuation()) {
                1
            } else {
                0
            };
            plain.push_str(&rest[..width]);
            at += width;
        } else if rest.starts_with('*') {
            let length = rest.bytes().take_while(|byte| *byte == b'*').count();
            let before = rendered[..at].chars().next_back();
            let after = rendered[at + length..].chars().next();
            if flanks(before, after) == (false, false) || tags {
                plain.push_str(&rest[..length]);
            } else {
                runs.push((at, length));
                plain.push(SYNTAX_MARK);
            }
            at += length;
        } else {
            let char = rest.chars().next()?;
            plain.push(char);
            at += char.len_utf8();
        }
    }
    Some((plain, runs))
}

fn flanks(before: Option<char>, after: Option<char>) -> (bool, bool) {
    let space = |char: Option<char>| char.is_none_or(crate::punctuation::is_space);
    let punct = |char: Option<char>| char.is_some_and(crate::punctuation::is_punctuation);
    let left = !space(after) && (!punct(after) || space(before) || punct(before));
    let right = !space(before) && (!punct(before) || space(after) || punct(after));
    (left, right)
}

fn emphasis_around(before: &str, text: &str, after: &str, bold: bool, italic: bool) -> String {
    let mut inline = Inline::default();
    inline.push(before, &Style::default());
    inline.push(
        text,
        &Style {
            bold,
            italic,
            link: None,
            ..Style::default()
        },
    );
    inline.push(after, &Style::default());
    escape_line_start(render_inline(&inline, true), 3).text
}

#[test]
fn emphasis_comes_out_as_its_own_text_with_markers_that_parse() {
    let texts: Vec<String> = generated()
        .into_iter()
        .filter(|text| !text.contains('*'))
        .step_by(generated().len() / EMPHASIS_CASES)
        .collect();
    for text in &texts {
        for before in NEIGHBORS {
            for after in NEIGHBORS {
                for (bold, italic) in [(true, false), (false, true), (true, true)] {
                    let rendered = emphasis_around(before, text, after, bold, italic);
                    assert_eq!(block_start(&rendered), None, "{rendered:?}");
                    if !text.chars().any(char::is_alphanumeric) {
                        let expected = format!("{before}{text}{after}");
                        assert_eq!(
                            literal(&rendered).as_deref(),
                            Some(expected.trim_start_matches([' ', '\t'])),
                            "{expected:?} gave {rendered:?}"
                        );
                        continue;
                    }
                    let (plain, runs) = markers(&rendered).unwrap();
                    let expected = format!("{before}{text}{after}");
                    let expected = expected.trim_start_matches([' ', '\t']);
                    assert_eq!(
                        literal(&plain).as_deref(),
                        Some(expected),
                        "{expected:?} gave {rendered:?}"
                    );
                    assert!(runs.len() <= 2, "{rendered:?}");
                    if let [(open, length), (close, same)] = runs[..] {
                        assert_eq!(length, same, "{rendered:?}");
                        let before_open = rendered[..open].chars().next_back();
                        let after_open = rendered[open + length..].chars().next();
                        let before_close = rendered[..close].chars().next_back();
                        let after_close = rendered[close + same..].chars().next();
                        assert!(flanks(before_open, after_open).0, "{rendered:?}");
                        assert!(flanks(before_close, after_close).1, "{rendered:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn plain_prose_stays_readable() {
    for text in [
        "Section 3.2 - Results (see Table 1): 50% & more, e.g. a/b",
        "The C# language and the #1 team, 2 + 2 = 4",
        "Prices rose 3.5% > last year; see [1] or www.example.com",
        "Version 1.2.3 of the tool, item 4) and a > b",
        "See [24] and [25], then js_Array_set for a < b and x<=y, 2 * 3",
        "Notes: p < 0.05; (*) marks a note, and f(x)=y; a=b | c, <F@-<> and <1 2> stay",
        "Fill in the blank ______ or the ____ and a_b, then 5 % of x_",
        "Use =5 as a value, ~5 or ~6 here, and &amp-free text and AT&T",
    ] {
        let rendered = page_of(vec![text_block(text, 10.0)]);
        let expected = text
            .replace("[1]", "\\[1\\]")
            .replace("[24]", "\\[24\\]")
            .replace("[25]", "\\[25\\]");
        assert_eq!(rendered, format!("{expected}\n"));
    }
}
