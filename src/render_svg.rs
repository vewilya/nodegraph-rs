//! SVG output backend.

use std::fmt::Write as _;

use crate::geometry::edge_points;
use crate::layout::{
    comment_text_positions, header_positions, layout, text_block_line_centers,
    COMMENT_HEADING_SIZE, COMMENT_LINE_GAP, COMMENT_SUBTEXT_SIZE, EDGE_LABEL_LINE_H,
    HEADER_SUBTITLE_SIZE, HEADER_TITLE_SIZE, NODE_SUBTITLE_LINE_H, NODE_TITLE_LINE_H,
    SUBTITLE_SIZE, TITLE_SIZE,
};
use crate::model::{Background, Graph};
use crate::text_metrics::{line_count, max_line_width, Fonts};
use crate::theme::{get_theme, Theme};

const ARROW_LEN: f32 = 9.0;
const ARROW_WIDTH: f32 = 6.0;
const EDGE_LABEL_PAD_X: f32 = 6.0;
const EDGE_LABEL_PAD_Y: f32 = 3.0;

fn arrowhead(out: &mut String, x: f32, y: f32, angle: f32, color: &str) {
    let tip = (x, y);
    let back = (x - ARROW_LEN * angle.cos(), y - ARROW_LEN * angle.sin());
    let perp = angle + std::f32::consts::FRAC_PI_2;
    let p1 = (
        back.0 + ARROW_WIDTH / 2.0 * perp.cos(),
        back.1 + ARROW_WIDTH / 2.0 * perp.sin(),
    );
    let p2 = (
        back.0 - ARROW_WIDTH / 2.0 * perp.cos(),
        back.1 - ARROW_WIDTH / 2.0 * perp.sin(),
    );
    let _ = write!(
        out,
        "<polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"{color}\"/>",
        tip.0, tip.1, p1.0, p1.1, p2.0, p2.1
    );
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes one `<text>` element per `\n`-separated line in `text`, paired
/// with its precomputed y-center from `ys` (see `text_block_line_centers`).
#[allow(clippy::too_many_arguments)]
fn write_lines(out: &mut String, text: &str, ys: &[f32], x: f32, anchor: &str, bold: bool, size: f32, color: &str) {
    let weight = if bold { " font-weight=\"700\"" } else { "" };
    for (line, y) in text.split('\n').zip(ys) {
        let _ = write!(
            out,
            "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"Liberation Sans, Helvetica, Arial, sans-serif\"{weight} font-size=\"{size}\" fill=\"{color}\">{}</text>\n",
            escape(line)
        );
    }
}

/// Renders `graph` to an SVG string. Mutates `graph` in place with
/// computed layout positions (same as the PNG renderer), so call this
/// before reading `graph.nodes[..].x/y/w/h` if you need them elsewhere.
pub fn render_svg(graph: &mut Graph, fonts: &Fonts, theme_override: Option<&str>) -> Result<String, String> {
    let theme_name = theme_override.unwrap_or(&graph.theme);
    let theme: &Theme = get_theme(theme_name).ok_or_else(|| format!("unknown theme '{theme_name}'"))?;
    let lay = layout(graph, fonts);

    let mut out = String::new();
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">\n",
        lay.canvas_w, lay.canvas_h, lay.canvas_w, lay.canvas_h
    );

    match &graph.bg {
        Background::Transparent => {}
        Background::Theme => {
            let _ = write!(out, "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n", theme.page_bg);
        }
        Background::Hex(hex) => {
            let _ = write!(out, "<rect width=\"100%\" height=\"100%\" fill=\"{hex}\"/>\n");
        }
    }

    // Comment divider lines stop at content_y0 so they don't run up
    // through the header title/subtitle.
    for line_x in [lay.comment_left_x, lay.comment_right_x].into_iter().flatten() {
        let _ = write!(
            out,
            "<line x1=\"{line_x:.1}\" y1=\"{:.1}\" x2=\"{line_x:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"1\"/>\n",
            lay.content_y0, lay.canvas_h, theme.node_stroke
        );
    }

    // Header title/subtitle are centered over the diagram's own content
    // area (content_x0..content_x1), not the full canvas - which may be
    // wider than the diagram due to comment margins on one or both sides.
    let header_cx = (lay.content_x0 + lay.content_x1) / 2.0;
    let (title_ys, subtitle_ys) = header_positions(graph);
    if let Some(title) = &graph.title {
        write_lines(&mut out, title, &title_ys, header_cx, "middle", true, HEADER_TITLE_SIZE, theme.title_text);
    }
    if let Some(subtitle) = &graph.subtitle {
        write_lines(&mut out, subtitle, &subtitle_ys, header_cx, "middle", false, HEADER_SUBTITLE_SIZE, theme.subtitle_text);
    }

    // Edges first so nodes draw on top.
    for e in &graph.edges {
        let source = &graph.nodes[&e.source];
        let target = &graph.nodes[&e.target];
        let (x1, y1, x2, y2) = edge_points(source, target, graph.direction);
        let angle = (y2 - y1).atan2(x2 - x1);
        // Stop the line short of any arrowed end, at the arrowhead's base
        // rather than its tip - otherwise the line's stroke width pokes
        // out past the triangle near the point, where it tapers to 0.
        let (lx1, ly1) = if e.bidirectional {
            (x1 + ARROW_LEN * angle.cos(), y1 + ARROW_LEN * angle.sin())
        } else {
            (x1, y1)
        };
        let (lx2, ly2) = if e.arrow {
            (x2 - ARROW_LEN * angle.cos(), y2 - ARROW_LEN * angle.sin())
        } else {
            (x2, y2)
        };
        let _ = write!(
            out,
            "<line x1=\"{lx1:.1}\" y1=\"{ly1:.1}\" x2=\"{lx2:.1}\" y2=\"{ly2:.1}\" stroke=\"{}\" stroke-width=\"1.5\"/>\n",
            theme.line_color
        );
        if e.arrow {
            arrowhead(&mut out, x2, y2, angle, theme.line_color);
            out.push('\n');
        }
        if e.bidirectional {
            arrowhead(&mut out, x1, y1, angle + std::f32::consts::PI, theme.line_color);
            out.push('\n');
        }
        if let Some(label) = &e.label {
            let mx = (x1 + x2) / 2.0 + e.label_dx;
            let my = (y1 + y2) / 2.0 - 6.0 + e.label_dy;
            let lines = line_count(label);
            let box_w = max_line_width(&fonts.regular, label, SUBTITLE_SIZE) + 2.0 * EDGE_LABEL_PAD_X;
            let box_h = lines as f32 * EDGE_LABEL_LINE_H + 2.0 * EDGE_LABEL_PAD_Y;
            let _ = write!(
                out,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{box_w:.1}\" height=\"{box_h:.1}\" rx=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>\n",
                mx - box_w / 2.0,
                my - box_h / 2.0,
                theme.page_bg,
                theme.node_stroke
            );
            let (label_ys, _) = text_block_line_centers(lines, EDGE_LABEL_LINE_H, 0, 0.0, my);
            write_lines(&mut out, label, &label_ys, mx, "middle", false, SUBTITLE_SIZE, theme.title_text);
        }
    }

    for id in &graph.order {
        let node = &graph.nodes[id];
        let cx = node.x + node.w / 2.0;
        let (fill, stroke) = theme.node_color(node.color);
        let _ = write!(
            out,
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>\n",
            node.x, node.y, node.w, node.h, fill, stroke
        );

        let title_lines = line_count(&node.title);
        let sub_lines = node.subtitle.as_deref().map(line_count).unwrap_or(0);
        let (node_title_ys, node_sub_ys) =
            text_block_line_centers(title_lines, NODE_TITLE_LINE_H, sub_lines, NODE_SUBTITLE_LINE_H, node.y + node.h / 2.0);
        write_lines(&mut out, &node.title, &node_title_ys, cx, "middle", true, TITLE_SIZE, theme.title_text);
        if let Some(subtitle) = &node.subtitle {
            write_lines(&mut out, subtitle, &node_sub_ys, cx, "middle", false, SUBTITLE_SIZE, theme.subtitle_text);
        }

        let comment_cy = node.y + node.h / 2.0;
        let comment_color = theme.node_color(node.color).1;
        if let (Some(comment), Some(line_x)) = (&node.comment_left, lay.comment_left_x) {
            let (heading_ys, subtext_ys) = comment_text_positions(comment, comment_cy);
            let x = line_x - COMMENT_LINE_GAP;
            write_lines(&mut out, &comment.heading, &heading_ys, x, "end", true, COMMENT_HEADING_SIZE, comment_color);
            if let Some(subtext) = &comment.subtext {
                write_lines(&mut out, subtext, &subtext_ys, x, "end", false, COMMENT_SUBTEXT_SIZE, comment_color);
            }
        }
        if let (Some(comment), Some(line_x)) = (&node.comment_right, lay.comment_right_x) {
            let (heading_ys, subtext_ys) = comment_text_positions(comment, comment_cy);
            let x = line_x + COMMENT_LINE_GAP;
            write_lines(&mut out, &comment.heading, &heading_ys, x, "start", true, COMMENT_HEADING_SIZE, comment_color);
            if let Some(subtext) = &comment.subtext {
                write_lines(&mut out, subtext, &subtext_ys, x, "start", false, COMMENT_SUBTEXT_SIZE, comment_color);
            }
        }
    }

    out.push_str("</svg>\n");
    Ok(out)
}

pub fn save_svg(graph: &mut Graph, fonts: &Fonts, path: &str, theme_override: Option<&str>) -> Result<(), String> {
    let svg = render_svg(graph, fonts, theme_override)?;
    std::fs::write(path, svg).map_err(|e| e.to_string())
}
