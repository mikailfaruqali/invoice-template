use crate::cli::Config;

pub const POINTS_PER_INCH: f64 = 72.0;
const MIN_CONTENT_INCHES: f64 = 0.2;

/// Page measurements in inches.
#[derive(Clone, Debug)]
pub struct Geometry {
    pub paper_width: f64,
    pub paper_height: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub header_spacing: f64,
    pub footer_spacing: f64,
    pub page_number_height: f64,
}

impl Geometry {
    pub fn header_height(&self) -> f64 {
        self.margin_top - self.header_spacing
    }

    pub fn footer_height(&self) -> f64 {
        self.margin_bottom - self.footer_spacing
    }

    pub fn printable_width(&self) -> f64 {
        self.paper_width - self.margin_left - self.margin_right
    }

    pub fn resolve(cfg: &Config) -> Result<Self, String> {
        let (paper_width, paper_height) = match (cfg.page_width.trim(), cfg.page_height.trim()) {
            ("", "") => paper_dimensions(&cfg.page_size, &cfg.orientation)?,
            ("", _) | (_, "") => {
                return Err("both --page-width and --page-height must be provided together".into());
            }
            (width, height) => {
                let width = parse_dimension("page-width", width)?;
                let height = parse_dimension("page-height", height)?;
                if width <= 0.0 || height <= 0.0 {
                    return Err("page width and height must be greater than zero".into());
                }
                if is_landscape(&cfg.orientation) { (height, width) } else { (width, height) }
            }
        };

        let geometry = Self {
            paper_width,
            paper_height,
            margin_top: parse_dimension("margin-top", &cfg.margin_top)?,
            margin_bottom: parse_dimension("margin-bottom", &cfg.margin_bottom)?,
            margin_left: parse_dimension("margin-left", &cfg.margin_left)?,
            margin_right: parse_dimension("margin-right", &cfg.margin_right)?,
            header_spacing: parse_dimension("header-spacing", &cfg.header_spacing)?,
            footer_spacing: parse_dimension("footer-spacing", &cfg.footer_spacing)?,
            page_number_height: parse_dimension("page-number-height", &cfg.page_number_height)?,
        };

        if paper_height - geometry.margin_top - geometry.margin_bottom <= MIN_CONTENT_INCHES {
            return Err(format!("top and bottom margins leave no room for content on a {paper_height:.2}in tall page"));
        }
        if geometry.printable_width() <= MIN_CONTENT_INCHES {
            return Err(format!("left and right margins leave no room for content on a {paper_width:.2}in wide page"));
        }

        Ok(geometry)
    }
}

pub fn leaves_room(paper_height: f64, top: f64, bottom: f64) -> bool {
    paper_height - top - bottom > MIN_CONTENT_INCHES
}

pub fn is_landscape(orientation: &str) -> bool {
    orientation.trim().eq_ignore_ascii_case("landscape")
}

pub fn paper_dimensions(paper: &str, orientation: &str) -> Result<(f64, f64), String> {
    let (width, height) = match paper.trim().to_ascii_uppercase().as_str() {
        "A3" => (297.0 / 25.4, 420.0 / 25.4),
        "A4" => (210.0 / 25.4, 297.0 / 25.4),
        "A5" => (148.0 / 25.4, 210.0 / 25.4),
        "LETTER" => (8.5, 11.0),
        "LEGAL" => (8.5, 14.0),
        _ => return Err(format!("unsupported page size: {paper} (supported: A3, A4, A5, Letter, Legal)")),
    };

    Ok(if is_landscape(orientation) { (height, width) } else { (width, height) })
}

fn parse_dimension(name: &str, value: &str) -> Result<f64, String> {
    let lower = value.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Ok(0.0);
    }

    let units = [("mm", 25.4), ("cm", 2.54), ("in", 1.0), ("pt", 72.0), ("px", 96.0)];
    let (number, divisor) = units
        .iter()
        .find_map(|(suffix, divisor)| lower.strip_suffix(suffix).map(|number| (number.trim(), *divisor)))
        .unwrap_or((lower.as_str(), 25.4));

    match number.parse::<f64>() {
        Ok(number) if number.is_finite() && number >= 0.0 => Ok(number / divisor),
        Ok(_) => Err(format!("invalid --{name}: must not be negative")),
        Err(_) => Err(format!("invalid --{name}: '{value}' is not a number with an optional mm/cm/in/pt/px unit")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_accept_units_and_default_to_millimetres() {
        for value in ["25.4", "25.4mm", "2.54 cm", "1in", "72pt", "96px"] {
            assert!((parse_dimension("x", value).unwrap() - 1.0).abs() < 1e-9, "{value}");
        }
        assert_eq!(parse_dimension("x", "").unwrap(), 0.0);
        assert!(parse_dimension("x", "-1").is_err());
        assert!(parse_dimension("x", "abc").is_err());
    }

    #[test]
    fn landscape_swaps_the_sides() {
        let (width, height) = paper_dimensions("a4", "Landscape").unwrap();
        assert!(width > height);
        assert!(paper_dimensions("B9", "portrait").is_err());
    }
}
