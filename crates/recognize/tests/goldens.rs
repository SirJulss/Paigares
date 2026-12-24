//! Golden tests on recorded model output: the cleanup against what the Python cleanup of
//! Paigares 0.3 made of the same replies, and the replay reader on the committed crops.

use std::path::Path;

use paigares_model::CancelToken;
use paigares_model::{Lang, RegionHash, RegionKind};
use paigares_recognize::cleanup::{clean_latex, clean_reading, tidy_spacing};
use paigares_recognize::{
    CropJob, GOLDEN_RECORDINGS, RecError, Recognizer, ReplayRecognizer, block_on, is_uncertain,
    manifest, parse_recordings,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Golden {
    kind: String,
    raw: String,
    want: String,
}

/// 465 replies of Qwen3-VL-2B, Qwen3.5-2B and Uni-MuMER to the synthetic crops of SP-MODELS,
/// each with the reading `server/cleanup.py` of 0.3 produced.
#[test]
fn cleanup_matches_the_python_cleanup_on_recorded_replies() {
    let text = include_str!("fixtures/cleanup-goldens.jsonl");
    let mut n = 0;
    for line in text.lines() {
        let g: Golden = serde_json::from_str(line).unwrap();
        let got = match g.kind.as_str() {
            "unimumer" => {
                let m = clean_latex(&tidy_spacing(&g.raw));
                if m.is_empty() {
                    String::new()
                } else {
                    format!("${m}$")
                }
            }
            "code" => clean_reading(&g.raw, RegionKind::Code),
            "label" => clean_reading(&g.raw, RegionKind::Label),
            "line" => clean_reading(&g.raw, RegionKind::Line),
            other => panic!("unknown kind {other}"),
        };
        assert_eq!(got, g.want, "{} reply {:?}", g.kind, g.raw);
        n += 1;
    }
    assert!(n >= 400, "{n} goldens");
}

fn crop(id: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/crops")
        .join(format!("{id}.png"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn job(n: u8, kind: RegionKind, lang: Lang, png: Vec<u8>) -> CropJob {
    let spec = manifest().default_reader();
    CropJob {
        region: RegionHash([n; 16]),
        kind,
        lang,
        model: spec.id().to_string(),
        prompt: spec.prompts.version,
        png,
        rows: Default::default(),
    }
}

/// Every committed crop is answered with its recording, cleaned like a live reply.
#[test]
fn the_replay_reader_answers_the_committed_crops() {
    let replay = ReplayRecognizer::golden();
    let recordings = parse_recordings(GOLDEN_RECORDINGS).unwrap();
    assert_eq!(recordings.len(), 24);
    let (mut unsure, mut with_alts) = (0, 0);
    for (n, r) in recordings.iter().enumerate() {
        let lang = if r.lang == "en" { Lang::En } else { Lang::De };
        let job = job(n as u8, r.region_kind(), lang, crop(&r.id));
        let got = block_on(replay.read(job, CancelToken::new()));
        if r.want.is_empty() {
            assert_eq!(got, Err(RecError::Unusable), "{}", r.id);
            continue;
        }
        let reading = got.unwrap_or_else(|e| panic!("{}: {e}", r.id));
        assert_eq!(reading.text, r.want, "{}", r.id);
        assert_eq!(reading.token_conf.len(), r.probs.len(), "{}", r.id);
        assert_eq!(reading.ms, r.ms, "{}", r.id);
        assert!(reading.alts.len() <= 3);
        assert!(
            reading
                .alts
                .iter()
                .all(|a| a.text != reading.text && !a.text.is_empty())
        );
        unsure += usize::from(is_uncertain(&reading));
        if r.id == "F001" {
            // A matrix read as a set; the model wavered between its closing brace and a space.
            assert!(is_uncertain(&reading), "{:?}", reading.token_conf);
        }
        with_alts += usize::from(!reading.alts.is_empty());
    }
    // the set was picked half sure, half with a token below the threshold
    assert!((8..=16).contains(&unsure), "{unsure} unsure readings");
    assert!(with_alts >= 2, "{with_alts} readings with alternatives");
    assert_eq!(replay.seen().len(), 24);
}

#[test]
fn an_unknown_crop_has_no_recording_unless_a_default_is_set() {
    let png = b"\x89PNG\r\n\x1a\nunknown".to_vec();
    let replay = ReplayRecognizer::golden();
    let got = block_on(replay.read(
        job(1, RegionKind::Line, Lang::De, png.clone()),
        CancelToken::new(),
    ));
    assert_eq!(
        got,
        Err(RecError::Backend("no recording for this crop".into()))
    );

    let replay = ReplayRecognizer::new("test").with_default(RegionKind::Math, "$a^2 + b^2$");
    let reading = block_on(replay.read(
        job(1, RegionKind::Math, Lang::De, png.clone()),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(reading.text, "$a^2 + b^2$");
    assert!(!is_uncertain(&reading));
    // a default stands in for any crop: it stays sure on one it is far too short for, where
    // the same words as the reply to that crop are doubted
    let wide = crop("T001");
    let replay = ReplayRecognizer::new("test").with_default(RegionKind::Line, "Banane");
    let reading = block_on(replay.read(
        job(4, RegionKind::Line, Lang::De, wide.clone()),
        CancelToken::new(),
    ))
    .unwrap();
    assert!(!is_uncertain(&reading));
    let token = paigares_recognize::chat::Token {
        bytes: b"Banane".to_vec(),
        logprob: -0.01,
        top: Vec::new(),
    };
    let reply = paigares_recognize::chat::RawReply {
        text: "Banane".into(),
        tokens: vec![token],
        truncated: false,
        model_ms: Some(1),
    };
    let replay = ReplayRecognizer::new("test").with_crop(&wide, reply);
    let reading =
        block_on(replay.read(job(5, RegionKind::Line, Lang::De, wide), CancelToken::new()))
            .unwrap();
    assert!(is_uncertain(&reading));
    assert!(
        block_on(replay.read(job(2, RegionKind::Line, Lang::De, png), CancelToken::new())).is_err()
    );

    let cancel = CancelToken::new();
    cancel.cancel();
    let replay = ReplayRecognizer::golden();
    assert_eq!(
        block_on(replay.read(job(3, RegionKind::Line, Lang::De, crop("T001")), cancel)),
        Err(RecError::Cancelled)
    );
}

/// Regression (issue 99): asked with the task of a line ("write out its words exactly"), the
/// model wrote formulas down as text: 45 of 80 came out exact, 53 with the prompts of 0.3 and
/// 54 with a task of their own.
#[test]
fn a_formula_is_asked_for_its_symbols() {
    let p = manifest().default_reader().prompts;
    let task = p.task(RegionKind::Math).unwrap();
    assert!(
        task.contains("formula") && task.contains("symbols exactly"),
        "{task}"
    );
    assert!(!task.contains("words"), "{task}");
}

/// Regression (issue 99): the reply `L = {a^n b^n | n ≥ 0}` came out as a set without braces.
#[test]
fn the_braces_of_a_set_are_drawn() {
    let read = |kind, raw| {
        let replay = ReplayRecognizer::new("test").with_default(kind, raw);
        let job = job(1, kind, Lang::De, b"\x89PNG\r\n\x1a\nany".to_vec());
        block_on(replay.read(job, CancelToken::new())).unwrap().text
    };
    assert_eq!(
        read(RegionKind::Math, "L = {a^n b^n | n ≥ 0}"),
        r"L = $\{a^n b^n | n \geq 0\}$"
    );
    assert_eq!(
        read(RegionKind::Line, r"Sei $w \in {a, b}^*$ ein Wort {kurz}."),
        r"Sei $w \in \{a, b\}^*$ ein Wort {kurz}."
    );
    let same = r"$x_{1, 2} = \frac{a, b}{c}$";
    assert_eq!(read(RegionKind::Math, same), same);
}
