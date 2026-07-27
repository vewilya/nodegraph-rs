//! Tiny text DSL for describing node/edge diagrams. See README for the
//! full grammar. No regex dependency - the grammar is simple enough to
//! hand-parse line by line.
//!
//! theme: kraft
//! direction: right
//! bg: transparent
//! title: Signal Chain Overview
//! subtitle: v2 mastering chain
//!
//! node measurement "Measurement"
//! node eq "Parametric EQ" / "apply filters" offset=10,-6
//! node note "Note" side=right           (visually right of its own spot)
//! node amp  "Amp" comment_left="Analog front end" / "see rev B schematic"
//!
//! measurement -> eq : "coefficients" offset=0,-8
//! a -- b        (plain line, no arrowhead)
//! a <-> b       (bidirectional arrow)
//! offset=dx,dy  optional pixel nudge (+dx right, +dy down) on a node or
//!               an edge's label, applied after layout - see README.
//! side=D[:n]    node-only shorthand for offset= in one of the 4 page-
//!               relative directions (left/right/up/down, independent of
//!               `direction:`), n px (default 100) - see README.
//! comment_left="Heading" / "Subtext", comment_right=same
//!               node-only margin annotation (the `/ "Subtext"` part is
//!               optional, same shape as a node's own title/subtitle),
//!               drawn outside the diagram in the node's own color and
//!               vertically centered on it; a divider line is drawn
//!               automatically on any side that has at least one comment -
//!               see README and layout::comment_columns.
//! \n            inside any quoted string ("Title", "Subtitle", a label,
//!               a comment), inserts a line break - see README.

use crate::model::{Background, Comment, Direction, Graph, NodeAttrs};

pub fn parse(text: &str) -> Result<Graph, String> {
    let mut graph = Graph::new();

    for (lineno, raw) in text.lines().enumerate() {
        let line_no = lineno + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }

        if let Some(rest) = line.strip_prefix("theme:") {
            graph.theme = rest.trim().to_string();
            continue;
        }
        if let Some(rest) = line.strip_prefix("direction:") {
            let value = rest.trim();
            graph.direction = Direction::from_str(value)
                .ok_or_else(|| format!("line {line_no}: invalid direction '{value}'"))?;
            continue;
        }
        if let Some(rest) = line.strip_prefix("bg:") {
            let value = rest.trim();
            graph.bg = match value {
                "theme" => Background::Theme,
                "transparent" => Background::Transparent,
                hex if is_valid_hex_color(hex) => Background::Hex(hex.to_string()),
                other => {
                    return Err(format!(
                        "line {line_no}: invalid bg '{other}', expected 'theme', 'transparent', or a hex color like '#RRGGBB'"
                    ))
                }
            };
            continue;
        }
        if let Some(rest) = line.strip_prefix("title:") {
            graph.title = Some(rest.trim().to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("subtitle:") {
            graph.subtitle = Some(rest.trim().to_string());
            continue;
        }

        if let Some(rest) = line.strip_prefix("node ") {
            let (id, title, subtitle, attrs) = parse_node(rest)
                .ok_or_else(|| format!("line {line_no}: could not parse node: '{raw}'"))?;
            graph.add_node(&id, &title, subtitle.as_deref(), attrs);
            continue;
        }

        if let Some((a, op, b, label, label_offset)) = parse_edge(line) {
            graph
                .add_edge(&a, &b, label.as_deref(), op != "--", op == "<->", label_offset)
                .map_err(|e| format!("line {line_no}: {e}"))?;
            continue;
        }

        return Err(format!("line {line_no}: could not parse '{raw}'"));
    }

    Ok(graph)
}

/// True if `s` is a well-formed `#RRGGBB` (or `RRGGBB`) hex color - the
/// only shape `theme::hex_to_rgb` and the SVG/PNG renderers accept for a
/// `bg:` value. Rejecting anything else here (rather than at render time)
/// keeps malformed or adversarial `bg:` text out of `Background::Hex`
/// entirely, so it can never reach an unescaped SVG attribute or a fixed-
/// width byte slice.
fn is_valid_hex_color(s: &str) -> bool {
    let h = s.strip_prefix('#').unwrap_or(s);
    h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(idx) => &line[..idx],
        None => line,
    }
}

