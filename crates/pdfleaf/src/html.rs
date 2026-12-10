use crate::work;

const RAW_TEXT_NAMES: [&str; 4] = ["script", "pre", "style", "textarea"];

const BLOCK_NAMES: [&str; 62] = [
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// Finds where the text of one line, as it will be written, holds the inline HTML, autolinks, and
/// HTML block starts of CommonMark.
///
/// The scans share a budget of a few steps for each character, and a start that runs the budget out
/// counts as markup, so the cost stays linear and the only error is to escape too much.
pub(crate) struct Markup<'a> {
    chars: &'a [char],
    budget: usize,
    last_comment_end: Option<usize>,
    last_instruction_end: Option<usize>,
    last_cdata_end: Option<usize>,
    last_close: Option<usize>,
}

impl<'a> Markup<'a> {
    pub(crate) fn new(chars: &'a [char]) -> Markup<'a> {
        let last_of = |pattern: &[char]| {
            chars
                .windows(pattern.len())
                .rposition(|window| window == pattern)
        };
        work::add(chars.len());
        Markup {
            chars,
            budget: chars.len() * 8 + 64,
            last_comment_end: last_of(&['-', '-', '>']),
            last_instruction_end: last_of(&['?', '>']),
            last_cdata_end: last_of(&[']', ']', '>']),
            last_close: chars.iter().rposition(|char| *char == '>'),
        }
    }

    /// Whether a `<` at `at` starts inline HTML or an autolink.
    pub(crate) fn starts_inline(&mut self, at: usize) -> bool {
        let Some(&next) = self.chars.get(at + 1) else {
            return false;
        };
        let found = match next {
            '!' => self.comment(at) || self.declaration(at) || self.cdata(at),
            '?' => self.last_instruction_end.is_some_and(|end| end >= at + 2),
            '/' => self.closing_tag(at),
            char if char.is_ascii_alphabetic() => self.open_tag(at) || self.uri_autolink(at),
            _ => false,
        };
        found || self.email_autolink(at) || self.budget == 0
    }

    /// Whether a `<` at `at`, first on its line, starts an HTML block of the kinds that a tag
    /// that is not whole still opens.
    pub(crate) fn starts_block(&self, at: usize) -> bool {
        let rest = &self.chars[at + 1..];
        let lower = |count: usize| -> String {
            rest.iter()
                .take(count)
                .map(char::to_ascii_lowercase)
                .collect()
        };
        match rest.first() {
            Some('!') => {
                lower(3) == "!--"
                    || rest.get(1).is_some_and(char::is_ascii_alphabetic)
                    || lower(8) == "![cdata["
            }
            Some('?') => true,
            Some(_) => {
                let name_start = usize::from(rest.first() == Some(&'/'));
                let name_end = name_start
                    + rest[name_start..]
                        .iter()
                        .take_while(|char| char.is_ascii_alphanumeric())
                        .count();
                let name: String = rest[name_start..name_end]
                    .iter()
                    .map(char::to_ascii_lowercase)
                    .collect();
                let after = rest.get(name_end);
                let ends = after.is_none_or(|char| matches!(char, ' ' | '\t' | '>'))
                    || (after == Some(&'/') && rest.get(name_end + 1) == Some(&'>'));
                let raw = name_start == 0 && RAW_TEXT_NAMES.contains(&name.as_str());
                ends && !name.is_empty() && (raw || BLOCK_NAMES.contains(&name.as_str()))
            }
            None => false,
        }
    }

    fn at(&mut self, index: usize) -> Option<char> {
        self.budget = self.budget.saturating_sub(1);
        work::add(1);
        self.chars.get(index).copied()
    }

    fn comment(&self, at: usize) -> bool {
        let chars = self.chars;
        if chars.get(at + 2) != Some(&'-') || chars.get(at + 3) != Some(&'-') {
            return false;
        }
        let tiny = chars.get(at + 4) == Some(&'>')
            || (chars.get(at + 4) == Some(&'-') && chars.get(at + 5) == Some(&'>'));
        tiny || self.last_comment_end.is_some_and(|end| end >= at + 4)
    }

    fn declaration(&self, at: usize) -> bool {
        self.chars
            .get(at + 2)
            .is_some_and(char::is_ascii_alphabetic)
            && self.last_close.is_some_and(|end| end >= at + 3)
    }

    fn cdata(&self, at: usize) -> bool {
        let head: String = self.chars[at + 2..].iter().take(7).collect();
        head == "[CDATA[" && self.last_cdata_end.is_some_and(|end| end >= at + 9)
    }

    fn name_end(&mut self, from: usize) -> usize {
        let mut at = from;
        while self
            .at(at)
            .is_some_and(|char| char.is_ascii_alphanumeric() || char == '-')
        {
            at += 1;
        }
        at
    }

    fn skip_blanks(&mut self, mut at: usize) -> usize {
        while self.at(at).is_some_and(is_blank) {
            at += 1;
        }
        at
    }

    fn closing_tag(&mut self, at: usize) -> bool {
        if !self
            .chars
            .get(at + 2)
            .is_some_and(char::is_ascii_alphabetic)
        {
            return false;
        }
        let end = self.name_end(at + 3);
        let end = self.skip_blanks(end);
        self.at(end) == Some('>')
    }

    fn open_tag(&mut self, at: usize) -> bool {
        if !self.last_close.is_some_and(|end| end > at) {
            return false;
        }
        let mut cursor = self.name_end(at + 2);
        loop {
            let after_blanks = self.skip_blanks(cursor);
            let spaced = after_blanks > cursor;
            match self.at(after_blanks) {
                Some('>') => return true,
                Some('/') => return self.at(after_blanks + 1) == Some('>'),
                Some(char)
                    if spaced && (char.is_ascii_alphabetic() || matches!(char, '_' | ':')) =>
                {
                    cursor = after_blanks + 1;
                    while self.at(cursor).is_some_and(|char| {
                        char.is_ascii_alphanumeric() || matches!(char, '_' | '.' | ':' | '-')
                    }) {
                        cursor += 1;
                    }
                    let name_end = cursor;
                    let equals = self.skip_blanks(cursor);
                    if self.at(equals) != Some('=') {
                        cursor = name_end;
                        continue;
                    }
                    let value = self.skip_blanks(equals + 1);
                    match self.at(value) {
                        Some(quote @ ('"' | '\'')) => {
                            let mut end = value + 1;
                            while self.at(end).is_some_and(|char| char != quote) {
                                end += 1;
                            }
                            if self.at(end).is_none() {
                                return false;
                            }
                            cursor = end + 1;
                        }
                        Some(first) if !is_unquoted_stop(first) => {
                            cursor = value + 1;
                            while self.at(cursor).is_some_and(|char| !is_unquoted_stop(char)) {
                                cursor += 1;
                            }
                        }
                        _ => return false,
                    }
                }
                _ => return false,
            }
            if self.budget == 0 {
                return true;
            }
        }
    }

    fn uri_autolink(&mut self, at: usize) -> bool {
        let mut cursor = at + 2;
        while self
            .at(cursor)
            .is_some_and(|char| char.is_ascii_alphanumeric() || matches!(char, '+' | '.' | '-'))
        {
            cursor += 1;
        }
        let scheme = cursor - (at + 1);
        if !(2..=32).contains(&scheme) || self.at(cursor) != Some(':') {
            return false;
        }
        cursor += 1;
        while self
            .at(cursor)
            .is_some_and(|char| char > ' ' && char != '\u{7f}' && !matches!(char, '<' | '>'))
        {
            cursor += 1;
        }
        self.at(cursor) == Some('>')
    }

    fn email_autolink(&mut self, at: usize) -> bool {
        let mut cursor = at + 1;
        while self.at(cursor).is_some_and(is_email_local) {
            cursor += 1;
        }
        if cursor == at + 1 || self.at(cursor) != Some('@') {
            return false;
        }
        cursor += 1;
        loop {
            let start = cursor;
            while self
                .at(cursor)
                .is_some_and(|char| char.is_ascii_alphanumeric() || char == '-')
            {
                cursor += 1;
            }
            let label = &self.chars[start..cursor];
            let edge = |char: Option<&char>| char.is_some_and(char::is_ascii_alphanumeric);
            if label.is_empty() || label.len() > 63 || !edge(label.first()) || !edge(label.last()) {
                return false;
            }
            match self.at(cursor) {
                Some('.') => cursor += 1,
                Some('>') => return true,
                _ => return false,
            }
        }
    }
}

fn is_blank(char: char) -> bool {
    char.is_whitespace()
}

fn is_unquoted_stop(char: char) -> bool {
    is_blank(char) || matches!(char, '"' | '\'' | '=' | '<' | '>' | '`')
}

fn is_email_local(char: char) -> bool {
    char.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(char)
}

#[cfg(test)]
#[path = "html.test.rs"]
mod tests;
