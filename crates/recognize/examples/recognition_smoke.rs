//! A manual check of the reader with the real model (not part of CI): reads the committed
//! synthetic crops through llama-server and prints what comes back next to the reference text.
//!
//! ```sh
//! paigares models fetch --data ~/paigares-data          # once, about 1.6 GB
//! cargo run --release -p paigares-recognize --example recognition_smoke -- \
//!     --models ~/paigares-data/models [--llama /path/to/llama-server] [--model ID] [--pen]
//! ```
//!
//! `--pen` reads as during a pen session (half the cores). The run directory with the socket
//! and llama-server's log is a temporary directory that is printed at the start.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use paigares_model::CancelToken;
use paigares_model::{Lang, RegionHash};
use paigares_recognize::download::installed;
use paigares_recognize::supervisor::Transport;
use paigares_recognize::{
    CropJob, GOLDEN_RECORDINGS, LlamaConfig, LlamaRecognizer, RecError, Recognizer, block_on,
    find_llama_server, is_uncertain, manifest, parse_recordings,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let Some(models) = value("--models").map(PathBuf::from) else {
        eprintln!("usage: recognition_smoke --models DIR [--llama FILE] [--model ID] [--pen]");
        return ExitCode::from(2);
    };
    let manifest = manifest();
    let id = value("--model").unwrap_or_else(|| manifest.default_reader().id().to_string());
    let Some(spec) = manifest.model(&id) else {
        eprintln!("the manifest has no model {id}");
        return ExitCode::from(2);
    };
    if !installed(&models, &spec) {
        eprintln!(
            "{id} is not in {}: run `paigares models fetch`",
            models.display()
        );
        return ExitCode::from(2);
    }
    let named = value("--llama").map(PathBuf::from);
    let Some(binary) = named.or_else(|| find_llama_server(None)) else {
        eprintln!("no llama-server found: pass --llama or set PAIGARES_LLAMA_SERVER");
        return ExitCode::from(2);
    };
    let run_dir = std::env::temp_dir().join(format!("paigares-smoke-{}", std::process::id()));
    println!(
        "model {id}, llama-server {}, run directory {}",
        binary.display(),
        run_dir.display()
    );
    let cfg = LlamaConfig {
        binary,
        models_dir: models,
        run_dir,
        model: id.clone(),
        transport: Transport::Auto,
    };
    let reader = match LlamaRecognizer::new(manifest, cfg) {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    reader.pen_session(args.iter().any(|a| a == "--pen"));

    let crops = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crops");
    let recordings = parse_recordings(GOLDEN_RECORDINGS).expect("the committed recordings parse");
    let (mut same, mut failed, mut times) = (0, 0, Vec::new());
    for (n, r) in recordings.iter().enumerate() {
        let png = std::fs::read(crops.join(format!("{}.png", r.id))).expect("a committed crop");
        let job = CropJob {
            region: RegionHash([n as u8; 16]),
            kind: r.region_kind(),
            lang: if r.lang == "en" { Lang::En } else { Lang::De },
            model: id.clone(),
            prompt: reader.prompt_version(),
            png,
            rows: Default::default(),
        };
        let t0 = Instant::now();
        match block_on(reader.read(job, CancelToken::new())) {
            Ok(reading) => {
                let wall = t0.elapsed().as_millis();
                times.push(wall);
                same += usize::from(reading.text == r.want);
                println!(
                    "{} {:7} {wall:6} ms  conf {:3}{}  {}\n{:37}{}",
                    r.id,
                    r.kind,
                    reading.conf,
                    if is_uncertain(&reading) { " ?" } else { "  " },
                    reading.text,
                    "wrote: ",
                    r.gt
                );
                for alt in &reading.alts {
                    println!("{:37}{} ({})", "or: ", alt.text, alt.conf);
                }
            }
            // the model answered NONE: a valid outcome, shown as "Nicht lesbar"
            Err(RecError::Unusable) => {
                println!("{} {:7} unreadable; wrote: {}", r.id, r.kind, r.gt);
            }
            Err(e) => {
                failed += 1;
                println!("{} {:7} FAILED: {e}", r.id, r.kind);
            }
        }
    }
    times.sort_unstable();
    let p50 = times.get(times.len() / 2).copied().unwrap_or(0);
    let max = times.last().copied().unwrap_or(0);
    println!(
        "\n{} crops: {same} read as in the recording, {failed} failed; wall time p50 {p50} ms, max {max} ms",
        recordings.len()
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
