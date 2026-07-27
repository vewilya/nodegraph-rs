# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A Rust port of a Python `nodegraph` library: parses a small text DSL describing
node/edge diagrams, computes a layered layout, and renders to SVG and PNG.
Only two external dependencies (`ttf-parser`, `tiny-skia`) — no `clap`, no
`resvg`/`usvg`. The build has been verified to compile and produce output
(`cargo build` succeeds).

## Commands

```bash
cargo build                      # build lib + CLI
cargo run --bin nodegraph -- examples/signal_chain.txt -o out.svg out.png
cargo run --bin nodegraph -- examples/branching.txt -o out.png --theme teal --transparent
cargo check                      # fast type-check without codegen
cargo test                       # run the unit test suite
```

Unit tests live in `#[cfg(test)]` modules colocated with the code they cover
(`parser.rs`, `model.rs`, `theme.rs`, `geometry.rs`, `layout.rs`,
`text_metrics.rs`) rather than in a separate integration test crate, since
the crate is small enough that a colocated module per file is sufficient.
Keep new tests colocated the same way unless a case genuinely needs to
exercise multiple modules together.

## Architecture: one layout, two renderers

The core design principle (carried over from the Python original) is **one
layout pass, two independent output backends that both consume it exactly**:

```
parser.rs  →  Graph (model.rs)  →  layout.rs  →  render_svg.rs
                                                →  render_png.rs
```

- `model.rs` — `Graph`/`Node`/`Edge`/`Direction`/`Background`. `Node.x/y/w/h`
  start at zero and are filled in by `layout::layout()`. `Graph` keeps both a
  `HashMap` (`nodes`) and an explicit `order: Vec<String>` because node
  insertion order matters for tie-breaking within a rank and for stable
  render order — always iterate via `order`, not the `HashMap`, when order
  matters.
- `parser.rs` — hand-rolled line-by-line parser for the text DSL (see README
  for grammar: `theme:`, `direction:`, `bg:`, `node id "Title" / "Subtitle"`,
  edges via `->`, `--`, `<->`, optional `: "label"`). No regex; deliberately
  simple grammar. `#` starts a line comment. `bg:` values other than `theme`/
  `transparent` are validated as a well-formed 6-digit hex color
  (`is_valid_hex_color`) at parse time and rejected otherwise — this is the
  one field in the DSL that ends up unescaped in generated SVG output
  (`render_svg.rs` writes it straight into a `fill="..."` attribute), so
  keep the validation at parse time rather than relaxing it; without it a
  crafted `bg:` line can break out of that attribute and inject arbitrary
  SVG/script markup.
- `layout.rs` — layered (Sugiyama-style) layout, *not* a general graph layout
  engine. Ranks nodes by longest path from a source (BFS-style relaxation,
  bounded by `graph.order.len()` iterations so cycles can't infinite-loop).
  Sizes node boxes from text metrics (`text_metrics.rs`) so the box is always
  exactly as wide as its rendered text. Handles all 4 `Direction`s by laying
  out `Right`/`Down` first, then mirroring for `Left`/`Up`.
- `text_metrics.rs` — the single source of truth for glyph measurement,
  backed by `ttf-parser`. Both `layout.rs` (box sizing) and `render_png.rs`
  (glyph outlines) call into this, which is *why* PNG and SVG output stay in
  sync: PNG doesn't rasterize the SVG, it draws primitives directly against
  the same measurements.
- `geometry.rs` — `edge_points()` computes where an edge line touches each
  node's box edge, based on `Direction`. Shared by both renderers.
- `theme.rs` — five built-in palettes (`kraft`, `teal`, `coral`, `mono`,
  `dark`) as plain hex-string structs, consumed identically by both
  renderers. `hex_to_rgb` slices its input at fixed byte offsets and can
  panic on malformed hex — only ever called on the theme's own `&'static`
  color constants or a `bg:` value that `parser.rs` has already validated
  as well-formed; don't add a new caller without validating first.
- `render_svg.rs` — string-building SVG output.
- `render_png.rs` — draws the *same* geometry as vector primitives via
  `tiny-skia` (rounded rects, stroked lines, filled arrowhead triangles) and
  extracts glyph outlines directly from the embedded font via `ttf-parser`'s
  `OutlineBuilder`, rather than piping the SVG through a rasterizer. This is
  the file most likely to need adjustment if `tiny-skia`/`ttf-parser` APIs
  drift — the geometry/logic should stay correct even if a method signature
  moves; check docs.rs for the current signatures.
- `src/bin/nodegraph.rs` — CLI entry point with hand-rolled arg parsing
  (`-o out.svg out.png` accepts multiple outputs in one invocation; extension
  determines which renderer runs).

## Fonts

Liberation Sans (Regular + Bold) is embedded via `include_bytes!` from
`assets/` (SIL Open Font License) — no system font lookup, no network access
at runtime. If adding new glyphs/scripts, note that `text_width` in
`text_metrics.rs` only sums horizontal advances with no kerning.

## Known limitations (by design, not bugs to silently "fix")

- Straight-line edges only; layout is DAG-oriented (chains, fan-in/fan-out),
  not a general graph layout engine.
- Error handling is `Result<_, String>` throughout rather than a proper error
  enum — intentional to keep the crate compact.
