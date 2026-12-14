use super::*;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;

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

fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn dict(entries: &[(&str, Object)]) -> Object {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), value.clone());
    }
    Object::Dictionary(dict)
}

fn page_ref(number: u32) -> ObjRef {
    ObjRef {
        number,
        generation: 0,
    }
}

fn reference(number: u32) -> Object {
    Object::Reference(page_ref(number))
}

fn element(kind: &str, kids: Object, page: Option<u32>) -> Object {
    let mut entries = vec![("S", name(kind)), ("K", kids)];
    if let Some(page) = page {
        entries.push(("Pg", reference(page)));
    }
    dict(&entries)
}

fn marked(mcid: i64, page: Option<u32>) -> Object {
    let mut entries = vec![("Type", name("MCR")), ("MCID", Object::Integer(mcid))];
    if let Some(page) = page {
        entries.push(("Pg", reference(page)));
    }
    dict(&entries)
}

fn read(root: &[(&str, Object)], objects: Vec<(u32, Object)>) -> Structure {
    let mut all: HashMap<u32, Object> = objects.into_iter().collect();
    all.insert(1, dict(root));
    Structure::read(&Objects(all), &reference(1))
}

fn tags_of(structure: &Structure, page: u32) -> Vec<(u32, Tag)> {
    let mut tags: Vec<(u32, Tag)> = structure
        .page(page_ref(page))
        .map(|tags| tags.iter().map(|(mcid, tag)| (*mcid, *tag)).collect())
        .unwrap_or_default();
    tags.sort_by_key(|(mcid, _)| *mcid);
    tags
}

