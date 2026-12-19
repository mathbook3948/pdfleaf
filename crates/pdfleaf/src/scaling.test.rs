use crate::Document;
use crate::hostile;
use crate::hostile::Nesting;
use crate::work;

const GROWTH: usize = 4;
const ALLOWED_GROWTH: u64 = 5;
const SLACK: u64 = 2_000;
const PER_WIDGET_SLACK: u64 = 20;
const CEILING_NEAR_RULING_CAP: u64 = 30_000_000;

fn work_to_read(bytes: Vec<u8>) -> u64 {
    work::measure(|| {
        if let Ok(document) = Document::from_bytes(bytes) {
            let _ = document.markdown(..);
        }
    })
    .1
}

fn assert_scales(name: &str, size: usize, file: impl Fn(usize) -> Vec<u8>) -> (u64, u64) {
    let small = work_to_read(file(size));
    let large = work_to_read(file(size * GROWTH));
    assert!(
        large <= ALLOWED_GROWTH * small + SLACK,
        "{name}: {small} at {size}, then {large} at {}",
        size * GROWTH
    );
    (small, large)
}

#[test]
fn a_line_fused_from_many_cells_costs_in_step_with_their_number() {
    assert_scales("fused cells", 1_000, hostile::fused_cells);
}

#[test]
fn a_sheet_of_fused_figures_with_a_text_row_every_third_row_costs_in_step_with_its_columns() {
    assert_scales("figure sheet", 300, hostile::figure_sheet);
}

#[test]
fn the_figure_sheet_is_cut_into_one_column_for_each_figure() {
    let markdown = Document::from_bytes(hostile::figure_sheet(5))
        .unwrap()
        .markdown(..)
        .unwrap();
    let figures = markdown
        .lines()
        .find(|line| line.contains("| 100 |"))
        .unwrap();
    assert_eq!(figures.matches('|').count(), 7, "{markdown}");
}

#[test]
fn boxes_drawn_apart_in_rows_cost_in_step_with_their_number() {
    assert_scales("spaced boxes", 500, hostile::spaced_boxes);
}

#[test]
fn a_hundred_thousand_rectangles_cost_in_step_with_their_number() {
    assert_scales("rectangles", 2_000, hostile::tiny_rectangles);
}

#[test]
fn a_grid_of_shaded_cells_costs_in_step_with_its_cells() {
    assert_scales("shaded cells", 400, hostile::shaded_cells);
}

#[test]
fn shaded_cells_past_the_shade_cap_cost_in_step_with_their_number() {
    assert_scales("shaded cells past the cap", 1_000, hostile::shaded_cells);
}

#[test]
fn many_grids_of_shaded_panels_cost_in_step_with_their_number() {
    assert_scales("shaded panels", 60, hostile::shaded_panels);
}

#[test]
fn many_shaded_rows_cost_in_step_with_their_number() {
    assert_scales("shaded rows", 200, hostile::shaded_rows);
}

#[test]
fn shaded_rectangles_piled_on_two_shared_edges_cost_in_step_with_their_number() {
    assert_scales("piled shades", 400, hostile::shaded_clutter);
}

#[test]
fn shaded_cells_just_under_the_shade_cap_cost_a_bounded_amount() {
    let counted = work_to_read(hostile::shaded_cells(1_900));
    assert!(counted <= CEILING_NEAR_RULING_CAP, "{counted}");
}

#[test]
fn many_empty_ruled_grids_past_the_ruling_cap_cost_in_step_with_their_number() {
    assert_scales("grids past the cap", 800, hostile::empty_grids);
}

#[test]
fn many_empty_ruled_grids_just_under_the_ruling_cap_cost_a_bounded_amount() {
    let counted = work_to_read(hostile::empty_grids(650));
    assert!(counted <= CEILING_NEAR_RULING_CAP, "{counted}");
}

#[test]
fn a_crowd_of_glyphs_under_nested_ruled_grids_costs_in_step_with_its_size() {
    assert_scales(
        "crowd under grids",
        2_000,
        hostile::crowd_under_nested_grids,
    );
}

#[test]
fn hatched_highlighted_and_struck_out_text_costs_in_step_with_its_size() {
    assert_scales(
        "struck, hatched, highlighted",
        400,
        hostile::struck_hatched_and_highlighted_text,
    );
}

