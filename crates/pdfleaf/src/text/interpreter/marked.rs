use super::Interpreter;
use super::MAX_MARKS;
use super::Scope;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::dictionary_of;
use crate::syntax::resolve::resolved;
use crate::work;

#[derive(Clone, Copy)]
pub(super) struct Open {
    pub(super) hidden: bool,
    mcid: Option<u32>,
}

#[derive(Default)]
pub(super) struct Marks {
    pub(super) open: Vec<Open>,
    overflow: usize,
}

impl Interpreter<'_> {
    pub(super) fn is_hidden(&mut self, entry: &Object) -> bool {
        let Some(reference) = entry.as_reference() else {
            return self.optional.is_hidden(self.resolver, entry);
        };
        if let Some(hidden) = self.hidden_by_reference.get(&reference) {
            return *hidden;
        }
        let hidden = self.optional.is_hidden(self.resolver, entry);
        self.hidden_by_reference.insert(reference, hidden);
        hidden
    }

    pub(super) fn begin_marked(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        scope: &mut Scope,
    ) {
        let [Object::Name(tag), properties] = operands else {
            self.open_mark(&mut scope.marks, false, None);
            return;
        };
        let hidden = tag.is("OC") && {
            let entry = match properties {
                Object::Name(name) => {
                    let table = scope.properties.get_or_insert_with(|| {
                        dictionary_of(self.resolver, resources, "Properties")
                    });
                    let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
                    table.as_ref().and_then(|table| table.get(&key)).cloned()
                }
                other => Some(other.clone()),
            };
            entry.is_some_and(|entry| self.is_hidden(&entry))
        };
        let mcid = match (self.tags.is_some() || self.figures.is_some()) && !tag.is("OC") {
            true => self.mcid_of(properties, resources, scope),
            false => None,
        };
        self.open_mark(&mut scope.marks, hidden, mcid);
    }

    fn mcid_of(
        &mut self,
        properties: &Object,
        resources: &Dictionary,
        scope: &mut Scope,
    ) -> Option<u32> {
        let found;
        let entry = match properties {
            Object::Name(name) => {
                let table = scope
                    .properties
                    .get_or_insert_with(|| dictionary_of(self.resolver, resources, "Properties"));
                let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
                found = table.as_ref().and_then(|table| table.get(&key)).cloned()?;
                &found
            }
            other => other,
        };
        let value = resolved(self.resolver, entry);
        let mcid = resolved(self.resolver, value.as_dictionary()?.get("MCID")?);
        u32::try_from(mcid.as_integer()?).ok()
    }

    pub(super) fn figure_here(&self) -> Option<usize> {
        if self.hidden > 0 {
            return None;
        }
        if self.annotating {
            return self.annotation_figure;
        }
        let mcid = match self.in_form {
            0 => self.mcid,
            _ => self.outer_mcid,
        };
        mcid.and_then(|mcid| self.figures?.get(&mcid).copied())
    }

    pub(super) fn grow_figure(&mut self, [x0, y0, x1, y1]: [f64; 4]) {
        let Some(figure) = self.figure_here() else {
            return;
        };
        if ![x0, y0, x1, y1].iter().all(|value| value.is_finite()) {
            return;
        }
        work::add(1);
        self.figure_boxes
            .entry(figure)
            .and_modify(|held| {
                *held = [
                    held[0].min(x0),
                    held[1].min(y0),
                    held[2].max(x1),
                    held[3].max(y1),
                ]
            })
            .or_insert([x0, y0, x1, y1]);
    }

    pub(super) fn open_mark(&mut self, marks: &mut Marks, hidden: bool, mcid: Option<u32>) {
        if marks.open.len() >= MAX_MARKS {
            marks.overflow += 1;
            return;
        }
        let mcid = mcid.or(self.mcid);
        marks.open.push(Open { hidden, mcid });
        self.mcid = mcid;
        if hidden {
            self.hidden += 1;
        }
    }

    pub(super) fn close_mark(&mut self, marks: &mut Marks) {
        if marks.overflow > 0 {
            marks.overflow -= 1;
        } else if let Some(closed) = marks.open.pop() {
            self.mcid = marks.open.last().and_then(|open| open.mcid);
            if closed.hidden {
                self.hidden -= 1;
            }
        }
    }
}
