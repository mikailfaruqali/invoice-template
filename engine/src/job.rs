use std::{sync::Mutex, time::Duration};

use crate::{
    cli::Config,
    compose::{Composer, Form},
    geometry::{Geometry, POINTS_PER_INCH, leaves_room, paper_dimensions},
    html::{has_page_tokens, has_scripts, paged_band},
    render::{Content, Page, Renderer},
};

const COPY_FIT_TOLERANCE: f64 = 0.02;
const COPY_STACK_GAP: f64 = 6.0 / 25.4;
const SMALL_TEXT_SCALE: f64 = 0.5;

#[derive(Default)]
pub struct Parts {
    pub content: String,
    pub header: String,
    pub footer: String,
    pub page_number: String,
    pub watermark: String,
}

pub struct Job<'a> {
    cfg: &'a Config,
    parts: Parts,
    renderer: Renderer,
    log: Mutex<Vec<String>>,
}

struct Built {
    composer: Composer,
    /// How far the content reaches down the first page, in inches.
    content_bottom: f64,
}

#[derive(Clone, Copy)]
enum Pages {
    All,
    First,
    Last,
}

struct Band<'a> {
    name: &'static str,
    html: &'a str,
    height: f64,
    from_bottom: f64,
    pages: Pages,
}

struct Sheet {
    width: f64,
    height: f64,
    left: f64,
    top: f64,
    item_width: f64,
    item_height: f64,
    gap: f64,
    cols: usize,
    rows: usize,
    copies: usize,
}

type Result<T> = std::result::Result<T, String>;

impl<'a> Job<'a> {
    pub fn new(cfg: &'a Config, parts: Parts) -> Self {
        Self { cfg, parts, renderer: Renderer::new(Duration::from_secs(cfg.timeout_seconds)), log: Mutex::default() }
    }

    fn note(&self, message: impl Into<String>) {
        let message = message.into();
        let mut log = self.log.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !log.contains(&message) {
            if !self.cfg.quiet {
                eprintln!("{message}");
            }
            log.push(message);
        }
    }

    pub fn run(&self) -> Result<Vec<u8>> {
        let parts = &self.parts;
        if [&parts.content, &parts.header, &parts.footer, &parts.page_number, &parts.watermark].into_iter().any(|html| has_scripts(html)) {
            self.note("JavaScript in the documents does not run");
        }

        let geometry = Geometry::resolve(self.cfg)?;
        let built = self.build(&geometry)?;
        let pages = built.composer.page_count();
        let title = built.composer.title();

        let mut composer = match self.cfg.copies {
            0 | 1 => built.composer,
            _ => self.impose(&geometry, built)?,
        };
        if let Some(title) = title.filter(|_| composer.title().is_none()) {
            composer.set_title(title);
        }

        let pdf = composer.finish()?;
        self.note(format!("Generated {pages} page(s)"));
        Ok(pdf)
    }

