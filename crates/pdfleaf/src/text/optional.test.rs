use super::*;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;
use std::collections::HashMap;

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

fn reference(number: u32) -> Object {
    Object::Reference(ObjRef {
        number,
        generation: 0,
    })
}

fn array(items: Vec<Object>) -> Object {
    Object::Array(items)
}

fn group() -> Object {
    dict(&[("Type", name("OCG"))])
}

fn catalog(base: Option<&str>, on: &[u32], off: &[u32]) -> Dictionary {
    let refs = |numbers: &[u32]| array(numbers.iter().map(|n| reference(*n)).collect());
    let mut entries = vec![("ON", refs(on)), ("OFF", refs(off))];
    if let Some(base) = base {
        entries.push(("BaseState", name(base)));
    }
    let properties = dict(&[("D", dict(&entries))]);
    let Object::Dictionary(catalog) = dict(&[("OCProperties", properties)]) else {
        unreachable!()
    };
    catalog
}

fn hidden(optional: &OptionalContent, objects: Vec<(u32, Object)>, entry: Object) -> bool {
    optional.is_hidden(&Objects(objects.into_iter().collect()), &entry)
}

fn groups(count: u32) -> Vec<(u32, Object)> {
    (1..=count).map(|number| (number, group())).collect()
}

fn setup(base: Option<&str>, on: &[u32], off: &[u32]) -> OptionalContent {
    OptionalContent::read(&Objects(HashMap::new()), &catalog(base, on, off))
}

#[test]
fn a_document_without_properties_hides_nothing() {
    let optional = OptionalContent::read(&Objects(HashMap::new()), &Dictionary::new());
    assert!(!hidden(&optional, groups(1), reference(1)));
}

#[test]
fn a_group_in_the_off_array_is_hidden_and_others_are_shown() {
    let optional = setup(None, &[], &[1]);
    assert!(hidden(&optional, groups(2), reference(1)));
    assert!(!hidden(&optional, groups(2), reference(2)));
}

#[test]
fn unchanged_counts_as_on() {
    let optional = setup(Some("Unchanged"), &[], &[1]);
    assert!(hidden(&optional, groups(2), reference(1)));
    assert!(!hidden(&optional, groups(2), reference(2)));
}

#[test]
fn base_state_off_hides_every_group_but_the_on_list() {
    let optional = setup(Some("OFF"), &[2], &[]);
    assert!(hidden(&optional, groups(2), reference(1)));
    assert!(!hidden(&optional, groups(2), reference(2)));
}

#[test]
fn a_group_in_both_lists_is_shown() {
    let optional = setup(Some("OFF"), &[1], &[1]);
    assert!(!hidden(&optional, groups(1), reference(1)));
}

#[test]
fn a_direct_or_foreign_entry_is_shown() {
    let optional = setup(Some("OFF"), &[], &[]);
    assert!(!hidden(&optional, vec![], group()));
    assert!(!hidden(&optional, vec![], Object::Null));
    assert!(!hidden(
        &optional,
        vec![(1, dict(&[("Type", name("Font"))]))],
        reference(1)
    ));
}

fn membership(policy: Option<&str>, members: &[u32]) -> Object {
    let mut entries = vec![
        ("Type", name("OCMD")),
        (
            "OCGs",
            array(members.iter().map(|n| reference(*n)).collect()),
        ),
    ];
    if let Some(policy) = policy {
        entries.push(("P", name(policy)));
    }
    dict(&entries)
}

#[test]
fn membership_policies_combine_group_states() {
    let one_off = setup(None, &[], &[2]);
    let both_off = setup(None, &[], &[1, 2]);
    let both_on = setup(None, &[], &[]);
    let cases = [
        (None, [true, false, true]),
        (Some("AnyOn"), [true, false, true]),
        (Some("AllOn"), [false, false, true]),
        (Some("AnyOff"), [true, true, false]),
        (Some("AllOff"), [false, true, false]),
    ];
    for (policy, [with_one_off, with_both_off, with_both_on]) in cases {
        for (optional, shown) in [
            (&one_off, with_one_off),
            (&both_off, with_both_off),
            (&both_on, with_both_on),
        ] {
            let entry = membership(policy, &[1, 2]);
            assert_eq!(!hidden(optional, groups(2), entry), shown, "{policy:?}");
        }
    }
}

