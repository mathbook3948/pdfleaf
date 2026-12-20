use super::*;
use crate::layout::Style;
use crate::layout::plain_runs;
use crate::text::Direction;

fn font(bold: bool) -> Arc<FontStyle> {
    Arc::new(FontStyle {
        name: if bold { "Bold" } else { "Plain" }.to_string(),
        bold,
        ..FontStyle::default()
    })
}

fn build(chars: Vec<TextChar>) -> Vec<Line> {
    super::build(&chars)
}

fn glyph(text: &str, x: f64, baseline: f64, size: f64) -> TextChar {
    let width = size * 0.5 * text.chars().count() as f64;
    TextChar {
        text: text.into(),
        x0: x,
        y0: baseline - size * 0.2,
        x1: x + width,
        y1: baseline + size * 0.8,
        origin_x: x,
        origin_y: baseline,
        size,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: font(false),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn next_to(previous: &TextChar, text: &str, gap: f64) -> TextChar {
    glyph(text, previous.x1 + gap, previous.origin_y, previous.size)
}

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn glyphs_on_one_baseline_join_into_one_line() {
    let h = glyph("H", 0.0, 100.0, 10.0);
    let i = next_to(&h, "i", 0.0);
    let bang = next_to(&i, "!", 0.0);
    assert_eq!(texts(&build(vec![h, i, bang])), vec!["Hi!"]);
}

#[test]
fn a_line_keeps_the_order_of_the_content_stream() {
    let first = glyph("b", 20.0, 100.0, 10.0);
    let second = next_to(&first, "a", 0.0);
    let lines = build(vec![first, second]);
    assert_eq!(texts(&lines), vec!["ba"]);
}

#[test]
fn a_wide_gap_between_glyphs_inserts_one_space() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 3.0);
    assert_eq!(texts(&build(vec![a, b])), vec!["a b"]);
}

#[test]
fn a_small_gap_between_glyphs_inserts_no_space() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 0.5);
    assert_eq!(texts(&build(vec![a, b])), vec!["ab"]);
}

#[test]
fn a_gap_next_to_an_explicit_space_does_not_add_another() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let space = next_to(&a, " ", 0.0);
    let b = next_to(&space, "b", 3.0);
    assert_eq!(texts(&build(vec![a, space, b])), vec!["a b"]);
}

#[test]
fn a_glyph_whose_baseline_moves_beyond_the_tolerance_starts_a_new_line() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = glyph("b", a.x1, 90.0, 10.0);
    assert_eq!(texts(&build(vec![a, b])), vec!["a", "b"]);
}

#[test]
fn a_small_baseline_wobble_stays_on_the_line() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = glyph("b", a.x1, 102.0, 10.0);
    assert_eq!(texts(&build(vec![a, b])), vec!["ab"]);
}

#[test]
fn a_glyph_that_steps_back_far_to_the_left_starts_a_new_line() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 0.0);
    let c = glyph("c", 0.0, 100.0, 10.0);
    assert_eq!(texts(&build(vec![a, b, c])), vec!["ab", "c"]);
}

#[test]
fn a_glyph_far_to_the_right_on_the_same_baseline_starts_a_new_line() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 40.0);
    assert_eq!(texts(&build(vec![a, b])), vec!["a", "b"]);
}

#[test]
fn the_same_letter_twice_in_a_row_is_kept_when_they_are_apart() {
    let a = glyph("l", 0.0, 100.0, 10.0);
    let b = next_to(&a, "l", 0.0);
    assert_eq!(texts(&build(vec![a, b])), vec!["ll"]);
}

#[test]
fn a_space_drawn_away_from_its_neighbours_does_not_break_the_line_between_them() {
    let two = glyph("2", 0.0, 100.0, 10.0);
    let dot = next_to(&two, ".", 0.0);
    let space = glyph(" ", 400.0, 100.0, 10.0);
    let word = glyph("Step", dot.x1 + 8.0, 100.0, 10.0);
    assert_eq!(texts(&build(vec![two, dot, space, word])), vec!["2. Step"]);
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 0.0);
    let space = glyph(" ", 400.0, 100.0, 10.0);
    let c = glyph("c", 0.0, 100.0, 10.0);
    assert_eq!(texts(&build(vec![a, b, space, c])), vec!["ab", "c"]);
}

fn tracked(text: &str, track: f64) -> Vec<TextChar> {
    let mut chars: Vec<TextChar> = Vec::new();
    for piece in text.chars() {
        let x = chars.last().map_or(0.0, |last| last.x1 + track);
        chars.push(glyph(&piece.to_string(), x, 100.0, 10.0));
    }
    chars
}

#[test]
fn letters_spaced_evenly_with_their_spaces_drawn_read_as_words() {
    assert_eq!(
        texts(&build(tracked("ANNUAL REPORT", 3.0))),
        vec!["ANNUAL REPORT"]
    );
}

#[test]
fn one_kerned_pair_in_a_letter_spaced_line_leaves_its_tracking_alone() {
    let mut chars = tracked("ANNUAL REPORT", 3.0);
    let shift = 2.5;
    for char in &mut chars[1..] {
        char.x0 -= shift;
        char.x1 -= shift;
        char.origin_x -= shift;
    }
    assert_eq!(texts(&build(chars)), vec!["ANNUAL REPORT"]);
}

#[test]
fn figures_set_apart_after_one_drawn_space_keep_their_spaces() {
    let mut chars = tracked("Total ", 0.0);
    let mut last = chars.last().expect("drawn").clone();
    for digit in ["1", "2", "3", "4", "5", "6", "7"] {
        let gap = if digit == "1" { 0.0 } else { 3.0 };
        last = next_to(&last, digit, gap);
        chars.push(last.clone());
    }
    assert_eq!(texts(&build(chars)), vec!["Total 1 2 3 4 5 6 7"]);
}

#[test]
fn single_letters_set_apart_where_no_space_is_drawn_beside_them_keep_their_spaces() {
    let a = glyph("A", 0.0, 100.0, 10.0);
    let space = next_to(&a, " ", 0.0);
    let b = next_to(&space, "B", 0.0);
    let c = next_to(&b, "C", 3.0);
    assert_eq!(texts(&build(vec![a, space, b, c])), vec!["A B C"]);
    assert_eq!(
        texts(&build(tracked("A N N U A L", 3.0))),
        vec!["A N N U A L"]
    );
}

