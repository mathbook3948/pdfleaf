use super::super::PageGeometry;
use super::super::PageMarks;
use super::super::extract_page;
use super::*;
use crate::Document;
use crate::error::Result;
use crate::hostile::assemble;
use crate::hostile::stream_object;
use crate::syntax::lexer::Lexer;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;
use crate::syntax::parser::parse_object;
use crate::text::Direction;
use crate::text::PageContent;
use crate::text::optional::OptionalContent;
use std::collections::HashMap;
use std::sync::Arc;

const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const FORM: &str =
    "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> >>";
const ACRO: &str = "/AcroForm << /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >>";

fn file(catalog: &str, widgets: &[&str], extra: &[Vec<u8>]) -> Vec<u8> {
    let numbers: String = (0..widgets.len())
        .map(|index| format!("{} 0 R ", 6 + index))
        .collect();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [{numbers}] >>").into_bytes(),
        stream_object("", "BT ET"),
        HELVETICA.as_bytes().to_vec(),
    ];
    objects.extend(widgets.iter().map(|widget| widget.as_bytes().to_vec()));
    objects.extend(extra.iter().cloned());
    assemble(&objects)
}

fn read(bytes: Vec<u8>) -> String {
    Document::from_bytes(bytes).unwrap().markdown(..).unwrap()
}

fn text_widget(extra: &str) -> String {
    format!("<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [100 700 200 720] {extra} >>")
}

fn appearance(content: &str) -> Vec<u8> {
    stream_object(FORM, content)
}

const FILLED: &str = "BT /F1 12 Tf 2 5 Td (Filled) Tj ET";

fn count(text: &str, word: &str) -> usize {
    text.matches(word).count()
}

#[test]
fn a_text_field_shows_the_text_its_appearance_draws() {
    let bytes = file(
        "",
        &[&text_widget("/V (Filled) /AP << /N 7 0 R >>")],
        &[appearance(FILLED)],
    );
    assert_eq!(count(&read(bytes), "Filled"), 1);
}

#[test]
fn an_appearance_that_holds_no_text_gives_way_to_the_value() {
    let bytes = file(
        ACRO,
        &[&text_widget("/V (Typed) /AP << /N 7 0 R >>")],
        &[appearance("/Tx BMC EMC")],
    );
    assert_eq!(count(&read(bytes), "Typed"), 1);
}

const REBUILT: &str =
    "/AcroForm << /NeedAppearances true /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >>";

#[test]
fn a_form_that_asks_for_new_appearances_shows_the_value_and_not_the_stale_appearance() {
    let bytes = file(
        REBUILT,
        &[&text_widget("/V (Typed) /AP << /N 7 0 R >>")],
        &[appearance(FILLED)],
    );
    let text = read(bytes);
    assert_eq!(
        (count(&text, "Typed"), count(&text, "Filled")),
        (1, 0),
        "{text}"
    );
}

#[test]
fn without_the_request_the_appearance_wins_over_the_value() {
    let bytes = file(
        ACRO,
        &[&text_widget("/V (Typed) /AP << /N 7 0 R >>")],
        &[appearance(FILLED)],
    );
    let text = read(bytes);
    assert_eq!(
        (count(&text, "Typed"), count(&text, "Filled")),
        (0, 1),
        "{text}"
    );
}

#[test]
fn a_choice_field_keeps_its_appearance_when_asked_to_rebuild() {
    let combo = "<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /Opt [[(US) (Filled)]] /V (US) /Rect [100 700 200 720] /AP << /N 7 0 R >> >>";
    let text = read(file(REBUILT, &[combo], &[appearance(FILLED)]));
    assert_eq!(
        (count(&text, "Filled"), count(&text, "US")),
        (1, 0),
        "{text}"
    );
}

#[test]
fn a_value_beyond_latin_1_keeps_the_appearance_even_when_asked_to_rebuild() {
    let bytes = file(
        REBUILT,
        &[&text_widget("/V <FEFF D55C AE00> /AP << /N 7 0 R >>")],
        &[appearance(FILLED)],
    );
    assert_eq!(count(&read(bytes), "Filled"), 1);
}

#[test]
fn a_rebuilt_form_still_draws_a_check_box_and_hides_a_password() {
    let check = "<< /Type /Annot /Subtype /Widget /FT /Btn /V /Yes /AS /Yes /Rect [100 600 200 620] /AP << /N << /Yes 8 0 R >> >> >>";
    let secret = text_widget("/Ff 8192 /V (Secret)");
    let text = read(file(REBUILT, &[check, &secret], &[appearance(FILLED)]));
    assert_eq!(
        (count(&text, "Filled"), count(&text, "Secret")),
        (1, 0),
        "{text}"
    );
}

#[test]
fn a_field_with_only_a_value_places_it_through_the_default_appearance() {
    let bytes = file(ACRO, &[&text_widget("/V (Typed here)")], &[]);
    assert_eq!(count(&read(bytes), "Typed here"), 1);
}

#[test]
fn a_value_is_read_from_the_parent_field() {
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [100 700 200 720] /Parent 7 0 R >>";
    let parent = b"<< /FT /Tx /V (Inherited) /DA (/Helv 9 Tf 0 g) >>".to_vec();
    assert_eq!(
        count(&read(file(ACRO, &[widget], &[parent])), "Inherited"),
        1
    );
}

