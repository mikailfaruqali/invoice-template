use std::fmt::Write as _;

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// A PDF page turned into a drawing that can be placed on other pages.
#[derive(Clone, Copy, Debug)]
pub struct Form(ObjectId);

pub struct Composer {
    doc: Document,
    pages: Vec<ObjectId>,
    drawings: Vec<String>,
    used: Vec<Dictionary>,
    opacity: Option<ObjectId>,
}

type Result<T> = std::result::Result<T, String>;

fn failed(action: &str) -> impl Fn(lopdf::Error) -> String + '_ {
    move |error| format!("failed to {action}: {error}")
}

impl Composer {
    pub fn from_pdf(pdf: &[u8]) -> Result<Self> {
        let doc = Document::load_mem(pdf).map_err(failed("parse PDF"))?;
        let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let count = pages.len();
        Ok(Self { doc, pages, drawings: vec![String::new(); count], used: vec![Dictionary::new(); count], opacity: None })
    }

    /// A document of empty pages, `width` by `height` points large.
    pub fn blank(count: usize, width: f64, height: f64) -> Self {
        let mut doc = Document::with_version("1.7");
        let tree = doc.new_object_id();
        let pages: Vec<ObjectId> = (0..count)
            .map(|_| {
                doc.add_object(dictionary! {
                    "Type" => "Page",
                    "Parent" => tree,
                    "MediaBox" => vec![0.into(), 0.into(), real(width), real(height)],
                })
            })
            .collect();
        doc.objects.insert(
            tree,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => count as i64,
                "Kids" => pages.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", catalog);

        Self { doc, pages, drawings: vec![String::new(); count], used: vec![Dictionary::new(); count], opacity: None }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn title(&self) -> Option<Object> {
        let info = self.doc.trailer.get(b"Info").ok()?;
        let (_, info) = self.doc.dereference(info).ok()?;
        info.as_dict().ok()?.get(b"Title").ok().cloned()
    }

    pub fn set_title(&mut self, title: Object) {
        let info = self.doc.add_object(dictionary! { "Title" => title });
        self.doc.trailer.set("Info", info);
    }

    /// Brings the pages of another PDF in as drawings, at most `limit` of them.
    pub fn import(&mut self, pdf: &[u8], limit: usize) -> Result<Vec<Form>> {
        let mut other = Document::load_mem(pdf).map_err(failed("parse PDF"))?;
        other.renumber_objects_with(self.doc.max_id + 1);

        let pages: Vec<ObjectId> = other.get_pages().into_values().take(limit).collect();
        let mut forms = Vec::with_capacity(pages.len());
        for page in pages {
            let content = other.get_page_content(page);
            let media_box = inherited(&other, page, b"MediaBox").ok_or("a page has no size")?;
            let bounds = rectangle(&other, &media_box)?;

            let mut dict = dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => bounds.iter().map(|value| real(*value)).collect::<Vec<_>>(),
                "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), real(-bounds[0]), real(-bounds[1])],
                "Resources" => inherited(&other, page, b"Resources").unwrap_or_else(|| Dictionary::new().into()),
            };
            if let Some(group) = inherited(&other, page, b"Group") {
                dict.set("Group", group);
            }

            let mut stream = Stream::new(dict, content);
            stream.compress().map_err(failed("compress page"))?;
            forms.push(Form(other.add_object(stream)));
        }

        self.doc.max_id = other.max_id;
        self.doc.objects.extend(other.objects);
        Ok(forms)
    }

    /// Draws `form` over the page at `index`, its lower left corner at `x`, `y` in points.
    pub fn place(&mut self, index: usize, form: Form, x: f64, y: f64) {
        self.draw(index, form, x, y, "");
    }

    pub fn place_transparent(&mut self, index: usize, form: Form, x: f64, y: f64, opacity: f64) {
        let state = *self.opacity.get_or_insert_with(|| {
            self.doc.add_object(dictionary! { "Type" => "ExtGState", "ca" => real(opacity), "CA" => real(opacity) })
        });
        if let Ok(form) = self.doc.get_object_mut(form.0).and_then(Object::as_stream_mut) {
            form.dict.set("Group", dictionary! { "S" => "Transparency", "I" => true, "CS" => "DeviceRGB" });
        }
        self.used[index].set("PdfOpacity", Object::Reference(state));
        self.draw(index, form, x, y, "/PdfOpacity gs ");
    }

    fn draw(&mut self, index: usize, form: Form, x: f64, y: f64, state: &str) {
        let name = format!("PdfPart{}", form.0.0);
        let _ = writeln!(self.drawings[index], "q {state}1 0 0 1 {x:.3} {y:.3} cm /{name} Do Q");
        self.used[index].set(name, Object::Reference(form.0));
    }

    /// Adds a dashed cutting guide from one point to another.
    pub fn guide(&mut self, index: usize, from: (f64, f64), to: (f64, f64)) {
        let _ = writeln!(
            self.drawings[index],
            "q 0.604 0.643 0.698 RG 0.75 w [2.25 2.25] 0 d {:.3} {:.3} m {:.3} {:.3} l S Q",
            from.0, from.1, to.0, to.1
        );
    }

    pub fn finish(mut self) -> Result<Vec<u8>> {
        for (index, page) in self.pages.clone().into_iter().enumerate() {
            let drawing = std::mem::take(&mut self.drawings[index]);
            if drawing.is_empty() {
                continue;
            }
            let used = std::mem::take(&mut self.used[index]);
            self.add_resources(page, used)?;

            let original = match self.page(page)?.get(b"Contents") {
                Ok(Object::Array(parts)) => parts.clone(),
                Ok(Object::Reference(id)) => match self.doc.get_object(*id) {
                    Ok(Object::Array(parts)) => parts.clone(),
                    _ => vec![Object::Reference(*id)],
                },
                _ => Vec::new(),
            };
            let before = self.doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
            let after = self.doc.add_object(Stream::new(Dictionary::new(), format!("\nQ\n{drawing}").into_bytes()));

            let mut contents = vec![Object::Reference(before)];
            contents.extend(original);
            contents.push(Object::Reference(after));
            self.page_mut(page)?.set("Contents", contents);
        }

        self.doc.prune_objects();
        let mut pdf = Vec::new();
        self.doc.save_to(&mut pdf).map_err(|error| format!("failed to write PDF: {error}"))?;
        Ok(pdf)
    }

    fn page(&self, id: ObjectId) -> Result<&Dictionary> {
        self.doc.get_dictionary(id).map_err(failed("read page"))
    }

    fn page_mut(&mut self, id: ObjectId) -> Result<&mut Dictionary> {
        self.doc.get_object_mut(id).and_then(Object::as_dict_mut).map_err(failed("change page"))
    }

    fn add_resources(&mut self, page: ObjectId, used: Dictionary) -> Result<()> {
        let mut resources = match inherited(&self.doc, page, b"Resources") {
            Some(resources) => dictionary_of(&self.doc, &resources),
            None => Dictionary::new(),
        };
        for (kind, is_state) in [("XObject", false), ("ExtGState", true)] {
            let mut entries = resources.get(kind.as_bytes()).map(|entry| dictionary_of(&self.doc, entry)).unwrap_or_default();
            for (name, object) in used.iter().filter(|(name, _)| name.as_slice().eq(b"PdfOpacity") == is_state) {
                entries.set(name.clone(), object.clone());
            }
            if !entries.is_empty() {
                resources.set(kind, entries);
            }
        }
        self.page_mut(page)?.set("Resources", resources);
        Ok(())
    }
}

fn real(value: f64) -> Object {
    Object::Real((value * 1000.0).round() / 1000.0)
}

fn dictionary_of(doc: &Document, object: &Object) -> Dictionary {
    doc.dereference(object).ok().and_then(|(_, object)| object.as_dict().ok().cloned()).unwrap_or_default()
}

/// A page attribute, taken from the page tree where the page does not set it.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut node = doc.get_dictionary(page).ok()?;
    for _ in 0..64 {
        if let Ok(value) = node.get(key) {
            return Some(value.clone());
        }
        node = doc.get_dictionary(node.get(b"Parent").ok()?.as_reference().ok()?).ok()?;
    }
    None
}