#[test]
fn a_membership_with_one_group_given_directly_follows_it() {
    let optional = setup(None, &[], &[1]);
    let entry = dict(&[("Type", name("OCMD")), ("OCGs", reference(1))]);
    assert!(hidden(&optional, groups(1), entry));
}

#[test]
fn a_membership_that_is_empty_or_malformed_is_shown() {
    let optional = setup(None, &[], &[1]);
    let empty = dict(&[("Type", name("OCMD")), ("OCGs", array(vec![]))]);
    let none = dict(&[("Type", name("OCMD"))]);
    let odd_policy = membership(Some("Sometimes"), &[1]);
    let missing_member = membership(None, &[1, 9]);
    for entry in [empty, none, odd_policy, missing_member] {
        assert!(!hidden(&optional, groups(1), entry));
    }
}

fn expression(items: Vec<Object>) -> Object {
    dict(&[("Type", name("OCMD")), ("VE", array(items))])
}

#[test]
fn visibility_expressions_combine_with_and_or_not() {
    let optional = setup(None, &[], &[2]);
    let and = expression(vec![name("And"), reference(1), reference(2)]);
    let or = expression(vec![name("Or"), reference(1), reference(2)]);
    let not = expression(vec![name("Not"), reference(2)]);
    let nested = expression(vec![
        name("And"),
        reference(1),
        array(vec![
            name("Not"),
            array(vec![name("Or"), reference(2), reference(2)]),
        ]),
    ]);
    assert!(hidden(&optional, groups(2), and));
    assert!(!hidden(&optional, groups(2), or));
    assert!(!hidden(&optional, groups(2), not));
    assert!(!hidden(&optional, groups(2), nested));
}

#[test]
fn an_expression_overrides_the_groups_and_policy() {
    let optional = setup(None, &[], &[1]);
    let entry = dict(&[
        ("Type", name("OCMD")),
        ("OCGs", array(vec![reference(1)])),
        ("P", name("AllOn")),
        ("VE", array(vec![name("Not"), reference(1)])),
    ]);
    assert!(!hidden(&optional, groups(1), entry));
}

#[test]
fn a_malformed_expression_is_shown() {
    let optional = setup(None, &[], &[1]);
    let bad = [
        expression(vec![]),
        expression(vec![name("And")]),
        expression(vec![name("Xor"), reference(1)]),
        expression(vec![name("Not"), reference(1), reference(1)]),
        expression(vec![name("Or"), Object::Integer(3)]),
        expression(vec![name("Or"), reference(1), Object::Null]),
    ];
    for entry in bad {
        assert!(!hidden(&optional, groups(1), entry));
    }
}

#[test]
fn a_cycle_or_a_deep_expression_is_shown() {
    let optional = setup(None, &[], &[1]);
    let mut objects = groups(1);
    objects.push((5, array(vec![name("And"), reference(1), reference(5)])));
    let looped = expression(vec![name("And"), reference(1), reference(5)]);
    assert!(!hidden(&optional, objects, looped));

    let mut deep = reference(1);
    for _ in 0..40 {
        deep = array(vec![name("Not"), deep]);
    }
    let Object::Array(items) = deep else {
        unreachable!()
    };
    assert!(!hidden(&optional, groups(1), expression(items)));
}

#[test]
fn an_expression_larger_than_the_bound_is_shown() {
    let optional = setup(None, &[], &[1]);
    let mut items = vec![name("Or")];
    items.extend((0..1000).map(|_| reference(1)));
    assert!(!hidden(&optional, groups(1), expression(items)));
    let many: Vec<u32> = vec![1; 1000];
    assert!(!hidden(&optional, groups(1), membership(None, &many)));
}

#[test]
fn a_membership_listing_a_membership_is_shown() {
    let optional = setup(None, &[], &[1]);
    let mut objects = groups(1);
    objects.push((3, membership(None, &[1])));
    assert!(!hidden(&optional, objects, membership(None, &[3])));
}

