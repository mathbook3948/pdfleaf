use super::tests::block_of;
use super::tests::page;
use super::tests::styled;
use super::tests::table_of;
use super::*;
use crate::layout::Cell;
use crate::layout::Script;
use crate::layout::Style;

type Piece = (&'static str, bool);

fn prose(text: &'static str) -> Piece {
    (text, false)
}

fn code(text: &'static str) -> Piece {
    (text, true)
}

fn line_of(pieces: &[Piece]) -> Line {
    let mut inline = Inline::default();
    for (text, code) in pieces {
        inline.push(
            text,
            &Style {
                code: *code,
                ..Style::default()
            },
        );
    }
    Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    }
}

fn render_lines(lines: &[&[Piece]]) -> String {
    page(vec![block_of(
        lines.iter().map(|pieces| line_of(pieces)).collect(),
    )])
}

fn render_one(pieces: &[Piece]) -> String {
    render_lines(&[pieces])
}

#[test]
fn a_monospace_word_in_a_sentence_is_a_code_span() {
    let rendered = render_one(&[prose("Call "), code("read_document()"), prose(" now.")]);

    assert_eq!(rendered, "Call `read_document()` now.\n");
}

#[test]
fn a_flag_and_a_path_are_code_spans() {
    let rendered = render_one(&[
        prose("Pass "),
        code("--release"),
        prose(" and edit "),
        code("/etc/hosts"),
        prose("."),
    ]);

    assert_eq!(rendered, "Pass `--release` and edit `/etc/hosts`.\n");
}

#[test]
fn nothing_inside_a_code_span_is_escaped() {
    let rendered = render_one(&[
        prose("Use "),
        code("*ptr_a_*_b [x](y) <b> &amp; \\"),
        prose(" here, once, and then again later."),
    ]);

    assert_eq!(
        rendered,
        "Use `*ptr_a_*_b [x](y) <b> &amp; \\` here, once, and then again later.\n"
    );
}

#[test]
fn the_fence_is_longer_than_any_backtick_run_inside() {
    let rendered = render_one(&[prose("Type "), code("a`b``c"), prose(" now.")]);

    assert_eq!(rendered, "Type ```a`b``c``` now.\n");
}

#[test]
fn a_span_that_starts_or_ends_with_a_backtick_is_padded_with_a_space() {
    let rendered = render_one(&[
        prose("Type "),
        code("`x"),
        prose(" or "),
        code("y`"),
        prose(" now."),
    ]);

    assert_eq!(rendered, "Type `` `x `` or `` y` `` now.\n");
}

#[test]
fn a_backtick_of_the_prose_beside_a_span_is_escaped() {
    let rendered = render_one(&[prose("A ` mark and "), code("code"), prose(" and `.")]);

    assert_eq!(rendered, "A \\` mark and `code` and `.\n");
}

#[test]
fn a_line_that_is_all_monospace_stays_plain() {
    assert_eq!(render_one(&[code("read_document()")]), "read_document()\n");
}

#[test]
fn a_paragraph_of_monospace_lines_stays_plain() {
    let rendered = render_lines(&[&[code("first line of")], &[code("typed text here")]]);

    assert_eq!(rendered, "first line of typed text here\n");
}

#[test]
fn a_span_that_wraps_across_a_line_is_one_span() {
    let rendered = render_lines(&[
        &[prose("Run "), code("cargo build")],
        &[code("--release"), prose(" to build.")],
    ]);

    assert_eq!(rendered, "Run `cargo build --release` to build.\n");
}

#[test]
fn a_hyphen_that_ends_a_wrapped_span_is_kept() {
    let rendered = render_lines(&[
        &[prose("Pass "), code("--dry-")],
        &[code("run"), prose(" to try it.")],
    ]);

    assert_eq!(rendered, "Pass `--dry- run` to try it.\n");
}

#[test]
fn a_span_made_of_digits_and_dots_is_not_code() {
    let rendered = render_one(&[prose("Chapter 1 "), code("......... 2")]);

    assert_eq!(rendered, "Chapter 1 ......... 2\n");
}

#[test]
fn a_span_in_a_heading_is_a_code_span() {
    let heading = block_of(vec![line_of(&[
        prose("The "),
        code("parse_page()"),
        prose(" function"),
    ])]);
    let rendered = render_page(&[heading], &[Some(1)], &[], 1).0;

    assert_eq!(rendered, "# The `parse_page()` function\n");
}

#[test]
fn a_span_in_a_table_cell_escapes_its_pipe() {
    let mut table = table_of(&[&["Flag", "Meaning"], &["x", "y"]]);
    let Block::Table(inner) = &mut table else {
        unreachable!()
    };
    inner.cells[2] = Cell {
        lines: vec![line_of(&[prose("Use "), code("a|b"), prose(" now")])],
        ..inner.cells[2].clone()
    };

    assert_eq!(
        render(&[table]),
        "| Flag | Meaning |\n| --- | --- |\n| Use `a\\|b` now | y |\n"
    );
}

