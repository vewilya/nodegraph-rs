//! Simple layered (Sugiyama-style) layout for small node/edge diagrams.
//! Not a general graph-layout engine - tuned for the 2-8 node pipeline
//! and flow diagrams this library targets. Nodes are ranked by longest
//! path from a source; siblings within a rank are stacked along the
//! cross axis; edges are drawn as straight lines between box edges.

use std::collections::BTreeMap;

use crate::model::{Comment, Direction, Graph, Node};
use crate::text_metrics::{line_count, max_line_width, Fonts};

pub const TITLE_SIZE: f32 = 14.0;
pub const SUBTITLE_SIZE: f32 = 12.0;
const PAD_X: f32 = 20.0;
const NODE_PAD_Y: f32 = 13.0;
pub const NODE_TITLE_LINE_H: f32 = 18.0;
pub const NODE_SUBTITLE_LINE_H: f32 = 12.0;
const GAP_MAIN: f32 = 70.0;
const GAP_CROSS: f32 = 24.0;
const MARGIN: f32 = 40.0;

// Edge labels: same `SUBTITLE_SIZE` text as before, but now the box/label
// can span multiple lines.
pub const EDGE_LABEL_LINE_H: f32 = 15.0;

// Diagram-level title/subtitle, drawn centered above the whole diagram
// regardless of flow direction.
pub const HEADER_TITLE_SIZE: f32 = 20.0;
pub const HEADER_SUBTITLE_SIZE: f32 = 13.0;
const HEADER_TITLE_LINE_H: f32 = 28.0;
const HEADER_SUBTITLE_LINE_H: f32 = 18.0;
const HEADER_GAP: f32 = 20.0;

/// Centers a two-part text block - a top part with `top_lines` lines at
/// `top_line_h` each, and a bottom part with `bottom_lines` lines at
/// `bottom_line_h` each (either count may be 0, skipping that part) -
/// around `center_y`. Returns the y-center of every individual line, top
/// part first. Shared by node title/subtitle, the diagram header, and
/// margin comments so all three stack multi-line text the same way.
pub fn text_block_line_centers(
    top_lines: usize,
    top_line_h: f32,
    bottom_lines: usize,
    bottom_line_h: f32,
    center_y: f32,
) -> (Vec<f32>, Vec<f32>) {
    let total_h = top_lines as f32 * top_line_h + bottom_lines as f32 * bottom_line_h;
    let mut y = center_y - total_h / 2.0;
    let mut top = Vec::with_capacity(top_lines);
    for _ in 0..top_lines {
        top.push(y + top_line_h / 2.0);
        y += top_line_h;
    }
    let mut bottom = Vec::with_capacity(bottom_lines);
    for _ in 0..bottom_lines {
        bottom.push(y + bottom_line_h / 2.0);
        y += bottom_line_h;
    }
    (top, bottom)
}

fn header_content_height(graph: &Graph) -> f32 {
    let title_lines = graph.title.as_deref().map(line_count).unwrap_or(0);
    let subtitle_lines = graph.subtitle.as_deref().map(line_count).unwrap_or(0);
    title_lines as f32 * HEADER_TITLE_LINE_H + subtitle_lines as f32 * HEADER_SUBTITLE_LINE_H
}

/// Vertical centers for every line of the diagram title/subtitle text,
/// relative to the top of the canvas (empty when that line isn't present).
/// Renderers call this rather than recomputing offsets, so they stay in
/// sync with the space `layout()` reserved for the header.
pub fn header_positions(graph: &Graph) -> (Vec<f32>, Vec<f32>) {
    let title_lines = graph.title.as_deref().map(line_count).unwrap_or(0);
    let subtitle_lines = graph.subtitle.as_deref().map(line_count).unwrap_or(0);
    let content_h = header_content_height(graph);
    text_block_line_centers(title_lines, HEADER_TITLE_LINE_H, subtitle_lines, HEADER_SUBTITLE_LINE_H, content_h / 2.0)
}

// Margin annotations (`comment_left=`/`comment_right=`). Each side that has
// at least one comment gets its own column: a divider line, with comment
// text right/left-aligned against it (left column reads right-to-left
// into the line, right column left-to-right away from it) and vertically
// centered on the node it annotates. The divider only spans the diagram's
// own content area, not the header (see LayoutResult::content_y0).
pub const COMMENT_HEADING_SIZE: f32 = SUBTITLE_SIZE;
pub const COMMENT_SUBTEXT_SIZE: f32 = 10.5;
const COMMENT_HEADING_LINE_H: f32 = 14.0;
const COMMENT_SUBTEXT_LINE_H: f32 = 13.0;
pub const COMMENT_LINE_GAP: f32 = 12.0;
const COMMENT_OUTER_MARGIN: f32 = 16.0;

