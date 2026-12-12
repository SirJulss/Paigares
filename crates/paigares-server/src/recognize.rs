//! Reading one piece of handwriting: a line of notes, a table cell or a label in a drawing.
//!
//! The text model reads every piece. When its reading is nothing but a formula, the math model reads
//! the same strokes again (drawn tighter, as it was trained) and its reading is used: it was right more
//! often on formulas (Mathboard's evaluation, docs/BOARD_BACKENDS.md there).
//!
//! Ported from server/recognize.py.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::cleanup::{clean_latex, clean_reading, math_only, tidy_spacing};
use crate::models::{CHAT_TIMEOUT, Model, ModelError, State};

// The rules sit in the system message, before the image: llama-server keeps that prefix cached, so
// only the image and the one-line task are processed for each piece.
const SYSTEM_HEAD: &str = "You transcribe handwritten lecture notes of a computer science student from images.
You copy exactly what is written; you never solve, complete, correct or translate anything.";
const SYSTEM_RULES: &str = r"
Rules:
- Output only the transcription, on one line. No code fences, no quotes, no comments.
- Words stay plain text.
- Put every mathematical expression, formula, variable, set or symbol into $...$ as LaTeX, for example $q_0 \in Q$, $\frac{a}{b}$, $x \leq y$.
- If the whole image is a formula, output only $...$ with the formula.
- Copy spelling, capital letters and punctuation exactly as written. Numbers stay as written.
- If nothing readable is written (a doodle or a shape), output exactly: NONE";
/// per notebook language; other languages get no hint
pub const LANG: [(&str, &str); 2] = [
    ("de", " The notes are mostly German: keep ä, ö, ü and ß."),
    ("en", " The notes are mostly English."),
];
pub const TASK: [(&str, &str); 4] = [
    ("line", "Transcribe this handwritten line."),
    (
        "cell",
        "This is one cell of a handwritten table. Transcribe it. A number or a word is plain text; \
         a single variable letter is math, like $x$.",
    ),
    (
        "label",
        "This is a short label next to a drawing: a state name, an edge label or an axis name. \
         Transcribe it. State names and single letters are math, like $q_0$ or $a$.",
    ),
    (
        "code",
        "This is one handwritten line of program code or pseudocode. Transcribe it exactly as plain text, \
         keeping every symbol, bracket, operator and the indentation. Here: no LaTeX and no $ signs.",
    ),
];
/// Uni-MuMER's training prompt, verbatim (phxember/Uni-MuMER-Data); the image comes first, no system message.
pub const UNIMUMER_PROMPT: &str = "I have an image of a handwritten mathematical expression. \
     Please write out the expression of the formula in the image using LaTeX format.";
pub const KINDS: [&str; 4] = ["line", "cell", "label", "code"];
pub const MAX_PNG: usize = 6 << 20;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub fn system_for(lang: &str) -> String {
    let hint = LANG.iter().find(|(l, _)| *l == lang).map_or("", |(_, h)| h);
    format!("{SYSTEM_HEAD}{hint}{SYSTEM_RULES}")
}

/// The one-line task for a kind of piece.
pub fn task(kind: &str) -> Option<&'static str> {
    TASK.iter().find(|(k, _)| *k == kind).map(|(_, t)| *t)
}

/// A data:image/png;base64 URL (or bare base64) -> checked base64, or None for none.
pub fn png_b64(data_url: Option<&str>) -> Result<Option<String>, ModelError> {
    let Some(data_url) = data_url.filter(|d| !d.is_empty()) else { return Ok(None) };
    let bad = || ModelError::BadRequest("not a PNG, or too large".into());
    let b64 = if data_url.starts_with("data:") { data_url.split_once(',').ok_or_else(bad)?.1 } else { data_url };
    let raw = b64decode(b64).map_err(ModelError::BadRequest)?;
    if raw.len() > MAX_PNG || !raw.starts_with(PNG_SIGNATURE) {
        return Err(bad());
    }
    Ok(Some(STANDARD.encode(raw)))
}