#[test]
fn a_line_of_only_whitespace_is_dropped() {
    let a = glyph(" ", 0.0, 100.0, 10.0);
    let b = next_to(&a, " ", 0.0);
    assert!(build(vec![a, b]).is_empty());
}

#[test]
fn runs_of_whitespace_inside_a_line_collapse_to_single_spaces() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let gap = next_to(&a, "  \t ", 0.0);
    let b = next_to(&gap, "b", 0.0);
    assert_eq!(texts(&build(vec![a, gap, b])), vec!["a b"]);
}

#[test]
fn no_glyphs_give_no_lines() {
    assert!(build(Vec::new()).is_empty());
}

#[test]
fn the_rect_of_a_line_is_the_union_of_its_glyphs() {
    let a = glyph("a", 10.0, 100.0, 10.0);
    let mut b = next_to(&a, "b", 0.0);
    b.y1 = 120.0;
    let b_x1 = b.x1;
    let lines = build(vec![a, b]);
    assert_eq!(
        lines[0].rect,
        Rect {
            x0: 10.0,
            y0: 98.0,
            x1: b_x1,
            y1: 120.0,
        }
    );
}

#[test]
fn the_size_and_baseline_of_a_line_are_the_medians_of_its_glyphs() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let mut b = next_to(&a, "b", 0.0);
    b.origin_y = 101.0;
    b.size = 10.0;
    let mut c = next_to(&b, "c", 0.0);
    c.origin_y = 100.5;
    c.size = 12.0;
    let lines = build(vec![a, b, c]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].size, 10.0);
    assert_eq!(lines[0].baseline, 100.5);
}

#[test]
fn the_font_of_a_line_is_the_one_covering_the_most_characters() {
    let a = glyph("a", 0.0, 100.0, 10.0);
    let b = next_to(&a, "b", 0.0);
    let mut ligature = next_to(&b, "ffi", 0.0);
    ligature.font = font(true);
    let lines = build(vec![a, b, ligature]);
    assert!(lines[0].font.bold);
}

#[test]
fn the_plain_font_wins_when_it_covers_more_characters() {
    let a = glyph("abc", 0.0, 100.0, 10.0);
    let mut b = next_to(&a, "d", 0.0);
    b.font = font(true);
    let lines = build(vec![a, b]);
    assert!(!lines[0].font.bold);
}

fn glyphs(words: &[(&str, f64)], gap: f64) -> Vec<TextChar> {
    let mut chars: Vec<TextChar> = Vec::new();
    for (word, width) in words {
        for (at, text) in word.chars().enumerate() {
            let x = match chars.last() {
                Some(last) if at == 0 => last.x1 + gap,
                Some(last) => last.x1,
                None => 0.0,
            };
            let mut char = glyph(&text.to_string(), x, 100.0, 10.0);
            char.x1 = x + width;
            chars.push(char);
        }
    }
    chars
}

#[test]
fn a_line_measures_its_first_word_from_its_glyphs() {
    let lines = build(glyphs(&[("WIDE", 9.0), ("narrow", 3.0)], 3.0));
    assert_eq!(texts(&lines), vec!["WIDE narrow"]);
    assert!((lines[0].first_word - 36.0).abs() < 1e-9);
}

#[test]
fn an_explicit_space_glyph_ends_the_first_word() {
    let lines = build(glyphs(&[("ab", 5.0), (" ", 3.0), ("cd", 5.0)], 0.0));
    assert_eq!(texts(&lines), vec!["ab cd"]);
    assert!((lines[0].first_word - 10.0).abs() < 1e-9);
}

#[test]
fn a_line_of_unspaced_script_measures_its_first_character() {
    let lines = build(glyphs(&[("\u{65e5}\u{672c}\u{8a9e}", 10.0)], 0.0));
    assert!((lines[0].first_word - 10.0).abs() < 1e-9);
}

fn line_of(text: &str, baseline: f64) -> Line {
    let mut chars = glyphs(&[(text, 5.0)], 0.0);
    for char in &mut chars {
        char.origin_y = baseline;
    }
    build(chars).remove(0)
}

#[test]
fn lines_of_unspaced_script_join_without_a_space() {
    let lines = [
        line_of("\u{4e26}\u{3073}", 20.0),
        line_of("\u{306b}\u{9053}", 10.0),
    ];
    assert_eq!(join_inline(&lines).text, "\u{4e26}\u{3073}\u{306b}\u{9053}");
}

#[test]
fn lines_of_spaced_script_join_with_a_space() {
    let lines = [line_of("wrapped", 20.0), line_of("words", 10.0)];
    assert_eq!(join_inline(&lines).text, "wrapped words");
}

#[test]
fn a_latin_word_beside_unspaced_script_keeps_its_space() {
    let lines = [
        line_of("\u{9053}", 30.0),
        line_of("word", 20.0),
        line_of("\u{6a2a}", 10.0),
    ];
    assert_eq!(join_inline(&lines).text, "\u{9053} word \u{6a2a}");
}

#[test]
fn a_hyphenated_word_still_joins_without_the_hyphen() {
    let lines = [line_of("recog-", 20.0), line_of("nized", 10.0)];
    assert_eq!(join_inline(&lines).text, "recognized");
}

#[test]
fn a_range_that_ends_a_line_in_a_dash_joins_its_upper_bound_without_a_space() {
    for dash in ['-', '\u{2013}'] {
        let lines = [
            line_of(&format!("advertising, 12, 167{dash}"), 20.0),
            line_of("68, 90", 10.0),
        ];
        assert_eq!(
            join_inline(&lines).text,
            format!("advertising, 12, 167{dash}68, 90")
        );
    }
}

#[test]
fn a_range_that_ends_a_line_in_a_dash_does_not_take_a_list_item_for_its_upper_bound() {
    for marker in ["2. Second item", "2) Second item"] {
        let lines = [line_of("winter of 1990-", 20.0), line_of(marker, 10.0)];
        assert_eq!(
            join_inline(&lines).text,
            format!("winter of 1990- {marker}")
        );
    }
}

#[test]
fn a_range_that_ends_a_line_in_a_dash_keeps_an_upper_bound_that_ends_a_sentence() {
    let lines = [
        line_of("pages 291\u{2013}", 20.0),
        line_of("300. ACM New York", 10.0),
    ];
    assert_eq!(
        join_inline(&lines).text,
        "pages 291\u{2013}300. ACM New York"
    );
}

