use std::{sync::Arc, time::Duration};

use fagus::{Document, Engine, Layout, LayoutBox, Limits, Output};

use crate::{
    assets::Assets,
    geometry::POINTS_PER_INCH,
    html::{depends_on_page_width, root_id},
};

/// Below this scale tables are tightened before the page is scaled.
const COMFORTABLE_SCALE: f64 = 0.9;
/// The largest page a PDF can have is 14400 points long.
const LARGEST_PAGE_INCHES: f64 = 190.0;
const SMALLEST_SCALE: f64 = 0.1;
/// Styles that make tables narrower, from none to the tightest.
const TIGHTENING: [&str; 3] = [
    "",
    "th{white-space:normal!important}th,td{padding-inline:6px!important}",
    "th{white-space:normal!important}th,td{padding-inline:3px!important}",
];
/// A last page filled less than this is pulled back onto the page before it.
const SPILL_SHARE: f64 = 0.12;
const SPILL_SCALES: [f64; 3] = [0.97, 0.94, 0.91];
const SPILL_MAX_PAGES: usize = 5;

const AS_WRITTEN: Fit = Fit { tightening: TIGHTENING[0], scale: 1.0 };

const BODY_ID: &str = "pdf-body";
const END_ID: &str = "pdf-end";
const RULER_ID: &str = "pdf-ruler";
const RULER_POINTS: f64 = 75.0;

pub struct Renderer {
    engine: Engine,
    assets: Arc<Assets>,
}

/// The page a document is printed on, in inches.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
    /// The top margin of the first page, where it has one of its own.
    pub first_top: Option<f64>,
}

impl Page {
    pub fn plain(width: f64, height: f64) -> Self {
        Self { width, height, top: 0.0, right: 0.0, bottom: 0.0, left: 0.0, first_top: None }
    }

    fn css(&self) -> String {
        let first = self.first_top.map(|top| format!("@page :first{{margin-top:{top:.4}in!important}}")).unwrap_or_default();
        // Fagus drops a `size` that is marked important; as the last style sheet this one wins without it.
        format!(
            "@page{{size:{:.4}in {:.4}in;margin:{:.4}in {:.4}in {:.4}in {:.4}in!important}}{first}",
            self.width, self.height, self.top, self.right, self.bottom, self.left
        )
    }

    fn printable_points(&self) -> f64 {
        (self.width - self.left - self.right) * POINTS_PER_INCH
    }
}

pub struct Content<'a> {
    pub html: &'a str,
    pub page: Page,
    pub zoom: f64,
    pub smart_shrink: bool,
    /// Empty room kept at the end of the document, in inches.
    pub room_at_end: f64,
    pub measure_height: bool,
}

pub struct Rendered {
    pub pdf: Vec<u8>,
    pub pages: usize,
    pub scale: f64,
    /// Whether only a little of the content is left for the last page.
    spills: bool,
    /// How far the content reaches down the first page, in inches, when asked for.
    pub height: f64,
}

#[derive(Clone, Copy)]
struct Fit {
    tightening: &'static str,
    scale: f64,
}

impl Renderer {
    pub fn new(timeout: Duration) -> Self {
        let mut engine = Engine::new();
        engine.add_system_fonts();
        engine.set_limits(Limits::new().time(Some(timeout)));
        Self { engine, assets: Arc::new(Assets::new(timeout)) }
    }

    fn document(&self, html: impl Into<String>, css: String) -> Document {
        Document::html(html).stylesheet("invoice-pdf", css).loader(self.assets.clone()).tagged(false)
    }

    /// Prints a document that is laid out as it is: a header, a footer or a watermark.
    pub fn band(&self, html: &str, page: Page) -> Result<Vec<u8>, String> {
        let output = self.engine.render(&self.document(html, page.css())).map_err(|error| error.to_string())?;
        Ok(output.pdf)
    }

