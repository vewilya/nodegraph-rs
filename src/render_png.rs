//! PNG output backend, built on tiny-skia + skrifa.
//!
//! Draws the same layout as render_svg.rs (identical Node.x/y/w/h, from
//! the same layout() call) directly as vector primitives - rounded
//! rects, stroked lines, filled arrowhead triangles, and glyph outlines
//! extracted straight from the embedded font - rather than going through
//! an SVG rasterizer. Keeps SVG and PNG output in sync deliberately,
//! since both consume layout.rs and text_metrics.rs.
//!
//! NOTE: this file was written against the tiny-skia / skrifa APIs
//! as documented up to early 2026 training data, but was NOT compiled in
//! the environment that generated it (no Rust toolchain / network there).
//! If method names have shifted in the versions Cargo resolves, the
//! fixes should be local to this file - check docs.rs for the exact
//! `tiny_skia::Pixmap` / `PathBuilder` signatures if `cargo build` flags
//! anything here.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::geometry::edge_points;
use crate::layout::{
    comment_text_positions, header_positions, layout, text_block_line_centers,
    COMMENT_HEADING_SIZE, COMMENT_LINE_GAP, COMMENT_SUBTEXT_SIZE, EDGE_LABEL_LINE_H,
    HEADER_SUBTITLE_SIZE, HEADER_TITLE_SIZE, NODE_SUBTITLE_LINE_H, NODE_TITLE_LINE_H,
    SUBTITLE_SIZE, TITLE_SIZE,
};
use crate::model::{Background, Graph};
use crate::text_metrics::{line_count, max_line_width, text_width, Fonts};
use crate::theme::{get_theme, hex_to_rgb, Theme};

const ARROW_LEN: f32 = 9.0;
const ARROW_WIDTH: f32 = 6.0;
const EDGE_LABEL_PAD_X: f32 = 6.0;
const EDGE_LABEL_PAD_Y: f32 = 3.0;

fn color(hex: &str) -> Color {
    let (r, g, b) = hex_to_rgb(hex);
    Color::from_rgba8(r, g, b, 255)
}

fn solid_paint(hex: &str) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(hex));
    p.anti_alias = true;
    p
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn arrow_path(x: f32, y: f32, angle: f32) -> Option<tiny_skia::Path> {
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
    let mut pb = PathBuilder::new();
    pb.move_to(tip.0, tip.1);
    pb.line_to(p1.0, p1.1);
    pb.line_to(p2.0, p2.1);
    pb.close();
    pb.finish()
}

/// Extracts a single glyph's outline in font design units (y-up, origin
/// at the glyph's own baseline/left-sidebearing).
struct GlyphOutline {
    pb: PathBuilder,
}

impl OutlinePen for GlyphOutline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// Draws a single line of `text` centered at (center_x, center_y) in
/// `face` at `size` px, in canvas-pixel space (i.e. before
/// `page_transform` is applied).
fn draw_text(
    pixmap: &mut Pixmap,
    face: &FontRef,
    text: &str,
    center_x: f32,
    center_y: f32,
    size: f32,
    hex_color: &str,
    page_transform: Transform,
) {
    // Unscaled = design units, scaled to px here with the same arithmetic
    // text_metrics uses, so drawn glyphs land exactly inside measured boxes.
    let unscaled = (Size::unscaled(), LocationRef::default());
    let metrics = face.metrics(unscaled.0, unscaled.1);
    let scale = size / metrics.units_per_em as f32;
    let total_w = text_width(face, text, size);

    let ascent = metrics.ascent * scale;
    let descent = metrics.descent * scale;
    let baseline_y = center_y + (ascent + descent) / 2.0;

    let paint = solid_paint(hex_color);
    let mut pen_x = center_x - total_w / 2.0;

    let charmap = face.charmap();
    let advances = face.glyph_metrics(unscaled.0, unscaled.1);
    let outlines = face.outline_glyphs();

    for c in text.chars() {
        let Some(gid) = charmap.map(c) else {
            continue;
        };
        let advance = advances.advance_width(gid).unwrap_or(0.0) * scale;

        let mut outline = GlyphOutline { pb: PathBuilder::new() };
        let drawn = outlines
            .get(gid)
            .map(|glyph| glyph.draw(DrawSettings::unhinted(unscaled.0, unscaled.1), &mut outline));
        if matches!(drawn, Some(Ok(_))) {
            if let Some(path) = outline.pb.finish() {
                let transform = Transform::from_row(scale, 0.0, 0.0, -scale, pen_x, baseline_y)
                    .post_concat(page_transform);
                pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
            }
        }
        pen_x += advance;
    }
}

