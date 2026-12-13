//! SP-PDF formula harness: LaTeX (KaTeX-accepted) -> MiTeX 0.2.4 -> Typst 0.15.1.
//!
//! For every KaTeX-accepted formula of the corpus and every variant:
//! - `published`: `mitex::convert_math` (Rust crate 0.2.4) + `eval(.., scope: mitex-scope)` with the
//!   verbatim specs of the Typst package @preview/mitex:0.2.4 (imports @preview/xarrow:0.2.0, GPL).
//! - `clean`: same conversion, specs with the xarrow import replaced by an MIT shim.
//! - `package`: the official package call `#mitex(..)` / `#mi(..)`, i.e. conversion by the WASM
//!   plugin inside Typst. Used to check that the Rust crate and the plugin agree (SVG equality).
//! - `own` (optional, `--own-converter <file>`): see the `ownconv` module (only if needed).
//!
//! Writes one JSON line per (formula, variant) and SVGs for the sampled ids.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::Instant;

use serde::Deserialize;
use serde_json::json;
use spike_world::{SpikeWorld, load_fonts};
use typst::diag::Severity;
use typst_layout::PagedDocument;

#[derive(Deserialize)]
struct Formula {
    id: String,
    part: String,
    latex: String,
    display: bool,
    katex_ok: bool,
}

struct Args {
    corpus: PathBuf,
    root: PathBuf,
    packages: PathBuf,
    fonts: Vec<PathBuf>,
    sample: Option<PathBuf>,
    out: PathBuf,
    variants: Vec<String>,
    limit: Option<usize>,
}

fn parse_args() -> Args {
    let mut a = Args {
        corpus: PathBuf::new(),
        root: PathBuf::new(),
        packages: PathBuf::new(),
        fonts: vec![],
        sample: None,
        out: PathBuf::new(),
        variants: vec!["published".into(), "clean".into(), "package".into(), "package-clean".into(), "own".into()],
        limit: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {k}"));
        match k.as_str() {
            "--corpus" => a.corpus = v.into(),
            "--root" => a.root = v.into(),
            "--packages" => a.packages = v.into(),
            "--font" => a.fonts.push(v.into()),
            "--sample" => a.sample = Some(v.into()),
            "--out" => a.out = v.into(),
            "--variants" => a.variants = v.split(',').map(String::from).collect(),
            "--limit" => a.limit = Some(v.parse().unwrap()),
            _ => panic!("unknown argument {k}"),
        }
    }
    a
}

/// Escapes a string as a Typst string literal (with quotes).
fn typst_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const PREAMBLE: &str = r#"#set page(width: auto, height: auto, margin: 1pt, fill: none)
#set text(font: "New Computer Modern", size: 12pt, lang: "de", top-edge: "bounds", bottom-edge: "bounds")
#show math.equation: set text(font: "New Computer Modern Math")
"#;

fn source_for(variant: &str, f: &Formula, converted: Option<&str>) -> String {
    let block = if f.display { "true" } else { "false" };
    match variant {
        "own" => {
            let code = converted.unwrap_or("").trim();
            if f.display {
                format!("#import \"/ownconv-prelude.typ\": *\n{PREAMBLE}$ {code} $\n")
            } else {
                format!("#import \"/ownconv-prelude.typ\": *\n{PREAMBLE}${code}$\n")
            }
        }
        "published" | "clean" => {
            let scope_import = match variant {
                "published" => "#import \"/mitex-scope-published/mod.typ\": mitex-scope\n",
                _ => "#import \"/mitex-scope-clean/mod.typ\": mitex-scope\n",
            };
            format!(
                "{scope_import}{PREAMBLE}#math.equation(block: {block}, eval(\"$\" + {} + \"$\", scope: mitex-scope))\n",
                typst_str(converted.unwrap_or(""))
            )
        }
        "package" | "package-clean" => {
            let call = if f.display { "mitex" } else { "mi" };
            let ns = if variant == "package" { "preview" } else { "patched" };
            format!(
                "#import \"@{ns}/mitex:0.2.4\": mitex, mi\n{PREAMBLE}#{call}({})\n",
                typst_str(&f.latex)
            )
        }
        _ => unreachable!(),
    }
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(300).collect()
}

