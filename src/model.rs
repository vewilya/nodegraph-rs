//! Core data model: nodes, edges, and the graph container.

/// A margin annotation: a bold heading with an optional regular-weight
/// subtext line below it, from `comment_left="Heading" / "Subtext"` (the
/// `/ "Subtext"` part is optional, same shape as a Node's own
/// title/subtitle). Rendered in the commented node's own color - see
/// Theme::node_color.
#[derive(Debug, Clone)]
pub struct Comment {
    pub heading: String,
    pub subtext: Option<String>,
}

/// Optional per-node attributes beyond id/title/subtitle, bundled up so
/// `Graph::add_node` doesn't grow a new positional parameter every time the
/// text DSL gains another `node` line option.
#[derive(Debug, Clone, Default)]
pub struct NodeAttrs {
    // 1..=3 selects one of the theme's alternate (fill, stroke) pairs, for
    // tagging nodes as belonging to different layers/groups; None/0 is the
    // theme's default node color. See Theme::node_color.
    pub color: Option<u8>,
    // Manual pixel nudge from `offset=dx,dy`/`side=` (+dx right, +dy down),
    // applied by layout::layout() after automatic positioning.
    pub offset: (f32, f32),
    // Margin annotation from `comment_left=`/`comment_right=`, drawn
    // outside the diagram, vertically centered on the node - see
    // layout::comment_columns.
    pub comment_left: Option<Comment>,
    pub comment_right: Option<Comment>,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub color: Option<u8>,
    pub dx: f32,
    pub dy: f32,
    pub comment_left: Option<Comment>,
    pub comment_right: Option<Comment>,

    // Filled in by layout::compute()
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rank: usize,
}

impl Node {
    fn new(id: &str, title: &str, subtitle: Option<&str>, attrs: NodeAttrs) -> Self {
        Node {
            id: id.to_string(),
            title: title.to_string(),
            subtitle: subtitle.map(|s| s.to_string()),
            color: attrs.color,
            dx: attrs.offset.0,
            dy: attrs.offset.1,
            comment_left: attrs.comment_left,
            comment_right: attrs.comment_right,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            rank: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub arrow: bool,
    pub bidirectional: bool,
    // Manual pixel nudge for the label box/text from `offset=dx,dy` on the
    // edge line (+dx right, +dy down); (0, 0) when unset.
    pub label_dx: f32,
    pub label_dy: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Right,
    Left,
    Down,
    Up,
}

impl Direction {
    pub fn from_str(s: &str) -> Option<Direction> {
        match s {
            "right" => Some(Direction::Right),
            "left" => Some(Direction::Left),
            "down" => Some(Direction::Down),
            "up" => Some(Direction::Up),
            _ => None,
        }
    }

    pub fn is_horizontal(&self) -> bool {
        matches!(self, Direction::Right | Direction::Left)
    }
}

#[derive(Debug, Clone)]
pub enum Background {
    Theme,
    Transparent,
    Hex(String),
}

pub struct Graph {
    pub theme: String,
    pub direction: Direction,
    pub bg: Background,
    // Diagram-level heading, drawn centered above the diagram - distinct
    // from a Node's own title/subtitle.
    pub title: Option<String>,
    pub subtitle: Option<String>,
    // Node insertion order matters for tie-breaking within a rank, so we
    // keep both a lookup map and an explicit order vector.
    pub nodes: std::collections::HashMap<String, Node>,
    pub order: Vec<String>,
    pub edges: Vec<Edge>,
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            theme: "kraft".to_string(),
            direction: Direction::Right,
            bg: Background::Theme,
            title: None,
            subtitle: None,
            nodes: std::collections::HashMap::new(),
            order: Vec::new(),
            edges: Vec::new(),
        }
    }
}

impl Graph {
    pub fn new() -> Self {
        Graph::default()
    }

    pub fn add_node(&mut self, id: &str, title: &str, subtitle: Option<&str>, attrs: NodeAttrs) {
        if !self.nodes.contains_key(id) {
            self.order.push(id.to_string());
        }
        self.nodes
            .insert(id.to_string(), Node::new(id, title, subtitle, attrs));
    }

    pub fn add_edge(
        &mut self,
        source: &str,
        target: &str,
        label: Option<&str>,
        arrow: bool,
        bidirectional: bool,
        label_offset: (f32, f32),
    ) -> Result<(), String> {
        if !self.nodes.contains_key(source) {
            return Err(format!("edge references unknown node '{source}'"));
        }
        if !self.nodes.contains_key(target) {
            return Err(format!("edge references unknown node '{target}'"));
        }
        self.edges.push(Edge {
            source: source.to_string(),
            target: target.to_string(),
            label: label.map(|s| s.to_string()),
            arrow,
            bidirectional,
            label_dx: label_offset.0,
            label_dy: label_offset.1,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_node_registers_order_once_and_last_write_wins() {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        g.add_node("b", "B", None, NodeAttrs::default());
        g.add_node("a", "A2", Some("sub"), NodeAttrs::default());
        assert_eq!(g.order, vec!["a", "b"]);
        assert_eq!(g.nodes["a"].title, "A2");
        assert_eq!(g.nodes["a"].subtitle.as_deref(), Some("sub"));
    }

    #[test]
    fn add_edge_rejects_unknown_endpoints() {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        assert!(g.add_edge("a", "missing", None, true, false, (0.0, 0.0)).is_err());
        assert!(g.add_edge("missing", "a", None, true, false, (0.0, 0.0)).is_err());
    }

    #[test]
    fn add_edge_succeeds_between_known_nodes() {
        let mut g = Graph::new();
        g.add_node("a", "A", None, NodeAttrs::default());
        g.add_node("b", "B", None, NodeAttrs::default());
        g.add_edge("a", "b", Some("lbl"), true, false, (1.0, 2.0)).unwrap();
        assert_eq!(g.edges.len(), 1);
        assert_eq!(g.edges[0].label.as_deref(), Some("lbl"));
        assert_eq!((g.edges[0].label_dx, g.edges[0].label_dy), (1.0, 2.0));
    }

    #[test]
    fn direction_from_str_recognizes_all_four_and_rejects_others() {
        assert_eq!(Direction::from_str("right"), Some(Direction::Right));
        assert_eq!(Direction::from_str("left"), Some(Direction::Left));
        assert_eq!(Direction::from_str("up"), Some(Direction::Up));
        assert_eq!(Direction::from_str("down"), Some(Direction::Down));
        assert_eq!(Direction::from_str("diagonal"), None);
    }
}
