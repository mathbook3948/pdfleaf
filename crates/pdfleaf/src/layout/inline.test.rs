use super::*;

fn bold() -> Style {
    Style {
        bold: true,
        ..Style::default()
    }
}

fn ranges(inline: &Inline) -> Vec<(usize, usize, bool)> {
    inline
        .runs
        .iter()
        .map(|run| (run.range.start, run.range.end, run.style.bold))
        .collect()
}

#[test]
fn text_in_one_style_is_one_run() {
    let mut inline = Inline::default();
    inline.push("ab", &Style::default());
    inline.push("cd", &Style::default());
    assert_eq!(inline.text, "abcd");
    assert_eq!(ranges(&inline), vec![(0, 4, false)]);
}

#[test]
fn a_change_of_style_starts_a_run() {
    let mut inline = Inline::default();
    inline.push("ab", &Style::default());
    inline.push("cd", &bold());
    assert_eq!(ranges(&inline), vec![(0, 2, false), (2, 4, true)]);
}

#[test]
fn a_space_takes_the_style_before_it() {
    let mut inline = Inline::default();
    inline.push("ab", &bold());
    inline.push_space();
    inline.push("cd", &bold());
    assert_eq!(inline.text, "ab cd");
    assert_eq!(ranges(&inline), vec![(0, 5, true)]);
}

#[test]
fn popping_shortens_the_last_run_and_drops_it_when_empty() {
    let mut inline = Inline::default();
    inline.push("ab", &Style::default());
    inline.push("\u{e9}", &bold());
    inline.pop();
    assert_eq!(ranges(&inline), vec![(0, 2, false)]);
    inline.pop();
    inline.pop();
    inline.pop();
    assert_eq!(inline, Inline::default());
}

#[test]
fn slicing_from_a_byte_keeps_the_styles_after_it() {
    let mut inline = Inline::default();
    inline.push("ab", &Style::default());
    inline.push("cd", &bold());
    let tail = inline.slice_from(1);
    assert_eq!(tail.text, "bcd");
    assert_eq!(ranges(&tail), vec![(0, 1, false), (1, 3, true)]);
    assert_eq!(inline.slice_from(4), Inline::default());
}

#[test]
fn collapsing_trims_and_joins_white_space_in_the_style_of_its_first_character() {
    let mut inline = Inline::default();
    inline.push("  a ", &Style::default());
    inline.push(" b\t", &bold());
    let collapsed = inline.collapsed();
    assert_eq!(collapsed.text, "a b");
    assert_eq!(ranges(&collapsed), vec![(0, 2, false), (2, 3, true)]);
}

#[test]
fn collapsing_only_white_space_leaves_nothing() {
    let mut inline = Inline::default();
    inline.push(" \u{a0} ", &Style::default());
    assert_eq!(inline.collapsed(), Inline::default());
}

fn raised() -> Style {
    Style {
        script: Script::Superscript,
        ..Style::default()
    }
}

#[test]
fn a_space_after_raised_text_sits_on_the_baseline() {
    let mut inline = Inline::default();
    inline.push("1", &raised());
    inline.push_space();
    assert_eq!(inline.runs[1].style.script, Script::Normal);
}

#[test]
fn collapsed_white_space_after_raised_text_sits_on_the_baseline() {
    let mut inline = Inline::default();
    inline.push("1", &raised());
    inline.push("  ", &raised());
    inline.push("a", &Style::default());
    let collapsed = inline.collapsed();
    assert_eq!(collapsed.text, "1 a");
    assert_eq!(collapsed.runs[1].style.script, Script::Normal);
}

#[test]
fn slicing_a_range_keeps_the_styles_inside_it() {
    let mut inline = Inline::default();
    inline.push("ab", &Style::default());
    inline.push("cd", &bold());
    inline.push("ef", &Style::default());
    let middle = inline.slice(1..5);
    assert_eq!(middle.text, "bcde");
    assert_eq!(
        ranges(&middle),
        vec![(0, 1, false), (1, 3, true), (3, 4, false)]
    );
    assert_eq!(inline.slice(2..2), Inline::default());
    assert_eq!(inline.slice(0..6), inline);
}

#[test]
fn collapsing_white_space_split_over_runs_keeps_the_style_of_the_first_blank() {
    let mut inline = Inline::default();
    inline.push("a ", &Style::default());
    inline.push(" ", &bold());
    inline.push(" b  c", &Style::default());
    let collapsed = inline.collapsed();
    assert_eq!(collapsed.text, "a b c");
    assert_eq!(ranges(&collapsed), vec![(0, 5, false)]);
}

#[test]
fn pushing_the_parts_of_a_style_joins_a_run_of_the_same_style() {
    let mut inline = Inline::default();
    inline.push_as("a", (true, false, false, false), Script::Normal, None);
    inline.push_as("b", (true, false, false, false), Script::Normal, None);
    inline.push_as("c", (true, false, false, false), Script::Superscript, None);
    assert_eq!(inline.text, "abc");
    assert_eq!(ranges(&inline), vec![(0, 2, true), (2, 3, true)]);
    assert_eq!(inline.runs[1].style.script, Script::Superscript);
}

#[test]
fn a_blank_that_ends_the_text_is_left_out_with_the_space_before_it() {
    let text = Inline {
        text: "Name of the student ________".into(),
        runs: plain_runs("Name of the student ________"),
    };
    assert_eq!(text.without_blank(), "Name of the student");
}

#[test]
fn a_short_run_a_glued_run_or_a_lone_blank_is_kept() {
    for text in ["Fill in ___", "snake____", "________", "________ then text"] {
        let inline = Inline {
            text: text.into(),
            runs: plain_runs(text),
        };
        assert_eq!(inline.without_blank(), text);
    }
}