#[test]
fn a_value_without_a_font_to_draw_it_in_is_left_out() {
    let bytes = file("", &[&text_widget("/V (Typed)")], &[]);
    assert_eq!(count(&read(bytes), "Typed"), 0);
}

#[test]
fn a_password_field_shows_nothing() {
    let widget = text_widget("/Ff 8192 /V (secret) /AP << /N 7 0 R >>");
    let bytes = file(
        ACRO,
        &[&widget],
        &[appearance("BT /F1 12 Tf 2 5 Td (******) Tj ET")],
    );
    let text = read(bytes);
    assert_eq!(count(&text, "secret") + count(&text, "******"), 0);
}

#[test]
fn a_push_button_caption_is_left_out_and_a_check_box_draws_only_its_mark() {
    let button = "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /Rect [10 10 90 30] /AP << /N 8 0 R >> >>";
    let boxed = "<< /Type /Annot /Subtype /Widget /FT /Btn /V /Yes /AS /Off /Rect [10 40 30 60] /AP << /N << /Yes 9 0 R /Off 10 0 R >> >> >>";
    let caption = appearance("BT /F1 12 Tf 2 5 Td (Submit) Tj ET");
    let on = appearance("BT /F1 12 Tf 2 5 Td (X) Tj ET");
    let off = appearance("");
    let text = read(file("", &[button, boxed], &[caption, on, off]));
    assert_eq!(count(&text, "Submit") + count(&text, "X"), 0);
    let checked = boxed
        .replace("/AS /Off", "/AS /Yes")
        .replace("/Yes 9 0 R /Off 10 0 R", "/Yes 8 0 R /Off 9 0 R");
    let on = appearance("BT /F1 12 Tf 2 5 Td (X) Tj ET");
    let text = read(file("", &[&checked], &[appearance(""), on, appearance("")]));
    assert_eq!(count(&text, "X"), 1);
}

#[test]
fn hidden_and_no_view_widgets_show_nothing_but_a_print_only_one_does() {
    for (flags, shown) in [(2, 0), (32, 0), (4, 1), (0, 1)] {
        let widget = text_widget(&format!("/F {flags} /AP << /N 7 0 R >>"));
        let text = read(file("", &[&widget], &[appearance(FILLED)]));
        assert_eq!(count(&text, "Filled"), shown, "flags {flags}");
    }
}

#[test]
fn a_widget_in_a_layer_that_is_off_shows_nothing() {
    let catalog = "/OCProperties << /OCGs [8 0 R] /D << /OFF [8 0 R] >> >>";
    let widget = text_widget("/OC 8 0 R /AP << /N 7 0 R >>");
    let layer = b"<< /Type /OCG /Name (Off) >>".to_vec();
    let text = read(file(catalog, &[&widget], &[appearance(FILLED), layer]));
    assert_eq!(count(&text, "Filled"), 0);
}

#[test]
fn free_text_and_stamp_appearances_show_their_text_and_links_do_not() {
    let free = "<< /Type /Annot /Subtype /FreeText /Rect [100 700 200 720] /AP << /N 9 0 R >> >>";
    let stamp = "<< /Type /Annot /Subtype /Stamp /Rect [100 600 200 620] /AP << /N 10 0 R >> >>";
    let link = "<< /Type /Annot /Subtype /Link /Rect [100 500 200 520] /AP << /N 11 0 R >> >>";
    let draw = |word: &str| appearance(&format!("BT /F1 12 Tf 2 5 Td ({word}) Tj ET"));
    let text = read(file(
        "",
        &[free, stamp, link],
        &[draw("Note"), draw("Seal"), draw("Skip")],
    ));
    assert_eq!(count(&text, "Note") + count(&text, "Seal"), 2);
    assert_eq!(count(&text, "Skip"), 0);
}

#[test]
fn a_free_text_set_at_an_angle_is_read_as_a_line_and_never_a_heading() {
    let free = "<< /Type /Annot /Subtype /FreeText /Rect [100 400 300 600] /AP << /N 7 0 R >> >>";
    let tilted = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Matrix [0.866 0.5 -0.5 0.866 0 0] /Resources << /Font << /F1 5 0 R >> >>",
        "BT /F1 24 Tf 2 5 Td (Tilted note) Tj ET",
    );
    let text = read(file("", &[free], &[tilted]));
    assert_eq!(count(&text, "Tilted note"), 1, "{text}");
    assert!(!text.contains('#'), "{text}");
}

#[test]
fn an_appearance_that_draws_itself_is_skipped_and_the_page_still_reads() {
    let looping = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> /XObject << /Me 7 0 R >> >>",
        "/Me Do BT /F1 12 Tf 2 5 Td (Once) Tj ET",
    );
    let text = read(file("", &[&text_widget("/AP << /N 7 0 R >>")], &[looping]));
    assert_eq!(count(&text, "Once"), 1);
}

#[test]
fn a_huge_appearance_ends_the_annotations_and_keeps_the_page() {
    let text = read(crate::hostile::widgets_sharing_appearance_of(1, 100 << 20));
    assert_eq!(count(&text, "Hello damaged world"), 1);
}