    pub fn content(&self, content: &Content) -> Result<Rendered, String> {
        let (mut rendered, mut fit) = match content.smart_shrink {
            true => self.print_fitted(content)?,
            false => (self.print(content, &AS_WRITTEN)?, AS_WRITTEN),
        };

        if content.smart_shrink && (2..=SPILL_MAX_PAGES).contains(&rendered.pages) && rendered.spills {
            for scale in SPILL_SCALES {
                let tighter = Fit { scale: fit.scale * scale, ..fit };
                let attempt = self.print(content, &tighter)?;
                if attempt.pages < rendered.pages {
                    (rendered, fit) = (attempt, tighter);
                    break;
                }
            }
        }
        if content.measure_height {
            rendered.height = self.end_of(content, &fit)? / POINTS_PER_INCH;
        }

        Ok(rendered)
    }

    fn print(&self, content: &Content, fit: &Fit) -> Result<Rendered, String> {
        let output = self.lay_out(content, fit, &body_with_id(content.html))?;
        let page = &content.page;
        let room = (page.height - page.top - page.bottom) * POINTS_PER_INCH;
        let filled =
            output.layout.as_ref().and_then(|layout| body_boxes(layout, content.html).last()).map_or(room, |body| match body.page {
                last if last == output.pages => f64::from(body.y + body.height) - page.top * POINTS_PER_INCH,
                _ => room,
            });

        Ok(Rendered {
            pdf: output.pdf,
            pages: output.pages,
            scale: content.zoom * fit.scale,
            spills: filled < room * SPILL_SHARE,
            height: 0.0,
        })
    }

    fn lay_out(&self, content: &Content, fit: &Fit, end: &str) -> Result<Output, String> {
        let zoom = (content.zoom * fit.scale).clamp(SMALLEST_SCALE, 2.0);
        let mut css = content.page.css() + fit.tightening;
        if zoom != 1.0 {
            // On the root element it would scale the page margins as well.
            css += &format!("body{{zoom:{zoom:.5}}}");
        }

        let mut html = content.html.to_string();
        if content.room_at_end > 0.0 {
            html +=
                &format!("<div style=\"height:{:.4}in;margin:0;padding:0;border:0;break-inside:avoid\"></div>", content.room_at_end / zoom);
        }
        html += end;

        self.engine.render(&self.document(html, css).report_layout(true)).map_err(|error| error.to_string())
    }

    /// How far down its page the content ends, in points.
    fn end_of(&self, content: &Content, fit: &Fit) -> Result<f64, String> {
        let marker = format!("<div id=\"{END_ID}\" style=\"clear:both;height:0;margin:0;padding:0;border:0\"></div>");
        let layout = self.lay_out(content, fit, &marker)?.layout.unwrap_or_default();
        let end = layout.element(END_ID).and_then(|end| end.boxes.last());
        Ok(end.map_or(0.0, |end| f64::from(end.y + end.height)))
    }

    /// Prints the content in the gentlest way that makes it as narrow as the page.
    fn print_fitted(&self, content: &Content) -> Result<(Rendered, Fit), String> {
        // Most documents fit, so the plain print runs while the width is measured.
        let (printed, natural) = join(|| self.print(content, &AS_WRITTEN), || self.fit(content, TIGHTENING[0]));
        let mut best = natural?;
        if best.scale >= 1.0 {
            return Ok((printed?, best));
        }

        if best.scale < COMFORTABLE_SCALE {
            let (tight, tightest) = join(|| self.fit(content, TIGHTENING[1]), || self.fit(content, TIGHTENING[2]));
            for fit in [tight?, tightest?] {
                if best.scale < COMFORTABLE_SCALE && fit.scale > best.scale {
                    best = fit;
                }
            }
        }
        Ok((self.print(content, &best)?, best))
    }

    fn fit(&self, content: &Content, tightening: &'static str) -> Result<Fit, String> {
        let needed = self.needed_points(content, tightening)? * content.zoom;
        // The slack keeps rounding from pushing the last column off the page.
        Ok(Fit { tightening, scale: (content.page.printable_points() / (needed + 0.75)).min(1.0) })
    }

