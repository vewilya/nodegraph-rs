//! nodegraph diagram.txt -o out.svg out.png [--theme kraft] [--transparent] [--scale 2]
//!
//! Hand-rolled argument parsing to keep the dependency list to exactly
//! two crates (ttf-parser, tiny-skia) - no clap.

use nodegraph::model::Background;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Err(e) = run(&args[1..]) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut outputs: Vec<String> = Vec::new();
    let mut theme: Option<String> = None;
    let mut transparent = false;
    let mut scale: Option<f32> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                while i < args.len() && !args[i].starts_with('-') {
                    outputs.push(args[i].clone());
                    i += 1;
                }
                continue;
            }
            "--theme" => {
                i += 1;
                theme = args.get(i).cloned();
            }
            "--transparent" => {
                transparent = true;
            }
            "--scale" => {
                i += 1;
                let raw = args.get(i).ok_or("--scale needs a value, e.g. --scale 2")?;
                scale = Some(
                    raw.parse::<f32>()
                        .map_err(|_| format!("invalid --scale value '{raw}'"))?,
                );
            }
            other => {
                if input.is_none() && !other.starts_with('-') {
                    input = Some(other.to_string());
                } else {
                    return Err(format!("unrecognized argument '{other}'"));
                }
            }
        }
        i += 1;
    }

    let input = input.ok_or("missing input file. usage: nodegraph <input.txt> -o out.svg out.png")?;
    if outputs.is_empty() {
        return Err("no output files given. use -o out.svg out.png".to_string());
    }

    let mut graph = nodegraph::parse_file(&input)?;
    let fonts = nodegraph::Fonts::load()?;

    for out_path in &outputs {
        let lower = out_path.to_lowercase();
        if lower.ends_with(".svg") {
            if transparent {
                graph.bg = Background::Transparent;
            }
            nodegraph::save_svg(&mut graph, &fonts, out_path, theme.as_deref())?;
        } else if lower.ends_with(".png") {
            let t_override = if transparent { Some(true) } else { None };
            nodegraph::render_png(&mut graph, &fonts, out_path, theme.as_deref(), t_override, scale)?;
        } else {
            return Err(format!("unsupported output extension for '{out_path}'"));
        }
        println!("wrote {out_path}");
    }

    Ok(())
}
