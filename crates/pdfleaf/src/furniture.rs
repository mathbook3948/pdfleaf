use std::collections::HashMap;
use std::collections::HashSet;

use crate::layout::Block;
use crate::layout::Rect;
use crate::markdown;
use crate::markdown::HEADING_RATIO;

const EDGE_FRACTION: f64 = 0.1;
const HEIGHT_TOLERANCE: f64 = 3.0;
const MIN_PAGES: usize = 3;
const MAX_DIGITS: usize = 5;
const MIN_SEQUENCE: usize = 2;
const MIN_LONG_SEQUENCE: usize = 3;

type Member = (f64, usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NumberStyle {
    Arabic,
    LowerRoman,
    UpperRoman,
}

/// The value and style of a block whose whole text is a page number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageNumber {
    pub(crate) value: i64,
    pub(crate) style: NumberStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Edge {
    Top,
    Bottom,
}

/// A text block that could be furniture: it lies wholly within the top or bottom tenth of the
/// page with no other text block between it and that edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub(crate) block: usize,
    pub(crate) edge: Edge,
    pub(crate) key: String,
    pub(crate) y: f64,
    pub(crate) page_number: Option<PageNumber>,
    pub(crate) heading: bool,
}

/// The displayed box of a page: its crop box turned by the page rotation, lowered to the origin.
pub(crate) fn displayed_box(crop_box: [f64; 4], rotate: i64) -> Rect {
    let width = (crop_box[2] - crop_box[0]).abs();
    let height = (crop_box[3] - crop_box[1]).abs();
    let (width, height) = match rotate.rem_euclid(360) {
        90 | 270 => (height, width),
        _ => (width, height),
    };
    Rect {
        x0: 0.0,
        y0: 0.0,
        x1: width,
        y1: height,
    }
}

/// The blocks of a page that could be furniture, in block order.
pub(crate) fn candidates(blocks: &[Block], displayed: Rect) -> Vec<Candidate> {
    let band = (displayed.y1 - displayed.y0) * EDGE_FRACTION;
    let top_line = displayed.y1 - band;
    let bottom_line = displayed.y0 + band;
    let texts = || {
        blocks
            .iter()
            .filter_map(Block::as_text)
            .map(|block| block.rect)
    };
    let highest_bottom = texts().map(|rect| rect.y0).fold(f64::MIN, f64::max);
    let lowest_top = texts().map(|rect| rect.y1).fold(f64::MAX, f64::min);
    let body = markdown::body_size(blocks);
    let mut found = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let Some(text) = block.as_text() else {
            continue;
        };
        let rect = text.rect;
        if rect.y1.partial_cmp(&rect.y0) != Some(std::cmp::Ordering::Greater) {
            continue;
        }
        let edge = if rect.y0 >= top_line && rect.y1 <= displayed.y1 && highest_bottom < rect.y1 {
            Edge::Top
        } else if rect.y1 <= bottom_line && rect.y0 >= displayed.y0 && lowest_top > rect.y0 {
            Edge::Bottom
        } else {
            continue;
        };
        let words: Vec<&str> = text
            .lines
            .iter()
            .flat_map(|line| line.text.split_whitespace())
            .collect();
        let joined = words.join(" ");
        found.push(Candidate {
            block: index,
            edge,
            key: digits_as_placeholder(&joined),
            y: rect.y0,
            page_number: parse_page_number(&joined),
            heading: text
                .lines
                .iter()
                .any(|line| line.size >= HEADING_RATIO * body),
        });
    }
    found
}

/// For each page, the blocks that are page numbers of the pages read together.
///
/// `indices` holds each page's index in the whole document. A candidate is a page number when
/// at least three pages, or both pages of a two-page range, hold one at the same edge, in the
/// same style, whose value minus its page index is the same.
pub(crate) fn page_numbers(pages: &[Vec<Candidate>], indices: &[usize]) -> Vec<HashSet<usize>> {
    let mut groups: HashMap<(Edge, NumberStyle, i64), Vec<(usize, usize)>> = HashMap::new();
    for (page, (candidates, index)) in pages.iter().zip(indices).enumerate() {
        let index = *index as i64;
        for candidate in candidates {
            if let Some(number) = candidate.page_number {
                groups
                    .entry((candidate.edge, number.style, number.value - index))
                    .or_default()
                    .push((page, candidate.block));
            }
        }
    }
    let needed = if pages.len() >= MIN_LONG_SEQUENCE {
        MIN_LONG_SEQUENCE
    } else {
        MIN_SEQUENCE
    };
    let mut dropped = vec![HashSet::new(); pages.len()];
    for members in groups.into_values() {
        let distinct: HashSet<usize> = members.iter().map(|member| member.0).collect();
        if distinct.len() >= needed {
            for (page, block) in members {
                dropped[page].insert(block);
            }
        }
    }
    dropped
}