#[test]
fn hatched_or_highlighted_text_stays_plain_and_text_struck_word_by_word_reads_struck() {
    let markdown = Document::from_bytes(hostile::struck_hatched_and_highlighted_text(20))
        .and_then(|document| document.markdown(..))
        .unwrap_or_default();
    let rows: Vec<&str> = markdown
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('<'))
        .collect();
    assert_eq!(
        rows,
        [
            &"a".repeat(20),
            &format!("~~{}~~", "a".repeat(20)),
            &"a".repeat(20)
        ],
        "{markdown}"
    );
}

#[test]
fn deep_form_chains_cost_in_step_with_their_depth() {
    assert_scales("deep forms", 40, hostile::deep_forms);
}

#[test]
fn fanned_out_forms_stop_growing_at_the_depth_limit() {
    assert_scales("fanned forms", 40, hostile::fanned_forms);
}

#[test]
fn a_form_drawing_itself_costs_in_step_with_its_draws() {
    assert_scales("self drawing form", 100, hostile::self_drawing_form);
}

#[test]
fn one_form_drawn_many_times_costs_in_step_with_its_draws() {
    assert_scales("one form drawn", 300, hostile::one_form_drawn_many_times);
}

#[test]
fn nested_values_cost_in_step_with_their_depth_in_every_place() {
    for nesting in Nesting::ALL {
        assert_scales("nested object", 300, |depth| {
            hostile::nested_as_object(depth, nesting)
        });
        assert_scales("nested in page", 300, |depth| {
            hostile::nested_in_page(depth, nesting)
        });
        assert_scales("nested in content", 300, |depth| {
            hostile::nested_in_content(depth, nesting)
        });
    }
}

#[test]
fn references_to_huge_object_numbers_cost_in_step_with_their_number() {
    assert_scales("huge references", 500, hostile::huge_object_references);
}

#[test]
fn a_catalog_holding_a_long_inline_array_costs_in_step_with_its_entries() {
    assert_scales("inline array", 2_000, hostile::inline_array_catalog);
}

#[test]
fn an_xref_section_claiming_many_entries_costs_in_step_with_its_claim() {
    assert_scales("xref claim", 10_000, hostile::xref_claiming);
}

#[test]
fn a_balanced_page_tree_costs_in_step_with_its_pages() {
    assert_scales("balanced tree", 100, |pages| hostile::page_tree(pages, 8));
}

#[test]
fn narrow_and_wide_page_trees_cost_in_step_with_their_pages() {
    for fan_out in [4, 1000] {
        assert_scales("fan-out tree", 100, |pages| {
            hostile::page_tree(pages, fan_out)
        });
    }
}

#[test]
fn a_flat_page_tree_costs_in_step_with_its_pages() {
    assert_scales("flat tree", 100, hostile::flat_page_tree);
}

#[test]
fn a_deep_page_tree_costs_in_step_with_its_depth() {
    assert_scales("deep tree", 100, hostile::deep_page_tree);
}

#[test]
fn a_page_tree_sharing_its_nodes_costs_in_step_with_its_levels() {
    assert_scales("shared nodes", 100, hostile::shared_node_page_tree);
}

#[test]
fn kids_repeating_one_page_cost_in_step_with_their_number() {
    assert_scales("repeated kids", 100, hostile::repeated_kids);
}

#[test]
fn one_large_page_named_many_times_costs_in_step_with_its_number() {
    assert_scales("large page named often", 100, |count| {
        hostile::repeated_large_page(count, 5_000)
    });
}

#[test]
fn a_page_named_many_times_costs_the_same_per_name_however_large_its_dictionary_is() {
    let per_name = |junk: usize| {
        let once = work_to_read(hostile::repeated_large_page(1, junk));
        let often = work_to_read(hostile::repeated_large_page(201, junk));
        (often - once) / 200
    };
    let small = per_name(10);
    let large = per_name(20_000);
    assert!(
        large <= small + 10,
        "{small} per name with a small dictionary, then {large} with a large one"
    );
}

#[test]
fn one_font_shared_by_many_pages_costs_in_step_with_the_pages() {
    assert_scales("shared font", 50, hostile::shared_font_pages);
}

#[test]
fn one_font_program_shared_by_many_pages_is_read_once() {
    assert_scales(
        "shared font program",
        50,
        hostile::shared_font_program_pages,
    );
    let first = work_to_read(hostile::shared_font_program_pages(1));
    let second = work_to_read(hostile::shared_font_program_pages(2));
    assert!(first > 10_000, "{first}");
    assert!(
        second - first < first / 10,
        "{first} for one page, {second} for two"
    );
}

