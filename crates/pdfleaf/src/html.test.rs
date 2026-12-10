use super::*;

fn inline(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let at = chars.iter().position(|char| *char == '<').unwrap();
    Markup::new(&chars).starts_inline(at)
}

fn block(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    Markup::new(&chars).starts_block(0)
}

#[test]
fn an_open_tag_needs_a_name_and_well_formed_attributes() {
    for yes in [
        "<a>",
        "<a/>",
        "<a />",
        "<a-b c>",
        "<a href=\"x y\">",
        "<a b='c'>",
        "<a b=c d>",
        "<a b = c>",
        "<A-B c:d.e-f g_h>",
        "<a\u{a0}>",
        "<a\u{a0}b=c>",
    ] {
        assert!(inline(yes), "{yes}");
    }
    for no in [
        "<a",
        "<a b",
        "<1>",
        "<a @b>",
        "<a b=>",
        "<a b=\"c>",
        "<a b=c\"d>",
        "<a/b>",
        "<a<b>",
        "<F@-<>",
        "<a b=<c>",
        "< b >",
        "<=y>",
    ] {
        assert!(!inline(no), "{no}");
    }
}

#[test]
fn a_closing_tag_holds_a_name_and_blanks_only() {
    assert!(inline("</a>"));
    assert!(inline("</a >"));
    assert!(inline("</a-1>"));
    assert!(!inline("</a b>"));
    assert!(!inline("</>"));
    assert!(!inline("</1>"));
    assert!(!inline("</a"));
}

#[test]
fn comments_instructions_declarations_and_cdata_need_their_ends() {
    assert!(inline("<!-- x -->"));
    assert!(inline("<!-->"));
    assert!(inline("<!--->"));
    assert!(!inline("<!-- x"));
    assert!(!inline("<!- x ->"));
    assert!(inline("<?php x ?>"));
    assert!(!inline("<?php x"));
    assert!(inline("<!DOCTYPE html>"));
    assert!(!inline("<!1>"));
    assert!(!inline("<!DOCTYPE"));
    assert!(inline("<![CDATA[x]]>"));
    assert!(!inline("<![CDATA[x"));
    assert!(!inline("<![CDATA x]]>"));
}

#[test]
fn an_autolink_needs_a_scheme_or_a_mail_address_and_no_blank() {
    assert!(inline("<http://a.b/c?d=e>"));
    assert!(inline("<mailto:a@b.c>"));
    assert!(inline("<a+b.c-d:x>"));
    assert!(!inline("<http://a b>"));
    assert!(!inline("<a:b"));
    assert!(!inline("<a:\u{1}>"));
    assert!(!inline("<http://a<b>"));
    assert!(inline("<a@b.c>"));
    assert!(inline("<!--===ba@b.c>"));
    assert!(inline("<?x@y.z>"));
    assert!(inline("</a@b.c>"));
    assert!(inline("<#a@b.c>"));
    assert!(inline("<1@x.y>"));
    assert!(inline("<a.b+c@d-e.f.g>"));
    assert!(!inline("<a@>"));
    assert!(!inline("<a@-b>"));
    assert!(!inline("<a@b.>"));
    assert!(!inline("<a@b c>"));
    assert!(!inline("<@b.c>"));
}

#[test]
fn a_block_start_needs_only_the_head_of_the_tag() {
    for yes in [
        "<div",
        "<div class",
        "</div",
        "<DIV>",
        "<table is wide",
        "<script",
        "<pre x",
        "<style>",
        "<textarea ",
        "<!-- x",
        "<?x",
        "<!DOCTYPE",
        "<![CDATA[x",
        "<hr/>",
        "<p",
    ] {
        assert!(block(yes), "{yes}");
    }
    for no in [
        "<divx",
        "<a",
        "<span>",
        "</script>",
        "<1",
        "<",
        "<!1",
        "<![CDAT",
        "<h7>",
        "<p-q",
    ] {
        assert!(!block(no), "{no}");
    }
}

#[test]
fn an_adversarial_line_costs_in_step_with_its_length() {
    let measure = |count: usize| {
        let text = "<a b=\"".repeat(count) + ">";
        work::measure(|| inline(&text)).1
    };
    let (small, large) = (measure(500), measure(4_000));
    assert!(large <= 10 * small, "{small} then {large}");
    let measure = |count: usize| {
        let text = "<a b=c ".repeat(count) + "!";
        work::measure(|| inline(&text)).1
    };
    let (small, large) = (measure(500), measure(4_000));
    assert!(large <= 10 * small, "{small} then {large}");
}
