use std::ops::Range;
use std::sync::Arc;

const MIN_BLANK_RUN: usize = 4;

/// Where a stretch of text sits against the baseline of its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Script {
    /// On the baseline.
    #[default]
    Normal,
    /// Raised and set smaller.
    Superscript,
    /// Lowered and set smaller.
    Subscript,
    /// A raised mark that points at the footnote with this label.
    Note(usize),
}

/// How a stretch of text is set: bold, italic, monospace, struck out, its place against the
/// baseline, and the web link it sits in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    pub(crate) struck: bool,
    pub(crate) script: Script,
    pub(crate) link: Option<Arc<str>>,
}

impl Style {
    fn on_baseline(&self) -> Style {
        Style {
            script: Script::Normal,
            ..self.clone()
        }
    }
}

/// A stretch of text in one style, as a byte range of the text it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) range: Range<usize>,
    pub(crate) style: Style,
}

/// Text with the style of each stretch of it.
///
/// The runs follow one another from the start of `text` to its end, and two runs in a row
/// never share a style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Inline {
    pub(crate) text: String,
    pub(crate) runs: Vec<Run>,
}

impl Inline {
    /// Adds `text` in `style` to the end, joining the last run when it has the same style.
    pub(crate) fn push(&mut self, text: &str, style: &Style) {
        self.push_as(
            text,
            (style.bold, style.italic, style.code, style.struck),
            style.script,
            style.link.as_ref(),
        );
    }

    /// Adds `text` in the style the parts name, which is built only when no run can take it.
    pub(crate) fn push_as(
        &mut self,
        text: &str,
        (bold, italic, code, struck): (bool, bool, bool, bool),
        script: Script,
        link: Option<&Arc<str>>,
    ) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        match self.runs.last_mut() {
            Some(last)
                if last.style.bold == bold
                    && last.style.italic == italic
                    && last.style.code == code
                    && last.style.struck == struck
                    && last.style.script == script
                    && last.style.link.as_ref() == link =>
            {
                last.range.end = self.text.len();
            }
            _ => self.runs.push(Run {
                range: start..self.text.len(),
                style: Style {
                    bold,
                    italic,
                    code,
                    struck,
                    script,
                    link: link.cloned(),
                },
            }),
        }
    }

    /// Adds a space in the style of the text before it, on the baseline.
    pub(crate) fn push_space(&mut self) {
        let style = self.runs.last().map(|run| run.style.on_baseline());
        self.push(" ", &style.unwrap_or_default());
    }

    /// Adds `text` to the end, in the styles `runs` give it.
    pub(crate) fn append(&mut self, text: &str, runs: &[Run]) {
        for run in runs {
            self.push(&text[run.range.clone()], &run.style);
        }
    }

    /// Takes the last character off the end.
    pub(crate) fn pop(&mut self) {
        let Some(char) = self.text.pop() else {
            return;
        };
        if let Some(last) = self.runs.last_mut() {
            last.range.end -= char.len_utf8();
            if last.range.is_empty() {
                self.runs.pop();
            }
        }
    }

    /// The text in the byte range `range`, whose ends must fall on character boundaries.
    pub(crate) fn slice(&self, range: Range<usize>) -> Inline {
        let mut piece = Inline::default();
        let first = self
            .runs
            .partition_point(|run| run.range.end <= range.start);
        for run in &self.runs[first..] {
            if run.range.start >= range.end {
                break;
            }
            let kept = run.range.start.max(range.start)..run.range.end.min(range.end);
            piece.push(&self.text[kept], &run.style);
        }
        piece
    }

    /// The text from byte `start` on, which must fall on a character boundary.
    pub(crate) fn slice_from(&self, start: usize) -> Inline {
        let mut tail = Inline::default();
        for run in &self.runs {
            let range = run.range.start.max(start)..run.range.end;
            if range.start < range.end {
                tail.push(&self.text[range], &run.style);
            }
        }
        tail
    }

    /// The text without the fill-in blank that ends it, a run of underscores after other text,
    /// and the space before the blank. Text that is only a blank, whose underscores are fewer than
    /// a blank takes, or that has no space before them, is returned as it is.
    pub(crate) fn without_blank(&self) -> Inline {
        let kept = self.text.trim_end_matches('_');
        let blank = self.text.len() - kept.len();
        let before = kept.trim_end();
        if blank < MIN_BLANK_RUN || before.is_empty() || before.len() == kept.len() {
            return self.clone();
        }
        self.slice(0..before.len())
    }

    /// The same text with every run of white space made one space and none left at either end,
    /// a collapsed run of white space keeping the style of its first character.
    pub(crate) fn collapsed(&self) -> Inline {
        let mut out = Inline {
            text: String::with_capacity(self.text.len()),
            runs: Vec::new(),
        };
        let mut pending: Option<&Style> = None;
        for run in &self.runs {
            let text = &self.text[run.range.clone()];
            let mut at = 0;
            while at < text.len() {
                let rest = &text[at..];
                let blank = rest.find(|char: char| !char.is_whitespace());
                if blank != Some(0) {
                    pending.get_or_insert(&run.style);
                }
                let Some(skip) = blank else {
                    break;
                };
                at += skip;
                let rest = &text[at..];
                let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
                if let Some(style) = pending.take()
                    && !out.text.is_empty()
                {
                    out.push(" ", &style.on_baseline());
                }
                out.push(&rest[..word], &run.style);
                at += word;
            }
        }
        out
    }
}

#[cfg(test)]
pub(crate) fn plain_runs(text: &str) -> Vec<Run> {
    uniform_runs(text, false)
}

#[cfg(test)]
pub(crate) fn uniform_runs(text: &str, bold: bool) -> Vec<Run> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![Run {
        range: 0..text.len(),
        style: Style {
            bold,
            ..Style::default()
        },
    }]
}

#[cfg(test)]
impl PartialEq<&str> for Inline {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

#[cfg(test)]
#[path = "inline.test.rs"]
mod tests;