#[test]
fn a_font_program_shared_by_pages_is_read_for_its_text() {
    let document = Document::from_bytes(hostile::shared_font_program_pages(3)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches('\u{4E00}').count(), 3, "{text}");
}

#[test]
fn many_vertical_columns_cost_in_step_with_their_number() {
    assert_scales("vertical columns", 100, hostile::many_vertical_columns);
}

#[test]
fn many_heading_candidates_cost_in_step_with_their_number() {
    assert_scales("headings", 500, hostile::many_headings);
}

#[test]
fn heading_candidates_are_ranked_into_levels() {
    let document = Document::from_bytes(hostile::many_headings(40)).unwrap();
    let text = document.markdown(..).unwrap();
    assert!(text.contains("\n# 38.2 Heading\n"), "{text}");
    assert!(text.contains("\n## 37.1 Heading\n"), "{text}");
}

#[test]
fn vertical_columns_are_read_for_their_text() {
    let document = Document::from_bytes(hostile::many_vertical_columns(3)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches("あいうえ").count(), 3, "{text}");
}

#[test]
fn many_columns_of_stacked_glyphs_cost_in_step_with_their_number() {
    assert_scales("stacked columns", 100, hostile::many_stacked_columns);
}

#[test]
fn stacked_glyphs_are_read_down_each_column() {
    let document = Document::from_bytes(hostile::many_stacked_columns(3)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches("ああああああ").count(), 3, "{text}");
}

#[test]
fn many_tilted_lines_cost_in_step_with_their_number() {
    assert_scales("tilted lines", 200, hostile::many_tilted_lines);
}

#[test]
fn many_tilted_regions_of_their_own_angle_cost_in_step_with_their_number() {
    assert_scales("tilted angles", 200, hostile::many_tilted_angles);
}

#[test]
fn many_scattered_tilted_glyphs_cost_in_step_with_their_number() {
    assert_scales(
        "scattered glyphs",
        400,
        hostile::many_scattered_tilted_glyphs,
    );
}

#[test]
fn tilted_lines_are_read_for_their_text() {
    let document = Document::from_bytes(hostile::many_tilted_lines(3)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches("tilted words").count(), 3, "{text}");
}

#[test]
fn glyphs_that_each_turn_their_own_way_are_left_out() {
    let document = Document::from_bytes(hostile::many_scattered_tilted_glyphs(50)).unwrap();
    let text = document.markdown(..).unwrap();
    assert!(
        text.replace("<!-- page 1 -->", "").trim().is_empty(),
        "{text}"
    );
}

#[test]
fn many_charts_cost_in_step_with_their_number() {
    assert_scales("charts", 100, hostile::many_charts);
}

#[test]
fn many_charts_past_the_figure_cap_cost_in_step_with_their_number() {
    assert_scales("charts past the cap", 400, hostile::many_charts);
}

#[test]
fn many_bars_of_one_chart_cost_in_step_with_their_number() {
    assert_scales("bars of one chart", 500, hostile::one_chart_of_many_bars);
}

#[test]
fn many_bars_past_the_drawing_cap_cost_in_step_with_their_number() {
    assert_scales("bars past the cap", 3_000, hostile::one_chart_of_many_bars);
}

#[test]
fn the_labels_of_charts_are_read_for_their_text() {
    let document = Document::from_bytes(hostile::many_charts(3)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches("v1\n\nv2\n\nv0\n\nlow").count(), 3, "{text}");
}

#[test]
fn many_overprinted_runs_cost_in_step_with_their_number() {
    assert_scales("overprinted runs", 200, hostile::many_overprinted_runs);
}

#[test]
fn an_overprinted_run_is_read_once() {
    let document = Document::from_bytes(hostile::many_overprinted_runs(1)).unwrap();
    let text = document.markdown(..).unwrap();
    assert_eq!(text.matches("Bold").count(), 1, "{text}");
}

#[test]
fn contents_repeating_one_stream_cost_in_step_with_the_repeats() {
    assert_scales("repeated contents", 50, hostile::repeated_contents);
}

#[test]
fn a_long_content_stream_costs_in_step_with_its_length() {
    assert_scales("long content", 2_000, hostile::huge_content);
}