/// Python's base64.b64decode(s, validate=False): characters outside the alphabet are skipped, the
/// data ends at the first complete padding, and a broken length is an error (same messages).
fn b64decode(s: &str) -> Result<Vec<u8>, String> {
    if !s.is_ascii() {
        return Err("string argument should contain only ASCII characters".into());
    }
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(s.len() / 4 * 3 + 3);
    let (mut quad_pos, mut left, mut pads) = (0, 0u8, 0);
    for c in s.bytes() {
        if c == b'=' {
            if quad_pos >= 2 {
                pads += 1;
                if quad_pos + pads >= 4 {
                    return Ok(out);
                }
            }
            continue;
        }
        let Some(v) = value(c) else { continue };
        pads = 0;
        match quad_pos {
            0 => left = v,
            1 => {
                out.push((left << 2) | (v >> 4));
                left = v & 0x0f;
            }
            2 => {
                out.push((left << 4) | (v >> 2));
                left = v & 0x03;
            }
            _ => out.push((left << 6) | v),
        }
        quad_pos = (quad_pos + 1) % 4;
    }
    match quad_pos {
        0 => Ok(out),
        1 => Err(format!(
            "Invalid base64-encoded string: number of data characters ({}) cannot be 1 more than a multiple of 4",
            out.len() / 3 * 4 + 1
        )),
        _ => Err("Incorrect padding".into()),
    }
}

/// A formula up to spacing and ^ vs _ before one character (q_1 and q^{1} are the same).
fn loose(m: &str) -> String {
    // Python's \w: letters, digits (all of Unicode's numbers) and _
    static BRACED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\^_]\{([\p{L}\p{N}_])\}").expect("valid"));
    static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\^_]([\p{L}\p{N}_])").expect("valid"));
    let m: String = m.chars().filter(|c| !crate::cleanup::is_py_space(*c)).collect();
    let m = BRACED.replace_all(&m, "_${1}");
    BARE.replace_all(&m, "_${1}").into_owned()
}

fn cache_key(kind: &str, lang: &str, mode: &str, text_b64: &str, math_b64: Option<&str>) -> String {
    let key = format!("{kind}|{lang}|{mode}|{text_b64}|{}", math_b64.unwrap_or(""));
    hex::encode(Sha256::digest(key.as_bytes()))
}

fn ms_since(t0: Instant) -> Value {
    json!((t0.elapsed().as_secs_f64() * 1000.0).round_ties_even() as i64)
}

/// Python's OrderedDict as a cache: a hit moves to the end, the oldest goes first, and storing a key
/// that is there already keeps its place.
#[derive(Default)]
struct Cache {
    entries: HashMap<String, (u64, Map<String, Value>)>,
    order: BTreeMap<u64, String>,
    next: u64,
}

impl Cache {
    fn hit(&mut self, key: &str) -> Option<Map<String, Value>> {
        let (seq, out) = self.entries.get_mut(key)?;
        self.order.remove(seq);
        *seq = self.next;
        self.order.insert(self.next, key.to_string());
        self.next += 1;
        Some(out.clone())
    }

    fn keep(&mut self, key: String, out: Map<String, Value>, size: usize) {
        if let Some((_, old)) = self.entries.get_mut(&key) {
            *old = out;
        } else {
            self.order.insert(self.next, key.clone());
            self.entries.insert(key, (self.next, out));
            self.next += 1;
        }
        while self.entries.len() > size {
            let Some((_, oldest)) = self.order.pop_first() else { break };
            self.entries.remove(&oldest);
        }
    }
}

/// Reads pieces with the two models; one per server, shared by all requests (`Arc<Recognizer>`).
pub struct Recognizer {
    pub text: Arc<Model>,
    pub math: Option<Arc<Model>>,
    cache: Mutex<Cache>,
    cache_size: usize,
    /// one model computes at a time: on a laptop both share the same cores, and two at once take
    /// far longer than one after the other
    run: tokio::sync::Mutex<()>,
}

