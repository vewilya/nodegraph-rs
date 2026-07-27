//! Color themes. Plain hex strings so both renderers consume them identically.

pub struct Theme {
    pub name: &'static str,
    pub page_bg: &'static str,
    pub node_fill: &'static str,
    pub node_stroke: &'static str,
    pub title_text: &'static str,
    pub subtitle_text: &'static str,
    pub line_color: &'static str,
    pub label_text: &'static str,
    // Three extra (fill, stroke) pairs a node can opt into via `color=1..3`,
    // for tagging nodes as belonging to different layers/groups. Index 0
    // (the un-tagged default) is `node_fill`/`node_stroke` above.
    pub node_colors: [(&'static str, &'static str); 3],
}

impl Theme {
    /// Resolves a node's `color=N` value (1..=3, or `None`/`Some(0)` for the
    /// theme default) to a (fill, stroke) pair. Out-of-range values fall
    /// back to the default rather than panicking, since this may be called
    /// with user-supplied data.
    pub fn node_color(&self, variant: Option<u8>) -> (&'static str, &'static str) {
        match variant {
            Some(n @ 1..=3) => self.node_colors[(n - 1) as usize],
            _ => (self.node_fill, self.node_stroke),
        }
    }
}

pub const KRAFT: Theme = Theme {
    name: "kraft",
    page_bg: "#F2EDE4",
    node_fill: "#FFFFFF",
    node_stroke: "#B03A2E",
    title_text: "#1A1A18",
    subtitle_text: "#6B6459",
    line_color: "#B03A2E",
    label_text: "#6B6459",
    node_colors: [
        ("#E7EEF2", "#2E5C73"), // slate
        ("#EEF2E3", "#5C7A29"), // olive
        ("#FBF0DA", "#C08A1E"), // mustard
    ],
};

pub const TEAL: Theme = Theme {
    name: "teal",
    page_bg: "#FFFFFF",
    node_fill: "#E1F5EE",
    node_stroke: "#0F6E56",
    title_text: "#04342C",
    subtitle_text: "#0F6E56",
    line_color: "#0F6E56",
    label_text: "#5F5E5A",
    node_colors: [
        ("#EFE7F7", "#6A3FA0"), // purple
        ("#FDF1DC", "#C97B15"), // amber
        ("#FBE7EC", "#B23A5E"), // rose
    ],
};

pub const CORAL: Theme = Theme {
    name: "coral",
    page_bg: "#FFFFFF",
    node_fill: "#FAECE7",
    node_stroke: "#D85A30",
    title_text: "#4A1B0C",
    subtitle_text: "#993C1D",
    line_color: "#D85A30",
    label_text: "#5F5E5A",
    node_colors: [
        ("#E5EEF7", "#2A5C99"), // blue
        ("#E7F3E7", "#2F7D42"), // green
        ("#EFE6F5", "#6C4197"), // purple
    ],
};

pub const MONO: Theme = Theme {
    name: "mono",
    page_bg: "#FFFFFF",
    node_fill: "#F1EFE8",
    node_stroke: "#2C2C2A",
    title_text: "#2C2C2A",
    subtitle_text: "#5F5E5A",
    line_color: "#2C2C2A",
    label_text: "#5F5E5A",
    node_colors: [
        ("#E7E5DE", "#57564F"), // light gray
        ("#D6D4CB", "#403F3A"), // mid gray
        ("#C4C2B8", "#232320"), // dark gray
    ],
};

pub const DARK: Theme = Theme {
    name: "dark",
    page_bg: "#1A1A18",
    node_fill: "#2C2C2A",
    node_stroke: "#F2A623",
    title_text: "#FAEEDA",
    subtitle_text: "#D3D1C7",
    line_color: "#F2A623",
    label_text: "#B4B2A9",
    node_colors: [
        ("#1F333D", "#5AC8FA"), // blue
        ("#1F3324", "#6FCF6F"), // green
        ("#33212C", "#E36FA0"), // pink
    ],
};

pub fn get_theme(name: &str) -> Option<&'static Theme> {
    match name {
        "kraft" => Some(&KRAFT),
        "teal" => Some(&TEAL),
        "coral" => Some(&CORAL),
        "mono" => Some(&MONO),
        "dark" => Some(&DARK),
        _ => None,
    }
}

pub fn theme_names() -> &'static [&'static str] {
    &["kraft", "teal", "coral", "mono", "dark"]
}

/// Parse "#RRGGBB" into (r, g, b) bytes. Panics on malformed input by
/// design - this is only ever called on hex strings we generated or the
/// user typed in a `bg:` line, and callers validate first.
pub fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
    (r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_themes_resolve_and_unknown_does_not() {
        for name in theme_names() {
            assert!(get_theme(name).is_some(), "expected theme '{name}' to resolve");
        }
        assert!(get_theme("nonexistent").is_none());
    }

    #[test]
    fn node_color_falls_back_to_default_for_none_zero_and_out_of_range() {
        let theme = get_theme("kraft").unwrap();
        let default = (theme.node_fill, theme.node_stroke);
        assert_eq!(theme.node_color(None), default);
        assert_eq!(theme.node_color(Some(0)), default);
        assert_eq!(theme.node_color(Some(4)), default);
        assert_eq!(theme.node_color(Some(1)), theme.node_colors[0]);
        assert_eq!(theme.node_color(Some(3)), theme.node_colors[2]);
    }

    #[test]
    fn hex_to_rgb_parses_with_and_without_hash_prefix() {
        assert_eq!(hex_to_rgb("#000000"), (0, 0, 0));
        assert_eq!(hex_to_rgb("FFFFFF"), (255, 255, 255));
        assert_eq!(hex_to_rgb("#B03A2E"), (0xB0, 0x3A, 0x2E));
    }
}
