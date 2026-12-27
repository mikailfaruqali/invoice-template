use std::sync::LazyLock;

use regex::{Captures, Regex};

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static PAGE_TOKEN: LazyLock<Regex> = LazyLock::new(|| regex(r"\{(PAGENO|TOPAGE)\}"));
static HEAD: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)<head\b[^>]*>(.*?)</head>"));
static BODY: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)<body\b([^>]*)>(.*?)</body>"));
static DOCTYPE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)<!doctype[^>]*>"));
static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)</?html[^>]*>"));
static STYLE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)(<style[^>]*>)(.*?)(</style>)"));
static ROOT_SELECTOR: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)(^|[\s,(])(?:html|body)([\s,.:#\[>~+)]|$)"));
static PAGE_WIDTH: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)\dvw|\dv(?:min|max|i)\b|@media[^{]*(?:width|height|orientation|aspect)|@container|@import|<link\b"));
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)<script\b"));

/// Whether the page's width can change the styles: viewport units, queries or styles from elsewhere.
pub fn depends_on_page_width(html: &str) -> bool {
    PAGE_WIDTH.is_match(html)
}

pub fn has_page_tokens(html: &str) -> bool {
    PAGE_TOKEN.is_match(html)
}

pub fn has_scripts(html: &str) -> bool {
    SCRIPT.is_match(html)
}

pub fn root_id(html: &str, tag: &str) -> Option<String> {
    let id = regex(&format!(r#"(?i)<{tag}\b[^>]*?\sid\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>"']+))"#));
    let found = id.captures(html)?;
    (1..=3).find_map(|group| found.get(group)).map(|id| id.as_str().to_string()).filter(|id| !id.is_empty())
}

fn replace_page_tokens(template: &str, page: usize, total: usize) -> String {
    PAGE_TOKEN
        .replace_all(template, |token: &Captures| if &token[1] == "TOPAGE" { total.to_string() } else { page.to_string() })
        .into_owned()
}

/// Points the `html` and `body` selectors of a band's styles at the box that stands in for them.
fn scope_root_selectors(head: &str) -> String {
    STYLE
        .replace_all(head, |style: &Captures| {
            let css = &style[2];
            let mut scoped = String::with_capacity(css.len() + 64);
            let (mut depth, mut start) = (0usize, 0usize);
            for (at, byte) in css.bytes().enumerate() {
                match byte {
                    b'{' => {
                        if depth == 0 {
                            scoped += &ROOT_SELECTOR.replace_all(&css[start..at], "${1}.pdf-band-body${2}");
                            start = at;
                        }
                        depth += 1;
                    }
                    b'}' if depth > 0 => {
                        depth -= 1;
                        if depth == 0 {
                            scoped += &css[start..at];
                            start = at;
                        }
                    }
                    _ => {}
                }
            }
            scoped += &css[start..];
            format!("{}{}{}", &style[1], scoped, &style[3])
        })
        .into_owned()
}

/// Repeats a header, footer or page number once for every page, its page tokens filled in.
pub fn paged_band(template: &str, total: usize, height_inches: f64) -> String {
    let head = HEAD.captures(template).map(|head| scope_root_selectors(&head[1])).unwrap_or_default();
    let (attributes, inner) = match BODY.captures(template) {
        Some(body) => (body[1].trim().to_string(), body[2].to_string()),
        None => {
            let inner = HEAD.replace_all(template, "");
            let inner = DOCTYPE.replace_all(&inner, "");
            (String::new(), HTML_TAG.replace_all(&inner, "").into_owned())
        }
    };
    // Styles outside the head apply to every copy, so they are only written once.
    let shared: String = STYLE.find_iter(&inner).map(|style| scope_root_selectors(style.as_str())).collect();
    let inner = STYLE.replace_all(&inner, "");

    let mut html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">{head}{shared}<style>\
         *,*::before,*::after{{box-sizing:border-box}}\
         html,body{{margin:0;padding:0}}\
         .pdf-band-wrap{{height:{height_inches:.4}in;overflow:hidden;position:relative;break-after:page}}\
         .pdf-band-wrap:last-child{{break-after:auto}}\
         .pdf-band-wrap>div{{height:100%}}\
         .pdf-band-body{{height:100%;max-height:100%;overflow:hidden}}\
         </style></head><body>"
    );
    for page in 1..=total {
        html += &format!("<div class=\"pdf-band-wrap\"><div {attributes}><div class=\"pdf-band-body\">");
        html += &replace_page_tokens(&inner, page, total);
        html += "</div></div></div>";
    }
    html + "</body></html>"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_is_repeated_with_its_page_numbers() {
        let band = paged_band("<style>body{color:red}</style><b>{PAGENO}/{TOPAGE}</b>", 3, 0.5);
        for text in ["<b>1/3</b>", "<b>2/3</b>", "<b>3/3</b>", ".pdf-band-body{color:red}"] {
            assert!(band.contains(text), "{text}");
        }
        assert_eq!(band.matches("color:red").count(), 1);
    }

    #[test]
    fn only_root_selectors_are_scoped() {
        let scoped = scope_root_selectors("<style>html, body > p{a:b} .body{c:d} @media print{.x{e:f}} tbody{g:h}</style>");
        assert_eq!(scoped, "<style>.pdf-band-body, .pdf-band-body > p{a:b} .body{c:d} @media print{.x{e:f}} tbody{g:h}</style>");
    }

    #[test]
    fn knows_which_styles_follow_the_page_width() {
        for css in ["a{width:50vw}", "@media print and (min-width: 600px){}", "<link rel=stylesheet href=a.css>"] {
            assert!(depends_on_page_width(css), "{css}");
        }
        for css in ["@media print{a{width:100%}}", "a{height:10vh}"] {
            assert!(!depends_on_page_width(css), "{css}");
        }
    }

    #[test]
    fn finds_the_id_of_the_root() {
        assert_eq!(root_id("<html lang=ar id=\"doc\">", "html").as_deref(), Some("doc"));
        assert_eq!(root_id("<body class='a' data-id='x'>", "body"), None);
        assert!(has_scripts("<SCRIPT src=a>") && !has_scripts("<p>script</p>"));
    }
}