#[test]
fn widgets_sharing_one_large_appearance_leave_the_body_text_when_the_budget_runs_out() {
    let text = read(crate::hostile::widgets_sharing_appearance_of(4, 33 << 20));
    assert_eq!(count(&text, "Hello damaged world"), 1);
    assert_eq!(count(&text, "Filled"), 1);
}

fn free_text_page(body: &str, annotation: &str, extra: &[Vec<u8>]) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [6 0 R] >>".to_vec(),
        stream_object("", body),
        HELVETICA.as_bytes().to_vec(),
        annotation.as_bytes().to_vec(),
    ];
    objects.extend(extra.iter().cloned());
    assemble(&objects)
}

const BODY: &str =
    "BT /F1 12 Tf 72 700 Td (Above paragraph) Tj ET BT /F1 12 Tf 72 300 Td (Below paragraph) Tj ET";

fn free_text(entries: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /FreeText /Rect [72 480 300 540] /DA (/Helv 12 Tf 0 g) {entries} >>"
    )
}

fn position(text: &str, word: &str) -> usize {
    text.find(word)
        .unwrap_or_else(|| panic!("{word} missing in {text}"))
}

#[test]
fn a_free_text_with_no_appearance_shows_its_contents_by_position() {
    let note = free_text("/Contents (Margin note)");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(count(&text, "Margin note"), 1, "{text}");
    assert!(
        position(&text, "Above") < position(&text, "Margin note"),
        "{text}"
    );
    assert!(
        position(&text, "Margin note") < position(&text, "Below"),
        "{text}"
    );
}

#[test]
fn the_lines_of_a_free_text_keep_their_order() {
    let note = free_text("/Contents (First line\\r\\nSecond line\\rThird line\\nFourth line)");
    let text = read(free_text_page(BODY, &note, &[]));
    let order = ["First line", "Second line", "Third line", "Fourth line"]
        .map(|line| position(&text, line));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    assert!(!text.contains("\n\n\n"), "{text}");
}

#[test]
fn a_free_text_with_an_appearance_is_read_once_from_it() {
    let note = free_text("/Contents (From contents) /AP << /N 7 0 R >>");
    let drawn = appearance("BT /F1 12 Tf 2 5 Td (From appearance) Tj ET");
    let text = read(free_text_page(BODY, &note, &[drawn]));
    assert_eq!(count(&text, "From appearance"), 1, "{text}");
    assert_eq!(count(&text, "From contents"), 0, "{text}");
}

#[test]
fn a_hidden_free_text_shows_nothing() {
    let note = free_text("/F 2 /Contents (Secret note)");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(count(&text, "Secret note"), 0, "{text}");
}

#[test]
fn a_free_text_contents_is_read_as_utf_16_when_it_says_so() {
    let note = free_text("/Contents <FEFF0057006900640065002000E9>");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(count(&text, "Wide \u{e9}"), 1, "{text}");
}

#[test]
fn a_free_text_keeps_characters_beyond_latin_1() {
    let note =
        free_text("/Contents <FEFF0645064E0631062D0628064E06270020039A03CC03C303BC03BF03C2>");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(
        count(
            &text,
            "\u{645}\u{64e}\u{631}\u{62d}\u{628}\u{64e}\u{627} \u{39a}\u{3cc}\u{3c3}\u{3bc}\u{3bf}\u{3c2}"
        ),
        1,
        "{text}"
    );
}

#[test]
fn a_free_text_keeps_characters_beyond_the_basic_plane() {
    let note = free_text("/Contents <FEFF00480069D83DDE000020D842DFB7>");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(count(&text, "Hi\u{1F600} \u{20BB7}"), 1, "{text}");
    assert!(!text.contains('\u{FFFD}'), "{text}");
}

#[test]
fn a_free_text_with_a_rotation_still_reads_its_contents() {
    let note = free_text("/Rotate 90 /Contents (Turned note)");
    let text = read(free_text_page(BODY, &note, &[]));
    assert_eq!(count(&text, "Turned note"), 1, "{text}");
}

#[test]
fn the_work_of_a_free_text_grows_no_faster_than_its_contents() {
    let cost = |bytes: usize, subtype: &str| {
        let contents = "ab cd\\n".repeat(bytes / 7);
        let note = free_text(&format!("/Contents ({contents})")).replace("FreeText", subtype);
        let file = free_text_page(BODY, &note, &[]);
        crate::work::measure(|| read(file)).1
    };
    let drawing = |bytes: usize| cost(bytes, "FreeText") - cost(bytes, "Text");
    let (small, large) = (drawing(1 << 20), drawing(8 << 20));
    assert!(large <= small * 8, "{small} against {large}");
}

fn form_page(body: &str, widgets: &[String], extra: &[Vec<u8>]) -> Vec<u8> {
    turned_form_page(0, body, widgets, extra)
}

fn turned_form_page(rotate: i64, body: &str, widgets: &[String], extra: &[Vec<u8>]) -> Vec<u8> {
    let numbers: String = (0..widgets.len())
        .map(|index| format!("{} 0 R ", 6 + index))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /Rotate {rotate} /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{numbers}] >>").into_bytes(),
        stream_object("", body),
        HELVETICA.as_bytes().to_vec(),
    ];
    objects.extend(widgets.iter().map(|widget| widget.as_bytes().to_vec()));
    objects.extend(extra.iter().cloned());
    assemble(&objects)
}

