use super::*;

fn text(input: &str) -> String {
    escape([(input, false)])
}

#[test]
fn text_with_no_markup_is_left_alone() {
    for input in [
        "plain words, 50% & more",
        "js_Array_set and snake_case_name",
        "a < b and x<=y and 3 > 2",
        "2 * 3 = 6",
        "see [24] or [a b] and a]b",
        "a ` b",
        "back\\slash",
    ] {
        let expected = input.replace("[24]", "\\[24\\]");
        assert_eq!(text(input), expected, "{input}");
    }
}

#[test]
fn a_delimiter_run_is_escaped_where_it_could_pair_with_another() {
    assert_eq!(text("*a*"), "\\*a\\*");
    assert_eq!(text("a*b*"), "a\\*b\\*");
    assert_eq!(text("a*b c*d"), "a\\*b c\\*d");
    assert_eq!(text("_a_"), "\\_a\\_");
    assert_eq!(text("_a b_"), "\\_a b\\_");
    assert_eq!(text("a_b_c"), "a_b_c");
    assert_eq!(text("(*a) (b*)"), "(\\*a) (b\\*)");
}

#[test]
fn a_delimiter_run_with_no_partner_is_left_alone() {
    for input in [
        "*",
        "a*b",
        "(*)",
        "*a",
        "a*",
        "_a",
        "a_",
        "a_ b",
        "(_a",
        "a _",
        "a__b",
        "2 * 3",
        "a* b *c",
        "_a *b",
        "a_ and *b",
        "__",
        "(*",
    ] {
        assert_eq!(text(input), input, "{input}");
    }
}

#[test]
fn a_delimiter_run_pairs_only_with_the_same_character() {
    assert_eq!(text("*a_ _b*"), "\\*a_ _b\\*");
    assert_eq!(text("*a b_"), "*a b_");
    assert_eq!(text("_a b*"), "_a b*");
}

#[test]
fn a_run_pairs_with_our_own_markers_only_when_they_stay_open() {
    assert_eq!(
        escape([("**", true), ("bold", false), ("**", true), (" a*b", false)]),
        "**bold** a*b"
    );
    assert_eq!(
        escape([("**", true), ("a*b", false), ("**", true)]),
        "**a\\*b**"
    );
    assert_eq!(
        escape([("**", true), ("a ", false), ("*b", false), ("**", true)]),
        "**a \\*b**"
    );
    assert_eq!(
        escape([
            ("a*", false),
            ("b", false),
            ("**", true),
            ("c", false),
            ("**", true)
        ]),
        "a\\*b**c**"
    );
}

#[test]
fn a_run_touching_markup_of_the_same_character_is_escaped() {
    assert_eq!(escape([("*", true), ("*a", false), ("*", true)]), "*\\*a*");
    assert_eq!(escape([("a_", false), ("_", true)]), "a\\__");
}

#[test]
fn a_thematic_break_of_stars_or_underscores_is_escaped_at_its_first_mark() {
    assert_eq!(text("* * *"), "\\* * *");
    assert_eq!(text("___"), "\\___");
    assert_eq!(text("_______________"), "\\_______________");
    assert_eq!(text("  ***  "), "  \\***  ");
    assert_eq!(text("* *"), "* *");
}

#[test]
fn a_backslash_is_escaped_before_punctuation_and_at_the_end() {
    assert_eq!(text("a\\b"), "a\\b");
    assert_eq!(text("a\\"), "a\\\\");
    assert_eq!(text("\\"), "\\\\");
    assert_eq!(text("a\\ b"), "a\\ b");
    assert_eq!(text("a\\*"), "a\\\\*");
    assert_eq!(text("\\\\"), "\\\\\\\\");
    assert_eq!(escape([("\\", false), ("[", true)]), "\\\\[");
    assert_eq!(escape([("a\\", false), ("**", true)]), "a\\\\**");
    assert_eq!(escape_with_ends([("a\\", false)], false).0, "a\\");
    assert_eq!(escape_with_ends([("a\\*", false)], false).0, "a\\\\*");
}

