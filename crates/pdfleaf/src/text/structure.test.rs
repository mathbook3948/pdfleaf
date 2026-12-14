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