    fn build(&self, g: &Geometry) -> Result<Built> {
        let cfg = self.cfg;
        let page_number = self.usable("page number", &self.parts.page_number, g.page_number_height, "page-number-height is 0");
        let header = self.usable("header", &self.parts.header, g.header_height(), "margin-top leaves no room for it");
        let footer = self.usable("footer", &self.parts.footer, g.footer_height(), "margin-bottom leaves no room for it");

        let page_number_height = if page_number.is_empty() { 0.0 } else { g.page_number_height };
        let header_once = cfg.header_first_page_only && !header.is_empty();
        let footer_once = cfg.footer_last_page_only && !footer.is_empty();

        let top = if header_once { g.header_spacing } else { g.margin_top };
        let bottom = page_number_height + if footer_once { g.footer_spacing } else { g.margin_bottom };
        if !leaves_room(g.paper_height, g.margin_top, bottom) {
            return Err(format!("margins and page number leave no room for content on a {:.2}in tall page", g.paper_height));
        }

        let bands = [
            Band {
                name: "header",
                html: header,
                height: g.header_height(),
                from_bottom: g.paper_height - g.header_height(),
                pages: if header_once { Pages::First } else { Pages::All },
            },
            Band {
                name: "footer",
                html: footer,
                height: g.footer_height(),
                from_bottom: page_number_height,
                pages: if footer_once { Pages::Last } else { Pages::All },
            },
            Band { name: "page number", html: page_number, height: page_number_height, from_bottom: 0.0, pages: Pages::All },
        ];
        let content = Content {
            html: &self.parts.content,
            page: Page {
                width: g.paper_width,
                height: g.paper_height,
                top,
                right: g.margin_right,
                bottom,
                left: g.margin_left,
                first_top: header_once.then_some(g.margin_top),
            },
            zoom: cfg.zoom,
            smart_shrink: !cfg.disable_smart_shrinking,
            room_at_end: if footer_once { g.footer_height() } else { 0.0 },
            measure_height: cfg.copies > 1,
        };

        let renderer = &self.renderer;
        let paper = Page::plain(g.paper_width, g.paper_height);
        let (rendered, watermark, plain_bands) = std::thread::scope(|scope| {
            let watermark = (!self.parts.watermark.is_empty()).then(|| {
                scope.spawn(|| {
                    let css = "<style>html,body{background:transparent!important}</style>";
                    renderer.band(&format!("{}{css}", self.parts.watermark), paper).map_err(|e| format!("failed to render watermark: {e}"))
                })
            });
            let plain_bands: Vec<_> = bands
                .iter()
                .map(|band| (!band.html.is_empty() && !has_page_tokens(band.html)).then(|| scope.spawn(|| self.render_band(band, g, None))))
                .collect();
            let rendered = renderer.content(&content).map_err(|e| format!("failed to render content: {e}"));

            (
                rendered,
                watermark.map(join).transpose(),
                plain_bands.into_iter().map(|band| band.map(join).transpose()).collect::<Result<Vec<_>>>(),
            )
        });
        let (rendered, watermark, plain_bands) = (rendered?, watermark?, plain_bands?);

        if rendered.scale < SMALL_TEXT_SCALE * cfg.zoom {
            self.note(format!("The content is far wider than the page and was scaled to {:.0}%", rendered.scale * 100.0));
        }

        let mut composer = Composer::from_pdf(&rendered.pdf)?;
        let total = composer.page_count();

        for (band, plain) in bands.iter().zip(plain_bands) {
            if band.html.is_empty() {
                continue;
            }
            let forms = match plain {
                Some(pdf) => composer.import(&pdf, 1)?,
                None => composer.import(&self.render_band(band, g, Some(total))?, total)?,
            };
            if forms.len() > 1 && forms.len() != total {
                return Err(format!("{} produced {} pages for a {total} page document", band.name, forms.len()));
            }
            let targets = match band.pages {
                Pages::All => 0..total,
                Pages::First => 0..1,
                Pages::Last => total - 1..total,
            };
            for index in targets {
                let form = *forms.get(index).or(forms.first()).ok_or("a band has no pages")?;
                composer.place(index, form, 0.0, band.from_bottom * POINTS_PER_INCH);
            }
        }

        if let Some(watermark) = watermark
            && let Some(form) = composer.import(&watermark, 1)?.first().copied()
        {
            // Documents have always been printed with the opacity applied to both root elements.
            let opacity = cfg.watermark_opacity * cfg.watermark_opacity;
            for index in 0..total {
                composer.place_transparent(index, form, 0.0, 0.0, opacity);
            }
        }

        Ok(Built { composer, content_bottom: rendered.height })
    }