fn rectangle(doc: &Document, object: &Object) -> Result<[f64; 4]> {
    let (_, object) = doc.dereference(object).map_err(failed("read page size"))?;
    let values: Vec<f64> =
        object.as_array().map_err(failed("read page size"))?.iter().filter_map(|value| value.as_float().ok().map(f64::from)).collect();
    values.try_into().map_err(|_| "a page has an invalid size".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_can_be_placed_on_other_pages() {
        let mut stamp = Composer::blank(2, 100.0, 50.0);
        stamp.guide(0, (0.0, 0.0), (10.0, 0.0));
        let stamp = stamp.finish().unwrap();

        let mut sheet = Composer::blank(1, 200.0, 200.0);
        let forms = sheet.import(&stamp, 1).unwrap();
        assert_eq!(forms.len(), 1);
        sheet.place(0, forms[0], 10.0, 20.0);
        sheet.place_transparent(0, forms[0], 10.0, 90.0, 0.5);

        let sheet = Composer::from_pdf(&sheet.finish().unwrap()).unwrap();
        assert_eq!(sheet.page_count(), 1);
        let content = String::from_utf8(sheet.doc.get_page_content(sheet.pages[0])).unwrap();
        assert_eq!(content.matches(" Do Q").count(), 2);
    }
}
