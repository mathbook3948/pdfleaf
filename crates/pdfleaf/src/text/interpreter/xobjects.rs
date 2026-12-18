use std::sync::Arc;

use super::Interpreter;
use super::MAX_FORM_CALLS;
use super::MAX_FORM_DEPTH;
use super::MAX_PICS;
#[cfg(feature = "ocr")]
use super::MAX_SCANS;
use super::Scope;
use super::annotations;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::dictionary_of;
use crate::syntax::resolve::resolved;
use crate::text::Drawing;
use crate::text::DrawingKind;
use crate::text::Pic;
use crate::text::PicId;
#[cfg(feature = "ocr")]
use crate::text::ScanImage;
use crate::text::geometry::Matrix;
use crate::text::ink::Ink;
use crate::work;

/// The longest side, in points, of a placed image that is kept in `PageContent::pics`. It bounds
/// what the page stores, not what counts as a bullet, which layout decides from the line.
pub(crate) const MAX_STORED_PIC_SIDE: f64 = 40.0;
const MIN_PIC_SQUARENESS: f64 = 0.5;

pub(super) enum Image {
    Shown { stencil: bool, id: PicId },
    Hidden,
    Other,
}

#[cfg(feature = "ocr")]
pub(super) enum Source<'a> {
    Entry(&'a Object),
    Inline {
        dict: &'a Dictionary,
        data: &'a [u8],
        space: Option<Object>,
    },
}

#[cfg(feature = "ocr")]
impl Source<'_> {
    fn entry(&self) -> Option<Object> {
        match self {
            Source::Entry(entry) => Some((*entry).clone()),
            Source::Inline { dict, data, space } => {
                crate::scan::inline_stream(dict, space.as_ref(), data).ok()
            }
        }
    }
}

