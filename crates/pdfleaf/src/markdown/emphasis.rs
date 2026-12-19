use std::collections::HashMap;

use super::Markup;
use crate::layout::Inline;
use crate::layout::Run;
use crate::layout::Script;

fn uniform_emphasis(inline: &Inline) -> (bool, bool) {
    let words: Vec<&Run> = inline
        .runs
        .iter()
        .filter(|run| !inline.text[run.range.clone()].trim().is_empty())
        .collect();
    (
        !words.is_empty() && words.iter().all(|run| run.style.bold),
        !words.is_empty() && words.iter().all(|run| run.style.italic),
    )
}

pub(super) fn without_uniform_emphasis(inline: &Inline) -> Inline {
    let (bold, italic) = uniform_emphasis(inline);
    without_emphasis(inline, bold, italic)
}

fn without_emphasis(inline: &Inline, bold: bool, italic: bool) -> Inline {
    let runs: Vec<Run> = inline
        .runs
        .iter()
        .map(|run| {
            let mut run = run.clone();
            run.style.bold &= !bold;
            run.style.italic &= !italic;
            run
        })
        .collect();
    let mut plain = Inline::default();
    plain.append(&inline.text, &runs);
    plain
}

pub(super) fn settle_emphasis(items: Vec<Markup>, chains: &[usize]) -> Vec<Markup> {
    let mut shared: HashMap<usize, (bool, bool)> = HashMap::new();
    for (item, chain) in items.iter().zip(chains) {
        if let Markup::Paragraph(text, _) = item {
            let (bold, italic) = uniform_emphasis(text);
            let entry = shared.entry(*chain).or_insert((true, true));
            entry.0 &= bold;
            entry.1 &= italic;
        }
    }
    items
        .into_iter()
        .zip(chains)
        .map(|(item, chain)| match item {
            Markup::Paragraph(text, left) => {
                let (bold, italic) = shared[chain];
                Markup::Paragraph(without_emphasis(&text, bold, italic), left)
            }
            other => other,
        })
        .collect()
}

fn is_minority(inline: &Inline) -> bool {
    let (mut mono, mut prose) = (0, 0);
    let mut word = (false, false);
    let mut close = |word: &mut (bool, bool)| {
        match *word {
            (_, true) => prose += 1,
            (true, false) => mono += 1,
            (false, false) => {}
        }
        *word = (false, false);
    };
    for run in &inline.runs {
        let counts_as_prose = run.style.script == Script::Normal;
        for char in inline.text[run.range.clone()].chars() {
            if char.is_whitespace() {
                close(&mut word);
            } else if char.is_alphanumeric() {
                match run.style.code {
                    true => word.0 = true,
                    false => word.1 |= counts_as_prose,
                }
            }
        }
    }
    close(&mut word);
    mono <= prose
}

fn is_lead_in(text: &str) -> bool {
    text.split_whitespace().nth(1).is_some()
        && text.chars().next().is_some_and(char::is_uppercase)
        && text.chars().all(|char| {
            char.is_alphanumeric() || char.is_whitespace() || ",.;:'\u{2019}-".contains(char)
        })
}

pub(super) fn settled(inline: &Inline, emphasis: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = inline.runs.clone();
    let code = is_minority(inline);
    let lead = runs
        .iter()
        .position(|run| !inline.text[run.range.clone()].trim().is_empty())
        .filter(|&at| {
            runs[at].style.code && is_lead_in(inline.text[runs[at].range.clone()].trim())
        });
    for (at, run) in runs.iter_mut().enumerate() {
        if !emphasis {
            run.style.bold = false;
            run.style.italic = false;
        }
        run.style.code &= code && lead != Some(at);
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
        if before.struck == after.struck {
            style.struck = before.struck;
        }
        style.code = before.code && after.code;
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