#[test]
fn a_stream_claiming_a_huge_length_costs_the_same_whatever_it_claims() {
    assert_scales("length claim", 1 << 20, hostile::huge_declared_length);
}

#[test]
fn a_scan_for_objects_costs_in_step_with_their_number() {
    assert_scales("scanned objects", 500, hostile::objects_without_an_index);
}

#[test]
fn a_scan_through_stray_obj_words_costs_in_step_with_their_number() {
    assert_scales("obj words", 500, hostile::obj_words_without_an_index);
}

#[test]
fn a_scan_through_nested_strings_costs_in_step_with_their_depth() {
    assert_scales(
        "nested strings",
        2_000,
        hostile::nested_strings_without_an_index,
    );
}

#[test]
fn a_scan_through_unclosed_trailers_costs_in_step_with_their_number() {
    assert_scales(
        "unclosed trailers",
        500,
        hostile::unclosed_trailers_without_an_index,
    );
}

#[test]
fn many_glyphs_cost_in_step_with_their_number() {
    assert_scales("glyphs", 2_000, hostile::many_glyphs);
}

#[test]
fn one_long_line_costs_in_step_with_its_glyphs() {
    assert_scales("long line", 2_000, hostile::one_long_line);
}

#[test]
fn glyphs_drawn_right_to_left_cost_in_step_with_their_number() {
    assert_scales(
        "glyphs right to left",
        2_000,
        hostile::glyphs_drawn_right_to_left,
    );
}

#[test]
fn glyphs_on_many_neighbouring_baselines_cost_in_step_with_their_number() {
    assert_scales(
        "glyphs on many baselines",
        4_000,
        hostile::glyphs_on_many_baselines,
    );
}

#[test]
fn many_fonts_on_one_line_cost_in_step_with_their_number() {
    assert_scales("fonts on a line", 100, hostile::many_fonts_on_one_line);
}

#[test]
fn two_big_pieces_that_almost_join_beside_many_small_ones_cost_in_step_with_their_number() {
    assert_scales(
        "two big pieces",
        1_000,
        hostile::two_big_pieces_then_many_small,
    );
}

#[test]
fn many_link_annotations_over_one_line_cost_in_step_with_their_number() {
    assert_scales("links over a line", 500, hostile::many_links);
}

#[test]
fn many_links_down_a_page_cost_in_step_with_their_number() {
    assert_scales("links down a page", 500, hostile::many_marked_lines);
}

#[test]
fn many_rows_of_prose_columns_cost_in_step_with_their_number() {
    let markdown = Document::from_bytes(hostile::prose_columns(40))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(!markdown.contains('|'), "{markdown}");
    assert_scales("prose columns", 400, hostile::prose_columns);
}

#[test]
fn many_numbered_lines_of_prose_cost_in_step_with_their_number() {
    let markdown = Document::from_bytes(hostile::numbered_prose(40))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(!markdown.contains('|'), "{markdown}");
    assert_scales("numbered prose", 400, hostile::numbered_prose);
}

#[test]
fn a_long_run_of_alternating_emphasis_costs_in_step_with_its_length() {
    assert_scales("alternating emphasis", 500, hostile::alternating_emphasis);
}

#[test]
fn a_long_list_costs_in_step_with_its_items() {
    assert_scales("bullets", 500, hostile::long_list);
    assert_scales("numbers", 500, hostile::long_numbered_list);
    assert_scales("letters", 500, hostile::long_lettered_list);
}

#[test]
fn bullets_drawn_as_shapes_cost_in_step_with_their_items() {
    assert_scales("vector bullets", 500, hostile::vector_bullet_list);
}

#[test]
fn bullets_drawn_as_images_cost_in_step_with_their_items() {
    assert_scales("image bullets", 500, hostile::image_bullet_list);
    assert_scales(
        "inline image bullets",
        500,
        hostile::inline_image_bullet_list,
    );
}

#[test]
fn checked_boxes_before_lines_cost_in_step_with_their_rows() {
    assert_scales("checked boxes", 500, hostile::checked_box_list);
}

#[test]
fn markers_set_apart_from_their_text_cost_in_step_with_their_items() {
    assert_scales("set apart markers", 500, hostile::marker_set_apart_list);
}

#[test]
fn markers_far_from_their_text_cost_in_step_with_their_items() {
    assert_scales("far markers", 500, hostile::far_marker_list);
}