impl Recognizer {
    pub fn new(text: Arc<Model>, math: Option<Arc<Model>>) -> Recognizer {
        Recognizer::with_cache_size(text, math, 2000)
    }

    pub fn with_cache_size(text: Arc<Model>, math: Option<Arc<Model>>, cache_size: usize) -> Recognizer {
        Recognizer { text, math, cache: Mutex::default(), cache_size, run: tokio::sync::Mutex::new(()) }
    }

    /// kind: line, cell, label or code. text_png / math_png: data URLs (or bare base64) of the piece
    /// drawn for each model. lang: the notebook's language ("de", "en"), a hint for the text model.
    /// fresh: skip the cache. mode: auto (route), text (text model only) or math (math model only: the
    /// user says it is a formula).
    /// -> {latex, model, raw: {text?, math?}, timings: {text?, math?}, math_error?, ms, cached?}
    pub async fn read(
        &self,
        kind: &str,
        text_png: Option<&str>,
        math_png: Option<&str>,
        lang: &str,
        fresh: bool,
        mode: &str,
    ) -> Result<Value, ModelError> {
        if !["auto", "text", "math"].contains(&mode) {
            return Err(ModelError::BadRequest(format!("unknown mode: {mode}")));
        }
        let Some(task) = task(kind) else {
            return Err(ModelError::BadRequest(format!("unknown kind: {kind}")));
        };
        let (text_b64, math_b64) = (png_b64(text_png)?, png_b64(math_png)?);
        let Some(text_b64) = text_b64 else {
            return Err(ModelError::BadRequest("image missing".into()));
        };
        let key = cache_key(kind, lang, mode, &text_b64, math_b64.as_deref());
        if !fresh && let Some(mut out) = self.lock_cache().hit(&key) {
            out.insert("cached".into(), true.into());
            return Ok(Value::Object(out));
        }
        let t0 = Instant::now();
        if mode == "math"
            && let (Some(math), Some(math_b64)) = (&self.math, &math_b64)
        {
            let (mraw, mt) = {
                let _one_at_a_time = self.run.lock().await;
                math.chat(math_b64, UNIMUMER_PROMPT, None, 256, CHAT_TIMEOUT).await?
            };
            let m = clean_latex(&tidy_spacing(&mraw));
            let mut out = Map::new();
            out.insert("latex".into(), (if m.is_empty() { String::new() } else { format!("${m}$") }).into());
            out.insert("model".into(), "math".into());
            out.insert("raw".into(), json!({"math": mraw}));
            out.insert("timings".into(), json!({"math": mt}));
            out.insert("ms".into(), ms_since(t0));
            return Ok(self.keep(key, out));
        }
        let (raw, timing) = {
            let _one_at_a_time = self.run.lock().await;
            let max_tokens = if kind == "code" { 320 } else { 256 };
            self.text.chat(&text_b64, task, Some(&system_for(lang)), max_tokens, CHAT_TIMEOUT).await?
        };
        let reading = clean_reading(&raw, kind);
        let formula = if kind != "code" && mode == "auto" { math_only(&reading) } else { None };
        let mut out = Map::new();
        out.insert("latex".into(), reading.into());
        out.insert("model".into(), "text".into());
        out.insert("raw".into(), json!({"text": raw}));
        out.insert("timings".into(), json!({"text": timing}));
        if let (Some(formula), Some(math_b64), Some(math)) = (formula, &math_b64, &self.math)
            && matches!(math.state(), State::Ready | State::Starting)
        {
            let answer = {
                let _one_at_a_time = self.run.lock().await;
                math.chat(math_b64, UNIMUMER_PROMPT, None, 256, CHAT_TIMEOUT).await
            };
            match answer {
                Ok((mraw, mt)) => {
                    let m = clean_latex(&tidy_spacing(&mraw));
                    out["raw"]["math"] = mraw.into();
                    out["timings"]["math"] = mt;
                    // the same up to spacing and ^ vs _ on a digit (q_1 / q^{1}): the text model's
                    // reading is the usual one; anything else: the math model knows formulas better
                    if !m.is_empty() && loose(&m) != loose(&formula) {
                        out["latex"] = format!("${m}$").into();
                        out["model"] = "math".into();
                    }
                }
                // the text model's reading stands
                Err(e) => {
                    out.insert("math_error".into(), e.to_string().into());
                }
            }
        }
        out.insert("ms".into(), ms_since(t0));
        Ok(self.keep(key, out))
    }