#[test]
fn backticks_are_escaped_where_a_later_run_could_close_them() {
    assert_eq!(text("`a`"), "\\`a`");
    assert_eq!(text("`a` `b`"), "\\`a\\` \\`b`");
    assert_eq!(text("``a`"), "``a`");
    assert_eq!(text("`a``"), "`a``");
    assert_eq!(text("```x"), "\\`\\`\\`x");
    assert_eq!(text("x ```"), "x ```");
}

#[test]
fn an_angle_bracket_is_escaped_only_where_markup_could_start() {
    assert_eq!(text("<a>"), "\\<a>");
    assert_eq!(text("a <b"), "a <b");
    assert_eq!(text("a <b c>"), "a \\<b c>");
    assert_eq!(text("a < b >"), "a < b >");
    assert_eq!(text("x<=y>"), "x<=y>");
    assert_eq!(text("<1@x.y>"), "\\<1@x.y>");
    assert_eq!(text("<1 x>"), "<1 x>");
    assert_eq!(text("<div"), "\\<div");
    assert_eq!(text("a <!-- b -->"), "a \\<!-- b -->");
}

#[test]
fn an_angle_bracket_before_a_tag_that_cannot_be_one_is_left_alone() {
    assert_eq!(text("x<F@-<>y"), "x<F@-<>y");
    assert_eq!(text("a <b @c> d"), "a <b @c> d");
    assert_eq!(text("a <b c=> d"), "a <b c=> d");
    assert_eq!(text("a <!-- b"), "a <!-- b");
    assert_eq!(text("a <http://x y>"), "a <http://x y>");
    assert_eq!(text("a <b@c> d"), "a \\<b@c> d");
    assert_eq!(text("a <b c=\"d\"> e"), "a \\<b c=\"d\"> e");
    assert_eq!(text("a <http://x.y/z> e"), "a \\<http://x.y/z> e");
    assert_eq!(text("a </b> e"), "a \\</b> e");
}

#[test]
fn an_angle_bracket_that_starts_a_line_is_escaped_for_an_html_block() {
    assert_eq!(text("<table is wide"), "\\<table is wide");
    assert_eq!(text("</div"), "\\</div");
    assert_eq!(text("<script"), "\\<script");
    assert_eq!(text("<!DOCTYPE"), "\\<!DOCTYPE");
    assert_eq!(text("<span"), "<span");
    assert_eq!(text("<divx a"), "<divx a");
    assert_eq!(text("a <div"), "a <div");
}

#[test]
fn an_ampersand_is_escaped_only_before_an_entity() {
    assert_eq!(
        text("a & b &amp; &#35; &#x41; &x"),
        "a & b \\&amp; \\&#35; \\&#x41; &x"
    );
}

#[test]
fn a_tilde_run_is_escaped_only_where_another_could_pair_with_it() {
    assert_eq!(text("~a~"), "\\~a\\~");
    assert_eq!(text("~~a~~"), "\\~\\~a\\~\\~");
    assert_eq!(text("a~b~c"), "a\\~b\\~c");
    assert_eq!(text("a~b"), "a~b");
    assert_eq!(text("~5 and ~6"), "~5 and ~6");
    assert_eq!(text("~a b~ and ~ c ~"), "\\~a b\\~ and ~ c ~");
    assert_eq!(text("a ~ b ~ c"), "a ~ b ~ c");
    assert_eq!(text("~~~"), "~~~");
    assert_eq!(text("*a ~*"), "\\*a ~\\*");
    assert_eq!(text("*~ a*"), "\\*~ a\\*");
    assert_eq!(text("*~a b~*"), "\\*\\~a b\\~\\*");
    assert_eq!(
        escape([("***", true), ("a ~~~", false), ("***", true)]),
        "***a ~~~***"
    );
    assert_eq!(
        escape([("~a", false), ("*", true), ("b~", false)]),
        "\\~a*b\\~"
    );
}