#[test]
fn a_dash_after_a_word_or_before_a_word_keeps_the_space_at_a_line_break() {
    let lines = [line_of("see 12 \u{2013}", 20.0), line_of("68", 10.0)];
    assert_eq!(join_inline(&lines).text, "see 12 \u{2013} 68");
    let lines = [line_of("page 12\u{2013}", 20.0), line_of("and more", 10.0)];
    assert_eq!(join_inline(&lines).text, "page 12\u{2013} and more");
}

fn styled_glyph(text: &str, x: f64, bold: bool, italic: bool, link: Option<&str>) -> TextChar {
    let mut char = glyph(text, x, 100.0, 10.0);
    char.font = Arc::new(FontStyle {
        bold,
        italic,
        ..FontStyle::default()
    });
    char.link = link.map(Arc::from);
    char
}

fn run_summary(line: &Line) -> Vec<(&str, bool, bool, Option<&str>)> {
    line.runs
        .iter()
        .map(|run| {
            (
                &line.text[run.range.clone()],
                run.style.bold,
                run.style.italic,
                run.style.link.as_deref(),
            )
        })
        .collect()
}

fn scripts(line: &Line) -> Vec<(&str, Script)> {
    line.runs
        .iter()
        .map(|run| (&line.text[run.range.clone()], run.style.script))
        .collect()
}

fn with_script(text: &str, previous: &TextChar, size: f64, rise: f64) -> TextChar {
    glyph(text, previous.x1, previous.origin_y + rise, size)
}

#[test]
fn a_smaller_raised_glyph_is_a_superscript_of_its_line() {
    let word = glyph("word", 0.0, 100.0, 10.0);
    let mark = with_script("1", &word, 6.0, 3.5);
    let lines = build(vec![word, mark]);
    assert_eq!(texts(&lines), vec!["word1"]);
    assert_eq!(
        scripts(&lines[0]),
        vec![("word", Script::Normal), ("1", Script::Superscript)]
    );
}

#[test]
fn a_smaller_lowered_glyph_is_a_subscript_of_its_line() {
    let h = glyph("H", 0.0, 100.0, 12.0);
    let two = with_script("2", &h, 7.0, -1.2);
    let o = glyph("O", two.x1, 100.0, 12.0);
    let lines = build(vec![h, two, o]);
    assert_eq!(texts(&lines), vec!["H2O"]);
    assert_eq!(
        scripts(&lines[0]),
        vec![
            ("H", Script::Normal),
            ("2", Script::Subscript),
            ("O", Script::Normal)
        ]
    );
}

#[test]
fn a_mark_set_a_little_smaller_and_raised_against_its_word_is_a_superscript() {
    let word = glyph("mc", 0.0, 100.0, 10.0);
    let mark = with_script("2", &word, 8.5, 4.2);
    let after = glyph("in", mark.x1 + 2.5, 100.0, 10.0);
    let lines = build(vec![word, mark, after]);
    assert_eq!(texts(&lines), vec!["mc2 in"]);
    assert_eq!(
        scripts(&lines[0]),
        vec![
            ("mc", Script::Normal),
            ("2", Script::Superscript),
            (" in", Script::Normal)
        ]
    );
}

#[test]
fn a_word_a_little_smaller_and_raised_after_a_space_stays_plain() {
    let word = glyph("method:", 0.0, 100.0, 10.0);
    let answer = glyph("transfer", word.x1 + 3.0, 101.0, 8.5);
    let lines = build(vec![word, answer]);
    assert_eq!(texts(&lines), vec!["method: transfer"]);
    assert_eq!(
        scripts(&lines[0]),
        vec![("method: transfer", Script::Normal)]
    );
}

#[test]
fn a_little_smaller_text_raised_beyond_a_space_starts_its_own_line() {
    let word = glyph("considered", 0.0, 100.0, 10.0);
    let beside = glyph("alien", word.x1 + 3.0, 105.0, 9.0);
    assert_eq!(
        texts(&build(vec![word, beside])),
        vec!["considered", "alien"]
    );
}

#[test]
fn a_line_keeps_the_baseline_and_size_of_its_body_glyphs() {
    let word = glyph("word", 0.0, 100.0, 10.0);
    let first = with_script("1", &word, 6.0, 3.5);
    let second = with_script("2", &first, 6.0, 0.0);
    let line = build(vec![word, first, second]).remove(0);
    assert_eq!(line.baseline, 100.0);
    assert_eq!(line.size, 10.0);
}

#[test]
fn a_mark_raised_far_above_the_baseline_stays_on_its_line() {
    let word = glyph("word", 0.0, 100.0, 10.0);
    let mark = with_script("1", &word, 6.0, 5.0);
    let after = glyph("x", mark.x1, 100.0, 10.0);
    assert_eq!(texts(&build(vec![word, mark, after])), vec!["word1x"]);
}

#[test]
fn a_small_glyph_on_the_baseline_is_not_a_script() {
    let word = glyph("Word", 0.0, 100.0, 10.0);
    let small = glyph("s", word.x1, 100.0, 6.0);
    let lines = build(vec![word, small]);
    assert_eq!(scripts(&lines[0]), vec![("Words", Script::Normal)]);
}

#[test]
fn a_glyph_of_the_body_size_off_the_baseline_is_not_a_script() {
    let word = glyph("word", 0.0, 100.0, 10.0);
    let shifted = glyph("x", word.x1, 100.8, 10.0);
    let lines = build(vec![word, shifted]);
    assert_eq!(lines[0].runs.len(), 1);
    assert_eq!(lines[0].runs[0].style.script, Script::Normal);
}

#[test]
fn a_glyph_that_is_both_far_from_the_baseline_and_not_smaller_starts_a_new_line() {
    let word = glyph("word", 0.0, 100.0, 10.0);
    let below = glyph("x", word.x1, 94.0, 10.0);
    assert_eq!(texts(&build(vec![word, below])), vec!["word", "x"]);
}

#[test]
fn a_line_has_one_run_per_style_covering_its_text() {
    let chars = vec![
        styled_glyph("a", 0.0, false, false, None),
        styled_glyph("b", 5.0, true, false, None),
        styled_glyph("c", 10.0, true, true, None),
        styled_glyph("d", 15.0, false, false, Some("https://x.test/")),
    ];
    let lines = build(chars);
    assert_eq!(
        run_summary(&lines[0]),
        vec![
            ("a", false, false, None),
            ("b", true, false, None),
            ("c", true, true, None),
            ("d", false, false, Some("https://x.test/")),
        ]
    );
}