#[test]
fn an_integer_kid_takes_the_page_of_its_element() {
    let tree = element("H1", Object::Integer(3), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(tags_of(&structure, 10), [(3, Tag::Heading(1))]);
}

#[test]
fn a_marked_content_reference_names_its_own_page() {
    let tree = element("P", marked(4, Some(11)), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(tags_of(&structure, 11), [(4, Tag::Paragraph)]);
    assert!(tags_of(&structure, 10).is_empty());
}

#[test]
fn an_array_of_kids_mixes_integers_references_and_child_elements() {
    let kids = Object::Array(vec![
        Object::Integer(0),
        marked(1, None),
        reference(20),
        element("H", Object::Integer(3), None),
    ]);
    let tree = element("H2", kids, Some(10));
    let structure = read(
        &[("K", tree)],
        vec![(20, element("P", Object::Integer(2), None))],
    );
    assert_eq!(
        tags_of(&structure, 10),
        [
            (0, Tag::Heading(2)),
            (1, Tag::Heading(2)),
            (2, Tag::Paragraph),
            (3, Tag::Heading(0)),
        ]
    );
}

#[test]
fn the_page_comes_down_from_the_nearest_ancestor_that_names_one() {
    let inner = element("P", Object::Integer(5), None);
    let outer = element("Sect", Object::Array(vec![inner]), Some(10));
    let structure = read(&[("K", outer)], Vec::new());
    assert_eq!(tags_of(&structure, 10), [(5, Tag::Paragraph)]);
}

#[test]
fn a_kid_with_no_page_anywhere_is_dropped() {
    let tree = element(
        "H1",
        Object::Array(vec![Object::Integer(1), marked(2, None)]),
        None,
    );
    let structure = read(&[("K", tree)], Vec::new());
    assert!(structure.pages.is_empty());
}

#[test]
fn the_role_map_turns_a_custom_type_into_a_standard_one() {
    let roles = dict(&[
        ("Headline", name("Banner")),
        ("Banner", name("H1")),
        ("Body Text", name("P")),
    ]);
    let kids = Object::Array(vec![
        element("Headline", Object::Integer(0), Some(10)),
        element("Body Text", Object::Integer(1), Some(10)),
        element("Unmapped", Object::Integer(2), Some(10)),
    ]);
    let structure = read(&[("K", kids), ("RoleMap", roles)], Vec::new());
    assert_eq!(
        tags_of(&structure, 10),
        [(0, Tag::Heading(1)), (1, Tag::Paragraph)]
    );
}

#[test]
fn a_role_map_that_loops_leaves_the_type_unknown() {
    let roles = dict(&[("A", name("B")), ("B", name("A"))]);
    let tree = element("A", Object::Integer(0), Some(10));
    let structure = read(&[("K", tree), ("RoleMap", roles)], Vec::new());
    assert!(structure.pages.is_empty());
}

#[test]
fn an_inline_type_takes_the_tag_of_the_element_around_it() {
    let span = element("Span", Object::Integer(0), None);
    let link = element("Link", Object::Integer(1), None);
    let tree = element("H3", Object::Array(vec![span, link]), Some(10));
    let in_paragraph = element("Span", Object::Integer(2), Some(10));
    let structure = read(
        &[(
            "K",
            Object::Array(vec![tree, element("P", in_paragraph, None)]),
        )],
        Vec::new(),
    );
    assert_eq!(
        tags_of(&structure, 10),
        [
            (0, Tag::Heading(3)),
            (1, Tag::Heading(3)),
            (2, Tag::Paragraph)
        ]
    );
}

#[test]
fn a_paragraph_inside_a_heading_is_a_paragraph() {
    let tree = element(
        "H1",
        Object::Array(vec![
            Object::Integer(0),
            element("P", Object::Integer(1), None),
        ]),
        Some(10),
    );
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        tags_of(&structure, 10),
        [(0, Tag::Heading(1)), (1, Tag::Paragraph)]
    );
}

#[test]
fn other_standard_types_carry_no_tag() {
    let cell = element("TD", Object::Integer(0), Some(10));
    let figure = element("Figure", Object::Integer(1), Some(10));
    let structure = read(&[("K", Object::Array(vec![cell, figure]))], Vec::new());
    assert!(structure.pages.is_empty());
}

#[test]
fn an_element_that_contains_itself_is_read_once() {
    let looping = element(
        "H1",
        Object::Array(vec![Object::Integer(0), reference(20), reference(21)]),
        Some(10),
    );
    let sibling = element(
        "P",
        Object::Array(vec![Object::Integer(1), reference(20)]),
        Some(10),
    );
    let structure = read(&[("K", reference(20))], vec![(20, looping), (21, sibling)]);
    assert_eq!(
        tags_of(&structure, 10),
        [(0, Tag::Heading(1)), (1, Tag::Paragraph)]
    );
}

#[test]
fn a_marked_content_reference_into_a_stream_and_an_object_reference_are_left_out() {
    let stream = dict(&[
        ("Type", name("MCR")),
        ("MCID", Object::Integer(0)),
        ("Stm", reference(30)),
        ("Pg", reference(10)),
    ]);
    let object = dict(&[
        ("Type", name("OBJR")),
        ("Obj", reference(31)),
        ("Pg", reference(10)),
    ]);
    let tree = element("H1", Object::Array(vec![stream, object]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert!(structure.pages.is_empty());
}

#[test]
fn a_number_that_is_no_marked_content_id_is_dropped() {
    let tree = element(
        "H1",
        Object::Array(vec![Object::Integer(-1), Object::Integer(1 << 40)]),
        Some(10),
    );
    let structure = read(&[("K", tree)], Vec::new());
    assert!(structure.pages.is_empty());
}

#[test]
fn elements_nested_past_the_depth_limit_are_not_read() {
    let mut objects = Vec::new();
    let depth = MAX_TREE_DEPTH + 10;
    for level in 0..depth {
        let number = 100 + level as u32;
        let kids = match level + 1 == depth {
            true => Object::Integer(7),
            false => reference(number + 1),
        };
        objects.push((number, element("Div", kids, Some(10))));
    }
    let structure = read(&[("K", reference(100))], objects);
    assert!(structure.pages.is_empty());
}

#[test]
fn a_root_with_nothing_readable_has_no_tags() {
    let structure = read(&[], Vec::new());
    assert!(structure.pages.is_empty());
    let structure = Structure::read(&Objects(HashMap::new()), &Object::Integer(4));
    assert!(structure.pages.is_empty());
}

fn text(bytes: &[u8]) -> Object {
    Object::String(bytes.to_vec())
}

fn figure_with(entries: Vec<(&str, Object)>, kids: Object, page: Option<u32>) -> Object {
    let mut all = vec![("S", name("Figure")), ("K", kids)];
    if let Some(page) = page {
        all.push(("Pg", reference(page)));
    }
    all.extend(entries);
    dict(&all)
}

type Seen = (String, Option<[f64; 4]>, Vec<(u32, usize)>);

fn alts_of(structure: &Structure, page: u32) -> Vec<Seen> {
    let Some(figures) = structure.figures(page_ref(page)) else {
        return Vec::new();
    };
    let mut marks: Vec<(u32, usize)> = figures.marks.iter().map(|(m, f)| (*m, *f)).collect();
    marks.sort();
    figures
        .list
        .iter()
        .map(|figure| (figure.alt.clone(), figure.bbox, marks.clone()))
        .collect()
}

#[test]
fn a_figure_with_alt_holds_its_text_and_its_marked_content_ids() {
    let kids = Object::Array(vec![Object::Integer(2), marked(5, None)]);
    let tree = figure_with(vec![("Alt", text(b"A  chart\n"))], kids, Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        alts_of(&structure, 10),
        [("A chart".to_string(), None, vec![(2, 0), (5, 0)])]
    );
}

#[test]
fn a_figure_without_usable_text_is_not_kept() {
    for entries in [
        vec![],
        vec![("Alt", text(b" \n "))],
        vec![("Alt", Object::Integer(3))],
    ] {
        let tree = figure_with(entries, Object::Integer(1), Some(10));
        assert!(alts_of(&read(&[("K", tree)], Vec::new()), 10).is_empty());
    }
}

#[test]
fn a_role_mapped_to_figure_is_a_figure() {
    let tree = element("Picture", Object::Integer(1), Some(10));
    let Object::Dictionary(mut held) = tree else {
        unreachable!()
    };
    held.insert(Name(b"Alt".to_vec()), text(b"Mapped"));
    let roles = dict(&[("Picture", name("Figure"))]);
    let structure = read(
        &[("K", Object::Dictionary(held)), ("RoleMap", roles)],
        Vec::new(),
    );
    assert_eq!(alts_of(&structure, 10).len(), 1);
}

#[test]
fn a_figure_is_shown_on_the_page_of_the_first_reference_that_reaches_it() {
    let kids = Object::Array(vec![marked(1, Some(11)), marked(2, Some(12))]);
    let tree = figure_with(vec![("Alt", text(b"Split"))], kids, Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        alts_of(&structure, 11),
        [("Split".to_string(), None, vec![(1, 0)])]
    );
    assert!(alts_of(&structure, 12).is_empty());
    assert!(alts_of(&structure, 10).is_empty());
}

#[test]
fn a_figure_with_no_marked_content_is_shown_on_the_page_of_its_element() {
    let attribute = dict(&[(
        "BBox",
        Object::Array(vec![
            Object::Integer(50),
            Object::Integer(90),
            Object::Integer(10),
            Object::Integer(20),
        ]),
    )]);
    let tree = figure_with(
        vec![("Alt", text(b"Boxed")), ("A", attribute)],
        Object::Array(Vec::new()),
        Some(10),
    );
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        alts_of(&structure, 10),
        [("Boxed".to_string(), Some([10.0, 20.0, 50.0, 90.0]), vec![])]
    );
}

#[test]
fn an_empty_or_unfinished_box_is_no_box() {
    for numbers in [vec![1, 2, 1, 9], vec![1, 2, 5], vec![1, 2, 5, 9, 4]] {
        let attribute = dict(&[(
            "BBox",
            Object::Array(numbers.into_iter().map(Object::Integer).collect()),
        )]);
        let tree = figure_with(
            vec![("Alt", text(b"Boxed")), ("A", attribute)],
            Object::Integer(0),
            Some(10),
        );
        let structure = read(&[("K", tree)], Vec::new());
        assert_eq!(alts_of(&structure, 10)[0].1, None);
    }
}

#[test]
fn a_figure_inside_a_heading_or_a_table_is_left_out() {
    let figure = || figure_with(vec![("Alt", text(b"Held"))], Object::Integer(1), None);
    let heading = element("H1", Object::Array(vec![figure()]), Some(10));
    assert!(alts_of(&read(&[("K", heading)], Vec::new()), 10).is_empty());
    let cell = element("TD", Object::Array(vec![figure()]), None);
    let table = element("Table", Object::Array(vec![cell]), Some(10));
    assert!(alts_of(&read(&[("K", table)], Vec::new()), 10).is_empty());
    let paragraph = element("P", Object::Array(vec![figure()]), Some(10));
    assert_eq!(alts_of(&read(&[("K", paragraph)], Vec::new()), 10).len(), 1);
}

#[test]
fn one_alt_object_shared_by_many_figures_is_read_for_the_first_only() {
    let figures: Vec<Object> = (0..3)
        .map(|index| {
            figure_with(
                vec![("Alt", reference(30))],
                Object::Integer(index),
                Some(10),
            )
        })
        .collect();
    let structure = read(
        &[("K", Object::Array(figures))],
        vec![(30, text(b"Shared"))],
    );
    assert_eq!(alts_of(&structure, 10).len(), 1);
}

#[test]
fn an_inner_figure_keeps_its_own_marked_content() {
    let inner = figure_with(vec![("Alt", text(b"Inner"))], Object::Integer(2), None);
    let outer = figure_with(
        vec![("Alt", text(b"Outer"))],
        Object::Array(vec![Object::Integer(1), inner]),
        Some(10),
    );
    let structure = read(&[("K", outer)], Vec::new());
    let figures = structure.figures(page_ref(10)).unwrap();
    assert_eq!(figures.marks.get(&1), Some(&0));
    assert_eq!(figures.marks.get(&2), Some(&1));
}

fn cells_at(structure: &Structure, page: u32) -> Vec<(u32, TableCell)> {
    tags_of(structure, page)
        .into_iter()
        .filter_map(|(mcid, tag)| match tag {
            Tag::Cell(id) => Some((mcid, structure.cells()[id.0 as usize])),
            _ => None,
        })
        .collect()
}

fn cell_of(table: u32, row: u32, col: u32) -> TableCell {
    TableCell {
        table,
        row,
        col,
        row_span: 1,
        col_span: 1,
    }
}

fn row_of(cells: &[(&str, i64)]) -> Object {
    let cells = cells
        .iter()
        .map(|(kind, mcid)| element(kind, Object::Integer(*mcid), None))
        .collect();
    element("TR", Object::Array(cells), None)
}

#[test]
fn the_cells_of_a_table_are_numbered_by_row_and_by_place_in_the_row() {
    let rows = Object::Array(vec![
        row_of(&[("TH", 0), ("TH", 1)]),
        row_of(&[("TD", 2), ("TD", 3)]),
    ]);
    let tree = element("Table", rows, Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        cells_at(&structure, 10),
        [
            (0, cell_of(0, 0, 0)),
            (1, cell_of(0, 0, 1)),
            (2, cell_of(0, 1, 0)),
            (3, cell_of(0, 1, 1)),
        ]
    );
}

#[test]
fn rows_under_a_head_and_a_body_follow_one_another_across_both() {
    let head = element("THead", Object::Array(vec![row_of(&[("TH", 0)])]), None);
    let body = element("TBody", Object::Array(vec![row_of(&[("TD", 1)])]), None);
    let tree = element("Table", Object::Array(vec![head, body]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        cells_at(&structure, 10),
        [(0, cell_of(0, 0, 0)), (1, cell_of(0, 1, 0))]
    );
}

#[test]
fn two_tables_are_told_apart_and_rows_reached_by_reference_keep_their_order() {
    let first = element(
        "Table",
        Object::Array(vec![reference(20), reference(21)]),
        Some(10),
    );
    let second = element("Table", Object::Array(vec![row_of(&[("TD", 4)])]), Some(10));
    let structure = read(
        &[("K", Object::Array(vec![first, second]))],
        vec![(20, row_of(&[("TD", 0)])), (21, row_of(&[("TD", 1)]))],
    );
    assert_eq!(
        cells_at(&structure, 10),
        [
            (0, cell_of(0, 0, 0)),
            (1, cell_of(0, 1, 0)),
            (4, cell_of(1, 0, 0)),
        ]
    );
}

#[test]
fn a_span_in_the_attributes_moves_the_cells_after_it_and_is_kept() {
    let attributes = dict(&[
        ("O", name("Table")),
        ("ColSpan", Object::Integer(2)),
        ("RowSpan", Object::Integer(3)),
    ]);
    let wide = dict(&[
        ("S", name("TD")),
        ("K", Object::Integer(0)),
        ("A", Object::Array(vec![attributes])),
    ]);
    let row = element(
        "TR",
        Object::Array(vec![wide, element("TD", Object::Integer(1), None)]),
        None,
    );
    let tree = element("Table", Object::Array(vec![row]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        cells_at(&structure, 10),
        [
            (
                0,
                TableCell {
                    table: 0,
                    row: 0,
                    col: 0,
                    row_span: 3,
                    col_span: 2,
                }
            ),
            (1, cell_of(0, 0, 2)),
        ]
    );
}

#[test]
fn a_span_that_is_not_a_positive_integer_counts_as_one() {
    let attributes = dict(&[("ColSpan", Object::Integer(-4)), ("RowSpan", name("Two"))]);
    let odd = dict(&[
        ("S", name("TD")),
        ("K", Object::Integer(0)),
        ("A", attributes),
    ]);
    let row = element("TR", Object::Array(vec![odd]), None);
    let tree = element("Table", Object::Array(vec![row]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(cells_at(&structure, 10), [(0, cell_of(0, 0, 0))]);
}

#[test]
fn a_paragraph_and_a_table_inside_a_cell_belong_to_the_cell() {
    let inner = element("Table", Object::Array(vec![row_of(&[("TD", 1)])]), None);
    let kids = Object::Array(vec![element("P", Object::Integer(0), None), inner]);
    let row = element("TR", Object::Array(vec![element("TD", kids, None)]), None);
    let tree = element("Table", Object::Array(vec![row]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        cells_at(&structure, 10),
        [(0, cell_of(0, 0, 0)), (1, cell_of(0, 0, 0))]
    );
}

#[test]
fn a_table_with_a_heading_in_a_cell_is_a_layout_and_keeps_its_own_tags() {
    let held = element("TD", element("H2", Object::Integer(0), None), None);
    let plain = element("TD", element("P", Object::Integer(1), None), None);
    let row = element("TR", Object::Array(vec![held, plain]), None);
    let tree = element("Table", Object::Array(vec![row]), Some(10));
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        tags_of(&structure, 10),
        [(0, Tag::Heading(2)), (1, Tag::Paragraph)]
    );
}

#[test]
fn a_cell_outside_a_row_and_a_row_outside_a_table_are_no_cells() {
    let stray = element("TD", Object::Integer(0), Some(10));
    let row = element(
        "TR",
        Object::Array(vec![element("TD", Object::Integer(1), None)]),
        Some(10),
    );
    let structure = read(&[("K", Object::Array(vec![stray, row]))], Vec::new());
    assert!(tags_of(&structure, 10).is_empty());
}

fn grid_of(rows: Vec<Object>, objects: Vec<(u32, Object)>) -> Vec<(u32, TableCell)> {
    let tree = element("Table", Object::Array(rows), Some(10));
    cells_at(&read(&[("K", tree)], objects), 10)
}

fn td(mcid: i64) -> Object {
    element("TD", Object::Integer(mcid), None)
}

fn grid_of_two_by_two() -> Vec<(u32, TableCell)> {
    vec![
        (0, cell_of(0, 0, 0)),
        (1, cell_of(0, 0, 1)),
        (2, cell_of(0, 1, 0)),
        (3, cell_of(0, 1, 1)),
    ]
}

#[test]
fn direct_rows_with_cells_reached_by_reference_are_numbered_like_direct_cells() {
    let row = |a: u32, b: u32| element("TR", Object::Array(vec![reference(a), reference(b)]), None);
    let cells = grid_of(
        vec![row(30, 31), row(32, 33)],
        vec![(30, td(0)), (31, td(1)), (32, td(2)), (33, td(3))],
    );
    assert_eq!(cells, grid_of_two_by_two());
}

#[test]
fn a_row_mixing_direct_and_referenced_cells_keeps_the_order_of_its_kids() {
    let first = element("TR", Object::Array(vec![reference(30), td(1)]), None);
    let second = element("TR", Object::Array(vec![td(2), reference(33)]), None);
    let cells = grid_of(vec![first, second], vec![(30, td(0)), (33, td(3))]);
    assert_eq!(cells, grid_of_two_by_two());
}

#[test]
fn a_table_mixing_direct_and_referenced_rows_keeps_the_order_of_its_kids() {
    let cell_row = |a: i64, b: i64| element("TR", Object::Array(vec![td(a), td(b)]), None);
    let head = element("THead", Object::Array(vec![reference(20)]), None);
    let cells = grid_of(
        vec![reference(21), head, cell_row(2, 3)],
        vec![(20, cell_row(0, 1)), (21, cell_row(4, 5))],
    );
    assert_eq!(
        cells,
        [
            (0, cell_of(0, 1, 0)),
            (1, cell_of(0, 1, 1)),
            (2, cell_of(0, 2, 0)),
            (3, cell_of(0, 2, 1)),
            (4, cell_of(0, 0, 0)),
            (5, cell_of(0, 0, 1)),
        ]
    );
}

#[test]
fn a_figure_beside_and_inside_a_table_leaves_the_numbering_of_its_cells_alone() {
    let figure = |mcid: i64| {
        figure_with(
            vec![("Alt", text(b"Chart"))],
            Object::Integer(mcid),
            Some(10),
        )
    };
    let rows = Object::Array(vec![
        element(
            "TR",
            Object::Array(vec![
                element("TD", Object::Integer(0), None),
                element("TD", Object::Array(vec![figure(1)]), None),
            ]),
            None,
        ),
        row_of(&[("TD", 2), ("TD", 3)]),
    ]);
    let table = element("Table", rows, Some(10));
    let beside = figure(4);
    let tree = Object::Array(vec![beside.clone(), table.clone(), beside]);
    let structure = read(&[("K", tree)], Vec::new());
    assert_eq!(
        cells_at(&structure, 10),
        [
            (0, cell_of(0, 0, 0)),
            (1, cell_of(0, 0, 1)),
            (2, cell_of(0, 1, 0)),
            (3, cell_of(0, 1, 1)),
        ]
    );
    let figures = structure.figures(page_ref(10)).unwrap();
    assert_eq!(figures.list.len(), 2);
    assert_eq!(figures.marks.get(&4), Some(&0));
    assert_eq!(figures.marks.get(&1), None);
}