fn check_box(rect: [f64; 4], entries: &str) -> String {
    let [x0, y0, x1, y1] = rect;
    format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [{x0} {y0} {x1} {y1}] {entries} >>")
}

fn label(x: f64, y: f64, text: &str) -> String {
    format!("BT /F1 12 Tf {x} {y} Td ({text}) Tj ET ")
}

#[test]
fn a_check_box_reads_its_state_in_front_of_the_label_beside_it() {
    let body = label(86.0, 702.0, "Send me news") + &label(86.0, 652.0, "Share my data");
    let widgets = [
        check_box([70.0, 700.0, 80.0, 710.0], "/V /Yes /AS /Yes"),
        check_box([70.0, 650.0, 80.0, 660.0], "/V /Off /AS /Off"),
    ];
    let text = read(form_page(&body, &widgets, &[]));
    assert!(text.contains("\u{2612} Send me news"), "{text}");
    assert!(text.contains("\u{2610} Share my data"), "{text}");
}

#[test]
fn a_check_box_after_its_label_follows_it() {
    let body = label(72.0, 702.0, "I agree");
    let widgets = [check_box([120.0, 700.0, 130.0, 710.0], "/AS /On")];
    let text = read(form_page(&body, &widgets, &[]));
    assert!(text.contains("I agree \u{2612}"), "{text}");
}

#[test]
fn a_mark_shows_its_appearance_state_and_not_its_value() {
    let body = label(86.0, 702.0, "Subscribe");
    let widgets = [check_box([70.0, 700.0, 80.0, 710.0], "/V /Yes /AS /Off")];
    let text = read(form_page(&body, &widgets, &[]));
    assert!(text.contains("\u{2610} Subscribe"), "{text}");
}

#[test]
fn without_a_state_the_value_marks_the_button_whose_appearance_has_it() {
    let body = label(86.0, 702.0, "Tea") + &label(86.0, 652.0, "Coffee");
    let kid = |y: f64, state: &str| {
        let rect = [70.0, y, 80.0, y + 10.0];
        check_box(
            rect,
            &format!("/Parent 8 0 R /AP << /N << /{state} 9 0 R /Off 9 0 R >> >>"),
        )
        .replace("/FT /Btn ", "")
    };
    let widgets = [kid(700.0, "Tea"), kid(650.0, "Coffee")];
    let parent = b"<< /FT /Btn /Ff 49152 /V /Coffee >>".to_vec();
    let text = read(form_page(&body, &widgets, &[parent, appearance("")]));
    assert!(text.contains("\u{2610} Tea"), "{text}");
    assert!(text.contains("\u{2612} Coffee"), "{text}");
}

#[test]
fn a_mark_takes_the_label_on_its_own_line_and_not_the_line_above() {
    let body = label(86.0, 711.0, "Heading line") + &label(86.0, 699.0, "Own label");
    let widgets = [check_box([70.0, 697.0, 80.0, 707.0], "/AS /Yes")];
    let text = read(form_page(&body, &widgets, &[]));
    assert!(text.contains("\u{2612} Own label"), "{text}");
    assert!(!text.contains("\u{2612} Heading"), "{text}");
}

#[test]
fn a_box_with_no_text_on_its_line_draws_its_appearance_instead_of_a_mark() {
    let body = label(72.0, 500.0, "Far away text");
    let widgets = [check_box(
        [70.0, 700.0, 80.0, 710.0],
        "/AS /Yes /AP << /N << /Yes 7 0 R >> >>",
    )];
    let text = read(form_page(&body, &widgets, &[appearance(FILLED)]));
    assert_eq!(count(&text, "Filled"), 1, "{text}");
    assert_eq!(
        count(&text, "\u{2612}") + count(&text, "\u{2610}"),
        0,
        "{text}"
    );
}

#[test]
fn a_hidden_check_box_shows_no_mark() {
    let body = label(86.0, 702.0, "Hidden choice");
    let widgets = [check_box([70.0, 700.0, 80.0, 710.0], "/F 2 /AS /Yes")];
    let text = read(form_page(&body, &widgets, &[]));
    assert_eq!(count(&text, "\u{2612}"), 0, "{text}");
}

#[test]
fn the_work_of_seating_marks_grows_no_faster_than_the_page() {
    let cost = |boxes: usize| {
        let body = label(20.0, 702.0, &"a ".repeat(boxes * 4));
        let widgets: Vec<String> = (0..boxes)
            .map(|at| {
                let x = 20.0 + at as f64 * 0.01;
                check_box([x, 700.0, x + 10.0, 710.0], "/AS /Yes")
            })
            .collect();
        let file = form_page(&body, &widgets, &[]);
        crate::work::measure(|| read(file)).1
    };
    let (small, large) = (cost(500), cost(2000));
    assert!(large <= small * 5 + 10_000, "{small} against {large}");
}