#[test]
fn an_inserted_space_belongs_to_the_run_before_it() {
    let chars = vec![
        styled_glyph("a", 0.0, true, false, None),
        styled_glyph("b", 8.0, false, false, None),
    ];
    let lines = build(chars);
    assert_eq!(
        run_summary(&lines[0]),
        vec![("a ", true, false, None), ("b", false, false, None)]
    );
}

#[test]
fn a_space_glyph_in_the_same_style_stays_in_the_run() {
    let chars = vec![
        styled_glyph("a", 0.0, false, true, None),
        styled_glyph(" ", 5.0, false, true, None),
        styled_glyph("b", 10.0, false, true, None),
    ];
    let lines = build(chars);
    assert_eq!(run_summary(&lines[0]), vec![("a b", false, true, None)]);
}

#[test]
fn runs_follow_the_text_after_white_space_is_trimmed() {
    let chars = vec![
        styled_glyph(" ", 0.0, true, false, None),
        styled_glyph("a", 5.0, false, false, None),
        styled_glyph(" ", 10.0, true, false, None),
    ];
    let lines = build(chars);
    assert_eq!(lines[0].text, "a");
    assert_eq!(run_summary(&lines[0]), vec![("a", false, false, None)]);
}

#[test]
fn joined_lines_keep_styles_and_drop_a_hyphen_with_its_run() {
    let first = build(vec![
        styled_glyph("a", 0.0, true, false, None),
        styled_glyph("-", 5.0, true, false, None),
    ]);
    let second = build(vec![
        styled_glyph("b", 0.0, true, false, None),
        styled_glyph("c", 5.0, false, false, None),
    ]);
    let joined = join_inline(first.iter().chain(second.iter()));
    assert_eq!(joined.text, "abc");
    assert_eq!(joined.runs.len(), 2);
    assert_eq!(joined.runs[0].range, 0..2);
    assert!(joined.runs[0].style.bold);
}

#[test]
fn a_space_between_joined_lines_takes_the_style_of_the_line_before() {
    let first = build(vec![styled_glyph("a", 0.0, false, true, None)]);
    let second = build(vec![styled_glyph("b", 0.0, false, true, None)]);
    let joined = join_inline(first.iter().chain(second.iter()));
    assert_eq!(joined.text, "a b");
    assert_eq!(joined.runs.len(), 1);
}

#[test]
fn counting_lines_agrees_with_building_them() {
    let mut stream = Vec::new();
    let mut baseline = 100.0;
    for step in 0..400 {
        let text = match step % 7 {
            0 => " ",
            1 => "a",
            2 => "a",
            3 => "b",
            4 => "",
            _ => "cd",
        };
        let x = f64::from((step * 37) % 90) * 0.5;
        if step % 11 == 0 {
            baseline += 6.0 * f64::from(step % 3);
        }
        stream.push(glyph(text, x, baseline, 10.0));
        if step % 5 == 0 {
            stream.push(glyph(text, x + 0.05, baseline, 10.0));
        }
    }
    for length in 0..=stream.len() {
        let siblings = Siblings::of(&stream[..length]);
        let mut count = LineCount::new(&siblings);
        for char in &stream[..length] {
            count.push(char);
        }
        assert_eq!(count.lines(), build(stream[..length].to_vec()).len());
    }
}

fn marker_then_text(marker: &str, gap: f64) -> Vec<TextChar> {
    let mark = glyph(marker, 10.0, 100.0, 10.0);
    let first = glyph("T", mark.x1 + gap, 100.0, 10.0);
    let second = next_to(&first, "x", 0.0);
    vec![mark, first, second]
}

fn marker_rows(markers: [(&str, f64); 2], gap: f64) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (row, (marker, x)) in markers.into_iter().enumerate() {
        let baseline = 100.0 - 20.0 * row as f64;
        let mark = glyph(marker, x, baseline, 10.0);
        let first = glyph("T", mark.x1 + gap, baseline, 10.0);
        let second = next_to(&first, "x", 0.0);
        chars.extend([mark, first, second]);
    }
    chars
}

fn far_rows(rows: &[(&str, f64)]) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (row, (marker, text_x)) in rows.iter().enumerate() {
        let baseline = 100.0 - 20.0 * row as f64;
        let mark = glyph(marker, 10.0, baseline, 10.0);
        let first = glyph("T", *text_x, baseline, 10.0);
        let second = next_to(&first, "x", 0.0);
        chars.extend([mark, first, second]);
    }
    chars
}

#[test]
fn markers_that_count_up_join_their_far_text() {
    let chars = far_rows(&[("(1)", 200.0), ("(2)", 200.0), ("(3)", 200.0)]);
    assert_eq!(texts(&build(chars)), vec!["(1) Tx", "(2) Tx", "(3) Tx"]);
    let chars = far_rows(&[("1.", 200.0), ("2.", 200.0)]);
    assert_eq!(texts(&build(chars)), vec!["1. Tx", "2. Tx"]);
}

#[test]
fn the_line_count_follows_far_markers_that_count_up() {
    let chars = far_rows(&[("(1)", 200.0), ("(2)", 200.0), ("(3)", 200.0)]);
    let siblings = Siblings::of(&chars);
    let mut count = LineCount::new(&siblings);
    for char in &chars {
        count.push(char);
    }
    assert_eq!(count.lines(), 3);
}

#[test]
fn repeated_far_markers_do_not_join_their_text() {
    let chars = far_rows(&[("(785)", 200.0), ("(785)", 200.0)]);
    assert_eq!(texts(&build(chars)), vec!["(785)", "Tx", "(785)", "Tx"]);
}

#[test]
fn a_far_marker_with_no_consecutive_sibling_does_not_join_its_text() {
    let chars = far_rows(&[("970.", 200.0), ("972.", 200.0)]);
    assert_eq!(texts(&build(chars)), vec!["970.", "Tx", "972.", "Tx"]);
}

#[test]
fn a_far_marker_after_text_on_its_baseline_does_not_join() {
    let lead = glyph("A", 10.0, 100.0, 10.0);
    let mark = glyph("2.", 100.0, 100.0, 10.0);
    let text = glyph("T", 300.0, 100.0, 10.0);
    let next = glyph("3.", 100.0, 80.0, 10.0);
    let first = glyph("T", 300.0, 80.0, 10.0);
    let second = next_to(&first, "x", 0.0);
    let chars = vec![lead, mark, text, next, first, second];
    assert_eq!(texts(&build(chars)), vec!["A", "2.", "T", "3.", "Tx"]);
}