/// Draws one line per `\n`-separated line in `text`, paired with its
/// precomputed y-center from `ys` (see `text_block_line_centers`).
/// `anchor` is "middle" (x is the center), "end" (x is the right edge,
/// text grows left) or "start" (x is the left edge, text grows right).
#[allow(clippy::too_many_arguments)]
fn draw_lines(
    pixmap: &mut Pixmap,
    face: &FontRef,
    text: &str,
    ys: &[f32],
    x: f32,
    anchor: &str,
    size: f32,
    hex_color: &str,
    page_transform: Transform,
) {
    for (line, y) in text.split('\n').zip(ys) {
        let cx = match anchor {
            "end" => x - text_width(face, line, size) / 2.0,
            "start" => x + text_width(face, line, size) / 2.0,
            _ => x,
        };
        draw_text(pixmap, face, line, cx, *y, size, hex_color, page_transform);
    }
}

/// Renders `graph` to a PNG at `path`. `scale` multiplies the pixel
/// dimensions (and every stroke/font size along with them) versus the
/// layout's logical size - e.g. `Some(2.0)` for a retina-density export.
/// `None`/`Some(1.0)` renders at 1 physical pixel per logical px, same as
/// `render_svg`'s viewBox.
pub fn render_png(
    graph: &mut Graph,
    fonts: &Fonts,
    path: &str,
    theme_override: Option<&str>,
    transparent_override: Option<bool>,
    scale: Option<f32>,
) -> Result<(), String> {
    let scale = scale.unwrap_or(1.0);
    if !(scale > 0.0) {
        return Err(format!("scale must be positive, got {scale}"));
    }

    let theme_name = theme_override.unwrap_or(&graph.theme);
    let theme: &Theme = get_theme(theme_name).ok_or_else(|| format!("unknown theme '{theme_name}'"))?;
    let lay = layout(graph, fonts);
    let page_transform = Transform::from_scale(scale, scale);

    let mut pixmap = Pixmap::new(
        (lay.canvas_w * scale).round() as u32,
        (lay.canvas_h * scale).round() as u32,
    )
    .ok_or_else(|| "canvas dimensions must be non-zero".to_string())?;

    let is_transparent = transparent_override
        .unwrap_or(matches!(graph.bg, Background::Transparent));
    if !is_transparent {
        let bg_hex = match &graph.bg {
            Background::Hex(hex) => hex.as_str(),
            _ => theme.page_bg,
        };
        pixmap.fill(color(bg_hex));
    }

    // Comment divider lines stop at content_y0 so they don't run up
    // through the header title/subtitle.
    let line_stroke_paint = solid_paint(theme.node_stroke);
    let mut divider_stroke = Stroke::default();
    divider_stroke.width = 1.0;
    for line_x in [lay.comment_left_x, lay.comment_right_x].into_iter().flatten() {
        let mut pb = PathBuilder::new();
        pb.move_to(line_x, lay.content_y0);
        pb.line_to(line_x, lay.canvas_h);
        if let Some(divider_path) = pb.finish() {
            pixmap.stroke_path(&divider_path, &line_stroke_paint, &divider_stroke, page_transform, None);
        }
    }

    // Header title/subtitle are centered over the diagram's own content
    // area (content_x0..content_x1), not the full canvas - which may be
    // wider than the diagram due to comment margins on one or both sides.
    let header_cx = (lay.content_x0 + lay.content_x1) / 2.0;
    let (title_ys, subtitle_ys) = header_positions(graph);
    if let Some(title) = &graph.title {
        draw_lines(&mut pixmap, &fonts.bold, title, &title_ys, header_cx, "middle", HEADER_TITLE_SIZE, theme.title_text, page_transform);
    }
    if let Some(subtitle) = &graph.subtitle {
        draw_lines(&mut pixmap, &fonts.regular, subtitle, &subtitle_ys, header_cx, "middle", HEADER_SUBTITLE_SIZE, theme.subtitle_text, page_transform);
    }

    let line_paint = solid_paint(theme.line_color);
    let mut stroke = Stroke::default();
    stroke.width = 1.5;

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
        let mut pb = PathBuilder::new();
        pb.move_to(lx1, ly1);
        pb.line_to(lx2, ly2);
        if let Some(line_path) = pb.finish() {
            pixmap.stroke_path(&line_path, &line_paint, &stroke, page_transform, None);
        }

        if e.arrow {
            if let Some(head) = arrow_path(x2, y2, angle) {
                pixmap.fill_path(&head, &line_paint, FillRule::Winding, page_transform, None);
            }
        }
        if e.bidirectional {
            if let Some(head) = arrow_path(x1, y1, angle + std::f32::consts::PI) {
                pixmap.fill_path(&head, &line_paint, FillRule::Winding, page_transform, None);
            }
        }
        if let Some(label) = &e.label {
            let mx = (x1 + x2) / 2.0 + e.label_dx;
            let my = (y1 + y2) / 2.0 - 6.0 + e.label_dy;
            let lines = line_count(label);
            let box_w = max_line_width(&fonts.regular, label, SUBTITLE_SIZE) + 2.0 * EDGE_LABEL_PAD_X;
            let box_h = lines as f32 * EDGE_LABEL_LINE_H + 2.0 * EDGE_LABEL_PAD_Y;
            if let Some(box_path) = rounded_rect_path(mx - box_w / 2.0, my - box_h / 2.0, box_w, box_h, 3.0) {
                pixmap.fill_path(&box_path, &solid_paint(theme.page_bg), FillRule::Winding, page_transform, None);
                let mut label_box_stroke = Stroke::default();
                label_box_stroke.width = 1.0;
                pixmap.stroke_path(&box_path, &solid_paint(theme.node_stroke), &label_box_stroke, page_transform, None);
            }
            let (label_ys, _) = text_block_line_centers(lines, EDGE_LABEL_LINE_H, 0, 0.0, my);
            draw_lines(&mut pixmap, &fonts.regular, label, &label_ys, mx, "middle", SUBTITLE_SIZE, theme.title_text, page_transform);
        }
    }

    let mut border_stroke = Stroke::default();
    border_stroke.width = 1.0;

    for id in &graph.order {
        let node = &graph.nodes[id];
        let (fill_hex, stroke_hex) = theme.node_color(node.color);
        if let Some(rect) = rounded_rect_path(node.x, node.y, node.w, node.h, 8.0) {
            pixmap.fill_path(&rect, &solid_paint(fill_hex), FillRule::Winding, page_transform, None);
            pixmap.stroke_path(&rect, &solid_paint(stroke_hex), &border_stroke, page_transform, None);
        }
        let cx = node.x + node.w / 2.0;
        let comment_cy = node.y + node.h / 2.0;
        let comment_color = theme.node_color(node.color).1;
        if let (Some(comment), Some(line_x)) = (&node.comment_left, lay.comment_left_x) {
            let (heading_ys, subtext_ys) = comment_text_positions(comment, comment_cy);
            let edge_x = line_x - COMMENT_LINE_GAP;
            draw_lines(&mut pixmap, &fonts.bold, &comment.heading, &heading_ys, edge_x, "end", COMMENT_HEADING_SIZE, comment_color, page_transform);
            if let Some(subtext) = &comment.subtext {
                draw_lines(&mut pixmap, &fonts.regular, subtext, &subtext_ys, edge_x, "end", COMMENT_SUBTEXT_SIZE, comment_color, page_transform);
            }
        }
        if let (Some(comment), Some(line_x)) = (&node.comment_right, lay.comment_right_x) {
            let (heading_ys, subtext_ys) = comment_text_positions(comment, comment_cy);
            let edge_x = line_x + COMMENT_LINE_GAP;
            draw_lines(&mut pixmap, &fonts.bold, &comment.heading, &heading_ys, edge_x, "start", COMMENT_HEADING_SIZE, comment_color, page_transform);
            if let Some(subtext) = &comment.subtext {
                draw_lines(&mut pixmap, &fonts.regular, subtext, &subtext_ys, edge_x, "start", COMMENT_SUBTEXT_SIZE, comment_color, page_transform);
            }
        }

        let title_lines = line_count(&node.title);
        let sub_lines = node.subtitle.as_deref().map(line_count).unwrap_or(0);
        let (node_title_ys, node_sub_ys) =
            text_block_line_centers(title_lines, NODE_TITLE_LINE_H, sub_lines, NODE_SUBTITLE_LINE_H, node.y + node.h / 2.0);
        draw_lines(&mut pixmap, &fonts.bold, &node.title, &node_title_ys, cx, "middle", TITLE_SIZE, theme.title_text, page_transform);
        if let Some(subtitle) = &node.subtitle {
            draw_lines(&mut pixmap, &fonts.regular, subtitle, &node_sub_ys, cx, "middle", SUBTITLE_SIZE, theme.subtitle_text, page_transform);
        }
    }

    pixmap.save_png(path).map_err(|e| e.to_string())
}
