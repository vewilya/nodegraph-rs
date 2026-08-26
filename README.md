# nodegraph

A small Rust library and CLI that parses a text DSL describing node/edge
diagrams, computes a layered layout, and renders it to SVG and PNG. Only
two dependencies (`ttf-parser`, `tiny-skia`) — no `clap`, no
`resvg`/`usvg`.

<img src="examples/branching.png" width="320" alt="example diagram rendered from examples/branching.txt">

## Disclaimer 

This library was shamelessly vibe coded for my own personal use and in a time of need - thanks to Claude! I know that there's a few tools out there in this department, that are kind of nice. But I had certain things in mind that I wanted to tackle with this. And Claude and I did. That's enough for me on this road. Use it, if you like, at your own peril. 

## Why tiny-skia + ttf-parser instead of resvg

Piping the generated SVG through `resvg` would get PNG output "for free,"
but that would mean *not* actually verifying the two output formats agree
- the PNG would depend on `usvg`'s text-layout behavior rather than the
same `layout.rs` the SVG renderer uses. Drawing PNG primitives directly
with `tiny-skia`, using the same glyph metrics via `ttf-parser` that size
the boxes in the first place, keeps a single "one layout, two independent
renderers" architecture - and it's two small, stable crates rather than
pulling in the full resvg/usvg stack.

## Text format

```
theme: kraft              # kraft | teal | coral | mono | dark
direction: right          # right | left | down | up
bg: transparent           # transparent | theme | a hex color, RRGGBB (6 hex
                            # digits, no leading #  - a literal # starts a
                            # line comment, so "bg: #112233" would have the
                            # color stripped off; write "bg: 112233" instead.
                            # Anything else is rejected at parse time.
title: Deploy Pipeline           # optional, drawn centered above the diagram
subtitle: staging to production  # optional, drawn below the title

node fetch    "Fetch"
node build    "Build"
node test     "Test" / "unit + integration"
node cache    "Cache" color=2   # color=1|2|3 picks one of the theme's
                                  # 3 alternate node colors, for tagging
                                  # nodes as different layers/groups.
                                  # omit for the theme's default color.
node deploy   "Deploy" offset=12,-8   # optional pixel nudge after
                                        # layout: +dx right/-dx left,
                                        # +dy down/-dy up.
node note     "Side note" side=right    # shorthand for offset= in one
                                          # of 4 page-relative directions:
                                          # left/right/up/down, 100px by
                                          # default - side=left:150 for a
                                          # custom distance. Handy for
                                          # dropping a node beside a
                                          # top-down flow, or above/below
                                          # a left-right one - "left"
                                          # always means visual left, no
                                          # matter what direction: is.
                                          # color=, offset= and side= can
                                          # all combine, in any order.
node runner   "CI Runner" comment_left="Runs on every push" / "see .github/workflows"
                                    # margin annotation: bold heading, plus
                                    # an optional "/ Subtext" line (same
                                    # shape as a node's own title/subtitle).
                                    # comment_right= for the other side.
                                    # Drawn in the node's own color (its
                                    # color=N, or the theme default) so it
                                    # visually matches what it's about. Any
                                    # side with at least one comment gets a
                                    # vertical divider line separating the
                                    # comment margin from the diagram.

fetch -> build
build -> test : "artifact" offset=0,-6   # nudges just the label box
# a -- b     plain line, no arrowhead
# a <-> b    bidirectional arrow
```

`offset=`/`side=` are manual nudges applied after the automatic layout
runs, so they don't affect spacing of other nodes - edges still connect to
wherever the node ends up, but nothing reserves space for the move, so a
large nudge can overlap another node or push past the canvas margin (canvas
size is computed before offsets are applied).

## CLI

```bash
cargo run --bin nodegraph -- examples/branching.txt -o out.svg out.png
cargo run --bin nodegraph -- examples/branching.txt -o out.png --theme teal --transparent
cargo run --bin nodegraph -- examples/branching.txt -o out.png --scale 2   # 2x pixel density
```

`--scale` only affects PNG output - SVG is already resolution-independent.
It multiplies the pixmap's pixel dimensions (and every stroke width/font
size along with them) versus the layout's logical size, the same way a
retina/HiDPI export works: same diagram, same proportions, more pixels.
Defaults to 1. Fractional values like `--scale 1.5` work too.

## Library use

```rust
use nodegraph::{Graph, Fonts, save_svg, render_png};

let mut graph = nodegraph::parse_file("examples/branching.txt")?;
let fonts = Fonts::load()?;
save_svg(&mut graph, &fonts, "out.svg", None)?;
render_png(&mut graph, &fonts, "out.png", None, None, None)?;
render_png(&mut graph, &fonts, "out@2x.png", None, None, Some(2.0))?; // 2x scale
```

## Tests

```bash
cargo test
```

Unit tests live in `#[cfg(test)] mod tests` blocks colocated with the code
they cover (`parser.rs`, `model.rs`, `theme.rs`, `geometry.rs`, `layout.rs`,
`text_metrics.rs`) — no separate integration test crate.

## Fonts

Liberation Sans (Regular + Bold) is embedded via `include_bytes!` from
`assets/` — SIL Open Font License, redistributable, metrically compatible
with Arial/Helvetica. No system font lookup, no network.

## Known limitations

- Straight-line edges only; layout is DAG-oriented (chains, fan-in/fan-out),
  not a general graph layout engine.
- Error handling is `Result<_, String>` throughout rather than a proper
  error enum, to keep the crate compact.

## License

MIT