#[test]
fn far_markers_whose_texts_start_at_different_x_do_not_join() {
    let chars = far_rows(&[("(1)", 200.0), ("(2)", 260.0)]);
    assert_eq!(texts(&build(chars)), vec!["(1)", "Tx", "(2)", "Tx"]);
}

#[test]
fn a_far_marker_whose_row_has_a_third_part_far_off_does_not_join() {
    let mut chars = Vec::new();
    for (row, marker) in ["1.", "2.", "3."].into_iter().enumerate() {
        let baseline = 100.0 - 20.0 * row as f64;
        let mark = glyph(marker, 10.0, baseline, 10.0);
        let name = glyph("T", 200.0, baseline, 10.0);
        let score = glyph("9", 350.0, baseline, 10.0);
        chars.extend([mark, name, score]);
    }
    let lines = build(chars);
    let texts = texts(&lines);
    assert_eq!(texts.len(), 9, "{texts:?}");
    assert_eq!(texts[0], "1.");
}

#[test]
fn a_far_marker_whose_row_has_a_far_part_after_a_near_break_does_not_join() {
    let mut chars = Vec::new();
    for (row, marker) in ["1.", "2.", "3."].into_iter().enumerate() {
        let baseline = 100.0 - 20.0 * row as f64;
        let mark = glyph(marker, 10.0, baseline, 10.0);
        let name = glyph("Alice", 200.0, baseline, 10.0);
        let surname = glyph("Kim", 200.0 + name.x1 - name.x0 + 20.0, baseline, 10.0);
        let score = glyph("91", 400.0, baseline, 10.0);
        chars.extend([mark, name, surname, score]);
    }
    let lines = build(chars);
    let texts = texts(&lines);
    assert_eq!(texts.len(), 12, "{texts:?}");
    assert_eq!(texts[0], "1.");
}

#[test]
fn a_far_marker_joins_when_only_the_sibling_row_has_no_third_part() {
    let mut chars = far_rows(&[("1.", 200.0), ("2.", 200.0)]);
    let mark = glyph("3.", 10.0, 40.0, 10.0);
    let name = glyph("T", 200.0, 40.0, 10.0);
    let score = glyph("9", 350.0, 40.0, 10.0);
    chars.extend([mark, name, score]);
    let lines = build(chars);
    let texts = texts(&lines);
    assert_eq!(&texts[..2], ["1. Tx", "2. Tx"], "{texts:?}");
    assert_eq!(&texts[2..], ["3.", "T", "9"], "{texts:?}");
}

#[test]
fn a_bullet_alone_joins_text_set_apart_by_a_hanging_indent() {
    let chars = marker_rows([("\u{2022}", 10.0), ("\u{2022}", 10.0)], 25.0);
    assert_eq!(texts(&build(chars)), vec!["\u{2022} Tx", "\u{2022} Tx"]);
}

#[test]
fn a_number_alone_joins_text_set_apart_by_a_hanging_indent() {
    let chars = marker_rows([("12.", 10.0), ("13.", 10.0)], 25.0);
    assert_eq!(texts(&build(chars)), vec!["12. Tx", "13. Tx"]);
}

#[test]
fn a_marker_alone_with_none_of_its_kind_in_its_column_stays_apart_from_text() {
    assert_eq!(
        texts(&build(marker_then_text("(99)", 25.0))),
        vec!["(99)", "Tx"]
    );
    assert_eq!(
        texts(&build(marker_then_text("\u{2022}", 25.0))),
        vec!["\u{2022}", "Tx"]
    );
    let other_column = marker_rows([("\u{2022}", 10.0), ("\u{2022}", 200.0)], 25.0);
    assert_eq!(texts(&build(other_column)).len(), 4);
    let other_kind = marker_rows([("\u{2022}", 10.0), ("12.", 10.0)], 25.0);
    assert_eq!(texts(&build(other_kind)).len(), 4);
}

#[test]
fn joining_a_marker_to_its_text_keeps_the_marker_as_it_is() {
    let chars = marker_rows([("(1)", 10.0), ("(2)", 10.0)], 25.0);
    assert_eq!(texts(&build(chars)), vec!["(1) Tx", "(2) Tx"]);
}

#[test]
fn a_marker_does_not_join_text_set_further_apart_than_a_hanging_indent() {
    assert_eq!(
        texts(&build(marker_then_text("\u{2022}", 45.0))),
        vec!["\u{2022}", "Tx"]
    );
}

#[test]
fn a_hyphen_or_an_asterisk_alone_stays_apart_from_text_at_a_wide_gap() {
    for plain in ["-", "*", "\u{2013}"] {
        assert_eq!(
            texts(&build(marker_then_text(plain, 25.0))),
            vec![plain, "Tx"],
            "{plain:?}"
        );
    }
}

#[test]
fn a_marker_after_other_text_does_not_widen_the_line() {
    let word = glyph("W", 10.0, 100.0, 10.0);
    let dot = next_to(&word, "\u{2022}", 1.0);
    let far = next_to(&dot, "T", 25.0);
    assert_eq!(texts(&build(vec![word, dot, far])), vec!["W\u{2022}", "T"]);
}

#[test]
fn text_set_apart_on_another_baseline_does_not_join_a_marker() {
    let mark = glyph("\u{2022}", 10.0, 100.0, 10.0);
    let text = glyph("T", mark.x1 + 25.0, 80.0, 10.0);
    assert_eq!(texts(&build(vec![mark, text])), vec!["\u{2022}", "T"]);
}

#[test]
fn the_line_count_follows_a_marker_that_joins_wide_text() {
    for chars in [
        marker_rows([("\u{2022}", 10.0), ("\u{2022}", 10.0)], 25.0),
        marker_rows([("\u{2022}", 10.0), ("\u{2022}", 10.0)], 45.0),
        marker_rows([("-", 10.0), ("-", 10.0)], 25.0),
        marker_then_text("\u{2022}", 25.0),
    ] {
        let siblings = Siblings::of(&chars);
        let mut count = LineCount::new(&siblings);
        for char in &chars {
            count.push(char);
        }
        assert_eq!(count.lines(), build(chars.clone()).len());
    }
}