#[test]
fn brackets_are_escaped_where_they_could_make_a_link() {
    assert_eq!(text("a] b"), "a] b");
    assert_eq!(text("[a]"), "[a]");
    assert_eq!(text("[a](b)"), "\\[a\\](b)");
    assert_eq!(text("[a][b]"), "[a][b]");
    assert_eq!(text("[a][24]"), "[a]\\[24\\]");
    assert_eq!(text("[24][]"), "\\[24\\][]");
    assert_eq!(text("[a] [b]"), "[a] [b]");
    assert_eq!(text("[24]"), "\\[24\\]");
    assert_eq!(text("[ 24 ]"), "\\[ 24 \\]");
    assert_eq!(text("[024]"), "[024]");
    assert_eq!(text("[2 4]"), "[2 4]");
    assert_eq!(text("[^1]"), "\\[^1\\]");
    assert_eq!(text("[^a]"), "\\[^a\\]");
    assert_eq!(text("[^a *b*]"), "\\[^a \\*b\\*\\]");
    assert_eq!(text("[ ^1]"), "[ ^1]");
    assert_eq!(text("[^[a]: b)"), "\\[^[a]: b)");
    assert_eq!(text("[^a"), "[^a");
    assert_eq!(text("[a]: b"), "\\[a\\]: b");
    assert_eq!(text("x [a]: b"), "x [a]: b");
    assert_eq!(text("[x] done"), "\\[x\\] done");
    assert_eq!(text("a [x] done"), "a [x] done");
    assert_eq!(text("[[a]](b)"), "\\[[a]\\](b)");
}

#[test]
fn a_bracket_inside_link_text_cannot_end_or_nest_the_link() {
    let link = |inside: &'static str| escape([("[", true), (inside, false), ("][1]", true)]);
    assert_eq!(link("a]b"), "[a\\]b][1]");
    assert_eq!(link("a[b"), "[a\\[b][1]");
    assert_eq!(link("a [b] c"), "[a [b] c][1]");
    assert_eq!(link("[b]"), "[[b]][1]");
    assert_eq!(link("^b"), "[\\^b][1]");
}

#[test]
fn a_bang_before_link_markup_is_escaped() {
    assert_eq!(
        escape([("wow!", false), ("[", true), ("x", false), ("][1]", true)]),
        "wow\\![x][1]"
    );
    assert_eq!(text("wow![x]"), "wow![x]");
}

#[test]
fn the_work_grows_in_step_with_the_input() {
    let line = |count: usize| {
        let unit = "a_b [c] `d` <e <1 &x; * ] [ ";
        unit.repeat(count)
    };
    let measure = |count: usize| work::measure(|| text(&line(count))).1;
    let (small, large) = (measure(500), measure(4_000));
    assert!(large <= 10 * small, "{small} then {large}");
    let nested = |count: usize| format!("{}{}", "[".repeat(count), "]".repeat(count));
    let (small, large) = (
        work::measure(|| text(&nested(500))).1,
        work::measure(|| text(&nested(4_000))).1,
    );
    assert!(large <= 10 * small, "{small} then {large}");
    let unclosed = |count: usize| "<a ".repeat(count) + &"1".repeat(count);
    let (small, large) = (
        work::measure(|| text(&unclosed(500))).1,
        work::measure(|| text(&unclosed(4_000))).1,
    );
    assert!(large <= 10 * small, "{small} then {large}");
}

#[test]
fn a_backtick_run_the_caller_writes_is_a_run_a_literal_one_could_pair_with() {
    let pieces = [("a ` b ", false), ("``", true), (" c ``` d", false)];

    assert_eq!(
        escape(pieces),
        "a ` b `` c ``` d",
        "different lengths pair with nothing"
    );
    let paired = [("a ` b ", false), ("`", true), (" c", false)];
    assert_eq!(escape(paired), "a \\` b ` c");
}

#[test]
fn a_literal_backtick_that_touches_a_run_the_caller_writes_is_escaped() {
    let pieces = [("a`", false), ("``", true), ("`b", false)];

    assert_eq!(escape(pieces), "a\\```\\`b");
}