#[test]
fn marks_inside_one_run_keep_a_label_drawn_twice_from_reading_twice() {
    let once = label(86.0, 702.0, "Yes        No");
    let twice = once.clone() + &label(86.3, 702.0, "Yes        No");
    let widgets = [
        check_box([70.0, 700.0, 80.0, 710.0], "/AS /Yes"),
        check_box([118.0, 700.0, 128.0, 710.0], "/AS /Off"),
    ];
    let plain = read(form_page(&once, &widgets, &[]));
    let bold = read(form_page(&twice, &widgets, &[]));
    assert_eq!(count(&bold, "Yes"), 1, "{bold}");
    assert_eq!(count(&bold, "No"), 1, "{bold}");
    assert!(bold.contains("\u{2612} Yes"), "{bold}");
    assert!(bold.contains("\u{2610} No"), "{bold}");
    assert_eq!(count(&plain, "Yes"), 1, "{plain}");
}

#[test]
fn a_check_box_on_a_turned_page_still_reads_its_state() {
    let body = label(86.0, 702.0, "Send me news");
    let widgets = [check_box([70.0, 700.0, 80.0, 710.0], "/AS /Yes")];
    for rotate in [90, 180, 270] {
        let text = read(turned_form_page(rotate, &body, &widgets, &[]));
        assert!(text.contains("\u{2612} Send me news"), "{rotate}: {text}");
    }
}

#[test]
fn a_seated_box_leaves_out_the_tick_its_appearance_draws() {
    let body = label(86.0, 702.0, "Agree");
    let widgets = [check_box(
        [70.0, 700.0, 80.0, 710.0],
        "/AS /Yes /AP << /N << /Yes 7 0 R >> >>",
    )];
    let text = read(form_page(&body, &widgets, &[appearance(FILLED)]));
    assert!(text.contains("\u{2612} Agree"), "{text}");
    assert_eq!(count(&text, "Filled"), 0, "{text}");
}

#[test]
fn a_mark_on_a_page_with_text_off_the_page_keeps_the_rest_in_step() {
    let body = label(-500.0, 702.0, "Off the page") + &label(86.0, 702.0, "On the page");
    let widgets = [check_box([70.0, 700.0, 80.0, 710.0], "/AS /Yes")];
    let text = read(form_page(&body, &widgets, &[]));
    assert!(text.contains("\u{2612} On the page"), "{text}");
    assert_eq!(count(&text, "Off the page"), 0, "{text}");
}

fn tall_boxes(boxes: usize, lines: usize) -> Vec<u8> {
    let body: String = (0..lines)
        .map(|line| label(90.0, 100.0 + line as f64 * 600.0 / lines as f64, "x"))
        .collect();
    let annots: String = (0..boxes)
        .map(|index| format!("{} 0 R ", 6 + 2 * index))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{annots}] >>").into_bytes(),
        stream_object("", &body),
        HELVETICA.as_bytes().to_vec(),
    ];
    for index in 0..boxes {
        let state = format!("/AS /Yes /AP << /N << /Yes {} 0 R >> >>", 7 + 2 * index);
        let x = 20.0 + index as f64 * 0.01;
        objects.push(check_box([x, 100.0, x + 60.0, 700.0], &state).into_bytes());
        objects.push(stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 60 600] /Resources << /Font << /F1 5 0 R >> >>",
            &format!("BT /F1 8 Tf 2 300 Td (Tick{index}) Tj ET"),
        ));
    }
    assemble(&objects)
}

#[test]
fn boxes_past_the_seating_budget_keep_their_appearance_and_no_mark() {
    let boxes = 400;
    let text = read(tall_boxes(boxes, 400));
    let marks = count(&text, "\u{2612}");
    assert!(marks > 0 && marks < boxes, "{marks} marks");
    assert_eq!(count(&text, "Tick"), boxes - marks, "{text}");
}

#[test]
fn the_work_of_seating_tall_boxes_grows_no_faster_than_the_page() {
    let cost = |size: usize| {
        let file = tall_boxes(size, size);
        crate::work::measure(|| read(file)).1
    };
    let (small, large) = (cost(100), cost(400));
    assert!(large <= small * 5 + 10_000, "{small} against {large}");
}

struct Objects(HashMap<u32, Object>);

impl Resolve for Objects {
    fn resolve(&self, object: &Object) -> Result<Object> {
        let mut current = object.clone();
        for _ in 0..8 {
            match current {
                Object::Reference(reference) => {
                    current = self
                        .0
                        .get(&reference.number)
                        .cloned()
                        .unwrap_or(Object::Null);
                }
                other => return Ok(other),
            }
        }
        Ok(Object::Null)
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }
}

fn parsed(text: &str) -> Object {
    parse_object(&mut Lexer::new(text.as_bytes(), 0)).unwrap()
}

fn form_stream(dict: &str, content: &str) -> Object {
    let Object::Dictionary(mut entries) = parsed(dict) else {
        unreachable!()
    };
    entries.insert(Name(b"Subtype".to_vec()), parsed("/Form"));
    Object::Stream(Stream {
        dict: entries,
        raw: Arc::from(content.as_bytes()),
    })
}