    fn lock_cache(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, key: String, out: Map<String, Value>) -> Value {
        self.lock_cache().keep(key, out.clone(), self.cache_size);
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use super::*;
    use crate::models::Role;
    use crate::models::fake::FakeLlama;

    /// tiny_png() in tests/test_server.py: a 1x1 PNG.
    const TINY: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGP4DwABAQEAsTj2FAAAAABJRU5ErkJggg==";

    fn tiny_png() -> String {
        format!("data:image/png;base64,{TINY}")
    }

    fn sha(s: &str) -> String {
        hex::encode(Sha256::digest(s.as_bytes()))
    }

    struct Setup {
        _dir: tempfile::TempDir,
        text: FakeLlama,
        math: FakeLlama,
        rec: Recognizer,
    }

    /// ServerTest.setUpClass: both models served by stand-ins with scripted replies.
    async fn setup(cache_size: usize) -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let text_name = "Qwen3VL-2B-Instruct-Q8_0.gguf";
        let math_name = "Uni-MuMER-Qwen3-VL-2B.Q8_0.gguf";
        let text = FakeLlama::start(
            text_name,
            &[("cell", "$\\alpha$"), ("label", "$q_1$"), ("code", "```\nx = 1\n```"), ("line", "$x ^ 2$")],
        )
        .await;
        let math = FakeLlama::start(math_name, &[("formula", "q ^ { 1 }")]).await;
        let d = dir.path();
        std::fs::write(d.join("p"), b"x").unwrap();
        let mk = |role, fake: &FakeLlama, name: &str| {
            std::fs::write(d.join(name), b"x").unwrap();
            let log = d.join(format!("{role}.log"));
            Arc::new(Model::new(role, d.join(name), d.join("p"), fake.port, None, log, vec![]))
        };
        let (tm, mm) = (mk(Role::Text, &text, text_name), mk(Role::Math, &math, math_name));
        for m in [&tm, &mm] {
            m.start().await;
            assert!(m.wait_ready(Duration::from_secs(10)).await, "{}", m.status().await);
        }
        let rec = Recognizer::with_cache_size(tm, Some(mm), cache_size);
        Setup { _dir: dir, text, math, rec }
    }

    async fn read(rec: &Recognizer, kind: &str, text: Option<&str>, math: Option<&str>, mode: &str) -> Value {
        rec.read(kind, text, math, "en", false, mode).await.unwrap()
    }