/// Widest line (heading or subtext) across all comments on the given side,
/// or `None` if no node has one there.
fn comment_column_width(fonts: &Fonts, graph: &Graph, comment: impl Fn(&Node) -> &Option<Comment>) -> Option<f32> {
    let mut any = false;
    let mut max_w = 0.0f32;
    for n in graph.nodes.values() {
        if let Some(c) = comment(n) {
            any = true;
            max_w = max_w.max(max_line_width(&fonts.bold, &c.heading, COMMENT_HEADING_SIZE));
            if let Some(sub) = &c.subtext {
                max_w = max_w.max(max_line_width(&fonts.regular, sub, COMMENT_SUBTEXT_SIZE));
            }
        }
    }
    any.then_some(max_w)
}

/// Vertical centers for every line of a comment's heading and optional
/// subtext, centered as a pair around `center_y` (the commented node's own
/// vertical center).
pub fn comment_text_positions(comment: &Comment, center_y: f32) -> (Vec<f32>, Vec<f32>) {
    let heading_lines = line_count(&comment.heading);
    let subtext_lines = comment.subtext.as_deref().map(line_count).unwrap_or(0);
    text_block_line_centers(heading_lines, COMMENT_HEADING_LINE_H, subtext_lines, COMMENT_SUBTEXT_LINE_H, center_y)
}

pub struct LayoutResult {
    pub canvas_w: f32,
    pub canvas_h: f32,
    // Divider line x position for each side, only present when at least
    // one node has a comment on that side. Comment text sits
    // `COMMENT_LINE_GAP` px to either side of the line: right-aligned
    // ending at `comment_left_x - COMMENT_LINE_GAP`, or left-aligned
    // starting at `comment_right_x + COMMENT_LINE_GAP`.
    pub comment_left_x: Option<f32>,
    pub comment_right_x: Option<f32>,
    // Bounds of the diagram's own content area (nodes/edges), excluding
    // any comment margins and the header: x0/x1 are the left/right edges,
    // y0 is the top edge (below the header, 0 if there's no header).
    // Renderers use x0/x1 to center the header title/subtitle over the
    // diagram rather than the full canvas (which may be wider due to
    // comment margins), and y0 as the comment divider lines' top end, so
    // they don't run up through the header.
    pub content_x0: f32,
    pub content_x1: f32,
    pub content_y0: f32,
}