#[test]
fn far_markers_with_scattered_texts_cost_in_step_with_their_items() {
    assert_scales("alike far markers", 500, hostile::alike_far_markers);
}

#[test]
fn far_markers_set_off_their_texts_cost_in_step_with_their_items() {
    assert_scales(
        "misaligned far markers",
        1_000,
        hostile::misaligned_far_markers,
    );
}

#[test]
fn a_list_in_two_columns_costs_in_step_with_its_items() {
    assert_scales("two columns", 500, hostile::list_in_two_columns);
}

#[test]
fn lists_that_deepen_and_close_cost_in_step_with_their_items() {
    assert_scales("deepening", 500, hostile::deepening_list);
    assert_scales("sawtooth", 500, hostile::sawtooth_list);
}

#[test]
fn many_footnote_marks_cost_in_step_with_their_number() {
    assert_scales("footnote marks", 200, hostile::many_footnote_marks);
    assert_scales("separate footnotes", 200, hostile::many_separate_footnotes);
    assert_scales(
        "one repeated mark",
        200,
        hostile::many_footnotes_with_one_mark,
    );
}

#[test]
fn the_footnote_files_are_read_as_footnotes() {
    for (name, file) in [
        ("marks", hostile::many_footnote_marks(30)),
        ("separate", hostile::many_separate_footnotes(30)),
    ] {
        let markdown = Document::from_bytes(file).unwrap().markdown(..).unwrap();
        assert_eq!(markdown.matches("]: ").count(), 30, "{name}: {markdown}");
    }
}

#[test]
fn a_dictionary_with_many_keys_costs_in_step_with_its_keys() {
    assert_scales("dictionary keys", 200, hostile::huge_dictionary);
}

#[test]
fn nested_hidden_marked_content_costs_in_step_with_its_depth() {
    assert_scales("nested marks", 2_000, hostile::nested_hidden_marks);
}

#[test]
fn many_distinct_visibility_expressions_cost_in_step_with_their_number() {
    assert_scales("memberships", 300, hostile::many_memberships);
}

#[test]
fn one_huge_membership_drawn_many_times_costs_in_step_with_its_draws() {
    assert_scales(
        "one membership",
        500,
        hostile::one_membership_drawn_many_times,
    );
}

#[test]
fn long_on_and_off_arrays_cost_in_step_with_their_length() {
    assert_scales("off array", 2_000, hostile::huge_off_array);
}

#[test]
fn self_referencing_expressions_cost_in_step_with_their_draws() {
    assert_scales("cyclic expressions", 500, hostile::cyclic_expressions);
}

#[test]
fn a_wide_structure_tree_costs_in_step_with_its_elements() {
    assert_scales("wide structure", 2_000, hostile::wide_structure);
}

#[test]
fn a_deep_structure_tree_costs_in_step_with_its_depth() {
    assert_scales("deep structure", 2_000, hostile::deep_structure);
}

#[test]
fn direct_structure_levels_over_a_long_array_cost_in_step_with_the_array() {
    assert_scales(
        "nested direct structure",
        2_000,
        hostile::nested_direct_structure,
    );
}

#[test]
fn a_structure_tree_that_loops_costs_in_step_with_its_elements() {
    assert_scales("cyclic structure", 500, hostile::cyclic_structure);
}

#[test]
fn one_element_named_many_times_costs_in_step_with_the_times() {
    assert_scales("repeated kid", 2_000, hostile::repeated_kid);
}

#[test]
fn many_tagged_marks_cost_in_step_with_their_number() {
    assert_scales("tagged marks", 2_000, hostile::many_tagged_marks);
}

#[test]
fn many_figures_reaching_annotations_cost_in_step_with_their_number() {
    assert_scales("stamps", 500, hostile::many_stamps);
}

#[test]
fn many_figures_cost_in_step_with_their_number() {
    assert_scales("figures", 500, hostile::many_figures);
}

#[test]
fn one_huge_alt_costs_in_step_with_its_length() {
    assert_scales("long alt", 20_000, hostile::one_long_alt);
}

#[test]
fn nested_tagged_marks_cost_in_step_with_their_depth() {
    assert_scales("nested tagged marks", 2_000, hostile::nested_tagged_marks);
}