/// For each page, the blocks that are running headers or footers of the pages read together,
/// apart from the first copy.
///
/// A block is one when its key, edge, and height, within a few points, repeat on at least half
/// of the pages and on at least three of them. Blocks in `numbered` are page numbers and take no
/// part. The copies on the first page of a group are kept.
pub(crate) fn running(
    pages: &[Vec<Candidate>],
    numbered: &[HashSet<usize>],
) -> Vec<HashSet<usize>> {
    let needed = MIN_PAGES.max(pages.len().div_ceil(2));
    let mut groups: HashMap<(Edge, &str), Vec<Member>> = HashMap::new();
    for (page, candidates) in pages.iter().enumerate() {
        for candidate in candidates.iter().filter(|candidate| {
            !candidate.heading
                && !numbered
                    .get(page)
                    .is_some_and(|blocks| blocks.contains(&candidate.block))
        }) {
            groups
                .entry((candidate.edge, candidate.key.as_str()))
                .or_default()
                .push((candidate.y, page, candidate.block));
        }
    }
    let mut dropped = vec![HashSet::new(); pages.len()];
    for mut members in groups.into_values() {
        if members.len() < needed {
            continue;
        }
        members.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut start = 0;
        while start < members.len() {
            let floor = members[start].0;
            let end = members[start..]
                .iter()
                .position(|member| member.0 - floor > HEIGHT_TOLERANCE)
                .map_or(members.len(), |offset| start + offset);
            let cluster = &members[start..end];
            let distinct: HashSet<usize> = cluster.iter().map(|member| member.1).collect();
            if distinct.len() >= needed {
                let first = distinct.iter().copied().min().unwrap_or(0);
                for (_, page, block) in cluster.iter().filter(|member| member.1 != first) {
                    dropped[*page].insert(*block);
                }
            }
            start = end;
        }
    }
    dropped
}

fn digits_as_placeholder(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let mut in_digits = false;
    for char in text.chars() {
        if char.is_ascii_digit() {
            if !in_digits {
                key.push('#');
            }
            in_digits = true;
        } else {
            key.push(char);
            in_digits = false;
        }
    }
    key
}

/// The value and style of the text when the whole text is a page number: a number or a Roman
/// numeral, with the word Page or a slash or "of" and a total, optionally between dashes or
/// brackets.
pub(crate) fn parse_page_number(text: &str) -> Option<PageNumber> {
    let inner = unwrapped(text.trim());
    let spaced = inner.replace('/', " / ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let rest = match tokens.split_first() {
        Some((first, rest)) if first.eq_ignore_ascii_case("page") => rest,
        _ => tokens.as_slice(),
    };
    match rest {
        [number] => read_number(number),
        [number, separator, total] => {
            let number = read_number(number)?;
            read_number(total)?;
            (*separator == "/" || separator.eq_ignore_ascii_case("of")).then_some(number)
        }
        _ => None,
    }
}

fn unwrapped(text: &str) -> &str {
    for (open, close) in [('(', ')'), ('[', ']'), ('-', '-')] {
        if let Some(inner) = text
            .strip_prefix(open)
            .and_then(|rest| rest.strip_suffix(close))
        {
            return inner.trim();
        }
    }
    text
}

fn read_number(token: &str) -> Option<PageNumber> {
    if !token.is_empty() && token.len() <= MAX_DIGITS && token.chars().all(|c| c.is_ascii_digit()) {
        return Some(PageNumber {
            value: token.parse().ok()?,
            style: NumberStyle::Arabic,
        });
    }
    let value = roman_value(token)?;
    let style = if token.chars().all(|char| char.is_ascii_uppercase()) {
        NumberStyle::UpperRoman
    } else {
        NumberStyle::LowerRoman
    };
    Some(PageNumber {
        value: i64::from(value),
        style,
    })
}

fn roman_value(token: &str) -> Option<u32> {
    let upper = token.chars().all(|char| char.is_ascii_uppercase());
    let lower = token.chars().all(|char| char.is_ascii_lowercase());
    if token.is_empty() || !(upper || lower) {
        return None;
    }
    let upper_token = token.to_ascii_uppercase();
    let mut total = 0u32;
    let mut previous = 0u32;
    for char in upper_token.chars().rev() {
        let value = match char {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if value < previous {
            total = total.saturating_sub(value);
        } else {
            total += value;
        }
        previous = value;
    }
    (total > 0 && total < 4000 && to_roman(total) == upper_token).then_some(total)
}

fn to_roman(mut value: u32) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (size, text) in NUMERALS {
        while value >= size {
            out.push_str(text);
            value -= size;
        }
    }
    out
}

#[cfg(test)]
#[path = "furniture.test.rs"]
mod tests;