fn main() {
    let args = parse_args();
    std::fs::create_dir_all(&args.out).unwrap();
    let fonts = load_fonts(&args.fonts);
    let world = SpikeWorld::new(args.root.clone(), Some(args.packages.clone()), fonts, "/main.typ");
    eprintln!("font families: {:?}", world.font_families());

    let sample: HashSet<String> = match &args.sample {
        Some(p) => serde_json::from_str::<Vec<String>>(&std::fs::read_to_string(p).unwrap())
            .unwrap()
            .into_iter()
            .collect(),
        None => HashSet::new(),
    };

    let mut formulas: Vec<Formula> = Vec::new();
    for line in std::io::BufReader::new(std::fs::File::open(&args.corpus).unwrap()).lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let f: Formula = serde_json::from_str(&line).unwrap();
        if f.katex_ok {
            formulas.push(f);
        }
    }
    if let Some(n) = args.limit {
        formulas.truncate(n);
    }
    eprintln!("{} KaTeX-accepted formulas", formulas.len());

    for v in &args.variants {
        std::fs::create_dir_all(args.out.join("svg").join(v)).unwrap();
    }
    let mut results = std::fs::File::create(args.out.join("results.jsonl")).unwrap();

    world.set_source_fresh("/ownconv-prelude.typ", ownconv::PRELUDE);
    // Warm-up compile so the first formula does not carry library and scope set-up.
    world.set_source("/main.typ", "#import \"/mitex-scope-clean/mod.typ\": mitex-scope\n$x$");
    let _ = typst::compile::<PagedDocument>(&world);

    let t_all = Instant::now();
    for (i, f) in formulas.iter().enumerate() {
        // MiTeX conversion with the Rust crate (shared by published/clean).
        let t0 = Instant::now();
        let conv = catch_unwind(AssertUnwindSafe(|| mitex::convert_math(&f.latex, None)));
        let convert_us = t0.elapsed().as_secs_f64() * 1e6;
        let (convert_ok, converted, convert_error) = match conv {
            Ok(Ok(s)) => (true, Some(s), None),
            Ok(Err(e)) => (false, None, Some(first_line(&e))),
            Err(_) => (false, None, Some("panic in mitex::convert_math".to_string())),
        };

        let t0 = Instant::now();
        let own = catch_unwind(AssertUnwindSafe(|| ownconv::convert(&f.latex, f.display)));
        let own_us = t0.elapsed().as_secs_f64() * 1e6;
        let (own_ok, own_code, own_error) = match own {
            Ok(Ok(s)) => (true, Some(s), None),
            Ok(Err(e)) => (false, None, Some(first_line(&e.0))),
            Err(_) => (false, None, Some("panic in ownconv::convert".to_string())),
        };
        let mut svgs: Vec<(String, Option<String>)> = Vec::new();
        for v in &args.variants {
            let needs_conv = !v.starts_with("package");
            let (v_ok, v_code, v_err, v_us) = if v == "own" {
                (own_ok, own_code.as_deref(), own_error.clone(), own_us)
            } else {
                (convert_ok, converted.as_deref(), convert_error.clone(), convert_us)
            };
            if needs_conv && !v_ok {
                let rec = json!({
                    "id": f.id, "part": f.part, "variant": v, "display": f.display,
                    "convert_ok": false, "convert_error": v_err, "convert_us": v_us,
                    "compile_ok": false, "compile_error": null,
                });
                writeln!(results, "{rec}").unwrap();
                svgs.push((v.clone(), None));
                continue;
            }
            let src = source_for(v, f, v_code);
            world.set_source_fresh("/main.typ", &src);
            let t1 = Instant::now();
            let compiled = catch_unwind(AssertUnwindSafe(|| typst::compile::<PagedDocument>(&world)));
            let compile_ms = t1.elapsed().as_secs_f64() * 1e3;
            let mut rec = json!({
                "id": f.id, "part": f.part, "variant": v, "display": f.display,
                "convert_ok": if needs_conv { json!(true) } else { json!(null) },
                "convert_us": if needs_conv { json!(v_us) } else { json!(null) },
                "converted": if needs_conv { json!(v_code) } else { json!(null) },
                "compile_ms": compile_ms,
            });
            let mut svg_out = None;
            match compiled {
                Err(_) => {
                    rec["compile_ok"] = json!(false);
                    rec["compile_error"] = json!("panic in typst::compile");
                }
                Ok(warned) => {
                    let warnings: Vec<String> =
                        warned.warnings.iter().map(|w| first_line(&w.message)).collect();
                    rec["warnings"] = json!(warnings);
                    match warned.output {
                        Ok(doc) => {
                            let page = &doc.pages()[0];
                            let size = page.frame.size();
                            let w = size.x.to_pt() - 2.0;
                            let h = size.y.to_pt() - 2.0;
                            let svg = typst_svg::svg(page, &typst_svg::SvgOptions::default());
                            // Coarse "non-empty" check: the frame must contain items and the SVG glyphs.
                            let items = page.frame.items().count();
                            let has_glyph = svg.contains("<use") || svg.contains("<path");
                            rec["compile_ok"] = json!(true);
                            rec["width_pt"] = json!(w);
                            rec["height_pt"] = json!(h);
                            rec["frame_items"] = json!(items);
                            rec["svg_has_glyphs"] = json!(has_glyph);
                            rec["svg_len"] = json!(svg.len());
                            rec["svg_hash"] = json!(format!("{:016x}", fxhash(&svg)));
                            svg_out = Some(svg);
                        }
                        Err(errors) => {
                            rec["compile_ok"] = json!(false);
                            let e = &errors[0];
                            let mut msg = first_line(&e.message);
                            if let Some(h) = e.hints.first() {
                                msg.push_str(" | hint: ");
                                msg.push_str(&first_line(&h.v));
                            }
                            rec["compile_error"] = json!(msg);
                            rec["n_errors"] = json!(errors.len());
                            let _ = e.severity == Severity::Error;
                        }
                    }
                }
            }
            if sample.contains(&f.id) {
                if let Some(svg) = &svg_out {
                    std::fs::write(args.out.join("svg").join(v).join(format!("{}.svg", f.id)), svg)
                        .unwrap();
                }
            }
            svgs.push((v.clone(), svg_out));
            writeln!(results, "{rec}").unwrap();
            typst::comemo::evict(10);
        }
        if (i + 1) % 100 == 0 {
            eprintln!("{} / {} formulas, {:.1} s", i + 1, formulas.len(), t_all.elapsed().as_secs_f64());
        }
    }
    eprintln!("done: {} formulas in {:.1} s", formulas.len(), t_all.elapsed().as_secs_f64());
}

/// Small stable hash for comparing SVG outputs across variants (FNV-1a 64).
fn fxhash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