#[test]
fn a_long_line_costs_one_marker_check_and_no_more_per_glyph() {
    let chars: Vec<TextChar> = (0..4_000)
        .map(|at| glyph("a", 10.0 + at as f64 * 5.0, 100.0, 10.0))
        .collect();
    let small = work::measure(|| build(chars[..1_000].to_vec())).1;
    let large = work::measure(|| build(chars)).1;
    assert!(large <= 5 * small + 1_000, "{small} then {large}");
}

#[test]
fn a_line_loses_the_bullet_the_layout_put_in_front_of_it_and_keeps_the_rest() {
    let mut bullet = glyph("\u{25AA}", 10.0, 100.0, 10.0);
    bullet.font = Arc::new(FontStyle::bullet());
    let item = glyph("Item", 20.0, 100.0, 10.0);
    let lines = build(vec![bullet, item]);
    assert_eq!(lines[0].text, "\u{25AA} Item");
    let plain = lines.into_iter().next().map(Line::without_bullet);
    assert_eq!(plain.as_ref().map(|line| line.text.as_str()), Some("Item"));
    assert_eq!(plain.map(|line| line.runs.len()), Some(1));
}

#[test]
fn a_line_without_its_bullet_keeps_one_word_range_per_word() {
    let mut bullet = glyph("\u{25AA}", 10.0, 100.0, 10.0);
    bullet.font = Arc::new(FontStyle::bullet());
    let item = glyph("Item", 20.0, 100.0, 10.0);
    let line = build(vec![bullet, item]).remove(0);
    assert_eq!(line.words.len(), 2);
    let plain = line.without_bullet();
    assert_eq!(plain.words.len(), 1);
    assert!(plain.word_spans().is_some());
}

#[test]
fn only_the_first_piece_of_a_split_line_keeps_the_bullet() {
    let mut bullet = glyph("\u{25AA}", 10.0, 100.0, 10.0);
    bullet.font = Arc::new(FontStyle::bullet());
    let first = glyph("one", 20.0, 100.0, 10.0);
    let second = glyph("two", 40.0, 100.0, 10.0);
    let line = build(vec![bullet, first, second]).remove(0);
    let lead = line.bullet;
    assert!(lead > 0);
    let spans = line.word_spans().unwrap();
    let pieces = line.split_at_words(&spans, &[2]);
    assert_eq!(pieces[0].bullet, lead);
    assert_eq!(pieces[1].bullet, 0);
}

#[test]
fn a_line_is_cut_into_pieces_before_the_named_words() {
    let mut inline = Inline::default();
    inline.push("one two ", &Style::default());
    inline.push("three four", &Style::default());
    let line = Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: inline.text.clone(),
        runs: inline.runs.clone(),
        rect: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: 10.0,
        },
        baseline: 2.0,
        size: 10.0,
        font: font(false),
        first_word: 20.0,
        bullet: 0,
        splits_word: false,
        words: vec![(0.0, 20.0), (30.0, 50.0), (60.0, 80.0), (85.0, 100.0)],
    };
    let spans = line.word_spans().unwrap();
    let pieces = line.split_at_words(&spans, &[1, 3]);
    assert_eq!(texts(&pieces), vec!["one", "two three", "four"]);
    assert_eq!(pieces[0].rect.x1, 20.0);
    assert_eq!((pieces[1].rect.x0, pieces[1].rect.x1), (30.0, 80.0));
    assert_eq!(pieces[1].first_word, 20.0);
    assert_eq!(pieces[2].words, vec![(85.0, 100.0)]);
    assert_eq!(line.split_at_words(&spans, &[]), vec![line.clone()]);
}

fn spaced(text: &str, words: &[(f64, f64)]) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: crate::layout::LineTag::None,
        text: text.into(),
        runs: plain_runs(text),
        rect: Rect {
            x0: words[0].0,
            y0: 0.0,
            x1: words[words.len() - 1].1,
            y1: 10.0,
        },
        baseline: 2.0,
        size: 10.0,
        font: Arc::new(FontStyle::default()),
        first_word: words[0].1 - words[0].0,
        bullet: 0,
        splits_word: false,
        words: words.to_vec(),
    }
}

#[test]
fn a_number_set_apart_from_the_text_before_it_is_a_page_number() {
    let apart = spaced(
        "Chapter One 21",
        &[(0.0, 30.0), (35.0, 50.0), (300.0, 310.0)],
    );
    assert!(apart.ends_in_page_number());
    let close = spaced("Chapter One 21", &[(0.0, 30.0), (35.0, 50.0), (53.0, 63.0)]);
    assert!(!close.ends_in_page_number());
}

#[test]
fn a_line_of_unspaced_script_is_full_when_one_more_character_would_not_fit() {
    let above = spaced("abc def", &[(0.0, 30.0), (35.0, 280.0)]);
    let unspaced = spaced("\u{4e00}\u{4e8c}\u{4e09}", &[(0.0, 100.0)]);
    let spaced_next = spaced("word next", &[(0.0, 100.0), (105.0, 150.0)]);
    assert!(!above.is_full_before_any_character(&unspaced, 295.0));
    assert!(above.is_full_before_any_character(&unspaced, 285.0));
    assert!(above.is_full_before(&unspaced, 285.0));
    assert!(above.is_full_before_any_character(&spaced_next, 300.0));
}

#[test]
fn a_justified_line_ending_in_a_year_is_not_a_page_number() {
    let line = spaced(
        "sales rose sharply in 2019",
        &[
            (0.0, 30.0),
            (42.0, 64.0),
            (77.0, 109.0),
            (121.0, 134.0),
            (146.0, 166.0),
        ],
    );
    assert!(!line.ends_in_page_number());
}

#[test]
fn a_number_after_one_wide_gap_on_a_line_of_two_words_is_a_page_number() {
    assert!(spaced("Index 5", &[(0.0, 30.0), (60.0, 66.0)]).ends_in_page_number());
    assert!(!spaced("Index 5", &[(0.0, 30.0), (33.0, 39.0)]).ends_in_page_number());
}

#[test]
fn a_number_after_leader_dots_is_a_page_number() {
    for text in [
        "Notes . . . . . . . . 14",
        "Notes ........ xiv",
        "Notes \u{2026} 9",
    ] {
        let line = spaced(text, &[(0.0, 30.0)]);
        assert!(line.ends_in_page_number(), "{text}");
    }
    assert!(!spaced("Notes ... 14", &[(0.0, 30.0)]).ends_in_page_number());
}

