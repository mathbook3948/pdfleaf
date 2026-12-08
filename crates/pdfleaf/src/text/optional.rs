use std::collections::HashSet;

use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::work;

const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 256;

/// Which optional content groups the document shows in its default configuration.
///
/// A group is shown unless the base state is `OFF` and the `/ON` array leaves it out, or the
/// base state is not `OFF` and the `/OFF` array names it. A group that both arrays name is
/// shown. Only this default configuration decides: `/Usage`, `/AS`, and the print and view
/// events are not consulted. A group whose `/Intent` does not match the configuration's, `View`
/// unless stated, has no effect on visibility and is shown.
#[derive(Clone, Debug)]
pub(crate) struct OptionalContent {
    base_on: bool,
    on: HashSet<ObjRef>,
    off: HashSet<ObjRef>,
    intents: Vec<Vec<u8>>,
}

impl Default for OptionalContent {
    fn default() -> Self {
        OptionalContent {
            base_on: true,
            on: HashSet::new(),
            off: HashSet::new(),
            intents: vec![b"View".to_vec()],
        }
    }
}

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    let value = resolver.resolve(object).unwrap_or(Object::Null);
    work::add_with(|| value.weight());
    value
}

fn dictionary_of(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Dictionary> {
    resolved(resolver, dict.get(key)?).as_dictionary().cloned()
}

fn references_of(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> HashSet<ObjRef> {
    let Some(entry) = dict.get(key) else {
        return HashSet::new();
    };
    let value = resolved(resolver, entry);
    let items = value.as_array().unwrap_or_default();
    work::add(items.len());
    items.iter().filter_map(Object::as_reference).collect()
}

fn intents_of(resolver: &dyn Resolve, dict: &Dictionary) -> Vec<Vec<u8>> {
    let value = dict.get("Intent").map(|entry| resolved(resolver, entry));
    let names: Vec<Vec<u8>> = match &value {
        Some(Object::Array(items)) => {
            work::add(items.len());
            items
                .iter()
                .filter_map(|item| match resolved(resolver, item) {
                    Object::Name(name) => Some(name.as_bytes().to_vec()),
                    _ => None,
                })
                .collect()
        }
        Some(Object::Name(name)) => vec![name.as_bytes().to_vec()],
        _ => Vec::new(),
    };
    if names.is_empty() {
        vec![b"View".to_vec()]
    } else {
        names
    }
}

fn intents_match(configuration: &[Vec<u8>], group: &[Vec<u8>]) -> bool {
    let all = |names: &[Vec<u8>]| names.iter().any(|name| name == b"All");
    all(configuration) || all(group) || group.iter().any(|name| configuration.contains(name))
}

fn spend(budget: &mut usize) -> Option<()> {
    *budget = budget.checked_sub(1)?;
    work::add(1);
    Some(())
}

impl OptionalContent {
    /// Reads the default configuration from the `/OCProperties` of the document catalog.
    pub(crate) fn read(resolver: &dyn Resolve, catalog: &Dictionary) -> OptionalContent {
        let configuration = dictionary_of(resolver, catalog, "OCProperties")
            .and_then(|properties| dictionary_of(resolver, &properties, "D"));
        let Some(configuration) = configuration else {
            return OptionalContent::default();
        };
        let base_off = configuration
            .get("BaseState")
            .map(|state| resolved(resolver, state))
            .and_then(|state| state.as_name().map(|name| name.is("OFF")))
            .unwrap_or(false);
        OptionalContent {
            base_on: !base_off,
            on: references_of(resolver, &configuration, "ON"),
            off: references_of(resolver, &configuration, "OFF"),
            intents: intents_of(resolver, &configuration),
        }
    }

    /// Whether the optional content an `/OC` entry names is hidden. The entry is a group, a
    /// membership dictionary, or a reference to one.
    ///
    /// Anything that cannot be decided, such as a malformed entry, a cycle, or an expression
    /// larger than the bounds, counts as shown.
    pub(crate) fn is_hidden(&self, resolver: &dyn Resolve, entry: &Object) -> bool {
        let mut budget = MAX_NODES;
        self.shown(resolver, entry, &mut budget) == Some(false)
    }

    fn shown(&self, resolver: &dyn Resolve, entry: &Object, budget: &mut usize) -> Option<bool> {
        spend(budget)?;
        let value = resolved(resolver, entry);
        let dict = value.as_dictionary()?;
        if has_type(resolver, dict, "OCMD") {
            return self.membership(resolver, dict, budget);
        }
        self.group(resolver, entry, dict)
    }

    fn group(&self, resolver: &dyn Resolve, entry: &Object, dict: &Dictionary) -> Option<bool> {
        let typed = dict.get("Type").map(|kind| resolved(resolver, kind));
        if typed.is_some_and(|kind| kind.as_name().is_none_or(|name| !name.is("OCG"))) {
            return None;
        }
        if !intents_match(&self.intents, &intents_of(resolver, dict)) {
            return Some(true);
        }
        let reference = entry.as_reference()?;
        let (named_on, named_off) = (self.on.contains(&reference), self.off.contains(&reference));
        Some(match (named_on, named_off) {
            (true, _) => true,
            (false, true) => false,
            (false, false) => self.base_on,
        })
    }

    fn membership(
        &self,
        resolver: &dyn Resolve,
        dict: &Dictionary,
        budget: &mut usize,
    ) -> Option<bool> {
        if let Some(expression) = dict.get("VE") {
            let value = resolved(resolver, expression);
            if let Some(items) = value.as_array() {
                return self.expression(resolver, items, 0, budget);
            }
        }
        let groups = resolved(resolver, dict.get("OCGs")?);
        let states = match &groups {
            Object::Array(items) => items
                .iter()
                .map(|item| self.member(resolver, item, budget))
                .collect::<Option<Vec<bool>>>()?,
            _ => vec![self.member(resolver, dict.get("OCGs")?, budget)?],
        };
        if states.is_empty() {
            return None;
        }
        let policy = dict
            .get("P")
            .map(|policy| resolved(resolver, policy))
            .map_or(Some(b"AnyOn".to_vec()), |policy| {
                policy.as_name().map(|name| name.as_bytes().to_vec())
            })?;
        match policy.as_slice() {
            b"AllOn" => Some(states.iter().all(|state| *state)),
            b"AnyOn" => Some(states.iter().any(|state| *state)),
            b"AnyOff" => Some(states.iter().any(|state| !*state)),
            b"AllOff" => Some(states.iter().all(|state| !*state)),
            _ => None,
        }
    }

    fn member(&self, resolver: &dyn Resolve, entry: &Object, budget: &mut usize) -> Option<bool> {
        spend(budget)?;
        let value = resolved(resolver, entry);
        let dict = value.as_dictionary()?;
        if has_type(resolver, dict, "OCMD") {
            return None;
        }
        self.group(resolver, entry, dict)
    }

    fn expression(
        &self,
        resolver: &dyn Resolve,
        items: &[Object],
        depth: usize,
        budget: &mut usize,
    ) -> Option<bool> {
        if depth >= MAX_DEPTH {
            return None;
        }
        spend(budget)?;
        let (operator, operands) = items.split_first()?;
        let operator = resolved(resolver, operator);
        let operator = operator.as_name()?;
        let mut values = Vec::with_capacity(operands.len());
        for operand in operands {
            let value = resolved(resolver, operand);
            values.push(match &value {
                Object::Array(inner) => self.expression(resolver, inner, depth + 1, budget)?,
                _ => self.member(resolver, operand, budget)?,
            });
        }
        if values.is_empty() {
            return None;
        }
        if operator.is("And") {
            Some(values.iter().all(|value| *value))
        } else if operator.is("Or") {
            Some(values.iter().any(|value| *value))
        } else if operator.is("Not") && values.len() == 1 {
            Some(!values[0])
        } else {
            None
        }
    }
}

fn has_type(resolver: &dyn Resolve, dict: &Dictionary, kind: &str) -> bool {
    dict.get("Type")
        .map(|value| resolved(resolver, value))
        .is_some_and(|value| value.as_name().is_some_and(|name| name.is(kind)))
}

#[cfg(test)]
#[path = "optional.test.rs"]
mod tests;