fn intent_group(intent: Object) -> Object {
    dict(&[("Type", name("OCG")), ("Intent", intent)])
}

fn setup_intent(intent: Option<Object>, off: &[u32]) -> OptionalContent {
    let Object::Dictionary(mut catalog) = dict(&[]) else {
        unreachable!()
    };
    let mut entries = vec![("OFF", array(off.iter().map(|n| reference(*n)).collect()))];
    if let Some(intent) = intent {
        entries.push(("Intent", intent));
    }
    let properties = dict(&[("D", dict(&entries))]);
    catalog.insert(Name(b"OCProperties".to_vec()), properties);
    OptionalContent::read(&Objects(HashMap::new()), &catalog)
}

#[test]
fn a_design_only_group_is_shown_while_a_view_group_is_hidden() {
    let optional = setup_intent(None, &[1, 2, 3]);
    let objects = vec![
        (1, intent_group(name("Design"))),
        (2, intent_group(name("View"))),
        (3, group()),
    ];
    assert!(!hidden(&optional, objects.clone(), reference(1)));
    assert!(hidden(&optional, objects.clone(), reference(2)));
    assert!(hidden(&optional, objects, reference(3)));
}

#[test]
fn array_intents_match_when_they_share_a_name() {
    let optional = setup_intent(None, &[1, 2, 3]);
    let objects = vec![
        (1, intent_group(array(vec![name("Design"), name("View")]))),
        (2, intent_group(array(vec![name("Design")]))),
        (3, intent_group(array(vec![]))),
    ];
    assert!(hidden(&optional, objects.clone(), reference(1)));
    assert!(!hidden(&optional, objects.clone(), reference(2)));
    assert!(hidden(&optional, objects, reference(3)));
}

#[test]
fn a_malformed_group_intent_falls_back_to_view() {
    let optional = setup_intent(None, &[1]);
    let objects = vec![(1, intent_group(Object::Null))];
    assert!(hidden(&optional, objects, reference(1)));
}

#[test]
fn a_configuration_intent_all_counts_every_group() {
    let optional = setup_intent(Some(name("All")), &[1]);
    assert!(hidden(
        &optional,
        vec![(1, intent_group(name("Design")))],
        reference(1)
    ));
    let optional = setup_intent(Some(array(vec![name("Design"), name("All")])), &[1]);
    assert!(hidden(
        &optional,
        vec![(1, intent_group(name("Other")))],
        reference(1)
    ));
}

#[test]
fn a_group_intent_all_counts_under_any_configuration() {
    let optional = setup_intent(Some(name("Design")), &[1]);
    assert!(hidden(
        &optional,
        vec![(1, intent_group(name("All")))],
        reference(1)
    ));
}

#[test]
fn a_design_configuration_ignores_view_groups() {
    let optional = setup_intent(Some(name("Design")), &[1, 2]);
    let objects = vec![(1, group()), (2, intent_group(name("Design")))];
    assert!(!hidden(&optional, objects.clone(), reference(1)));
    assert!(hidden(&optional, objects, reference(2)));
}

#[test]
fn a_malformed_configuration_intent_falls_back_to_view() {
    let optional = setup_intent(Some(Object::Integer(3)), &[1, 2]);
    let objects = vec![(1, group()), (2, intent_group(name("Design")))];
    assert!(hidden(&optional, objects.clone(), reference(1)));
    assert!(!hidden(&optional, objects, reference(2)));
}

#[test]
fn groups_with_other_intents_are_shown_in_memberships_and_expressions() {
    let optional = setup_intent(None, &[1, 2]);
    let objects = vec![
        (1, intent_group(name("Design"))),
        (2, group()),
        (3, membership(Some("AllOn"), &[1, 2])),
        (4, membership(Some("AnyOn"), &[1])),
        (5, expression(vec![name("Not"), reference(1)])),
    ];
    assert!(hidden(&optional, objects.clone(), reference(3)));
    assert!(!hidden(&optional, objects.clone(), reference(4)));
    assert!(hidden(&optional, objects, reference(5)));
}