#[test]
fn a_line_that_does_not_end_in_a_short_number_is_not_a_page_number() {
    for text in ["Chapter One", "Revenue grew 12345", "Total 1,200", "a b"] {
        let line = spaced(text, &[(0.0, 10.0), (300.0, 310.0)]);
        assert!(!line.ends_in_page_number(), "{text}");
    }
}

#[test]
fn a_line_of_unspaced_script_may_fall_short_by_the_characters_the_line_breaking_rules_pull_down() {
    let above = spaced("abc def", &[(0.0, 30.0), (35.0, 280.0)]);
    let plain = spaced("\u{4f5c}\u{4e1a}", &[(0.0, 100.0)]);
    let marked = spaced("\u{4f5c}\u{3002}\u{4e00}", &[(0.0, 100.0)]);
    let bracketed = spaced("\u{ff08}\u{ff14}\u{ff09}\u{4e00}", &[(0.0, 100.0)]);
    assert!(!above.is_full_before_any_character(&plain, 302.0));
    assert!(above.is_full_before_any_character(&marked, 302.0));
    assert!(!above.is_full_before_any_character(&marked, 310.0));
    assert!(above.is_full_before_any_character(&bracketed, 310.0));
}

#[test]
fn a_short_token_after_leader_dots_or_a_wide_gap_is_a_set_apart_cell() {
    let leaders = spaced("Total . . . . \u{25b6}", &[(0.0, 30.0)]);
    assert!(leaders.ends_in_set_apart_cell());
    assert!(!leaders.ends_in_page_number());
    let gap = spaced(
        "see below \u{25b6}",
        &[(0.0, 30.0), (35.0, 60.0), (300.0, 308.0)],
    );
    assert!(gap.ends_in_set_apart_cell());
    let close = spaced(
        "see below \u{25b6}",
        &[(0.0, 30.0), (35.0, 60.0), (63.0, 71.0)],
    );
    assert!(!close.ends_in_set_apart_cell());
}

#[test]
fn a_part_of_any_length_after_a_wide_gap_is_a_set_apart_part() {
    let far = spaced(
        "North Valley College ENG101",
        &[(0.0, 40.0), (45.0, 80.0), (85.0, 130.0), (300.0, 340.0)],
    );
    assert!(far.ends_in_set_apart_part());
    let near = spaced(
        "North Valley College ENG101",
        &[(0.0, 40.0), (45.0, 80.0), (85.0, 130.0), (135.0, 175.0)],
    );
    assert!(!near.ends_in_set_apart_part());
    let two = spaced("Index ENG101", &[(0.0, 30.0), (300.0, 340.0)]);
    assert!(two.ends_in_set_apart_part());
}

fn courier() -> Arc<FontStyle> {
    Arc::new(FontStyle {
        name: "Courier".to_string(),
        monospace: true,
        ..FontStyle::default()
    })
}

fn typed(text: &str, column: usize, baseline: f64) -> TextChar {
    let at = 20.0 + 6.0 * column as f64;
    TextChar {
        font: courier(),
        x1: at + 6.0,
        ..glyph(text, at, baseline, 10.0)
    }
}

fn typed_row(text: &str, baseline: f64) -> Vec<TextChar> {
    text.chars()
        .enumerate()
        .filter(|(_, char)| *char != ' ')
        .map(|(column, char)| typed(&char.to_string(), column, baseline))
        .collect()
}

#[test]
fn a_line_of_glyphs_at_one_advance_in_a_monospace_font_lays_out_on_its_grid() {
    let lines = build(typed_row("    if x {", 100.0));

    let mono = lines[0].mono.as_deref().unwrap();
    assert_eq!(mono.text, "if x {");
    assert_eq!((mono.x0, mono.pitch, mono.cells), (44.0, 6.0, 6));
}

#[test]
fn a_gap_of_whole_columns_inside_a_monospace_line_is_kept_as_spaces() {
    let lines = build(typed_row("a =  b", 100.0));

    assert_eq!(lines[0].mono.as_deref().unwrap().text, "a =  b");
}

#[test]
fn a_monospace_flag_on_proportional_glyphs_makes_no_grid() {
    let mut chars = typed_row("mill", 100.0);
    chars[1] = TextChar {
        x1: chars[1].x0 + 3.0,
        ..chars[1].clone()
    };

    assert!(build(chars)[0].mono.is_none());
}

#[test]
fn a_line_in_a_proportional_font_makes_no_grid() {
    let chars = vec![glyph("a", 0.0, 100.0, 10.0), glyph("b", 5.0, 100.0, 10.0)];

    assert!(build(chars)[0].mono.is_none());
}

#[test]
fn a_linked_monospace_line_makes_no_grid() {
    let mut chars = typed_row("go()", 100.0);
    chars[0].link = Some("https://example.com".into());

    assert!(build(chars)[0].mono.is_none());
}

#[test]
fn a_line_takes_the_tag_its_glyphs_share() {
    let mut first = glyph("Chap", 0.0, 100.0, 10.0);
    let mut second = next_to(&first, "ter", 5.0);
    first.tag = crate::text::Tag::Heading(2);
    second.tag = crate::text::Tag::Heading(2);
    let lines = build(vec![first, second]);
    assert_eq!(lines[0].tag, crate::layout::LineTag::Heading(2));
}

#[test]
fn a_line_whose_glyphs_differ_in_tag_has_none() {
    let mut first = glyph("Chap", 0.0, 100.0, 10.0);
    let second = next_to(&first, "ter", 5.0);
    first.tag = crate::text::Tag::Heading(2);
    let lines = build(vec![first, second]);
    assert_eq!(lines[0].tag, crate::layout::LineTag::None);
}

#[test]
fn a_space_between_tagged_glyphs_does_not_spoil_the_tag() {
    let mut first = glyph("Chap", 0.0, 100.0, 10.0);
    let mut space = next_to(&first, " ", 0.0);
    let mut second = next_to(&space, "ter", 0.0);
    for char in [&mut first, &mut second] {
        char.tag = crate::text::Tag::Paragraph;
    }
    space.tag = crate::text::Tag::None;
    let lines = build(vec![first, space, second]);
    assert_eq!(lines[0].tag, crate::layout::LineTag::Paragraph);
}