    /// ServerTest.test_router, without the HTTP around it.
    #[tokio::test]
    async fn router() {
        let Setup { text, math, rec, .. } = setup(2000).await;
        let png = tiny_png();
        let png = Some(png.as_str());
        let r = read(&rec, "line", png, png, "auto").await;
        assert_eq!((&r["model"], &r["latex"]), (&json!("math"), &json!("$q^{1}$")), "a formula: the math model's reading wins");
        math.clear();
        let r = read(&rec, "line", png, None, "auto").await;
        assert_eq!((&r["model"], &r["latex"]), (&json!("text"), &json!("$x ^ 2$")), "no math image: only the text model");
        assert_eq!(math.calls(), Vec::<Value>::new());
        math.clear();
        let r = read(&rec, "code", png, png, "auto").await;
        assert_eq!(r["latex"], "x = 1");
        assert_eq!(math.calls(), Vec::<Value>::new(), "code never goes to the math model");
        let r = read(&rec, "label", png, png, "auto").await;
        assert_eq!((&r["latex"], &r["model"], r.get("cached")), (&json!("$q_1$"), &json!("text"), None), "q_1 vs q^{{1}}: the usual reading");
        let r = read(&rec, "label", png, png, "auto").await;
        assert_eq!(r["cached"], true);
        let r = read(&rec, "cell", png, png, "math").await;
        assert_eq!((&r["model"], &r["latex"]), (&json!("math"), &json!("$q^{1}$")), "the user said: a formula");
        let r = read(&rec, "line", png, png, "text").await;
        assert_eq!((&r["model"], &r["latex"]), (&json!("text"), &json!("$x ^ 2$")), "the user said: text");
        let calls = text.calls();
        let sys_msg = &calls.last().unwrap()["messages"][0];
        assert_eq!(sys_msg["role"], "system");
        assert!(sys_msg["content"].as_str().unwrap().contains("mostly English"), "no lang: English");
        let r = rec.read("line", png, None, "de", false, "auto").await;
        assert!(r.is_ok(), "{r:?}");
        assert!(text.calls().last().unwrap()["messages"][0]["content"].as_str().unwrap().contains("mostly German"));
    }

    /// The result object, field by field and in Python's order.
    #[tokio::test]
    async fn result_like_python() {
        let Setup { text, math, rec, .. } = setup(2000).await;
        let png = tiny_png();
        let r = read(&rec, "line", Some(&png), Some(&png), "auto").await;
        let keys: Vec<&String> = r.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["latex", "model", "raw", "timings", "ms"]);
        assert_eq!(r["raw"], json!({"text": "$x ^ 2$", "math": "q ^ { 1 }"}));
        let t = json!({"prompt_n": 10, "predicted_n": 5, "ms": 2});
        assert_eq!(r["timings"], json!({"text": t, "math": t}));
        assert!(r["ms"].is_i64());
        let body = &text.calls()[0];
        assert_eq!(body["max_tokens"], 256);
        assert_eq!(body["messages"][0]["content"], system_for("en"));
        assert_eq!(body["messages"][1]["content"][0]["image_url"]["url"], tiny_png());
        assert_eq!(body["messages"][1]["content"][1]["text"], task("line").unwrap());
        let body = &math.calls()[0];
        assert_eq!(body["messages"].as_array().unwrap().len(), 1, "no system message for Uni-MuMER");
        assert_eq!(body["messages"][0]["content"][1]["text"], UNIMUMER_PROMPT);
        read(&rec, "code", Some(&png), None, "auto").await;
        assert_eq!(text.calls().last().unwrap()["max_tokens"], 320);

