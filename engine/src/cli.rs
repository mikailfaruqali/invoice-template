pub const USAGE: &str = "invoice-pdf - HTML to PDF engine for mikailfaruqali/invoice-template

Usage:
  invoice-pdf --content content.html --output invoice.pdf [options]

Input / output:
  --content <path>               Content HTML file, or \"-\" for stdin (required)
  --output <path>                Output PDF file, or \"-\" for stdout (required)
  --header-html <path>           Header HTML, drawn inside the top margin of every page
  --footer-html <path>           Footer HTML, drawn inside the bottom margin of every page
  --page-number-html <path>      Page number HTML, drawn in its own band at the bottom of every page
  --watermark-html <path>        Watermark HTML, stamped over every page
  --header-first-page-only       Draw the header on the first page only
  --footer-last-page-only        Draw the footer on the last page only

Page setup:
  --page-size <size>             A3, A4, A5, Letter or Legal (default: A4)
  --page-width <dim>             Explicit page width, used together with --page-height
  --page-height <dim>            Explicit page height
  --orientation <mode>           Portrait or Landscape (default: Portrait)
  --margin-top <dim>             Top margin, holds the header (default: 0)
  --margin-bottom <dim>          Bottom margin, holds the footer (default: 0)
  --margin-left <dim>            Left margin (default: 0)
  --margin-right <dim>           Right margin (default: 0)
  --header-spacing <dim>         Gap between the header and the content (default: 0)
  --footer-spacing <dim>         Gap between the content and the footer (default: 0)
  --page-number-height <dim>     Height of the page number band, added below margin-bottom (default: 8mm)
  --disable-smart-shrinking      Do not fit content that is wider than the page
                                 (by default tables are tightened first, then the page is scaled)
  --zoom <n>                     Content zoom, 0.1 - 2.0 (default: 1.0)
  --watermark-opacity <n>        Watermark opacity, 0.0 - 1.0 (default: 0.3)
  --copies <n>                   Place n copies of each page on one sheet when they fit; a short
                                 single-page document is stacked on its own paper (default: 1)
  --sheet-size <size>            Sheet the copies are placed on, A3, A4, A5, Letter or Legal (default: A4)

  Dimensions accept mm, cm, in, pt or px; a bare number is millimetres.
  {PAGENO} and {TOPAGE} in the header or footer become the page number and page count.

Behaviour:
  --timeout <seconds>            Per-render timeout (default: 120)
  --quiet, -q                    Suppress progress output
  --version, -v                  Print version and exit
  --help, -h                     Show this help

  No browser is needed. JavaScript in the documents does not run.
";

#[derive(Clone, Debug)]
pub struct Config {
    pub content: String,
    pub output: String,
    pub header: String,
    pub footer: String,
    pub page_number: String,
    pub watermark: String,
    pub header_first_page_only: bool,
    pub footer_last_page_only: bool,
    pub page_size: String,
    pub page_width: String,
    pub page_height: String,
    pub orientation: String,
    pub margin_top: String,
    pub margin_bottom: String,
    pub margin_left: String,
    pub margin_right: String,
    pub header_spacing: String,
    pub footer_spacing: String,
    pub page_number_height: String,
    pub disable_smart_shrinking: bool,
    pub zoom: f64,
    pub watermark_opacity: f64,
    pub copies: usize,
    pub sheet_size: String,
    pub timeout_seconds: u64,
    pub quiet: bool,
    pub help: bool,
    pub version: bool,
    pub detect_chrome: bool,
}

impl Default for Config {
    fn default() -> Self {
        let zero = || "0".to_string();
        Self {
            content: String::new(),
            output: String::new(),
            header: String::new(),
            footer: String::new(),
            page_number: String::new(),
            watermark: String::new(),
            header_first_page_only: false,
            footer_last_page_only: false,
            page_size: "A4".into(),
            page_width: String::new(),
            page_height: String::new(),
            orientation: "portrait".into(),
            margin_top: zero(),
            margin_bottom: zero(),
            margin_left: zero(),
            margin_right: zero(),
            header_spacing: zero(),
            footer_spacing: zero(),
            page_number_height: "8".into(),
            disable_smart_shrinking: false,
            zoom: 1.0,
            watermark_opacity: 0.3,
            copies: 1,
            sheet_size: "A4".into(),
            timeout_seconds: 120,
            quiet: false,
            help: false,
            version: false,
            detect_chrome: false,
        }
    }
}