#[test]
fn hidden_layers_hide_their_text_in_the_control_files() {
    for file in [
        hostile::nested_hidden_marks(5),
        hostile::many_memberships(3),
    ] {
        let markdown = Document::from_bytes(file).unwrap().markdown(..).unwrap();
        assert!(markdown.contains("kept"), "{markdown}");
        assert!(!markdown.contains("hidden"), "{markdown}");
    }
}

#[test]
fn expressions_too_big_or_cyclic_to_decide_leave_their_text_shown() {
    for file in [
        hostile::one_membership_drawn_many_times(3),
        hostile::cyclic_expressions(3),
    ] {
        let markdown = Document::from_bytes(file).unwrap().markdown(..).unwrap();
        assert!(markdown.contains("kept"), "{markdown}");
        assert!(markdown.contains("hidden"), "{markdown}");
    }
}

#[test]
fn the_control_file_is_read_with_its_text() {
    let document = Document::from_bytes(hostile::valid_pdf()).unwrap();
    assert!(document.markdown(..).unwrap().contains(hostile::GREETING));
}

#[test]
fn markers_far_from_their_text_make_a_numbered_list() {
    let markdown = Document::from_bytes(hostile::far_marker_list(3))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(
        markdown.ends_with("1. item number 0\n2. item number 1\n3. item number 2\n"),
        "{markdown}"
    );
}

#[test]
fn a_numbered_row_with_a_third_part_far_off_stays_a_table() {
    let markdown = Document::from_bytes(hostile::numbered_table(4))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(markdown.contains("| 1. | name 0 | 10 |"), "{markdown}");
    assert!(markdown.contains("| 4. | name 3 | 13 |"), "{markdown}");
}

#[test]
fn a_numbered_row_with_a_near_break_before_its_far_part_stays_a_table() {
    let markdown = Document::from_bytes(hostile::numbered_table_with_inner_gap(4))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(markdown.contains("| 1. | Alice | Kim | 10 |"), "{markdown}");
    assert!(markdown.contains("| 4. | Alice | Kim | 13 |"), "{markdown}");
}

#[test]
fn the_list_files_are_read_as_lists() {
    for (file, breaks) in [
        (hostile::long_list(30), 0),
        (hostile::long_numbered_list(30), 0),
        (hostile::long_lettered_list(30), 0),
        (hostile::deepening_list(30), 0),
        (hostile::sawtooth_list(30), 0),
        (hostile::vector_bullet_list(30), 0),
        (hostile::image_bullet_list(30), 0),
        (hostile::inline_image_bullet_list(30), 0),
        (hostile::marker_set_apart_list(30), 0),
        (hostile::far_marker_list(30), 0),
        (hostile::list_in_two_columns(30), 1),
    ] {
        let markdown = Document::from_bytes(file).unwrap().markdown(..).unwrap();
        let items = markdown
            .lines()
            .filter(|line| line.contains("item number"))
            .count();
        assert_eq!(items, 30, "{markdown}");
        assert_eq!(
            markdown
                .trim_start_matches("<!-- page 1 -->\n\n")
                .matches("\n\n")
                .count(),
            breaks,
            "{markdown}"
        );
    }
    let markdown = Document::from_bytes(hostile::sawtooth_list(30))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert!(
        markdown.lines().any(|line| line.starts_with("      - ")),
        "{markdown}"
    );
}

fn work_to_read_each_page_alone(pages: usize) -> u64 {
    let bytes = hostile::page_tree(pages, 8);
    work::measure(|| {
        let document = Document::from_bytes(bytes).unwrap();
        for index in 0..pages {
            document.markdown(index..=index).unwrap();
        }
    })
    .1
}

#[test]
fn reading_every_page_alone_costs_in_step_with_the_pages_and_not_their_square() {
    let small = work_to_read_each_page_alone(50);
    let large = work_to_read_each_page_alone(50 * GROWTH);
    assert!(
        large <= ALLOWED_GROWTH * small + SLACK,
        "{small} for 50 pages, then {large}"
    );
}

#[test]
fn a_page_read_after_the_first_costs_only_its_own_work() {
    let pages = 200;
    let document = Document::from_bytes(hostile::page_tree(pages, 8)).unwrap();
    let (_, first) = work::measure(|| document.markdown(0..=0).unwrap());
    let (_, second) = work::measure(|| document.markdown(1..=1).unwrap());
    assert!(
        second * (pages as u64 / 10) <= first,
        "{first} then {second}"
    );
}

