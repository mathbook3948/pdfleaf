use super::*;
use crate::layout::LineTag;
use crate::layout::Rect;
use crate::layout::join_inline;
use crate::layout::plain_runs;
use crate::text::FontStyle;
use std::sync::Arc;

fn line(text: &str, baseline: f64, word_end: f64, x1: f64) -> Line {
    Line {
        mono: None,
        annotation: false,
        tag: LineTag::None,
        runs: plain_runs(text),
        text: text.into(),
        rect: Rect {
            x0: 90.0,
            y0: baseline - 2.0,
            x1,
            y1: baseline + 9.0,
        },
        baseline,
        size: 11.0,
        font: Arc::new(FontStyle::default()),
        first_word: 11.0,
        bullet: 0,
        splits_word: false,
        words: vec![(90.0, word_end)],
    }
}

fn joined(lines: &mut [Line]) -> String {
    mark(lines);
    join_inline(lines.iter()).text
}

#[test]
fn a_korean_word_broken_where_no_space_was_drawn_joins_without_one() {
    let mut lines = [
        line("담당자는 분기마", 666.0, 518.2, 518.2),
        line("다 실적을 보고하고 신규", 651.0, 519.5, 523.0),
        line("사업의 진행 상황", 636.0, 260.0, 260.0),
    ];
    assert_eq!(
        joined(&mut lines),
        "담당자는 분기마다 실적을 보고하고 신규 사업의 진행 상황"
    );
}

#[test]
fn a_page_that_draws_no_space_at_any_line_end_keeps_word_breaks() {
    let mut lines = [
        line("담당자는 분기마", 666.0, 518.2, 518.2),
        line("다 실적을", 651.0, 300.0, 300.0),
    ];
    assert_eq!(joined(&mut lines), "담당자는 분기마 다 실적을");
}

#[test]
fn a_latin_line_end_is_never_a_broken_word() {
    let mut lines = [
        line("the report", 666.0, 518.2, 518.2),
        line("goes on and", 651.0, 519.5, 523.0),
        line("ends", 636.0, 260.0, 260.0),
    ];
    assert_eq!(joined(&mut lines), "the report goes on and ends");
}