#[test]
fn a_cell_that_is_all_monospace_stays_plain() {
    let mut table = table_of(&[&["Flag", "Meaning"], &["x", "y"]]);
    let Block::Table(inner) = &mut table else {
        unreachable!()
    };
    inner.cells[2] = Cell {
        lines: vec![line_of(&[code("--slow")])],
        ..inner.cells[2].clone()
    };

    assert_eq!(
        render(&[table]),
        "| Flag | Meaning |\n| --- | --- |\n| --slow | y |\n"
    );
}

#[test]
fn a_span_in_a_bold_stretch_is_bold_with_the_text_around_it() {
    let mut inline = Inline::default();
    let bold = |code| Style {
        bold: true,
        code,
        ..Style::default()
    };
    inline.push("Use ", &bold(false));
    inline.push("cargo build", &bold(true));
    inline.push(" now", &bold(false));
    inline.push(" and more text.", &Style::default());
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };

    assert_eq!(
        page(vec![block_of(vec![line])]),
        "**Use** **`cargo build`** **now** and more text.\n"
    );
}

#[test]
fn a_span_inside_a_link_and_a_link_inside_a_span_keep_their_label() {
    let link: Arc<str> = Arc::from("https://a.test/");
    let mut inline = Inline::default();
    inline.push("See ", &Style::default());
    inline.push(
        "the ",
        &Style {
            link: Some(link.clone()),
            ..Style::default()
        },
    );
    inline.push(
        "docs.rs",
        &Style {
            code: true,
            link: Some(link.clone()),
            ..Style::default()
        },
    );
    inline.push(" and ", &Style::default());
    inline.push(
        "https://b.test/",
        &Style {
            code: true,
            link: Some(Arc::from("https://b.test/")),
            ..Style::default()
        },
    );
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };

    assert_eq!(
        page(vec![block_of(vec![line])]),
        "See [the `docs.rs`][1] and [`https://b.test/`][2]\n\n[1]: https://a.test/\n[2]: https://b.test/\n"
    );
}

#[test]
fn a_raised_footnote_mark_after_a_span_stays_a_mark() {
    let mut inline = Inline::default();
    inline.push("The value ", &Style::default());
    inline.push(
        "foo()",
        &Style {
            code: true,
            ..Style::default()
        },
    );
    inline.push(
        "1",
        &Style {
            code: true,
            script: Script::Superscript,
            ..Style::default()
        },
    );
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };

    assert_eq!(
        page(vec![block_of(vec![line])]),
        "The value `foo()`<sup>1</sup>\n"
    );
}

#[test]
fn a_mark_beside_an_all_monospace_line_does_not_make_it_prose() {
    let mut inline = Inline::default();
    inline.push(
        "foo()",
        &Style {
            code: true,
            ..Style::default()
        },
    );
    inline.push(
        "1",
        &Style {
            script: Script::Superscript,
            ..Style::default()
        },
    );
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };

    assert_eq!(page(vec![block_of(vec![line])]), "foo()<sup>1</sup>\n");
}

#[test]
fn a_run_in_lead_set_in_a_monospace_face_is_not_code() {
    let rendered = render_one(&[code("At the end"), prose(" of his review he wrote this.")]);

    assert_eq!(rendered, "At the end of his review he wrote this.\n");
}

#[test]
fn a_lone_monospace_word_at_the_start_of_a_paragraph_is_code() {
    let rendered = render_one(&[code("read_all()"), prose(" gives the text.")]);

    assert_eq!(rendered, "`read_all()` gives the text.\n");
}

#[test]
fn two_spans_that_touch_are_one_span() {
    let rendered = render_one(&[prose("Run "), code("ab"), ("cd", true), prose(" now.")]);

    assert_eq!(rendered, "Run `abcd` now.\n");
}

fn spans_of(rendered: &str) -> Vec<String> {
    let chars: Vec<char> = rendered.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    let runs_from = |at: usize| chars[at..].iter().take_while(|char| **char == '`').count();
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 2,
            '`' => {
                let length = runs_from(at);
                let mut end = at + length;
                let mut closed = None;
                while end < chars.len() {
                    if chars[end] == '`' {
                        let close = runs_from(end);
                        if close == length {
                            closed = Some(end);
                            break;
                        }
                        end += close;
                    } else {
                        end += 1;
                    }
                }
                let Some(close) = closed else {
                    at += length;
                    continue;
                };
                let mut content: String = chars[at + length..close].iter().collect();
                let padded = content.starts_with(' ')
                    && content.ends_with(' ')
                    && content.chars().any(|char| char != ' ');
                if padded {
                    content = content[1..content.len() - 1].to_string();
                }
                found.push(content);
                at = close + length;
            }
            _ => at += 1,
        }
    }
    found
}