        // the math model fails: the text model's reading stands, with the error
        math.state.chat_status.store(500, Ordering::SeqCst);
        let r = rec.read("line", Some(&png), Some(&png), "en", true, "auto").await.unwrap();
        assert_eq!((&r["model"], &r["latex"]), (&json!("text"), &json!("$x ^ 2$")));
        assert_eq!(r["math_error"], "math: HTTP 500 b\"boom 'x'\"");
        assert_eq!(r.as_object().unwrap().keys().next_back().unwrap(), "ms");
        let err = rec.read("cell", Some(&png), Some(&png), "en", false, "math").await.unwrap_err();
        assert_eq!(err, ModelError::Unavailable("math: HTTP 500 b\"boom 'x'\"".into()));
    }

    /// ServerTest.test_bad_requests (the recognition part) and what Python's base64 makes of odd input.
    #[tokio::test]
    async fn bad_requests() {
        fn bad<T>(m: &str) -> Result<T, ModelError> {
            Err(ModelError::BadRequest(m.into()))
        }
        let Setup { rec, .. } = setup(2000).await;
        let png = tiny_png();
        let r = rec.read("line", Some("data:image/png;base64,AAAA"), None, "en", false, "auto").await;
        assert_eq!(r, bad("not a PNG, or too large"));
        assert_eq!(rec.read("line", Some(&png), None, "en", false, "fast").await, bad("unknown mode: fast"));
        assert_eq!(rec.read("table", Some(&png), None, "en", false, "auto").await, bad("unknown kind: table"));
        assert_eq!(rec.read("line", None, Some(&png), "en", false, "auto").await, bad("image missing"));
        assert_eq!(rec.read("line", Some(""), None, "en", false, "auto").await, bad("image missing"));
        assert_eq!(rec.read("line", Some(&png), Some("AAA"), "en", false, "auto").await, bad("Incorrect padding"));

        assert_eq!(png_b64(Some("data:,")), bad("not a PNG, or too large"));
        assert_eq!(
            png_b64(Some("AAAAA")),
            bad("Invalid base64-encoded string: number of data characters (5) cannot be 1 more than a multiple of 4")
        );
        assert_eq!(png_b64(Some("AA=")), bad("Incorrect padding"));
        assert_eq!(png_b64(Some("ä")), bad("string argument should contain only ASCII characters"));
        let spaced = format!("data:image/png;base64,{}\n {}!!", &TINY[..10], &TINY[10..]);
        for ok in [spaced, format!("{TINY}=="), format!("={TINY}"), format!("{}={}", &TINY[..4], &TINY[4..])] {
            assert_eq!(png_b64(Some(&ok)), Ok(Some(TINY.to_string())), "{ok:?}");
        }
        assert_eq!(png_b64(Some(TINY.trim_end_matches('='))), bad("Incorrect padding"));
        assert_eq!(png_b64(None), Ok(None));
        let big = STANDARD.encode([PNG_SIGNATURE, &vec![0; MAX_PNG]].concat());
        assert_eq!(png_b64(Some(&big)), bad("not a PNG, or too large"));
    }

    /// The prompts, byte for byte as server/recognize.py has them (SHA-256 of Python's strings).
    #[test]
    fn prompts_like_python() {
        assert_eq!(sha(&system_for("de")), "526ad7c2c7f516422ac66ba21b5ce224cd33054f604f2c71c5f9b36596493db5");
        assert_eq!(sha(&system_for("en")), "87068eb8985ac266330c799c88844b5725916848e23abaf7949439d2cec6d13c");
        assert_eq!(sha(&system_for("fr")), "5b640bf2f30bead191632d96b3b2a57e1b806dbea8d6e87554ccdb9765d4cc54");
        assert_eq!(sha(task("line").unwrap()), "14a50a5683fccbd207833f56265b58c10dcbad216ce6f9223d01c0f317ddea46");
        assert_eq!(sha(task("cell").unwrap()), "b669db892bd6cc353f8771f0a2a7c2e4bbb77beb2e533848ead95db59747db07");
        assert_eq!(sha(task("label").unwrap()), "5d20277fdd63bc4821ae8bc5bd92f7a8bc67dd73499e8ec447676e053ca50f63");
        assert_eq!(sha(task("code").unwrap()), "16f0121b56a0e6703e8d2fd6c365286347d12a9b133a467b1cdbeb26c826f627");
        assert_eq!(sha(UNIMUMER_PROMPT), "26a24ece367b5dede8a8d929de514beab4e941664d28383597a0f2a98fdbe672");
        assert_eq!(KINDS.map(|k| task(k).is_some()), [true; 4]);
    }

    #[test]
    fn cache_keys_and_loose_like_python() {
        assert_eq!(cache_key("line", "de", "auto", TINY, None), "e139dd4b0a6f4f1de244c6ff8feb42e61ab27a6faef093471e7c4ffa284de9b9");
        assert_eq!(cache_key("cell", "en", "math", TINY, Some(TINY)), "af96d6a0a3533717adab10e839143d2e8504b3fa67f70c06bacf2e4c40bf507b");
        let got: Vec<String> = ["q^{1}", "q_1", "x ^ 2", "a^{bc}", "x_{ä}", "x^½", "x^{a\u{301}}", "x_ 1"].map(loose).to_vec();
        assert_eq!(got, ["q_1", "q_1", "x_2", "a^{bc}", "x_ä", "x_½", "x^{a\u{301}}", "x_1"]);
    }

    /// What axum handlers share and await has to be Send (and the shared parts Sync).
    #[test]
    fn shareable_across_handlers() {
        fn send<T: Send>(_: &T) {}
        fn shared<T: Send + Sync>() {}
        shared::<Recognizer>();
        shared::<Model>();
        let m = Arc::new(Model::new(Role::Text, "m".into(), "p".into(), 1, None, "l".into(), vec![]));
        let rec = Recognizer::new(m.clone(), None);
        send(&rec.read("line", None, None, "en", false, "auto"));
        send(&m.start());
        send(&m.status());
        send(&m.stop());
        send(&m.chat("", "", None, 1, CHAT_TIMEOUT));
        send(&crate::export::compile_pdf(Path::new("x.tex"), false, Path::new("."), crate::export::TIMEOUT));
    }

    /// The oldest reading goes first; a hit counts as new; a fresh reading replaces the old one in place.
    #[tokio::test]
    async fn cache_order() {
        let Setup { text, rec, .. } = setup(2).await;
        let png = tiny_png();
        let read = |kind: &'static str, fresh: bool| rec.read(kind, Some(&png), None, "en", fresh, "text");
        let calls = || text.calls().len();
        read("line", false).await.unwrap();
        read("cell", false).await.unwrap();
        assert_eq!(read("line", false).await.unwrap()["cached"], true);
        read("label", false).await.unwrap(); // cell was the oldest: gone
        assert_eq!(calls(), 3);
        assert_eq!(read("line", false).await.unwrap()["cached"], true);
        assert_eq!(read("label", false).await.unwrap()["cached"], true);
        assert!(read("cell", false).await.unwrap().get("cached").is_none());
        assert_eq!(calls(), 4);
        let r = read("cell", true).await.unwrap();
        assert!(r.get("cached").is_none(), "fresh: read again");
        assert_eq!(calls(), 5);
    }

    /// By hand, against the real models (one pair needs about 5 GB of memory):
    ///
    ///     node tools/pieces.mjs 7 > /tmp/p.json && python3 tools/render_pieces.py /tmp/p.json /tmp/pieces
    ///     PAIGARES_SMOKE_PIECES=/tmp/pieces cargo test -p paigares-server --lib smoke -- --ignored --nocapture
    ///
    /// Starts llama-server for both models on ports 8881 and 8882 (PAIGARES_SMOKE_PORTS="a b" for others),
    /// reads the pieces, has server/recognize.py read the same pieces from the same servers, compares
    /// the two, and stops the servers it started. PAIGARES_MODELS, PAIGARES_LLAMA_SERVER, PAIGARES_SMOKE_N
    /// (how many pieces, default 10) and PAIGARES_SMOKE_LANG (default en) change the rest.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs the models and llama-server, see the doc comment"]
    async fn smoke_real_models() {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let models = PathBuf::from(env("PAIGARES_MODELS", "/home/user/models"));
        let hint = env("PAIGARES_LLAMA_SERVER", "/home/user/tools/llama.cpp/build/bin/llama-server");
        let binary = crate::models::find_llama_server(Some(Path::new(&hint)));
        let pieces = PathBuf::from(std::env::var("PAIGARES_SMOKE_PIECES").expect("PAIGARES_SMOKE_PIECES: a folder of rendered pieces"));
        let n: usize = env("PAIGARES_SMOKE_N", "10").parse().unwrap();
        let lang = env("PAIGARES_SMOKE_LANG", "en");
        let ports: Vec<u16> = env("PAIGARES_SMOKE_PORTS", "8881 8882").split(' ').map(|p| p.parse().unwrap()).collect();
        let logs = tempfile::tempdir().unwrap();
        let mk = |role: Role, port: u16| {
            let f = crate::models::model_files(role, "standard").unwrap();
            let log = logs.path().join(format!("{role}.log"));
            Arc::new(Model::new(role, models.join(f.model), models.join(f.mmproj), port, binary.clone(), log, vec![]))
        };
        let (text, math) = (mk(Role::Text, ports[0]), mk(Role::Math, ports[1]));
        let t0 = Instant::now();
        text.start().await;
        math.start().await;
        println!("llama-server pids: text {:?}, math {:?}", text.pid(), math.pid());
        let ready = text.wait_ready(crate::models::START_TIMEOUT).await && math.wait_ready(crate::models::START_TIMEOUT).await;
        assert!(ready, "{} {}", text.status().await, math.status().await);
        println!("both ready after {:.1} s", t0.elapsed().as_secs_f64());

        let mut names: Vec<String> = std::fs::read_dir(&pieces)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with("-text.png"))
            .collect();
        names.sort();
        names.truncate(n);
        let items: Vec<(String, PathBuf, PathBuf)> = names
            .iter()
            .map(|name| {
                let kind = name.split('-').nth(1).unwrap().to_string();
                let math_png = name.replace("-text.png", "-math.png");
                (kind, pieces.join(name), pieces.join(math_png))
            })
            .collect();
        let b64 = |p: &Path| STANDARD.encode(std::fs::read(p).unwrap());

        let rec = Recognizer::new(text.clone(), Some(math.clone()));
        let mut ours = Vec::new();
        for (kind, tp, mp) in &items {
            ours.push(rec.read(kind, Some(&b64(tp)), Some(&b64(mp)), &lang, false, "auto").await.unwrap());
        }

        let script = r#"
