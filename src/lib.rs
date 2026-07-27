pub mod geometry;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render_png;
pub mod render_svg;
pub mod text_metrics;
pub mod theme;

pub use model::{Background, Direction, Edge, Graph, Node, NodeAttrs};
pub use parser::parse;
pub use render_png::render_png;
pub use render_svg::{render_svg, save_svg};
pub use text_metrics::Fonts;
pub use theme::{get_theme, theme_names};

pub fn parse_file(path: &str) -> Result<Graph, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parser::parse(&text)
}