#[test]
fn widgets_sharing_one_appearance_cost_in_step_with_their_number() {
    assert_scales("widgets", 500, hostile::widgets_sharing_appearance);
}

#[test]
fn a_widget_under_parents_costs_in_step_with_the_chain() {
    assert_scales("parents", 5_000, hostile::widget_nested_under_parents);
}

#[test]
fn widgets_sharing_a_fat_parent_cost_in_step_with_their_number() {
    assert_scales("fat parent", 400, |count| {
        hostile::widgets_under_parent(count, count)
    });
}

#[test]
fn ten_times_the_kids_of_one_parent_cost_the_same_per_widget() {
    let small = work_to_read(hostile::widgets_under_parent(200, 0));
    let large = work_to_read(hostile::widgets_under_parent(2_000, 0));
    assert!(
        large / 2_000 <= small / 200 + PER_WIDGET_SLACK,
        "{small} for 200, {large} for 2000"
    );
}

#[test]
fn many_tagged_tables_cost_in_step_with_their_number() {
    assert_scales("tagged tables", 300, hostile::many_tagged_tables);
}

#[test]
fn one_huge_tagged_row_over_many_tiny_rows_costs_in_step_with_its_cells() {
    assert_scales(
        "tagged grid",
        300,
        hostile::one_huge_row_over_many_tiny_ones,
    );
}

#[test]
fn tagged_cells_with_huge_spans_cost_in_step_with_their_number() {
    assert_scales("tagged spans", 300, hostile::huge_spans);
}

#[test]
fn many_words_in_a_type3_font_cost_in_step_with_their_number() {
    assert_scales("type3 words", 200, |words| {
        hostile::type3_words(words, "[0 0 0 0]")
    });
}

#[test]
fn an_endless_type3_procedure_costs_the_same_whatever_its_length() {
    let small = work_to_read(hostile::type3_damaged(10_000));
    let large = work_to_read(hostile::type3_damaged(10_000 * GROWTH));
    assert!(large <= small + SLACK, "{small} then {large}");
}

#[test]
fn many_glyphs_naming_one_huge_type3_procedure_cost_the_same_whatever_its_length() {
    let small = work_to_read(hostile::type3_shared_stream(1 << 16));
    let large = work_to_read(hostile::type3_shared_stream(1 << 24));
    assert!(large <= small + SLACK, "{small} then {large}");
}

#[test]
fn an_outline_of_many_items_on_one_page_costs_in_step_with_its_items() {
    assert_scales("outline items", 300, hostile::crowded_outline_pdf);
}

#[test]
fn many_outline_items_with_one_title_cost_in_step_with_their_number() {
    assert_scales(
        "outline items, one title",
        300,
        hostile::same_title_outline_pdf,
    );
}

#[test]
fn many_names_in_one_catalog_destination_dictionary_cost_in_step_with_their_number() {
    assert_scales("catalog dests", 300, hostile::catalog_dests_outline_pdf);
}

#[test]
fn many_string_destinations_in_a_wide_name_tree_cost_in_step_with_their_number() {
    assert_scales("name tree", 300, hostile::name_tree_outline_pdf);
}

#[test]
fn outline_items_make_headings_of_the_blocks_they_point_at() {
    let document = Document::from_bytes(hostile::crowded_outline_pdf(20)).unwrap();
    let text = document.markdown(..).unwrap();
    assert!(text.contains("# Heading 7\n"), "{text}");
}

const BROKEN_BYTES: usize = 1 << 16;

fn pages_sharing_a_broken_object(pages: usize) -> Vec<u8> {
    let image = 3 + 2 * pages;
    let kids: String = (0..pages)
        .map(|at| format!("{} 0 R ", 3 + 2 * at))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>").into_bytes(),
    ];
    for at in 0..pages {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents {} 0 R /Resources << /XObject << /Im0 {image} 0 R >> >> >>",
                4 + 2 * at
            )
            .into_bytes(),
        );
        objects.push(hostile::stream_object("", "q 300 0 0 300 0 0 cm /Im0 Do Q"));
    }
    let mut broken = b"<< /Type /XObject /Subtype /Image /Width 1000 /Height 1000 /Bad (".to_vec();
    broken.resize(broken.len() + BROKEN_BYTES, b'a');
    objects.push(broken);
    hostile::assemble(&objects)
}