/// Default pixel distance for `side=D` when no `:n` override is given -
/// enough to clear a typical node box and the usual inter-rank gap.
const SIDE_DEFAULT_DISTANCE: f32 = 100.0;

/// Parses the remainder of a `node` line: `id "Title"`, optionally followed
/// by `/ "Subtitle"`, then any of `color=N` (N in 1..=3, selecting one of
/// the theme's alternate node colors - see Theme::node_color), `offset=dx,dy`,
/// `side=left|right|up|down[:n]` (both pixel nudges applied after layout)
/// and `comment_left="..."`/`comment_right="..."` (margin annotations), in
/// any order. `offset=` and `side=` compose additively if both are given.
fn parse_node(rest: &str) -> Option<(String, String, Option<String>, NodeAttrs)> {
    let rest = rest.trim_start();
    let id_end = rest.find(char::is_whitespace)?;
    let id = rest[..id_end].to_string();
    let after_id = rest[id_end..].trim_start();

    let (title, after_title) = extract_quoted(after_id)?;
    let after_title = after_title.trim_start();

    let (subtitle, after_subtitle) = if let Some(after_slash) = after_title.strip_prefix('/') {
        let (sub, rest) = extract_quoted(after_slash.trim_start())?;
        (Some(sub), rest.trim_start())
    } else {
        (None, after_title)
    };

    let mut attrs = NodeAttrs::default();
    let mut rest = after_subtitle;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if let Some(spec) = rest.strip_prefix("color=") {
            let (tok, remainder) = split_token(spec);
            let n: u8 = tok.parse().ok()?;
            if !(1..=3).contains(&n) {
                return None;
            }
            attrs.color = Some(n);
            rest = remainder;
        } else if let Some(spec) = rest.strip_prefix("offset=") {
            let (tok, remainder) = split_token(spec);
            let (dx, dy) = parse_offset_value(tok)?;
            attrs.offset.0 += dx;
            attrs.offset.1 += dy;
            rest = remainder;
        } else if let Some(spec) = rest.strip_prefix("side=") {
            let (tok, remainder) = split_token(spec);
            let (dx, dy) = parse_side_value(tok)?;
            attrs.offset.0 += dx;
            attrs.offset.1 += dy;
            rest = remainder;
        } else if let Some(spec) = rest.strip_prefix("comment_left=") {
            let (comment, remainder) = parse_comment_value(spec)?;
            attrs.comment_left = Some(comment);
            rest = remainder;
        } else if let Some(spec) = rest.strip_prefix("comment_right=") {
            let (comment, remainder) = parse_comment_value(spec)?;
            attrs.comment_right = Some(comment);
            rest = remainder;
        } else {
            return None;
        }
    }

    Some((id, title, subtitle, attrs))
}

/// Parses a `comment_left=`/`comment_right=` value: `"Heading"`, optionally
/// followed by `/ "Subtext"` - same shape as a node's own title/subtitle.
fn parse_comment_value(spec: &str) -> Option<(Comment, &str)> {
    let (heading, after_heading) = extract_quoted(spec)?;
    let after_heading = after_heading.trim_start();
    let (subtext, remainder) = if let Some(after_slash) = after_heading.strip_prefix('/') {
        let (sub, rest) = extract_quoted(after_slash.trim_start())?;
        (Some(sub), rest)
    } else {
        (None, after_heading)
    };
    Some((Comment { heading, subtext }, remainder))
}