#[test]
fn a_span_reads_back_as_the_text_it_was_made_of() {
    let contents = [
        "a",
        "`a`",
        "a``b",
        "```a",
        "``a`",
        "x y",
        "*_[]()<>&|#!~\\a",
        "a`",
        "` `a",
        "-- `x` --",
    ];
    let before = ["", "a ", "x ` y ", "`", "``", "a\\"];
    let after = ["", " b", " ` y", "`", " ``"];
    for content in contents {
        for before in before {
            for after in after {
                let content: &'static str = Box::leak(content.to_string().into_boxed_str());
                let before: &'static str = Box::leak(before.to_string().into_boxed_str());
                let after: &'static str = Box::leak(after.to_string().into_boxed_str());
                let rendered = render_one(&[
                    prose("Lead words go "),
                    prose(before),
                    code(content),
                    prose(after),
                    prose(" tail"),
                ]);
                assert_eq!(
                    spans_of(&rendered),
                    vec![content.to_string()],
                    "{rendered:?}"
                );
            }
        }
    }
}

#[test]
fn a_list_marker_set_in_monospace_is_not_part_of_a_span() {
    let rendered = render_one(&[
        code("\u{2022} "),
        prose("Run "),
        code("make"),
        prose(" now"),
    ]);

    assert_eq!(rendered, "- Run `make` now\n");
}

#[test]
fn a_span_after_a_numbered_marker_in_monospace_starts_after_the_marker() {
    let rendered = render_one(&[code("1. read_all()"), prose(" gives the text")]);

    assert_eq!(rendered, "1. `read_all()` gives the text\n");
}

#[test]
fn a_mostly_monospace_paragraph_stays_plain() {
    let rendered = render_one(&[
        code("The typed report says "),
        prose("Smith"),
        code(" was there."),
    ]);

    assert_eq!(rendered, "The typed report says Smith was there.\n");
}

#[test]
fn a_numbered_item_set_mostly_in_monospace_stays_plain() {
    let rendered = render_one(&[
        code("1. The typed report says "),
        prose("Smith"),
        code(" was there."),
    ]);

    assert_eq!(rendered, "1. The typed report says Smith was there.\n");
}

#[test]
fn a_second_line_of_a_typed_paragraph_stays_plain() {
    let rendered = render_lines(&[
        &[code(
            "The whole typed paragraph is set in courier and wraps",
        )],
        &[
            code("onto a second line where one word "),
            prose("Smith"),
            code(" is not."),
        ],
    ]);

    assert_eq!(
        rendered,
        "The whole typed paragraph is set in courier and wraps onto a second line where one word \
         Smith is not.\n"
    );
}

type Marked = (&'static str, bool, bool, bool);

fn render_marked(pieces: &[Marked]) -> String {
    let mut inline = Inline::default();
    for (text, code, bold, italic) in pieces {
        inline.push(
            text,
            &Style {
                code: *code,
                bold: *bold,
                italic: *italic,
                ..Style::default()
            },
        );
    }
    let line = Line {
        runs: inline.runs,
        ..styled(&inline.text, 10.0, false)
    };
    page(vec![block_of(vec![line])])
}

fn marked_span(text: &'static str, bold: bool, italic: bool) -> String {
    render_marked(&[
        ("Call ", false, false, false),
        (text, true, bold, italic),
        (" now and then.", false, false, false),
    ])
}

#[test]
fn a_bold_span_is_bold_code() {
    assert_eq!(
        marked_span("read_all()", true, false),
        "Call **`read_all()`** now and then.\n"
    );
}

#[test]
fn an_italic_span_is_italic_code() {
    assert_eq!(marked_span("x", false, true), "Call *`x`* now and then.\n");
}

#[test]
fn a_bold_italic_span_is_bold_italic_code() {
    assert_eq!(
        marked_span("x", true, true),
        "Call ***`x`*** now and then.\n"
    );
}

#[test]
fn a_span_with_one_plain_run_is_not_bold() {
    let rendered = render_marked(&[
        ("Call ", false, false, false),
        ("ab", true, true, false),
        ("cd", true, false, false),
        (" now and then.", false, false, false),
    ]);

    assert_eq!(rendered, "Call `abcd` now and then.\n");
}

#[test]
fn a_bold_span_glued_to_a_word_uses_tags() {
    let rendered = render_marked(&[
        ("Call", false, false, false),
        ("x", true, true, false),
        ("s now and then.", false, false, false),
    ]);

    assert_eq!(rendered, "Call<strong>`x`</strong>s now and then.\n");
}

#[test]
fn a_bold_span_beside_punctuation_keeps_stars() {
    let rendered = render_marked(&[
        ("See (", false, false, false),
        ("x", true, true, false),
        (") now and then.", false, false, false),
    ]);

    assert_eq!(rendered, "See (**`x`**) now and then.\n");
}