#[test]
fn a_line_that_holds_two_cells_of_one_table_is_marked_as_mixing_them() {
    use crate::layout::LineTag;
    let cell = |table, id| LineTag::Cell {
        table,
        id: crate::text::CellId(id),
    };
    let (a, b) = (cell(0, 0), cell(0, 1));
    assert_eq!(a.join(a), a);
    assert_eq!(a.join(b), LineTag::Cells(0));
    assert_eq!(LineTag::Cells(0).join(b), LineTag::Cells(0));
    assert_eq!(b.join(LineTag::Cells(0)), LineTag::Cells(0));
    assert_eq!(a.join(cell(1, 2)), LineTag::None);
    assert_eq!(a.join(LineTag::Paragraph), LineTag::None);
    assert_eq!(a.join(LineTag::None), LineTag::None);
}

fn marker_rows_apart(markers: [(&str, f64); 2]) -> Vec<TextChar> {
    let mut chars = Vec::new();
    for (row, (marker, gap)) in markers.into_iter().enumerate() {
        let baseline = 100.0 - 20.0 * row as f64;
        let mark = glyph(marker, 10.0, baseline, 10.0);
        let first = glyph("T", mark.x1 + gap, baseline, 10.0);
        let second = next_to(&first, "x", 0.0);
        chars.extend([mark, first, second]);
    }
    chars
}

#[test]
fn a_marker_alone_joins_its_text_when_a_marker_in_its_column_opens_a_line_with_its_text() {
    let chars = marker_rows_apart([("[1]", 25.0), ("[2]", 8.0)]);
    assert_eq!(texts(&build(chars)), vec!["[1] Tx", "[2] Tx"]);
}

#[test]
fn a_word_of_letters_or_digits_opening_a_line_is_no_sibling_of_a_marker_alone() {
    let chars = marker_rows_apart([("[1]", 25.0), ("A", 8.0)]);
    assert_eq!(texts(&build(chars)), vec!["[1]", "Tx", "A Tx"]);
}

fn seam_line(gap: f64, drawn_space: bool) -> Vec<TextChar> {
    let mut chars = vec![glyph("\u{c740}", 0.0, 100.0, 10.0)];
    let mut space = next_to(&chars[0], " ", 0.0);
    space.x1 = space.x0 + 3.0;
    let mut digit = next_to(&space, "3", 0.0);
    if !drawn_space {
        digit = next_to(&chars[0], "3", 3.0);
    } else {
        chars.push(space);
    }
    let month = next_to(&digit, "\u{c6d4}", gap);
    chars.extend([digit, month]);
    chars
}

#[test]
fn a_gap_narrower_than_a_drawn_space_at_a_script_seam_is_no_space() {
    assert_eq!(
        texts(&build(seam_line(2.0, true))),
        vec!["\u{c740} 3\u{c6d4}"]
    );
}

#[test]
fn a_gap_as_wide_as_a_drawn_space_at_a_script_seam_is_a_space() {
    assert_eq!(
        texts(&build(seam_line(3.5, true))),
        vec!["\u{c740} 3 \u{c6d4}"]
    );
}

#[test]
fn a_script_seam_on_a_page_without_drawn_spaces_keeps_its_space() {
    assert_eq!(
        texts(&build(seam_line(2.0, false))),
        vec!["\u{c740} 3 \u{c6d4}"]
    );
}

#[test]
fn a_narrow_gap_between_words_of_one_script_stays_a_space() {
    let mut chars = seam_line(2.0, true);
    chars[2].text = "a".into();
    chars[3].text = "b".into();
    assert_eq!(texts(&build(chars)), vec!["\u{c740} a b"]);
}

#[test]
fn the_narrowest_space_on_the_page_measures_seams_in_other_lines() {
    let mut chars = seam_line(2.0, true);
    for char in &mut chars[2..] {
        char.origin_y = 80.0;
        char.y0 -= 20.0;
        char.y1 -= 20.0;
    }
    let below = chars[2].x0;
    for char in &mut chars[2..] {
        char.x0 -= below;
        char.x1 -= below;
        char.origin_x -= below;
    }
    assert_eq!(texts(&build(chars)), vec!["\u{c740}", "3\u{c6d4}"]);
}

#[test]
fn a_seam_a_hair_narrower_than_a_drawn_space_is_no_space_and_a_hair_wider_is_one() {
    assert_eq!(
        texts(&build(seam_line(2.9, true))),
        vec!["\u{c740} 3\u{c6d4}"]
    );
    assert_eq!(
        texts(&build(seam_line(3.1, true))),
        vec!["\u{c740} 3 \u{c6d4}"]
    );
}

#[test]
fn ideographic_and_thin_spaces_do_not_measure_a_seam() {
    for blank in ["\u{3000}", "\u{2009}"] {
        let mut chars = seam_line(2.0, true);
        chars[1].text = blank.into();
        assert_eq!(
            texts(&build(chars)),
            vec!["\u{c740} 3 \u{c6d4}"],
            "{blank:?}"
        );
    }
}

#[test]
fn a_space_drawn_in_another_font_does_not_measure_a_seam() {
    let mut chars = seam_line(2.0, true);
    chars[1].font = font(true);
    assert_eq!(texts(&build(chars)), vec!["\u{c740} 3 \u{c6d4}"]);
}

fn two_font_seam(gap: f64) -> Vec<TextChar> {
    let wide = glyph("\u{c740}", 0.0, 100.0, 10.0);
    let mut wide_space = next_to(&wide, " ", 0.0);
    wide_space.x1 = wide_space.x0 + 5.0;
    let before = next_to(&wide_space, "\u{ac00}", 0.0);
    let mut digit = next_to(&before, "3", gap);
    digit.font = font(true);
    let mut latin_space = next_to(&digit, " ", 0.0);
    latin_space.x1 = latin_space.x0 + 2.5;
    latin_space.font = font(true);
    let mut after = next_to(&latin_space, "x", 0.0);
    after.font = font(true);
    vec![wide, wide_space, before, digit, latin_space, after]
}

#[test]
fn a_seam_between_two_fonts_is_measured_by_the_narrower_of_their_spaces() {
    assert_eq!(
        texts(&build(two_font_seam(3.0))),
        vec!["\u{c740} \u{ac00} 3 x"]
    );
    assert_eq!(
        texts(&build(two_font_seam(2.0))),
        vec!["\u{c740} \u{ac00}3 x"]
    );
}

#[test]
fn a_circled_number_before_wide_script_keeps_its_space() {
    let mut chars = seam_line(2.0, true);
    chars[2].text = "\u{2460}".into();
    chars[3].text = "\u{4e00}".into();
    assert_eq!(texts(&build(chars)), vec!["\u{c740} \u{2460} \u{4e00}"]);
}