/// Splits `s` at the next whitespace boundary into (token, remainder), for
/// scanning space-separated `key=value` tokens whose value has no spaces.
fn split_token(s: &str) -> (&str, &str) {
    match s.find(char::is_whitespace) {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

/// Parses a `side=D` or `side=D:n` token value (D one of left/right/up/down,
/// n an optional pixel distance) into a (dx, dy) offset - page-relative, so
/// "left" always means visually left regardless of `direction:`.
fn parse_side_value(spec: &str) -> Option<(f32, f32)> {
    let (dir, dist) = match spec.split_once(':') {
        Some((d, n)) => (d, n.parse().ok()?),
        None => (spec, SIDE_DEFAULT_DISTANCE),
    };
    match dir {
        "left" => Some((-dist, 0.0)),
        "right" => Some((dist, 0.0)),
        "up" => Some((0.0, -dist)),
        "down" => Some((0.0, dist)),
        _ => None,
    }
}

/// Parses an edge line: `a -> b`, `a -> b : "label"`, `a -- b`, `a <-> b`.
/// A label may be followed by `offset=dx,dy` to nudge just the label box.
fn parse_edge(line: &str) -> Option<(String, String, String, Option<String>, (f32, f32))> {
    let (op, idx) = if let Some(i) = line.find("<->") {
        ("<->", i)
    } else if let Some(i) = line.find("->") {
        ("->", i)
    } else if let Some(i) = line.find("--") {
        ("--", i)
    } else {
        return None;
    };

    let a = line[..idx].trim().to_string();
    if a.is_empty() {
        return None;
    }
    let after = line[idx + op.len()..].trim();

    let (b, label, label_offset) = match after.find(':') {
        Some(colon) => {
            let b = after[..colon].trim().to_string();
            let rest = after[colon + 1..].trim();
            let (label_text, after_label) = extract_quoted(rest)?;
            let after_label = after_label.trim_start();
            let offset = if let Some(spec) = after_label.strip_prefix("offset=") {
                parse_offset_value(spec)?
            } else if after_label.is_empty() {
                (0.0, 0.0)
            } else {
                return None;
            };
            (b, Some(label_text), offset)
        }
        None => (after.to_string(), None, (0.0, 0.0)),
    };
    if b.is_empty() {
        return None;
    }

    Some((a, op.to_string(), b, label, label_offset))
}

/// Parses `dx,dy` (each a plain float, e.g. `-6.5`) from an `offset=dx,dy`
/// token's value into pixel offsets: +dx is right, +dy is down.
fn parse_offset_value(spec: &str) -> Option<(f32, f32)> {
    let (dx_s, dy_s) = spec.split_once(',')?;
    let dx: f32 = dx_s.trim().parse().ok()?;
    let dy: f32 = dy_s.trim().parse().ok()?;
    Some((dx, dy))
}

/// Given a string starting with `"`, returns the quoted content (with any
/// `\n` escape unescaped to a real line break) and the remainder of the
/// string after the closing quote.
fn extract_quoted(s: &str) -> Option<(String, &str)> {
    let s = s.strip_prefix('"')?;
    let end = s.find('"')?;
    let text = s[..end].replace("\\n", "\n");
    Some((text, &s[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Background, Direction};

    #[test]
    fn parses_minimal_chain() {
        let g = parse("node a \"A\"\nnode b \"B\"\na -> b\n").unwrap();
        assert_eq!(g.order, vec!["a", "b"]);
        assert_eq!(g.edges.len(), 1);
        assert_eq!(g.edges[0].source, "a");
        assert_eq!(g.edges[0].target, "b");
        assert!(g.edges[0].arrow);
        assert!(!g.edges[0].bidirectional);
    }

    #[test]
    fn strips_comments_and_blank_lines() {
        let g = parse("# a top comment\n\nnode a \"A\" # trailing\n").unwrap();
        assert_eq!(g.order, vec!["a"]);
        assert_eq!(g.nodes["a"].title, "A");
    }

    #[test]
    fn header_theme_and_direction_keywords() {
        let g = parse("theme: teal\ndirection: down\ntitle: Overview\nsubtitle: v2\nnode a \"A\"\n").unwrap();
        assert_eq!(g.theme, "teal");
        assert_eq!(g.direction, Direction::Down);
        assert_eq!(g.title.as_deref(), Some("Overview"));
        assert_eq!(g.subtitle.as_deref(), Some("v2"));
    }

    #[test]
    fn rejects_invalid_direction() {
        let Err(err) = parse("direction: sideways\nnode a \"A\"\n") else {
            panic!("expected an error");
        };
        assert!(err.contains("line 1"));
    }

    #[test]
    fn bg_accepts_theme_transparent_and_hex() {
        assert!(matches!(parse("bg: theme\nnode a \"A\"\n").unwrap().bg, Background::Theme));
        assert!(matches!(
            parse("bg: transparent\nnode a \"A\"\n").unwrap().bg,
            Background::Transparent
        ));
        match parse("bg: 112233\nnode a \"A\"\n").unwrap().bg {
            Background::Hex(hex) => assert_eq!(hex, "112233"),
            other => panic!("expected Hex, got {other:?}"),
        }
    }

    #[test]
    fn bg_rejects_malformed_hex() {
        for bad in ["red", "12345", "1122333", "zzzzzz"] {
            let src = format!("bg: {bad}\nnode a \"A\"\n");
            let Err(err) = parse(&src) else {
                panic!("expected rejection for '{bad}'");
            };
            assert!(err.contains("invalid bg"), "expected rejection for '{bad}', got: {err}");
        }
    }

    #[test]
    fn bg_rejects_svg_attribute_injection_attempt() {
        let src = "bg: x\"/><script>alert(1)</script><rect fill=\"x\nnode a \"A\"\n";
        let Err(err) = parse(src) else {
            panic!("expected an error");
        };
        assert!(err.contains("invalid bg"));
    }

    #[test]
    fn node_parses_subtitle_color_offset_and_comments() {
        let g = parse("node a \"Title\" / \"Sub\" color=2 offset=3,-4 comment_left=\"H\" / \"S\"\n").unwrap();
        let n = &g.nodes["a"];
        assert_eq!(n.title, "Title");
        assert_eq!(n.subtitle.as_deref(), Some("Sub"));
        assert_eq!(n.color, Some(2));
        assert_eq!((n.dx, n.dy), (3.0, -4.0));
        let comment = n.comment_left.as_ref().unwrap();
        assert_eq!(comment.heading, "H");
        assert_eq!(comment.subtext.as_deref(), Some("S"));
    }

    #[test]
    fn node_rejects_out_of_range_color() {
        assert!(parse("node a \"A\" color=4\n").is_err());
        assert!(parse("node a \"A\" color=0\n").is_err());
    }

    #[test]
    fn side_shorthand_matches_explicit_offset() {
        let a = parse("node a \"A\" side=left\n").unwrap();
        let b = parse("node a \"A\" offset=-100,0\n").unwrap();
        assert_eq!((a.nodes["a"].dx, a.nodes["a"].dy), (b.nodes["a"].dx, b.nodes["a"].dy));

        let c = parse("node a \"A\" side=up:25\n").unwrap();
        assert_eq!((c.nodes["a"].dx, c.nodes["a"].dy), (0.0, -25.0));
    }

    #[test]
    fn edge_variants_and_label_offset() {
        let g = parse("node a \"A\"\nnode b \"B\"\na <-> b : \"lbl\" offset=1,2\n").unwrap();
        let e = &g.edges[0];
        assert!(e.arrow);
        assert!(e.bidirectional);
        assert_eq!(e.label.as_deref(), Some("lbl"));
        assert_eq!((e.label_dx, e.label_dy), (1.0, 2.0));

        let g2 = parse("node a \"A\"\nnode b \"B\"\na -- b\n").unwrap();
        assert!(!g2.edges[0].arrow);
        assert!(!g2.edges[0].bidirectional);
    }

    #[test]
    fn edge_to_unknown_node_is_an_error() {
        let Err(err) = parse("node a \"A\"\na -> b\n") else {
            panic!("expected an error");
        };
        assert!(err.contains("unknown node"));
    }

    #[test]
    fn quoted_string_escapes_newline() {
        let g = parse("node a \"Line1\\nLine2\"\n").unwrap();
        assert_eq!(g.nodes["a"].title, "Line1\nLine2");
    }

    #[test]
    fn unparseable_line_is_an_error() {
        assert!(parse("not a valid line\n").is_err());
    }
}