fn placed(widget: &str, appearance: Option<(&str, &str)>, rotate: i64) -> PageContent {
    let mut objects = HashMap::new();
    objects.insert(5, parsed(HELVETICA));
    objects.insert(6, parsed(widget));
    if let Some((dict, content)) = appearance {
        objects.insert(7, form_stream(dict, content));
    }
    let catalog = parsed(&format!("<< /Type /Catalog {ACRO} >>"));
    let acro = AcroForm::read(&Objects(objects.clone()), catalog.as_dictionary().unwrap());
    let annotations = parsed("[6 0 R]");
    let forms = PageForms {
        annotations: Some(&annotations),
        form: &acro,
    };
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate,
    };
    extract_page(
        &Objects(objects),
        &[Arc::from(&b""[..])],
        &Dictionary::new(),
        &geometry,
        &PageMarks::untagged(&OptionalContent::default()),
        Some(&forms),
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn an_appearance_is_mapped_from_its_box_onto_the_rectangle() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 200 90] /AP << /N 7 0 R >> >>";
    let content = placed(
        widget,
        Some((
            "<< /BBox [0 0 50 10] /Resources << /Font << /F1 5 0 R >> >> >>",
            "BT /F1 10 Tf 0 0 Td (A) Tj ET",
        )),
        0,
    );
    let glyph = &content.chars[0];
    assert!((glyph.origin_x - 100.0).abs() < 1e-6, "{}", glyph.origin_x);
    assert!((glyph.origin_y - 50.0).abs() < 1e-6, "{}", glyph.origin_y);
    assert!((glyph.size - 40.0).abs() < 1e-6, "{}", glyph.size);
}

fn measured_resources() -> String {
    let widths = vec!["500"; 256].join(" ");
    format!(
        "/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding /FirstChar 0 /Widths [{widths}] >> >> >>"
    )
}

#[test]
fn an_appearance_box_clips_the_text_it_draws_outside_of_it() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 200 90] /AP << /N 7 0 R >> >>";
    let dict = format!("<< /BBox [0 0 50 10] {} >>", measured_resources());
    let content = placed(
        widget,
        Some((&dict, "BT /F1 4 Tf 5 2 Td (A) Tj 50 0 Td (B) Tj ET")),
        0,
    );
    let hidden: Vec<bool> = content.chars.iter().map(|glyph| glyph.clipped).collect();
    assert_eq!(hidden, vec![false, true]);
}

#[test]
fn an_appearance_with_a_malformed_box_draws_nothing() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 200 90] /AP << /N 7 0 R >> >>";
    let dict = format!("<< /BBox [0 0 0 10] {} >>", measured_resources());
    let content = placed(widget, Some((&dict, "BT /F1 4 Tf 5 2 Td (A) Tj ET")), 0);
    assert!(content.chars.is_empty());
}

#[test]
fn an_appearance_matrix_turns_the_text_to_run_upward() {
    let widget = "<< /Subtype /Widget /FT /Tx /Rect [100 50 120 150] /AP << /N 7 0 R >> >>";
    let dict =
        "<< /BBox [0 0 100 20] /Matrix [0 1 -1 0 0 0] /Resources << /Font << /F1 5 0 R >> >> >>";
    let content = placed(widget, Some((dict, "BT /F1 10 Tf 0 0 Td (AB) Tj ET")), 0);
    assert_eq!(content.chars.len(), 2);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Upward)
    );
    assert!(content.chars[1].origin_y > content.chars[0].origin_y);
}

#[test]
fn a_value_in_a_rotated_widget_runs_upward() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /MK << /R 90 >> /Rect [100 50 120 150] >>";
    let content = placed(widget, None, 0);
    assert_eq!(content.chars.len(), 2);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Upward)
    );
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.x0 >= 100.0 && glyph.x1 <= 120.0)
    );
}

#[test]
fn a_page_rotation_carries_the_widget_text_with_it() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /Rect [100 50 200 70] >>";
    let content = placed(widget, None, 90);
    assert!(
        content
            .chars
            .iter()
            .all(|glyph| glyph.direction == Direction::Downward)
    );
}

#[test]
fn a_right_aligned_value_ends_at_the_right_edge() {
    let widget = "<< /Subtype /Widget /FT /Tx /V (AB) /Q 2 /Rect [100 50 200 70] >>";
    let content = placed(widget, None, 0);
    let last = content.chars.last().unwrap();
    assert!((last.x1 - 198.0).abs() < 1e-6, "{}", last.x1);
}

#[test]
fn a_multiline_value_wraps_to_the_width_of_the_widget() {
    let widget =
        "<< /Subtype /Widget /FT /Tx /Ff 4096 /V (aaaa bbbb cccc dddd) /Rect [100 50 140 150] >>";
    let content = placed(widget, None, 0);
    let mut rows: Vec<i64> = content
        .chars
        .iter()
        .map(|glyph| glyph.origin_y.round() as i64)
        .collect();
    rows.dedup();
    assert!(rows.len() >= 3, "{rows:?}");
}

#[test]
fn the_value_of_a_field_is_read_as_utf_16_when_it_says_so() {
    assert_eq!(
        decode_text(&[0xfe, 0xff, 0x00, 0x41, 0x00, 0xe9]),
        "A\u{e9}"
    );
    assert_eq!(decode_text(b"plain"), "plain");
}

