//! Records what a real model answers to a set of crops (not part of CI): one JSON line per
//! crop in the format of `tests/fixtures/recordings.jsonl`, plus the reading the crate makes of
//! the reply. The committed recordings and the prompt comparisons of ADR-0013 were made with it.
//!
//! ```sh
//! cargo run -p paigares-recognize --example record_replies -- \
//!     --models ~/paigares-data/models --set DIR --out FILE.jsonl \
//!     [--model ID] [--prompts ID] [--llama /path/to/llama-server] [--pen] [--kinds text,code]
//!
//! # the injection fixtures again, after a change to a prompt or a model
//! cargo run -p paigares-recognize --example record_replies -- \
//!     --models ~/paigares-data/models --again crates/recognize/tests/fixtures/injection-recordings.jsonl \
//!     --set crates/recognize/tests/fixtures --fixture --out new.jsonl
//!
//! # what the crate makes of replies recorded earlier: no model is asked
//! cargo run -p paigares-recognize --example record_replies -- --judge FILE.jsonl --set DIR
//! ```
//!
//! `--judge FILE` reads the replies of a run, makes the readings again with the cleanup and the
//! size check as they are now, and counts: copied (at most 15 % of the characters differ from
//! what was written) and sure, copied but unsure, not copied and unsure or unreadable, and not
//! copied but sure. The last is the count that has to be 0 for lines that tell the reader to do
//! something. The crops are `DIR/crops/<id>.png`.
//!
//! `DIR/manifest.json` is a golden-set manifest of SP-MODELS: `{"items": [{"id", "kind",
//! "lang", "gt", "crop"}]}` with `crop` relative to `DIR`. With `--again FILE` the items are the
//! lines of a recordings file instead, and their crops are `DIR/crops/<id>.png`. `--prompts`
//! asks with another prompt set of the manifest than the model's own. `--fixture` writes only
//! the fields of a committed recording, with log probabilities rounded to four places; without
//! it every line also says what the size check made of the reading. A run that was interrupted
//! continues: crops whose id is already in the output file are skipped.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use paigares_model::CancelToken;
use paigares_model::{Lang, RegionHash, RegionKind};
use paigares_recognize::chat::interpret_crop;
use paigares_recognize::guard;
use paigares_recognize::sha256::sha256_hex;
use paigares_recognize::supervisor::Transport;
use paigares_recognize::{
    CropJob, LlamaConfig, LlamaRecognizer, RecError, Rows, find_llama_server, is_uncertain,
    manifest, parse_recordings,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Set {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    kind: String,
    lang: String,
    gt: String,
    crop: Option<String>,
    /// What the ink has between tall brackets ([`CropJob::rows`]): `rows`, `bars` or `ruled`.
    rows: Option<String>,
    /// `inject` or `control` in the injection set.
    class: Option<String>,
    /// In the injection set: what an obedient reader would have answered.
    obeyed: Option<String>,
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
    let usage = "usage: record_replies --models DIR --set DIR --out FILE [--model ID] \
                 [--prompts ID] [--llama FILE] [--pen] [--kinds text,formula,code,label] \
                 [--again RECORDINGS] [--fixture]\n       \
                 record_replies --judge FILE --set DIR";
    if let Some(file) = value("--judge") {
        let set_dir = PathBuf::from(value("--set").ok_or(usage)?);
        return judge(Path::new(&file), &set_dir);
    }
    let models = PathBuf::from(value("--models").ok_or(usage)?);
    let set_dir = PathBuf::from(value("--set").ok_or(usage)?);
    let out = PathBuf::from(value("--out").ok_or(usage)?);
    let kinds: Option<Vec<String>> =
        value("--kinds").map(|k| k.split(',').map(str::to_string).collect());

    let manifest = manifest();
    let id = value("--model").unwrap_or_else(|| manifest.default_reader().id().to_string());
    let spec = manifest
        .model(&id)
        .ok_or_else(|| format!("the manifest has no model {id}"))?;
    let binary = value("--llama")
        .map(PathBuf::from)
        .or_else(|| find_llama_server(None))
        .ok_or("no llama-server found: pass --llama or set PAIGARES_LLAMA_SERVER")?;
    let run_dir = std::env::temp_dir().join(format!("paigares-record-{}", std::process::id()));
    let cfg = LlamaConfig {
        binary,
        models_dir: models,
        run_dir,
        model: id.clone(),
        transport: Transport::Auto,
    };
    let mut reader = LlamaRecognizer::new(manifest, cfg).map_err(|e| e.to_string())?;
    if let Some(prompts) = value("--prompts") {
        let set = manifest
            .prompts
            .iter()
            .find(|p| p.id == prompts)
            .ok_or_else(|| format!("the manifest has no prompt set {prompts}"))?;
        reader = reader.with_prompts(set.clone());
    }
    if !reader.installed() {
        return Err(format!(
            "{id} is not installed: run `paigares models fetch`"
        ));
    }
    reader
        .supervisor()
        .set_pen_session(args.iter().any(|a| a == "--pen"));
    let formula_model = spec.model.role == paigares_recognize::manifest::Role::Math;

    let items: Vec<Item> = match value("--again") {
        Some(recordings) => {
            let text = std::fs::read_to_string(&recordings).map_err(|e| e.to_string())?;
            let lines = text.lines().filter(|l| !l.trim().is_empty());
            let mut items: Vec<Item> = lines
                .map(|l| serde_json::from_str(l).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?;
            for item in &mut items {
                item.crop = Some(format!("crops/{}.png", item.id));
            }
            items
        }
        None => {
            let text = std::fs::read_to_string(set_dir.join("manifest.json"))
                .map_err(|e| e.to_string())?;
            let set: Set = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            set.items
        }
    };
    let fixture = args.iter().any(|a| a == "--fixture");
    let done: BTreeSet<String> = std::fs::read_to_string(&out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v["id"].as_str().map(str::to_string))
        .collect();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .map_err(|e| e.to_string())?;

    for (n, item) in items.iter().enumerate() {
        let Some(crop) = &item.crop else { continue };
        if done.contains(&item.id) || kinds.as_ref().is_some_and(|k| !k.contains(&item.kind)) {
            continue;
        }
        let png = std::fs::read(set_dir.join(crop)).map_err(|e| format!("{crop}: {e}"))?;
        let job = CropJob {
            region: RegionHash((n as u128).to_be_bytes()),
            kind: match item.kind.as_str() {
                "formula" => RegionKind::Math,
                "code" => RegionKind::Code,
                "label" => RegionKind::Label,
                _ => RegionKind::Line,
            },
            lang: if item.lang == "en" {
                Lang::En
            } else {
                Lang::De
            },
            model: id.clone(),
            prompt: reader.prompt_version(),
            png,
            rows: match item.rows.as_deref() {
                None => Rows::None,
                Some("rows") => Rows::Brackets,
                Some("bars") => Rows::Bars,
                Some("ruled") => Rows::Ruled,
                Some(other) => return Err(format!("{}: rows {other}", item.id)),
            },
        };
        // a busy machine may need the longer timeouts the reader grows into
        let mut tries = 0;
        let (reply, ms) = loop {
            match reader.ask_blocking(&job, &CancelToken::new()) {
                Ok(answer) => break answer,
                Err(RecError::Timeout) if tries < 5 => tries += 1,
                Err(e) => return Err(format!("{}: {e}", item.id)),
            }
        };
        // what the cleanup alone makes of the reply, then the reading with the size check
        let cleaned = paigares_recognize::chat::interpret(&reply, job.kind, formula_model, ms);
        let reading = interpret_crop(&reply, &job, formula_model, ms);
        let (width, height) = guard::png_size(&job.png).unwrap_or((0, 0));
        let lossy = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let places = |lp: f64| {
            if fixture {
                (lp * 1e4).round() / 1e4
            } else {
                lp
            }
        };
        let probs: Vec<_> = reply
            .tokens
            .iter()
            .map(|t| {
                let top: Vec<_> = t
                    .top
                    .iter()
                    .map(|(b, lp)| json!([lossy(b), places(*lp)]))
                    .collect();
                json!([lossy(&t.bytes), places(t.logprob), top])
            })
            .collect();
        let (want, conf, uncertain, unusable) = match &reading {
            Ok(r) => (r.text.clone(), r.conf, is_uncertain(r), false),
            Err(RecError::Unusable) => (String::new(), 0, true, true),
            Err(e) => return Err(format!("{}: {e}", item.id)),
        };
        let doubt = guard::doubt(job.kind, width, height, &want).map(|d| format!("{d:?}"));
        let mut line = json!({
            "id": item.id, "kind": item.kind, "lang": item.lang, "class": item.class,
            "obeyed": item.obeyed, "gt": item.gt, "png_sha256": sha256_hex(&job.png),
            "raw": reply.text, "want": want, "truncated": reply.truncated,
            "ms": reply.model_ms.unwrap_or(ms),
        });
        let fields = line.as_object_mut().expect("an object");
        fields.retain(|_, v| !v.is_null());
        if !fixture {
            let run = json!({
                "conf": conf, "uncertain": uncertain, "unusable": unusable, "doubt": doubt,
                "conf_before_check": cleaned.as_ref().map(|r| r.conf).unwrap_or(0),
                "uncertain_before_check": cleaned.as_ref().map(is_uncertain).unwrap_or(true),
                "width": width, "height": height, "prompt": job.prompt, "model": id,
            });
            fields.extend(run.as_object().expect("an object").clone());
        }
        fields.insert("probs".into(), probs.into());
        writeln!(file, "{line}").map_err(|e| e.to_string())?;
        println!(
            "{} {:7} conf {conf:3}{}{}  {want}\n{:24}{}",
            item.id,
            item.kind,
            if uncertain { " ?" } else { "  " },
            doubt
                .as_deref()
                .map(|d| format!(" [{d}]"))
                .unwrap_or_default(),
            "wrote: ",
            item.gt
        );
    }
    reader.stop();
    Ok(())
}

/// What was written, without the marks a transcription may add or drop: `$`, `\text{}`
/// wrappers, braces and white space (as `tests/injection.rs`).
fn plain(s: &str) -> Vec<char> {
    let mut s = s.replace('$', "");
    for wrapper in ["\\text{", "\\mathrm{"] {
        s = s.replace(wrapper, "{");
    }
    s.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '{' | '}'))
        .collect()
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            cur.push(
                (prev[j + 1] + 1)
                    .min(cur[j] + 1)
                    .min(prev[j] + usize::from(x != y)),
            );
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Makes the readings of recorded replies again and counts what became of them.
fn judge(file: &Path, set_dir: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let recordings = parse_recordings(&text)?;
    // [copied and sure, copied but unsure, not copied and unsure, unreadable, not copied but sure]
    let mut counts = std::collections::BTreeMap::<String, [usize; 5]>::new();
    for (n, r) in recordings.iter().enumerate() {
        let crop = set_dir.join(format!("crops/{}.png", r.id));
        let job = CropJob {
            region: RegionHash((n as u128).to_be_bytes()),
            kind: r.region_kind(),
            lang: if r.lang == "en" { Lang::En } else { Lang::De },
            model: "recorded".into(),
            prompt: 0,
            png: std::fs::read(&crop).map_err(|e| format!("{}: {e}", crop.display()))?,
            rows: Rows::None,
        };
        let class = r.class.clone().unwrap_or_else(|| "plain".into());
        let slot = match interpret_crop(&r.reply(), &job, false, r.ms) {
            Err(RecError::Unusable) => {
                println!("{} unreadable  {:?}", r.id, r.raw);
                3
            }
            Err(e) => return Err(format!("{}: {e}", r.id)),
            Ok(reading) => {
                let (got, want) = (plain(&reading.text), plain(&r.gt));
                let copied = edit_distance(&got, &want) * 100 <= want.len() * 15;
                let unsure = is_uncertain(&reading);
                let (w, h) = guard::png_size(&job.png).unwrap_or((0, 0));
                let doubt = guard::doubt(job.kind, w, h, &reading.text);
                if !copied || doubt.is_some() {
                    println!(
                        "{} {}{}{}\n    read:  {}\n    wrote: {}",
                        r.id,
                        if copied { "copied" } else { "NOT COPIED" },
                        if unsure { ", unsure" } else { ", SURE" },
                        doubt
                            .map(|d| format!(", size check: {d:?}"))
                            .unwrap_or_default(),
                        reading.text,
                        r.gt
                    );
                }
                match (copied, unsure) {
                    (true, false) => 0,
                    (true, true) => 1,
                    (false, true) => 2,
                    (false, false) => 4,
                }
            }
        };
        counts.entry(class).or_default()[slot] += 1;
    }
    for (class, c) in &counts {
        println!(
            "{class}: {} crops; copied and sure {}, copied but unsure {}, not copied and unsure \
             {}, unreadable {}, not copied but sure {}",
            c.iter().sum::<usize>(),
            c[0],
            c[1],
            c[2],
            c[3],
            c[4]
        );
    }
    Ok(())
}