    /// The narrowest the content can be without anything sticking out, at its natural size.
    fn needed_points(&self, content: &Content, tightening: &str) -> Result<f64, String> {
        // On a page with room to spare Fagus does not lay wide content out a second time.
        let width = match depends_on_page_width(content.html) {
            true => content.page.printable_points() / POINTS_PER_INCH,
            false => LARGEST_PAGE_INCHES,
        };
        let page = Page::plain(width, LARGEST_PAGE_INCHES);
        let css = format!(
            "{}{tightening}html{{width:min-content!important;min-width:0!important;max-width:none!important}}\
             #{RULER_ID}{{position:absolute;top:0;left:0;width:{RULER_POINTS}pt;height:1px}}",
            page.css()
        );
        let html = format!("{}{}<div id=\"{RULER_ID}\"></div>", content.html, body_with_id(content.html));

        let output = self.engine.render(&self.document(html, css).report_layout(true)).map_err(|error| error.to_string())?;
        let layout = output.layout.unwrap_or_default();

        let body = body_boxes(&layout, content.html).first();
        let needed = body.map_or(0.0, |body| f64::from(body.width + 2.0 * body.x.max(0.0)));
        // Fagus may have scaled the page itself; the ruler tells by how much.
        let ruler = layout.element(RULER_ID).and_then(|ruler| ruler.boxes.first()).map_or(0.0, |ruler| f64::from(ruler.width));
        Ok(if ruler > 0.0 { needed * RULER_POINTS / ruler } else { needed })
    }
}

/// Gives the body an id: a parser adds the attributes of a repeated body tag to the first one.
fn body_with_id(html: &str) -> String {
    match root_id(html, "body") {
        Some(_) => String::new(),
        None => format!("<body id=\"{BODY_ID}\">"),
    }
}

fn body_boxes<'a>(layout: &'a Layout, html: &str) -> &'a [LayoutBox] {
    let id = root_id(html, "body");
    layout.element(id.as_deref().unwrap_or(BODY_ID)).map_or(&[], |body| &body.boxes)
}

fn join<A: Send, B: Send>(first: impl FnOnce() -> A + Send, second: impl FnOnce() -> B) -> (A, B) {
    std::thread::scope(|scope| {
        let first = scope.spawn(first);
        let second = second();
        (first.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), second)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(html: &str, smart_shrink: bool) -> Rendered {
        let content = Content { html, page: Page::plain(8.27, 11.69), zoom: 1.0, smart_shrink, room_at_end: 0.0, measure_height: true };
        Renderer::new(Duration::from_secs(60)).content(&content).unwrap()
    }

    fn table(dir: &str, columns: usize) -> String {
        let cells = "<td style='white-space:nowrap;padding:0 10px'>گوڵەبەڕۆژە</td>".repeat(columns);
        format!("<body style='margin:0'><table dir={dir}><tr>{cells}</tr></table>")
    }

    #[test]
    fn content_that_fits_is_left_alone() {
        assert_eq!(render(&table("rtl", 3), true).scale, 1.0);
        assert_eq!(render("<div style='width:100%'>a</div>", true).scale, 1.0);
    }

    #[test]
    fn wide_tables_shrink_the_same_in_both_directions() {
        let (rtl, ltr) = (render(&table("rtl", 16), true).scale, render(&table("ltr", 16), true).scale);
        assert!(rtl < 1.0 && (rtl - ltr).abs() < 0.01, "{rtl} {ltr}");
        assert_eq!(render(&table("rtl", 16), false).scale, 1.0);
    }

    #[test]
    fn a_padded_full_width_box_barely_shrinks() {
        let scale = render("<div style='width:100%;padding:20px'>a</div>", true).scale;
        assert!(scale > 0.9, "{scale}");
    }

    #[test]
    fn a_few_lines_left_over_are_pulled_back() {
        let lines = |count| format!("<body style='margin:0'>{}", "<p style='margin:0;height:20px'>a</p>".repeat(count));
        assert_eq!((render(&lines(58), false).pages, render(&lines(58), true).pages), (2, 1));
        assert_eq!(render(&lines(80), true).pages, 2);
    }

    #[test]
    fn the_height_of_the_content_is_measured() {
        let height = render("<body style='margin:0'><div style='height:2in'></div>", false).height;
        assert!((height - 2.0).abs() < 0.02, "{height}");
    }
}