#[test]
fn pages_that_share_an_object_that_fails_to_load_parse_it_once() {
    let small = work_to_read(pages_sharing_a_broken_object(8));
    let large = work_to_read(pages_sharing_a_broken_object(32));
    assert!(
        large <= ALLOWED_GROWTH * small + SLACK,
        "{small} then {large}"
    );
    assert!(large - small < BROKEN_BYTES as u64, "{small} then {large}");
}

#[test]
fn images_in_the_slits_between_held_boxes_cost_in_step_with_their_number() {
    let work_for = |count: usize| {
        let (held, images) = slit_boxes(count);
        let (blocked, counted) = work::measure(|| crate::layout::overlap::blocked(&held, &images));
        assert!(blocked.iter().all(|&hit| !hit));
        counted
    };
    let (small, large) = (work_for(2_000), work_for(2_000 * GROWTH));
    assert!(
        large <= ALLOWED_GROWTH * small + SLACK,
        "slits: {small} at 2000, then {large} at {}",
        2_000 * GROWTH
    );
}

fn slit_boxes(count: usize) -> (Vec<crate::layout::Rect>, Vec<crate::layout::Rect>) {
    let at = |index: usize, from: f64, to: f64| crate::layout::Rect {
        x0: index as f64 + from,
        y0: 0.0,
        x1: index as f64 + to,
        y1: 1_000.0,
    };
    let held = (0..count).map(|index| at(index, 0.0, 0.5)).collect();
    let images = (0..count)
        .map(|index| crate::layout::Rect {
            y0: 100.0,
            y1: 200.0,
            ..at(index, 0.6, 0.8)
        })
        .collect();
    (held, images)
}

#[test]
fn a_paragraph_that_runs_through_many_pages_with_notes_costs_in_step_with_the_pages() {
    assert_scales("carried pages", 40, hostile::carried_pages);
    let length = |pages: usize| {
        Document::from_bytes(hostile::carried_pages(pages))
            .unwrap()
            .markdown(..)
            .unwrap()
            .len()
    };
    assert!(length(160) <= ALLOWED_GROWTH as usize * length(40));
}

#[test]
fn a_paragraph_that_runs_through_many_pages_comes_out_whole() {
    let markdown = Document::from_bytes(hostile::carried_pages(6))
        .unwrap()
        .markdown(..)
        .unwrap();
    let paragraphs = markdown
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with("<!--") && !line.starts_with("[^"))
        .count();
    assert_eq!(paragraphs, 1, "{markdown}");
    assert!(
        markdown.contains(
            "[^1]: Note on page 0.\n\n<!-- page 2 -->\n\n[^2]: Note on page 1.\n\n<!-- page 3 -->\n"
        ),
        "{markdown}"
    );
    assert!(markdown.ends_with("[^6]: Note on page 5.\n"), "{markdown}");
}

#[test]
fn a_list_item_that_runs_through_many_pages_costs_in_step_with_the_pages() {
    assert_scales("carried item pages", 40, hostile::carried_items);
}

#[test]
fn a_list_item_that_runs_through_many_pages_comes_out_whole() {
    let markdown = Document::from_bytes(hostile::carried_items(6))
        .unwrap()
        .markdown(..)
        .unwrap();
    let items = markdown
        .lines()
        .filter(|line| line.starts_with("1. "))
        .count();
    assert_eq!(items, 1, "{markdown}");
    assert!(!markdown.contains("\n2. "), "{markdown}");
}

#[test]
fn a_table_that_runs_through_many_pages_costs_in_step_with_the_pages() {
    assert_scales("table pages", 40, hostile::table_pages);
}

#[test]
fn a_table_that_runs_through_many_pages_comes_out_as_one_table() {
    let markdown = Document::from_bytes(hostile::table_pages(6))
        .unwrap()
        .markdown(..)
        .unwrap();
    assert_eq!(
        markdown
            .lines()
            .filter(|line| line.starts_with("| ---"))
            .count(),
        1,
        "{markdown}"
    );
    assert_eq!(
        markdown.matches("| Store | City | Revenue |").count(),
        1,
        "{markdown}"
    );
    assert!(markdown.ends_with("| Store 179 | City 179 | 279 |\n\n<!-- page 2 -->\n\n<!-- page 3 -->\n\n<!-- page 4 -->\n\n<!-- page 5 -->\n\n<!-- page 6 -->\n"), "{markdown}");
}