impl Interpreter<'_> {
    pub(super) fn invoke(
        &mut self,
        name: &[u8],
        resources: &Dictionary,
        depth: usize,
        scope: &mut Scope,
    ) {
        if depth >= MAX_FORM_DEPTH || self.hidden > 0 {
            return;
        }
        if self.form_calls >= MAX_FORM_CALLS {
            self.stop(Error::limit(
                "the page draws more forms than pdfleaf allows",
            ));
            return;
        }
        let xobjects = scope
            .xobjects
            .get_or_insert_with(|| dictionary_of(self.resolver, resources, "XObject"));
        let key = String::from_utf8_lossy(name).into_owned();
        let Some(entry) = xobjects
            .as_ref()
            .and_then(|xobjects| xobjects.get(&key))
            .cloned()
        else {
            return;
        };
        match scope.images.get(name) {
            Some(Image::Shown { stencil, id }) => {
                let (stencil, id) = (*stencil, id.clone());
                self.place_picture(
                    stencil,
                    id,
                    #[cfg(feature = "ocr")]
                    Some(Source::Entry(&entry)),
                );
                return;
            }
            Some(Image::Hidden) => return,
            Some(Image::Other) => {}
            None => {
                if let Object::Stream(stream) = resolved(self.resolver, &entry) {
                    let is_image = stream
                        .dict
                        .get("Subtype")
                        .map(|subtype| resolved(self.resolver, subtype))
                        .is_some_and(|subtype| {
                            subtype.as_name().is_some_and(|name| name.is("Image"))
                        });
                    if is_image {
                        let hidden = stream
                            .dict
                            .get("OC")
                            .is_some_and(|group| self.is_hidden(group));
                        let stencil = stream
                            .dict
                            .get("ImageMask")
                            .map(|mask| resolved(self.resolver, mask))
                            .is_some_and(|mask| mask == Object::Boolean(true));
                        let id = match entry.as_reference() {
                            Some(reference) => PicId::Object(reference),
                            None => PicId::Named {
                                scope: scope.id,
                                name: name.to_vec(),
                            },
                        };
                        if hidden {
                            scope.images.insert(name.to_vec(), Image::Hidden);
                        } else {
                            scope.images.insert(
                                name.to_vec(),
                                Image::Shown {
                                    stencil,
                                    id: id.clone(),
                                },
                            );
                            self.place_picture(
                                stencil,
                                id,
                                #[cfg(feature = "ocr")]
                                Some(Source::Entry(&entry)),
                            );
                        }
                        return;
                    }
                }
                scope.images.insert(name.to_vec(), Image::Other);
            }
        }
        self.draw_form(&entry, resources, depth);
    }

    #[cfg(feature = "ocr")]
    pub(super) fn inline_space(
        &self,
        dict: Option<&Object>,
        resources: &Dictionary,
        scope: &mut Scope,
    ) -> Option<Object> {
        if self.hidden > 0 || self.scans.len() >= MAX_SCANS {
            return None;
        }
        let name = crate::scan::inline_resource_space(dict?.as_dictionary()?)?;
        let key = String::from_utf8_lossy(name.as_bytes()).into_owned();
        scope
            .color_spaces
            .get_or_insert_with(|| dictionary_of(self.resolver, resources, "ColorSpace"))
            .as_ref()?
            .get(&key)
            .cloned()
    }

    pub(super) fn place_picture(
        &mut self,
        stencil: bool,
        id: PicId,
        #[cfg(feature = "ocr")] shown: Option<Source<'_>>,
    ) {
        if self.hidden > 0 {
            return;
        }
        let ctm = self.state.ctm;
        let corners = [
            ctm.apply(0.0, 0.0),
            ctm.apply(1.0, 0.0),
            ctm.apply(1.0, 1.0),
            ctm.apply(0.0, 1.0),
        ];
        let low = |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::INFINITY, f64::min);
        let high =
            |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        let (x0, y0, x1, y1) = (low(|c| c.0), low(|c| c.1), high(|c| c.0), high(|c| c.1));
        let (width, height) = (x1 - x0, y1 - y0);
        let finite = [x0, y0, x1, y1].iter().all(|value| value.is_finite());
        if !self.state.clip.touches(x0, y0, x1, y1) {
            return;
        }
        if finite {
            self.grow_figure([x0, y0, x1, y1]);
        }
        #[cfg(feature = "ocr")]
        if let Some(source) = shown
            && finite
            && width > 0.0
            && height > 0.0
            && self.scans.len() < MAX_SCANS
            && let Some(entry) = source.entry()
        {
            let ctm = self.state.ctm;
            self.scans.push(ScanImage {
                entry,
                ctm: [ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f],
            });
        }
        if finite && width > 0.0 && height > 0.0 {
            self.dots.add_drawing(Drawing {
                x0,
                y0,
                x1,
                y1,
                kind: DrawingKind::Image,
                slants: 0,
                ink: Ink::UNKNOWN,
                filled: true,
            });
        }
        let small = width.max(height) <= MAX_STORED_PIC_SIDE
            && width.min(height) >= MIN_PIC_SQUARENESS * width.max(height)
            && width.min(height) > 0.0;
        if small && finite && self.pics.len() < MAX_PICS {
            self.pics.push(Pic {
                id,
                x0,
                y0,
                x1,
                y1,
                ink: if stencil {
                    self.state.fill
                } else {
                    Ink::UNKNOWN
                },
            });
        }
    }

    fn draw_form(&mut self, entry: &Object, resources: &Dictionary, depth: usize) {
        let reference = entry.as_reference();
        if reference.is_some_and(|reference| self.forms_open.contains(&reference)) {
            return;
        }
        let Object::Stream(stream) = resolved(self.resolver, entry) else {
            return;
        };
        self.draw_stream(entry, &stream, resources, depth);
    }

    pub(super) fn draw_stream(
        &mut self,
        entry: &Object,
        stream: &Stream,
        resources: &Dictionary,
        depth: usize,
    ) {
        let reference = entry.as_reference();
        if reference.is_some_and(|reference| self.forms_open.contains(&reference)) {
            return;
        }
        let is_form = stream
            .dict
            .get("Subtype")
            .map(|subtype| resolved(self.resolver, subtype))
            .is_some_and(|subtype| subtype.as_name().is_some_and(|name| name.is("Form")));
        if !is_form {
            return;
        }
        if let Some(group) = stream.dict.get("OC")
            && self.is_hidden(group)
        {
            return;
        }
        let content = match entry.as_reference() {
            Some(_) => self.resolver.decode_shared(entry),
            None => self.resolver.decode(stream).map(Arc::from),
        };
        let content = match content {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::LimitExceeded => {
                self.stop(error);
                return;
            }
            Err(_) => return,
        };
        self.form_calls += 1;
        work::add(content.len());
        let matrix = self.form_matrix(&stream.dict);
        let own_resources = dictionary_of(self.resolver, &stream.dict, "Resources");
        let form_resources = own_resources.as_ref().unwrap_or(resources);
        let saved_state = self.state.clone();
        let saved_text = (self.text_matrix, self.line_matrix);
        let saved_path = std::mem::take(&mut self.path);
        let saved_clip = self.clip_next.take();
        let saved_glyph_clip = std::mem::take(&mut self.text_clip);
        self.state.ctm = matrix.then(self.state.ctm);
        if let Some(bounds) = self.form_bounds(&stream.dict) {
            self.state.clip = self.state.clip.narrowed(bounds);
        }
        self.forms_open.extend(reference);
        let saved_mcid = self.mcid.take();
        let saved_outer = self.outer_mcid;
        self.outer_mcid = match self.in_form {
            0 => saved_mcid,
            _ => saved_outer,
        };
        self.in_form += 1;
        self.run(&content, form_resources, depth + 1);
        self.in_form -= 1;
        self.outer_mcid = saved_outer;
        self.mcid = saved_mcid;
        if reference.is_some() {
            self.forms_open.pop();
        }
        self.state = saved_state;
        self.path = saved_path;
        self.clip_next = saved_clip;
        self.text_clip = saved_glyph_clip;
        (self.text_matrix, self.line_matrix) = saved_text;
    }

    fn form_bounds(&self, dict: &Dictionary) -> Option<[f64; 4]> {
        let [x0, y0, x1, y1] = annotations::rectangle(self.resolver, dict, "BBox")?;
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let ctm = self.state.ctm;
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| ctm.apply(x, y));
        let low = |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::INFINITY, f64::min);
        let high =
            |at: fn(&(f64, f64)) -> f64| corners.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        let bounds = [low(|c| c.0), low(|c| c.1), high(|c| c.0), high(|c| c.1)];
        bounds
            .iter()
            .all(|value| value.is_finite())
            .then_some(bounds)
    }

    pub(super) fn form_matrix(&self, dict: &Dictionary) -> Matrix {
        let Some(Object::Array(items)) = dict.get("Matrix").map(|m| resolved(self.resolver, m))
        else {
            return Matrix::IDENTITY;
        };
        let values: Vec<f64> = items
            .iter()
            .filter_map(|item| resolved(self.resolver, item).as_number())
            .collect();
        Matrix::from_numbers(&values).unwrap_or(Matrix::IDENTITY)
    }
}
