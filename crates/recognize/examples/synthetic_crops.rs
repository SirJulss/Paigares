//! Draws the items of a synthetic golden set of SP-MODELS with the product's crop policy
//! ([`paigares_recognize::crop`]) instead of the spike's renderer (not part of CI). The spike drew
//! its crops with its own policy (margin 0.5 x-height, at most 1.5 megapixels, padded to 32 px);
//! the read loop draws them with this crate. `tests/fixtures/crop-sizes.jsonl` and
//! `injection-sizes.jsonl` hold the sizes this prints, so the size check ([`paigares_recognize::guard`])
//! is counted on the crops the reader really gets.
//!
//! ```sh
//! cargo run -p paigares-recognize --example synthetic_crops -- --set DIR [--out DIR2]
//! ```
//!
//! `DIR/manifest.json` lists the items (`id`, `kind`, `strokes`); `DIR/strokes/<id>.json` is
//! `{"strokes": [{"pts": [[x, y, pressure], ...]}]}` in page units. Prints one JSON line per
//! item: `{"id", "width", "height"}`. With `--out` it also writes `DIR2/crops/<id>.png` and a
//! `DIR2/manifest.json` that `record_replies --set DIR2` reads.

use std::path::PathBuf;
use std::process::ExitCode;

use paigares_ink::quant::to_quanta;
use paigares_ink::{Channels, Colour, Point, Stroke, Tool};
use paigares_model::{BlockType, Id, Lang, StrokeId};
use paigares_recognize::crop::{CropStroke, crop};
use paigares_recognize::guard::png_size;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Strokes {
    strokes: Vec<Drawn>,
}

#[derive(Deserialize)]
struct Drawn {
    pts: Vec<(f64, f64, f64)>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let set = PathBuf::from(value("--set").ok_or("usage: synthetic_crops --set DIR [--out DIR]")?);
    let out = value("--out").map(PathBuf::from);
    let text = std::fs::read_to_string(set.join("manifest.json")).map_err(|e| e.to_string())?;
    let mut manifest: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if let Some(out) = &out {
        std::fs::create_dir_all(out.join("crops")).map_err(|e| e.to_string())?;
    }
    let items = manifest["items"].as_array_mut().ok_or("no items")?;
    for item in items.iter_mut() {
        let id = item["id"].as_str().ok_or("an item without id")?.to_string();
        let kind = item["kind"].as_str().unwrap_or("text").to_string();
        let path = set.join(item["strokes"].as_str().ok_or("an item without strokes")?);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let drawn: Strokes = serde_json::from_str(&text).map_err(|e| format!("{id}: {e}"))?;
        // the spike's pen: 0.11 x-heights of 12 units for text, 0.075 symbols of 18 for formulas
        let (block_type, width) = match kind.as_str() {
            "formula" => (BlockType::Math, 135),
            "code" => (BlockType::Code, 132),
            "label" => (BlockType::Label, 135),
            _ => (BlockType::Paragraph, 132),
        };
        let mut strokes = Vec::new();
        for d in &drawn.strokes {
            let mut s = Stroke::new(Tool::Fountain, Colour::default(), width);
            s.channels = Channels {
                pressure: false,
                tilt: false,
                time: false,
            };
            for &(x, y, _) in &d.pts {
                let q = |v: f64| to_quanta(v).ok_or(format!("{id}: a point off the page"));
                s.points.push(Point {
                    x: q(x)?,
                    y: q(y)?,
                    ..Point::default()
                });
            }
            strokes.push(s);
        }
        let views: Vec<CropStroke<'_>> = strokes
            .iter()
            .enumerate()
            .map(|(i, stroke)| CropStroke {
                id: StrokeId(Id::v7(1_797_400_000_000 + i as u64, [0; 10])),
                stroke,
                xf: None,
                width: None,
            })
            .collect();
        let job =
            crop(block_type, &views, Lang::De, "synthetic", 0).ok_or(format!("{id}: no crop"))?;
        let (w, h) = png_size(&job.png).ok_or(format!("{id}: not a PNG"))?;
        println!("{}", json!({"id": id, "width": w, "height": h}));
        if let Some(out) = &out {
            let name = format!("crops/{id}.png");
            std::fs::write(out.join(&name), &job.png).map_err(|e| e.to_string())?;
            item["crop"] = name.into();
            item["crop_w"] = w.into();
            item["crop_h"] = h.into();
        }
    }
    if let Some(out) = &out {
        let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        std::fs::write(out.join("manifest.json"), text).map_err(|e| e.to_string())?;
    }
    Ok(())
}