    fn usable<'h>(&self, name: &str, html: &'h str, height: f64, reason: &str) -> &'h str {
        if !html.is_empty() && height <= 0.0 {
            self.note(format!("Skipping {name}: {reason}"));
            return "";
        }
        html
    }

    fn render_band(&self, band: &Band, g: &Geometry, total: Option<usize>) -> Result<Vec<u8>> {
        let page = Page::plain(g.paper_width, band.height);
        let html = match total {
            Some(total) => paged_band(band.html, total, band.height),
            None => band.html.to_string(),
        };
        self.renderer.band(&html, page).map_err(|error| format!("failed to render {}: {error}", band.name))
    }

    fn impose(&self, g: &Geometry, built: Built) -> Result<Composer> {
        let (mut width, mut height) =
            paper_dimensions(&self.cfg.sheet_size, "portrait").map_err(|e| format!("invalid --sheet-size: {e}"))?;
        let grid = |width: f64, height: f64| {
            let fit = |sheet: f64, item: f64| ((sheet + COPY_FIT_TOLERANCE) / item) as usize;
            (fit(width, g.paper_width), fit(height, g.paper_height))
        };

        let (mut cols, mut rows) = grid(width, height);
        let turned = grid(height, width);
        if turned.0 * turned.1 > cols * rows {
            (cols, rows) = turned;
            (width, height) = (height, width);
        }

        let copies = self.cfg.copies.min(cols * rows);
        if copies <= 1 {
            return self.stack(g, built);
        }

        cols = cols.min(copies);
        rows = copies.div_ceil(cols);
        place_copies(
            built.composer,
            &Sheet {
                width,
                height,
                left: (width - cols as f64 * g.paper_width) / 2.0,
                top: (height - rows as f64 * g.paper_height) / 2.0,
                item_width: g.paper_width,
                item_height: g.paper_height,
                gap: 0.0,
                cols,
                rows,
                copies,
            },
        )
    }

    /// Puts copies of a short page under each other on its own paper.
    fn stack(&self, g: &Geometry, built: Built) -> Result<Composer> {
        if built.composer.page_count() != 1 || built.content_bottom <= 0.0 {
            self.note("Skipping copies: only single-page documents can share a sheet");
            return Ok(built.composer);
        }

        let mut short = g.clone();
        let has_footer = !self.parts.footer.is_empty() && g.footer_height() > 0.0;
        let has_page_number = !self.parts.page_number.is_empty() && g.page_number_height > 0.0;
        if !has_footer && !has_page_number {
            short.margin_bottom = 0.0;
        }
        let bottom = match has_footer && self.cfg.footer_last_page_only {
            true => g.footer_spacing,
            false => short.margin_bottom,
        } + if has_page_number { g.page_number_height } else { 0.0 };

        let used = built.content_bottom + bottom + COPY_FIT_TOLERANCE;
        let copies = self.cfg.copies.min(((g.paper_height + COPY_STACK_GAP + COPY_FIT_TOLERANCE) / (used + COPY_STACK_GAP)) as usize);
        if copies <= 1 {
            self.note("Skipping copies: the content is too tall to fit more than once on the page");
            return Ok(built.composer);
        }

        short.paper_height = used;
        let ticket = self.build(&short)?;
        if ticket.composer.page_count() != 1 {
            self.note("Skipping copies: the content does not fit on a shortened page");
            return Ok(built.composer);
        }

        place_copies(
            ticket.composer,
            &Sheet {
                width: g.paper_width,
                height: g.paper_height,
                left: 0.0,
                top: 0.0,
                item_width: g.paper_width,
                item_height: used,
                gap: COPY_STACK_GAP,
                cols: 1,
                rows: copies,
                copies,
            },
        )
    }
}

fn join<T>(thread: std::thread::ScopedJoinHandle<'_, Result<T>>) -> Result<T> {
    thread.join().unwrap_or_else(|_| Err("rendering stopped unexpectedly".into()))
}

fn place_copies(original: Composer, sheet: &Sheet) -> Result<Composer> {
    let points = |inches: f64| inches * POINTS_PER_INCH;
    let total = original.page_count();
    let pdf = original.finish()?;

    let mut composed = Composer::blank(total, points(sheet.width), points(sheet.height));
    let forms: Vec<Form> = composed.import(&pdf, total)?;
    let corner = |copy: usize| {
        let (row, col) = ((copy / sheet.cols) as f64, (copy % sheet.cols) as f64);
        let x = sheet.left + col * sheet.item_width;
        let y = sheet.height - sheet.top - (row + 1.0) * sheet.item_height - row * sheet.gap;
        (points(x), points(y))
    };
    let from_top = |y: f64| points(sheet.height - sheet.top - y);
    let last_row = sheet.copies - (sheet.rows - 1) * sheet.cols;
    for (index, form) in forms.into_iter().enumerate() {
        for (x, y) in (0..sheet.copies).map(corner) {
            composed.place(index, form, x, y);
        }
        for col in 1..sheet.cols {
            let rows = if col >= last_row { sheet.rows - 1 } else { sheet.rows } as f64;
            let x = points(sheet.left + col as f64 * sheet.item_width);
            composed.guide(index, (x, from_top(0.0)), (x, from_top(rows * sheet.item_height + (rows - 1.0).max(0.0) * sheet.gap)));
        }
        for row in 1..sheet.rows {
            let y = from_top(row as f64 * (sheet.item_height + sheet.gap) - sheet.gap / 2.0);
            composed.guide(index, (points(sheet.left), y), (points(sheet.left + sheet.cols as f64 * sheet.item_width), y));
        }
    }

    Ok(composed)
}
