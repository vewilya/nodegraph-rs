//! Font loading and text measurement, backed by ttf-parser.
//!
//! Both the layout engine (box sizing) and the PNG renderer (glyph
//! outlines) go through this module, so a box is always exactly wide
//! enough for the text that ends up drawn inside it.

use ttf_parser::Face;

pub static REGULAR_BYTES: &[u8] = include_bytes!("../assets/LiberationSans-Regular.ttf");
pub static BOLD_BYTES: &[u8] = include_bytes!("../assets/LiberationSans-Bold.ttf");

pub struct Fonts<'a> {
    pub regular: Face<'a>,
    pub bold: Face<'a>,
}

impl<'a> Fonts<'a> {
    pub fn load() -> Result<Fonts<'a>, String> {
        let regular = Face::parse(REGULAR_BYTES, 0).map_err(|e| e.to_string())?;
        let bold = Face::parse(BOLD_BYTES, 0).map_err(|e| e.to_string())?;
        Ok(Fonts { regular, bold })
    }
}

/// Width of `text` set in `face` at `size` px, no kerning.
pub fn text_width(face: &Face, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let scale = size / face.units_per_em() as f32;
    let mut w = 0.0f32;
    for c in text.chars() {
        if let Some(gid) = face.glyph_index(c) {
            let adv = face.glyph_hor_advance(gid).unwrap_or(0) as f32;
            w += adv * scale;
        }
    }
    w
}

/// Width of the widest `\n`-separated line in `text`.
pub fn max_line_width(face: &Face, text: &str, size: f32) -> f32 {
    text.split('\n').map(|line| text_width(face, line, size)).fold(0.0, f32::max)
}

/// Number of `\n`-separated lines in `text` (1 for text with no line breaks).
pub fn line_count(text: &str) -> usize {
    text.split('\n').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_load_embedded_font_data() {
        assert!(Fonts::load().is_ok());
    }

    #[test]
    fn text_width_is_zero_for_empty_and_grows_with_length() {
        let fonts = Fonts::load().unwrap();
        assert_eq!(text_width(&fonts.regular, "", 12.0), 0.0);
        let short = text_width(&fonts.regular, "A", 12.0);
        let long = text_width(&fonts.regular, "AAAA", 12.0);
        assert!(short > 0.0);
        assert!(long > short);
    }

    #[test]
    fn line_count_counts_newline_separated_lines() {
        assert_eq!(line_count("one line"), 1);
        assert_eq!(line_count("line1\nline2\nline3"), 3);
    }

    #[test]
    fn max_line_width_picks_the_widest_line() {
        let fonts = Fonts::load().unwrap();
        let w = max_line_width(&fonts.regular, "a\nlonger line\nb", 12.0);
        assert_eq!(w, text_width(&fonts.regular, "longer line", 12.0));
    }
}