impl Config {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut cfg = Self::default();
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            let Some(flag) = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-')).filter(|f| !f.is_empty()) else {
                return Err(format!("unexpected argument {arg:?} (all options use --flag form)"));
            };
            let (name, inline) = match flag.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (flag, None),
            };

            let switch = match name {
                "header-first-page-only" => Some(&mut cfg.header_first_page_only),
                "footer-last-page-only" => Some(&mut cfg.footer_last_page_only),
                "disable-smart-shrinking" => Some(&mut cfg.disable_smart_shrinking),
                "quiet" | "q" => Some(&mut cfg.quiet),
                "help" | "h" => Some(&mut cfg.help),
                "version" | "v" => Some(&mut cfg.version),
                // Asked by package versions that still check for a browser.
                "detect-chrome" => Some(&mut cfg.detect_chrome),
                _ => None,
            };
            if let Some(switch) = switch {
                *switch = match inline.as_deref() {
                    None | Some("true" | "1") => true,
                    Some("false" | "0") => false,
                    Some(value) => return Err(format!("invalid value {value:?} for --{name}")),
                };
                continue;
            }

            let mut value = || inline.clone().or_else(|| args.next()).ok_or(format!("--{name} needs a value"));
            match name {
                "content" => cfg.content = value()?,
                "output" => cfg.output = value()?,
                "header-html" => cfg.header = value()?,
                "footer-html" => cfg.footer = value()?,
                "page-number-html" => cfg.page_number = value()?,
                "watermark-html" => cfg.watermark = value()?,
                "page-size" => cfg.page_size = value()?,
                "page-width" => cfg.page_width = value()?,
                "page-height" => cfg.page_height = value()?,
                "orientation" => cfg.orientation = value()?,
                "margin-top" => cfg.margin_top = value()?,
                "margin-bottom" => cfg.margin_bottom = value()?,
                "margin-left" => cfg.margin_left = value()?,
                "margin-right" => cfg.margin_right = value()?,
                "header-spacing" => cfg.header_spacing = value()?,
                "footer-spacing" => cfg.footer_spacing = value()?,
                "page-number-height" => cfg.page_number_height = value()?,
                "sheet-size" => cfg.sheet_size = value()?,
                "zoom" => cfg.zoom = number(name, &value()?)?,
                "watermark-opacity" => cfg.watermark_opacity = number(name, &value()?)?,
                "copies" => cfg.copies = number::<i64>(name, &value()?)?.max(1) as usize,
                "timeout" => cfg.timeout_seconds = number(name, &value()?)?,
                // The browser based engine took a browser path; it is accepted so existing calls keep working.
                "chrome" => drop(value()?),
                _ => return Err(format!("unknown option --{name}")),
            }
        }

        cfg.validate()
    }

    fn validate(self) -> Result<Self, String> {
        if self.help || self.version || self.detect_chrome {
            return Ok(self);
        }
        if self.content.is_empty() || self.output.is_empty() {
            return Err("--content and --output are required".into());
        }
        if !(0.1..=2.0).contains(&self.zoom) {
            return Err(format!("--zoom must be between 0.1 and 2.0, got {}", self.zoom));
        }
        if !(0.0..=1.0).contains(&self.watermark_opacity) {
            return Err(format!("--watermark-opacity must be between 0.0 and 1.0, got {}", self.watermark_opacity));
        }
        if self.timeout_seconds == 0 {
            return Err("--timeout must be positive, got 0".into());
        }
        Ok(self)
    }
}

fn number<T: std::str::FromStr>(name: &str, value: &str) -> Result<T, String> {
    value.trim().parse().map_err(|_| format!("invalid value {value:?} for --{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Config, String> {
        Config::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn reads_values_switches_and_the_equals_form() {
        let cfg = parse("--content - --output=a.pdf -q --margin-top 37 --copies 2 --chrome /usr/bin/chromium").unwrap();
        assert_eq!((cfg.content.as_str(), cfg.output.as_str(), cfg.margin_top.as_str()), ("-", "a.pdf", "37"));
        assert!(cfg.quiet && cfg.copies == 2 && !cfg.disable_smart_shrinking);
    }

    #[test]
    fn rejects_bad_input() {
        for line in [
            "",
            "--content a",
            "file.html",
            "--content a --output b --nope",
            "--content a --output b --zoom 9",
            "--content a --output b --timeout 0",
            "--content a --output",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