fn compute_ranks(graph: &Graph) -> std::collections::HashMap<String, usize> {
    let mut incoming: std::collections::HashMap<String, Vec<String>> = graph
        .order
        .iter()
        .map(|id| (id.clone(), Vec::new()))
        .collect();
    for e in &graph.edges {
        incoming.get_mut(&e.target).unwrap().push(e.source.clone());
    }

    let mut rank: std::collections::HashMap<String, usize> =
        graph.order.iter().map(|id| (id.clone(), 0)).collect();

    // Sources: nodes with no incoming edge; if there are none (e.g. a
    // cycle), fall back to the first node so layout still produces
    // *something* rather than failing outright.
    let has_source = graph
        .order
        .iter()
        .any(|id| incoming.get(id).map(|v| v.is_empty()).unwrap_or(true));
    if !has_source {
        // nothing to seed beyond the default rank 0 already assigned
    }

    for _ in 0..=graph.order.len() {
        let mut changed = false;
        for e in &graph.edges {
            let candidate = rank[&e.source] + 1;
            if candidate > rank[&e.target] {
                rank.insert(e.target.clone(), candidate);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    rank
}

fn size_node(fonts: &Fonts, title: &str, subtitle: Option<&str>) -> (f32, f32) {
    let title_w = max_line_width(&fonts.bold, title, TITLE_SIZE);
    let title_lines = line_count(title) as f32;
    match subtitle {
        Some(sub) => {
            let sub_w = max_line_width(&fonts.regular, sub, SUBTITLE_SIZE);
            let sub_lines = line_count(sub) as f32;
            let h = 2.0 * NODE_PAD_Y + title_lines * NODE_TITLE_LINE_H + sub_lines * NODE_SUBTITLE_LINE_H;
            (title_w.max(sub_w) + 2.0 * PAD_X, h)
        }
        None => {
            let h = 2.0 * NODE_PAD_Y + title_lines * NODE_TITLE_LINE_H;
            (title_w + 2.0 * PAD_X, h)
        }
    }
}

pub fn layout(graph: &mut Graph, fonts: &Fonts) -> LayoutResult {
    let ranks = compute_ranks(graph);

    // Size and rank every node first (needs only read access to
    // title/subtitle, so clone them out before taking &mut).
    for id in graph.order.clone() {
        let (title, subtitle) = {
            let n = &graph.nodes[&id];
            (n.title.clone(), n.subtitle.clone())
        };
        let (w, h) = size_node(fonts, &title, subtitle.as_deref());
        let n = graph.nodes.get_mut(&id).unwrap();
        n.rank = ranks[&id];
        n.w = w;
        n.h = h;
    }

    // Group node ids by rank, preserving insertion order within a rank
    // (graph.order is already in source-text order).
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for id in &graph.order {
        groups.entry(graph.nodes[id].rank).or_default().push(id.clone());
    }

    let horizontal = graph.direction.is_horizontal();

    let rank_extent: BTreeMap<usize, f32> = groups
        .iter()
        .map(|(r, ids)| {
            let ext = ids
                .iter()
                .map(|id| {
                    let n = &graph.nodes[id];
                    if horizontal {
                        n.w
                    } else {
                        n.h
                    }
                })
                .fold(0.0_f32, f32::max);
            (*r, ext)
        })
        .collect();

    let mut main_offset: BTreeMap<usize, f32> = BTreeMap::new();
    let mut cursor = MARGIN;
    for (r, extent) in &rank_extent {
        main_offset.insert(*r, cursor);
        cursor += extent + GAP_MAIN;
    }
    let main_extent_total = cursor - GAP_MAIN + MARGIN;

    let cross_len: BTreeMap<usize, f32> = groups
        .iter()
        .map(|(r, ids)| {
            let cross_dim_sum: f32 = ids
                .iter()
                .map(|id| {
                    let n = &graph.nodes[id];
                    if horizontal {
                        n.h
                    } else {
                        n.w
                    }
                })
                .sum();
            let total = cross_dim_sum + GAP_CROSS * (ids.len().saturating_sub(1)) as f32;
            (*r, total)
        })
        .collect();
    let max_cross = cross_len.values().cloned().fold(0.0_f32, f32::max);

    for (r, ids) in &groups {
        let start = MARGIN + (max_cross - cross_len[r]) / 2.0;
        let mut pos = start;
        for id in ids {
            let n = graph.nodes.get_mut(id).unwrap();
            if horizontal {
                n.y = pos;
                n.x = main_offset[r];
                pos += n.h + GAP_CROSS;
            } else {
                n.x = pos;
                n.y = main_offset[r];
                pos += n.w + GAP_CROSS;
            }
        }
    }

    let canvas_main = main_extent_total;
    let canvas_cross = max_cross + 2.0 * MARGIN;

    match graph.direction {
        Direction::Left => {
            let max_x = graph
                .nodes
                .values()
                .map(|n| n.x + n.w)
                .fold(0.0_f32, f32::max);
            for n in graph.nodes.values_mut() {
                n.x = max_x - (n.x - MARGIN) - n.w;
            }
        }
        Direction::Up => {
            let max_y = graph
                .nodes
                .values()
                .map(|n| n.y + n.h)
                .fold(0.0_f32, f32::max);
            for n in graph.nodes.values_mut() {
                n.y = max_y - (n.y - MARGIN) - n.h;
            }
        }
        _ => {}
    }

    let (mut canvas_w, mut canvas_h) = if horizontal {
        (canvas_main, canvas_cross)
    } else {
        (canvas_cross, canvas_main)
    };

    // Diagram title/subtitle header. If the header text is wider than the
    // diagram itself, widen the canvas and re-center the diagram's nodes
    // under it, so title and content share a center rather than the title
    // sitting over blank space.
    let mut content_y0 = 0.0;
    let content_h = header_content_height(graph);
    if content_h > 0.0 {
        let header_h = content_h + HEADER_GAP;
        for n in graph.nodes.values_mut() {
            n.y += header_h;
        }
        canvas_h += header_h;
        content_y0 = header_h;

        let title_w = graph
            .title
            .as_deref()
            .map(|t| max_line_width(&fonts.bold, t, HEADER_TITLE_SIZE))
            .unwrap_or(0.0);
        let subtitle_w = graph
            .subtitle
            .as_deref()
            .map(|s| max_line_width(&fonts.regular, s, HEADER_SUBTITLE_SIZE))
            .unwrap_or(0.0);
        let needed_w = title_w.max(subtitle_w) + 2.0 * MARGIN;
        if needed_w > canvas_w {
            let extra = needed_w - canvas_w;
            for n in graph.nodes.values_mut() {
                n.x += extra / 2.0;
            }
            canvas_w = needed_w;
        }
    }

    // Comment columns: widen the canvas for whichever side(s) have at
    // least one `comment_left=`/`comment_right=`, shifting existing
    // content right to make room on the left. content_x0/x1 mark the
    // diagram's own left/right edges, excluding these margins, so the
    // header can stay centered on the diagram rather than the full page.
    let mut content_x0 = 0.0;
    let comment_left_x = comment_column_width(fonts, graph, |n| &n.comment_left).map(|w| {
        let block_w = COMMENT_OUTER_MARGIN + w + 2.0 * COMMENT_LINE_GAP;
        for n in graph.nodes.values_mut() {
            n.x += block_w;
        }
        canvas_w += block_w;
        content_x0 = block_w;
        COMMENT_OUTER_MARGIN + w + COMMENT_LINE_GAP
    });

    let content_x1 = canvas_w;

    let comment_right_x = comment_column_width(fonts, graph, |n| &n.comment_right).map(|w| {
        let line_x = canvas_w + COMMENT_LINE_GAP;
        canvas_w += 2.0 * COMMENT_LINE_GAP + w + COMMENT_OUTER_MARGIN;
        line_x
    });

    // Manual per-node `offset=dx,dy`/`side=` nudges, applied last so they
    // move a node (and the edges attached to it) without disturbing
    // automatic spacing. Not accounted for in canvas sizing - large
    // offsets can push a node outside the canvas margin.
    for n in graph.nodes.values_mut() {
        n.x += n.dx;
        n.y += n.dy;
    }

    LayoutResult {
        canvas_w,
        canvas_h,
        comment_left_x,
        comment_right_x,
        content_x0,
        content_x1,
        content_y0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NodeAttrs;
    use crate::text_metrics::Fonts;

    fn chain_graph() -> Graph {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        g.add_node("b", "B", None, NodeAttrs::default());
        g.add_node("c", "C", None, NodeAttrs::default());
        g.add_edge("a", "b", None, true, false, (0.0, 0.0)).unwrap();
        g.add_edge("b", "c", None, true, false, (0.0, 0.0)).unwrap();
        g
    }

    #[test]
    fn compute_ranks_orders_a_simple_chain() {
        let ranks = compute_ranks(&chain_graph());
        assert_eq!(ranks["a"], 0);
        assert_eq!(ranks["b"], 1);
        assert_eq!(ranks["c"], 2);
    }

    #[test]
    fn compute_ranks_uses_the_longest_path_on_fan_in() {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        g.add_node("b", "B", None, NodeAttrs::default());
        g.add_node("c", "C", None, NodeAttrs::default());
        // c is reachable directly from a (length 1) and via b (length 2);
        // longest-path ranking should place it clear of b's row.
        g.add_edge("a", "c", None, true, false, (0.0, 0.0)).unwrap();
        g.add_edge("a", "b", None, true, false, (0.0, 0.0)).unwrap();
        g.add_edge("b", "c", None, true, false, (0.0, 0.0)).unwrap();
        let ranks = compute_ranks(&g);
        assert_eq!(ranks["a"], 0);
        assert_eq!(ranks["b"], 1);
        assert_eq!(ranks["c"], 2);
    }

    #[test]
    fn compute_ranks_terminates_on_a_cycle() {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        g.add_node("b", "B", None, NodeAttrs::default());
        g.add_edge("a", "b", None, true, false, (0.0, 0.0)).unwrap();
        g.add_edge("b", "a", None, true, false, (0.0, 0.0)).unwrap();
        // The bound is graph.order.len() passes; this call returning at all
        // (rather than hanging) is the property under test.
        let ranks = compute_ranks(&g);
        assert!(ranks.contains_key("a") && ranks.contains_key("b"));
    }

    #[test]
    fn layout_sizes_and_positions_nodes_along_the_main_axis() {
        let fonts = Fonts::load().unwrap();
        let mut g = chain_graph();
        let lay = layout(&mut g, &fonts);
        assert!(lay.canvas_w > 0.0 && lay.canvas_h > 0.0);
        // Default direction is Right, so rank advances along x.
        assert!(g.nodes["a"].x < g.nodes["b"].x);
        assert!(g.nodes["b"].x < g.nodes["c"].x);
        for id in &g.order {
            let n = &g.nodes[id];
            assert!(n.w > 0.0 && n.h > 0.0);
        }
    }

    #[test]
    fn layout_handles_an_empty_graph_without_panicking() {
        let fonts = Fonts::load().unwrap();
        let mut g = Graph::new();
        let lay = layout(&mut g, &fonts);
        assert!(lay.canvas_w > 0.0 && lay.canvas_h > 0.0);
    }

    #[test]
    fn text_block_line_centers_centers_around_the_given_y() {
        let (top, bottom) = text_block_line_centers(2, 10.0, 1, 8.0, 100.0);
        assert_eq!(top, vec![91.0, 101.0]);
        assert_eq!(bottom, vec![110.0]);
    }
}