#[test]
fn the_value_of_a_field_without_a_mark_is_read_as_pdf_doc_encoding() {
    assert_eq!(
        decode_text(&[0x80, 0x20, 0xE9, 0x18, 0xAD]),
        "\u{2022} \u{E9}\u{2D8}\u{FFFD}"
    );
}

#[test]
fn parents_that_loop_are_followed_a_bounded_number_of_steps() {
    let widget = "<< /Subtype /Widget /Rect [100 50 200 70] /Parent 7 0 R >>";
    let objects: HashMap<u32, Object> = [
        (5, parsed(HELVETICA)),
        (6, parsed(widget)),
        (7, parsed("<< /Parent 7 0 R >>")),
    ]
    .into();
    let annotation = parsed(widget);
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate: 0,
    };
    let optional = OptionalContent::default();
    let resolver = Objects(objects);
    let interpreter = Interpreter::new(
        &resolver,
        PageMarks::untagged(&optional),
        &geometry,
        Vec::new(),
    );
    let mut nodes = HashMap::new();
    let found = interpreter.attributes_of(annotation.as_dictionary().unwrap(), &mut nodes);
    assert!(found.field.is_none());
    assert_eq!(nodes.len(), 1);
}

#[test]
fn a_parent_shared_by_many_widgets_is_read_once() {
    let objects: HashMap<u32, Object> = [
        (7, parsed("<< /FT /Tx /Ff 4096 /Q 1 /V (kept) >>")),
        (8, parsed("<< /Parent 7 0 R /Q 2 >>")),
    ]
    .into();
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate: 0,
    };
    let optional = OptionalContent::default();
    let resolver = Objects(objects);
    let interpreter = Interpreter::new(
        &resolver,
        PageMarks::untagged(&optional),
        &geometry,
        Vec::new(),
    );
    let mut nodes = HashMap::new();
    let widget = parsed("<< /Subtype /Widget /Parent 8 0 R >>");
    let first = interpreter.attributes_of(widget.as_dictionary().unwrap(), &mut nodes);
    let counted = crate::work::measure(|| {
        let again = interpreter.attributes_of(widget.as_dictionary().unwrap(), &mut nodes);
        assert_eq!(again.quadding, Some(Some(2)));
    })
    .1;
    assert_eq!(first.field, Some(Some(Field::Text)));
    assert_eq!(first.flags, Some(Some(4096)));
    assert_eq!(first.quadding, Some(Some(2)));
    assert_eq!(nodes.len(), 2);
    assert!(counted <= 4, "{counted}");
}

fn read_each(objects: &[(u32, &str)], widgets: &[&str]) -> Vec<Inherited> {
    let objects: HashMap<u32, Object> = objects
        .iter()
        .map(|(number, text)| (*number, parsed(text)))
        .collect();
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 300.0, 200.0],
        rotate: 0,
    };
    let optional = OptionalContent::default();
    let resolver = Objects(objects);
    let interpreter = Interpreter::new(
        &resolver,
        PageMarks::untagged(&optional),
        &geometry,
        Vec::new(),
    );
    let mut nodes = HashMap::new();
    widgets
        .iter()
        .map(|widget| {
            let widget = parsed(widget);
            interpreter.attributes_of(widget.as_dictionary().unwrap(), &mut nodes)
        })
        .collect()
}

fn summary(found: &Inherited) -> (Option<Option<Field>>, Option<Option<i64>>) {
    (found.field, found.quadding)
}

fn deep_chain(length: u32) -> Vec<(u32, String)> {
    (0..length)
        .map(|index| {
            let number = 100 + index;
            let text = if index + 1 == length {
                "<< /FT /Tx /Q 2 /V (root) >>".to_string()
            } else {
                format!("<< /Parent {} 0 R >>", number + 1)
            };
            (number, text)
        })
        .collect()
}

#[test]
fn widgets_sharing_a_deep_parent_read_the_same_whichever_comes_first() {
    let chain = deep_chain(40);
    let objects: Vec<(u32, &str)> = chain
        .iter()
        .map(|(number, text)| (*number, text.as_str()))
        .collect();
    let deep = "<< /Subtype /Widget /Parent 100 0 R >>";
    let shallow = "<< /Subtype /Widget /Parent 120 0 R >>";
    let near = "<< /Subtype /Widget /Parent 139 0 R >>";
    let first = read_each(&objects, &[deep, shallow, near]);
    let second = read_each(&objects, &[near, shallow, deep]);
    assert_eq!(summary(&first[1]), summary(&second[1]));
    assert_eq!(first[1].value, second[1].value);
    assert_eq!(summary(&first[0]), summary(&second[2]));
    assert_eq!(first[1].quadding, Some(Some(2)));
    assert!(first[1].value.is_some());
    assert!(first[0].value.is_none());
    assert_eq!(first[2].quadding, Some(Some(2)));
}

