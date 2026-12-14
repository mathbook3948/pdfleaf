use super::*;

fn key(index: usize) -> Name {
    Name(format!("K{index}").into_bytes())
}

fn filled(count: usize) -> Dictionary {
    let mut dict = Dictionary::new();
    for index in 0..count {
        dict.insert(key(index), Object::Integer(index as i64));
    }
    dict
}

#[test]
fn a_small_and_a_large_dictionary_answer_alike() {
    for count in [3, INDEXED_FROM - 1, INDEXED_FROM, INDEXED_FROM + 1, 200] {
        let dict = filled(count);

        for index in 0..count {
            assert_eq!(
                dict.get(&format!("K{index}")),
                Some(&Object::Integer(index as i64))
            );
        }
        assert_eq!(dict.get("missing"), None);
        assert_eq!(dict.len(), count);
    }
}

#[test]
fn inserting_a_key_again_replaces_its_value_at_its_place() {
    for count in [3, 100] {
        let mut dict = filled(count);

        dict.insert(key(1), Object::Integer(-1));
        dict.insert(key(count + 5), Object::Null);

        assert_eq!(dict.get("K1"), Some(&Object::Integer(-1)));
        assert_eq!(dict.len(), count + 1);
        let order: Vec<&Name> = dict.iter().map(|(name, _)| name).collect();
        assert_eq!(order[1], &key(1));
        assert_eq!(order[count], &key(count + 5));
    }
}

#[test]
fn changing_the_values_keeps_every_key_findable() {
    let dict = filled(100).map_values(|value| match value {
        Object::Integer(number) => Object::Integer(number + 1),
        other => other,
    });

    assert_eq!(dict.get("K0"), Some(&Object::Integer(1)));
    assert_eq!(dict.get("K99"), Some(&Object::Integer(100)));
}

#[test]
fn two_dictionaries_with_the_same_entries_are_equal() {
    assert_eq!(filled(40), filled(40));
    assert_ne!(filled(40), filled(41));
}

#[test]
fn an_object_is_no_wider_than_a_vector_and_a_tag() {
    assert_eq!(std::mem::size_of::<Object>(), 32);
}