import base64, json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from server.models import Model
from server.recognize import Recognizer
tport, mport, lang, items = int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], json.loads(sys.argv[5])
mk = lambda role, port: Model(role, Path("x"), Path("x"), port, None, Path("/dev/null"), state="ready")
rec = Recognizer(mk("text", tport), mk("math", mport))
b64 = lambda p: base64.b64encode(Path(p).read_bytes()).decode()
print(json.dumps([rec.read(kind, b64(t), b64(m), lang) for kind, t, m in items]))
"#;
        let paths: Vec<(&str, String, String)> =
            items.iter().map(|(k, t, m)| (k.as_str(), t.display().to_string(), m.display().to_string())).collect();
        let out = std::process::Command::new("python3")
            .args(["-c", script, &root.display().to_string(), &ports[0].to_string(), &ports[1].to_string(), &lang])
            .arg(serde_json::to_string(&paths).unwrap())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let theirs: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();

        let mut differ = 0;
        for ((kind, tp, _), (r, p)) in items.iter().zip(ours.iter().zip(&theirs)) {
            let same = r["latex"] == p["latex"] && r["model"] == p["model"] && r["raw"] == p["raw"];
            differ += usize::from(!same);
            println!(
                "{} {kind:5} {}\n  rust   {:5} {:6} ms  {}  raw {}\n  python {:5} {:6} ms  {}  raw {}",
                if same { "same" } else { "DIFF" },
                tp.file_name().unwrap().to_string_lossy(),
                r["model"].as_str().unwrap(),
                r["ms"],
                r["latex"],
                r["raw"],
                p["model"].as_str().unwrap(),
                p["ms"],
                p["latex"],
                p["raw"],
            );
        }
        text.stop().await;
        math.stop().await;
        assert_eq!(differ, 0, "readings that differ from Python's");
    }
}
