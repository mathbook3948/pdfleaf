use super::*;

#[test]
fn an_afm_file_gives_its_widths_sorted_by_glyph_name() {
    let text = "StartFontMetrics 4.1\nStartCharMetrics 3\nC 66 ; WX 667 ; N B ; B 16 0 619 662 ;\nC 65 ; WX 722 ; N A ; B 15 0 706 674 ;\nC -1 ; WX 500 ; N Euro ; B 0 0 0 0 ;\nEndCharMetrics\nKPX A B -10\n";
    assert_eq!(
        parse_afm(text).unwrap(),
        vec![
            ("A".to_string(), 722),
            ("B".to_string(), 667),
            ("Euro".to_string(), 500)
        ]
    );
}

#[test]
fn a_repeated_glyph_name_is_refused() {
    let text = "C 65 ; WX 722 ; N A ; B 0 0 0 0 ;\nC 66 ; WX 700 ; N A ; B 0 0 0 0 ;\n";
    assert!(parse_afm(text).is_err());
}

#[test]
fn a_character_line_without_a_width_is_refused() {
    assert!(parse_afm("C 65 ; N A ; B 0 0 0 0 ;\n").is_err());
}

#[test]
fn the_rendered_table_lists_each_font_with_its_widths() {
    let fonts = vec![("Courier".to_string(), vec![("A".to_string(), 600)])];
    let text = render(&fonts);
    assert!(text.starts_with("pub(super) static STANDARD_WIDTHS: [(&str, &[(&str, u16)]); 1]"));
    assert!(text.contains("\"Courier\""));
    assert!(text.contains("(\"A\", 600),"));
}