#[test]
fn a_chain_of_exactly_the_limit_still_reaches_its_root() {
    let chain = deep_chain(31);
    let objects: Vec<(u32, &str)> = chain
        .iter()
        .map(|(number, text)| (*number, text.as_str()))
        .collect();
    let widget = "<< /Subtype /Widget /Parent 100 0 R >>";
    assert_eq!(read_each(&objects, &[widget])[0].quadding, Some(Some(2)));
    let chain = deep_chain(32);
    let objects: Vec<(u32, &str)> = chain
        .iter()
        .map(|(number, text)| (*number, text.as_str()))
        .collect();
    assert_eq!(read_each(&objects, &[widget])[0].quadding, None);
}

#[test]
fn a_parent_cycle_gives_the_same_values_from_every_entry() {
    let objects = [
        (7, "<< /Parent 9 0 R /Q 1 >>"),
        (8, "<< /Parent 7 0 R /Q 2 >>"),
        (9, "<< /Parent 8 0 R /FT /Tx >>"),
    ];
    let widgets = [
        "<< /Subtype /Widget /Parent 7 0 R >>",
        "<< /Subtype /Widget /Parent 8 0 R >>",
        "<< /Subtype /Widget /Parent 9 0 R >>",
    ];
    let orders: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut seen: Vec<Vec<_>> = Vec::new();
    for order in orders {
        let picked: Vec<&str> = order.iter().map(|index| widgets[*index]).collect();
        let found = read_each(&objects, &picked);
        let mut by_widget = vec![None; 3];
        for (slot, index) in order.iter().enumerate() {
            by_widget[*index] = Some(summary(&found[slot]));
        }
        seen.push(by_widget);
    }
    assert!(seen.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(seen[0][0], Some((None, Some(Some(1)))));
    assert_eq!(seen[0][2], Some((Some(Some(Field::Text)), Some(Some(2)))));
}

#[test]
fn a_node_that_leads_into_a_cycle_reads_the_cycle_the_same_way() {
    let objects = [
        (7, "<< /Parent 8 0 R /Q 1 >>"),
        (8, "<< /Parent 7 0 R /FT /Tx >>"),
        (9, "<< /Parent 8 0 R >>"),
    ];
    let tail = "<< /Subtype /Widget /Parent 9 0 R >>";
    let member = "<< /Subtype /Widget /Parent 8 0 R >>";
    let one = read_each(&objects, &[tail, member]);
    let other = read_each(&objects, &[member, tail]);
    assert_eq!(summary(&one[0]), summary(&other[1]));
    assert_eq!(summary(&one[1]), summary(&other[0]));
    assert_eq!(summary(&one[0]), summary(&one[1]));
}

#[test]
fn a_value_that_is_present_but_not_text_is_not_inherited() {
    let objects = [(7, "<< /FT /Tx /V (parent) >>")];
    let found = read_each(
        &objects,
        &[
            "<< /Subtype /Widget /Parent 7 0 R /V /Chosen >>",
            "<< /Subtype /Widget /Parent 7 0 R /V 12 >>",
            "<< /Subtype /Widget /Parent 7 0 R /V null >>",
            "<< /Subtype /Widget /Parent 7 0 R >>",
        ],
    );
    assert_eq!(found[0].value, Some(None));
    assert_eq!(found[1].value, Some(None));
    assert!(matches!(&found[2].value, Some(Some(_))));
    assert!(matches!(&found[3].value, Some(Some(_))));
}

#[test]
fn the_other_keys_follow_the_same_presence_rule() {
    let objects = [(7, "<< /FT /Tx /Ff 8192 /Q 2 /DA (/Helv 9 Tf) >>")];
    let found = read_each(
        &objects,
        &[
            "<< /Subtype /Widget /Parent 7 0 R /FT (x) /Ff /x /Q /x /DA 3 >>",
            "<< /Subtype /Widget /Parent 7 0 R /FT null /Ff null /Q null /DA null >>",
        ],
    );
    assert_eq!(found[0].field, Some(None));
    assert_eq!(found[0].flags, Some(None));
    assert_eq!(found[0].quadding, Some(None));
    assert!(matches!(found[0].face, Some(None)));
    assert_eq!(found[1].field, Some(Some(Field::Text)));
    assert_eq!(found[1].flags, Some(Some(8192)));
    assert_eq!(found[1].quadding, Some(Some(2)));
    assert!(matches!(&found[1].face, Some(Some(_))));
}

#[test]
fn a_kid_with_an_unusable_value_does_not_show_the_parent_value() {
    let kid = |extra: &str| {
        format!("<< /Type /Annot /Subtype /Widget /Rect [100 700 200 720] /Parent 7 0 R {extra} >>")
    };
    let parent = b"<< /FT /Tx /V (Inherited) >>".to_vec();
    let unusable = kid("/V /Chosen");
    let absent = kid("");
    let text = read(file(ACRO, &[&unusable], std::slice::from_ref(&parent)));
    assert_eq!(count(&text, "Inherited"), 0);
    let text = read(file(ACRO, &[&absent], &[parent]));
    assert_eq!(count(&text, "Inherited"), 1);
}

#[test]
fn a_kid_with_an_unusable_flag_word_is_not_made_a_password_by_the_parent() {
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [100 700 200 720] /Parent 7 0 R /Ff /none /V (Open) >>";
    let parent = b"<< /FT /Tx /Ff 8192 >>".to_vec();
    assert_eq!(count(&read(file(ACRO, &[widget], &[parent])), "Open"), 1);
}
