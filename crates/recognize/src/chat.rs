//! One reading as a chat completion: the request llama-server gets, the streamed reply, and
//! what becomes of it (cleanup, confidence, alternatives).

use std::time::Instant;

use paigares_model::CancelToken;
use paigares_model::reading::DOUBTED;
use paigares_model::{Lang, RegionKind};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::cleanup::{clean_latex, clean_reading, has_empty_formula, plain_commands, tidy_spacing};
use crate::http::{self, Endpoint, HttpError, Request, SseLines};
use crate::manifest::PromptSet;
use crate::{Alt, CropJob, Reading, RecError, Rows, token_cap};

/// A token below this probability (in percent) is unsure, and so is a reading that has one
/// (plan "Erkennen und Korrigieren", calibrated on the golden set).
pub const CONFIDENCE_THRESHOLD: u8 = paigares_model::reading::UNCERTAIN_BELOW;
/// Alts per reading.
pub const MAX_ALTERNATIVES: usize = paigares_model::reading::ALTS_MAX;
/// Top tokens asked for per position.
pub const N_PROBS: u8 = 5;
/// A runner-up below this probability is noise, not an alternative.
const MIN_ALTERNATIVE_P: f64 = 0.05;
/// The largest crop accepted, as in 0.3.
pub const MAX_PNG: usize = 6 << 20;
/// Most tokens kept from one reply, whatever the server sends.
const MAX_TOKENS: usize = paigares_model::reading::TOKENS_MAX;
/// Most bytes of text kept from one reply: what a stored reading may hold.
const MAX_TEXT: usize = paigares_model::reading::READING_TEXT_MAX;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Whether a reading has an unsure part: it exports as ink until the owner confirms it.
///
/// The rule of `ReadingV1::is_uncertain`: a token below the threshold, or the mean when there
/// are no token confidences.
pub fn is_uncertain(reading: &Reading) -> bool {
    if reading.token_conf.is_empty() {
        reading.conf < CONFIDENCE_THRESHOLD
    } else {
        reading.token_conf.iter().any(|c| *c < CONFIDENCE_THRESHOLD)
    }
}

/// Standard base64 with padding.
pub(crate) fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The JSON body of the chat completion for one crop: temperature 0, the kind's token cap,
/// the top five tokens per position, no thinking, streamed.
pub fn request_body(
    prompts: &PromptSet,
    kind: RegionKind,
    lang: Lang,
    png: &[u8],
) -> Result<Vec<u8>, RecError> {
    request_body_for(prompts, kind, Rows::None, lang, png)
}

/// [`request_body`] for a crop whose ink has rows between tall brackets
/// ([`crate::CropJob::rows`]).
pub fn request_body_for(
    prompts: &PromptSet,
    kind: RegionKind,
    rows: Rows,
    lang: Lang,
    png: &[u8],
) -> Result<Vec<u8>, RecError> {
    if png.len() > MAX_PNG || !png.starts_with(PNG_SIGNATURE) {
        return Err(RecError::Backend(
            "the crop is not a PNG, or too large".into(),
        ));
    }
    let task = prompts.task_for(kind, rows).ok_or_else(|| {
        RecError::Backend(format!("prompt set {} cannot read {kind:?}", prompts.id))
    })?;
    let image = json!({
        "type": "image_url",
        "image_url": {"url": format!("data:image/png;base64,{}", base64(png))},
    });
    let text = json!({"type": "text", "text": task});
    let mut messages = Vec::new();
    if let Some(system) = prompts.system(lang) {
        messages.push(json!({"role": "system", "content": system}));
    }
    messages.push(json!({"role": "user", "content": [image, text]}));
    let body = json!({
        "messages": messages,
        "temperature": 0,
        "max_tokens": token_cap(kind),
        "cache_prompt": true,
        "n_probs": N_PROBS,
        "stream": true,
        "chat_template_kwargs": {"enable_thinking": false},
    });
    Ok(body.to_string().into_bytes())
}

/// One generated token with its runners-up.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// The token's bytes; a token may be part of a UTF-8 character.
    pub bytes: Vec<u8>,
    /// Its natural-log probability.
    pub logprob: f64,
    /// The top tokens at this position, the chosen one usually first.
    pub top: Vec<(Vec<u8>, f64)>,
}

/// What a model answered, before cleanup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawReply {
    /// The text as sent.
    pub text: String,
    /// The tokens with their probabilities; empty when the server sent none.
    pub tokens: Vec<Token>,
    /// The token cap ended the reply.
    pub truncated: bool,
    /// llama-server's own time for prompt and generation, in ms.
    pub model_ms: Option<u32>,
}

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
    timings: Option<Timings>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    delta: Option<Delta>,
    logprobs: Option<LogProbs>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

#[derive(Deserialize)]
struct LogProbs {
    #[serde(default)]
    content: Vec<TokenProb>,
}

#[derive(Deserialize)]
struct TokenProb {
    #[serde(default)]
    token: String,
    bytes: Option<Vec<u8>>,
    #[serde(default)]
    logprob: f64,
    #[serde(default)]
    top_logprobs: Vec<TopProb>,
}

#[derive(Deserialize)]
struct TopProb {
    #[serde(default)]
    token: String,
    bytes: Option<Vec<u8>>,
    #[serde(default)]
    logprob: f64,
}

#[derive(Deserialize)]
struct Timings {
    prompt_ms: Option<f64>,
    predicted_ms: Option<f64>,
}

/// Collects the events of a streamed chat completion.
#[derive(Default)]
pub struct ReplyCollector {
    reply: RawReply,
    done: bool,
}

impl ReplyCollector {
    /// Takes one `data:` payload. Errors on anything that is not a chunk of a chat completion.
    pub fn event(&mut self, data: &[u8]) -> Result<(), HttpError> {
        if data == b"[DONE]" {
            self.done = true;
            return Ok(());
        }
        let chunk: Chunk = serde_json::from_slice(data)
            .map_err(|_| HttpError::Protocol("an event is not JSON"))?;
        if chunk.error.is_some() {
            return Err(HttpError::Protocol(
                "the server reported an error in the stream",
            ));
        }
        if let Some(t) = chunk.timings {
            let ms = t.prompt_ms.unwrap_or(0.0) + t.predicted_ms.unwrap_or(0.0);
            if ms.is_finite() && ms >= 0.0 {
                self.reply.model_ms = Some(ms.min(f64::from(u32::MAX)) as u32);
            }
        }
        for choice in chunk.choices.into_iter().take(1) {
            if let Some(content) = choice.delta.and_then(|d| d.content) {
                self.reply.text.push_str(&content);
            }
            for t in choice.logprobs.map(|l| l.content).unwrap_or_default() {
                let top = t
                    .top_logprobs
                    .into_iter()
                    .take(usize::from(N_PROBS))
                    .map(|a| (a.bytes.unwrap_or_else(|| a.token.into_bytes()), a.logprob))
                    .collect();
                let bytes = t.bytes.unwrap_or_else(|| t.token.into_bytes());
                self.reply.tokens.push(Token {
                    bytes,
                    logprob: t.logprob,
                    top,
                });
            }
            if choice.finish_reason.as_deref() == Some("length") {
                self.reply.truncated = true;
            }
        }
        if self.reply.tokens.len() > MAX_TOKENS || self.reply.text.len() > MAX_TEXT {
            return Err(HttpError::TooLarge);
        }
        Ok(())
    }

    /// Whether the stream said it is complete.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// The reply so far.
    pub fn finish(self) -> RawReply {
        self.reply
    }
}

/// Most bytes of one streamed reply: a few hundred tokens with five runners-up each.
const MAX_REPLY: u64 = 4 << 20;

/// Sends one chat completion to a llama-server and collects the streamed reply. Cancelling or
/// passing the deadline closes the connection, which stops the model.
pub fn ask(
    endpoint: &Endpoint,
    key: Option<&str>,
    body: &[u8],
    deadline: Instant,
    cancel: &CancelToken,
) -> Result<RawReply, HttpError> {
    let request = Request {
        method: "POST",
        path: "/v1/chat/completions",
        body: Some(body),
        bearer: key,
        max_body: MAX_REPLY,
    };
    let mut response = http::send(endpoint, request, deadline, cancel)?;
    if response.status != 200 {
        // The body may quote the request; only the status goes into the error.
        let status = response.status;
        response.close();
        return Err(match status {
            401 | 403 => HttpError::Protocol("llama-server refused the API key"),
            503 => HttpError::Io("llama-server is not ready (HTTP 503)".into()),
            400..=499 => HttpError::Protocol("llama-server refused the request"),
            _ => HttpError::Io(format!("llama-server answered HTTP {status}")),
        });
    }
    let mut sse = SseLines::default();
    let mut collector = ReplyCollector::default();
    let mut piece = Vec::new();
    loop {
        piece.clear();
        let more = response.read_some(&mut piece)?;
        sse.feed(&piece, |data| collector.event(data))?;
        if collector.is_done() {
            response.close();
            break;
        }
        if !more {
            return Err(HttpError::Io(
                "the reply ended before it was complete".into(),
            ));
        }
    }
    Ok(collector.finish())
}

/// A probability in percent from a log probability.
fn percent(logprob: f64) -> u8 {
    let p = logprob.exp();
    if p.is_nan() {
        0
    } else {
        (p.clamp(0.0, 1.0) * 100.0).round() as u8
    }
}

fn clean(raw: &str, kind: RegionKind, formula_model: bool) -> String {
    let cleaned = if formula_model {
        let m = clean_latex(&tidy_spacing(raw));
        if m.is_empty() {
            String::new()
        } else {
            format!("${m}$")
        }
    } else {
        clean_reading(raw, kind)
    };
    plain_commands(&cleaned, kind)
}

/// Whether a runner-up can stand in for the chosen token while the tokens after it stay. The
/// model wrote those for the chosen token, so a runner-up of another shape leaves nonsense:
/// `UR` + `Ls` with `URLs` for `UR` gives "URLsls", and `x` for `\` turns `\lambda` into
/// "xlambda". A runner-up is used only if neither token is the start of the other and both have
/// the same number of `\` and `$`.
fn swappable(chosen: &[u8], other: &[u8]) -> bool {
    let core = |t: &'_ [u8]| -> Vec<u8> { t.trim_ascii().to_vec() };
    let (a, b) = (core(chosen), core(other));
    let count = |t: &[u8], c: u8| t.iter().filter(|x| **x == c).count();
    a != b
        && !a.is_empty()
        && !b.is_empty()
        && !a.starts_with(&b)
        && !b.starts_with(&a)
        && count(&a, b'\\') == count(&b, b'\\')
        && count(&a, b'$') == count(&b, b'$')
}

/// How likely the text goes on as it was read, per token, in percent. A model has many ways to
/// write the same: "Kultur" as `Kult` + `ur` or in one piece, a formula after `$` or `$$`, a
/// letter in it with or without a space before. Its bare token probability is split between them
/// and calls a right reading unsure. So a runner-up that the rest of the reply starts with counts
/// for the token.
///
/// Every other one counts against it: what says something else, and what leaves open how the text
/// would have gone on (`Kult` for `Kultur`; a space where the reading closes a set). In a formula
/// dollar signs and white space in front mean nothing, except the space between a command and a
/// letter (`\ne g` is not `\neg`).
///
/// One case says nothing at all and is left out: where the token opens a formula with a dollar
/// sign and its first sign (`$\`), a runner-up of nothing but dollar signs opens one too, only in
/// another way or in more tokens. Against a token without a dollar sign it counts: there the model
/// wavers between a formula and plain signs, which come out differently.
fn reads_on(tokens: &[Token], kind: RegionKind) -> Vec<u8> {
    let math = kind == RegionKind::Math;
    // The bytes without what means nothing in front of them.
    let text = |bytes: &[u8]| -> usize {
        let front = |b: &&u8| math && b" \n\r\t$".contains(b);
        bytes.iter().take_while(front).count()
    };
    let letter = |bytes: &[u8]| bytes.first().is_some_and(u8::is_ascii_alphabetic);
    let all: Vec<u8> = tokens.iter().flat_map(|t| t.bytes.clone()).collect();
    let mut at = 0;
    tokens
        .iter()
        .map(|token| {
            let (before, rest) = all.split_at(at);
            at += token.bytes.len();
            let bare = percent(token.logprob);
            if bare >= CONFIDENCE_THRESHOLD || !token.logprob.is_finite() {
                return bare;
            }
            let after_command = math && ends_with_a_command(before);
            let own = &token.bytes[text(&token.bytes)..];
            let dollar = |bytes: &[u8]| bytes.contains(&b'$');
            let same_text = |bytes: &[u8]| {
                let (other, rest) = (&bytes[text(bytes)..], &rest[text(rest)..]);
                if bytes.is_empty() {
                    // The reply would end here.
                    rest.is_empty()
                } else if other.is_empty() {
                    own.is_empty() && dollar(bytes) == dollar(&token.bytes)
                } else {
                    other.len() >= own.len() && rest.starts_with(other)
                }
            };
            let same: f64 = token
                .top
                .iter()
                .filter(|(bytes, logprob)| {
                    *bytes != token.bytes
                        && logprob.is_finite()
                        && same_text(bytes)
                        && !(after_command && letter(bytes) != letter(rest))
                })
                .map(|(_, logprob)| logprob.exp())
                .sum();
            let opens = !own.is_empty() && dollar(&token.bytes[..text(&token.bytes)]);
            let unsaid: f64 = token
                .top
                .iter()
                .filter(|(bytes, logprob)| {
                    opens
                        && logprob.is_finite()
                        && !bytes.is_empty()
                        && bytes.iter().all(|b| *b == b'$')
                })
                .map(|(_, logprob)| logprob.exp())
                .sum();
            let said = token.logprob.exp() + same;
            percent((said / (1.0 - unsaid).max(said)).ln())
        })
        .collect()
}

/// Whether the text ends with the name of a command (`\ne`), which a letter written right behind
/// it would change.
fn ends_with_a_command(text: &[u8]) -> bool {
    let name = text
        .iter()
        .rev()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    name > 0 && text[..text.len() - name].ends_with(b"\\")
}

/// Raw reply to reading, without the size check of [`interpret_crop`]: cleanup, confidence from
/// the token probabilities, and up to three alternatives. `formula_model` is the cleanup of a formula specialist (its whole reply is one
/// formula). `ms` is the wall time, used when the server sent no timings.
///
/// - `token_conf` says per token how likely the text goes on as it was read (see `reads_on`),
///   `conf` is the mean. A reply without probabilities has `conf` 0: no evidence counts as
///   unsure. A reply cut off by the token cap has its mean and its last token capped below
///   the threshold.
/// - An alternative replaces one unsure token by one of its runners-up of the same shape (see
///   `swappable`) and keeps the rest of the reply, cleaned the same way. That is a cheap guess,
///   not what the model would have written after the other token; it gives the review list
///   something to offer in one tap.
pub fn interpret(
    reply: &RawReply,
    kind: RegionKind,
    formula_model: bool,
    ms: u32,
) -> Result<Reading, RecError> {
    let text = clean(&reply.text, kind, formula_model);
    if text.is_empty() || text.len() > MAX_TEXT {
        return Err(RecError::Unusable);
    }
    let token_conf = reads_on(&reply.tokens, kind);
    let mean = |confs: &[u8]| -> u8 {
        if confs.is_empty() {
            return 0;
        }
        let sum: u32 = confs.iter().map(|c| u32::from(*c)).sum();
        ((f64::from(sum) / confs.len() as f64).round()) as u8
    };
    let mut conf = mean(&token_conf);

    // (probability of the runner-up, position, its bytes)
    let mut candidates: Vec<(f64, usize, &[u8])> = Vec::new();
    for (i, token) in reply.tokens.iter().enumerate() {
        if token_conf[i] >= CONFIDENCE_THRESHOLD {
            continue;
        }
        for (bytes, logprob) in &token.top {
            let p = logprob.exp();
            if p.is_finite() && p >= MIN_ALTERNATIVE_P && swappable(&token.bytes, bytes) {
                candidates.push((p, i, bytes));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut alts: Vec<Alt> = Vec::new();
    for (p, at, bytes) in candidates {
        if alts.len() == MAX_ALTERNATIVES {
            break;
        }
        let mut raw = Vec::new();
        for (i, token) in reply.tokens.iter().enumerate() {
            raw.extend_from_slice(if i == at { bytes } else { &token.bytes });
        }
        let Ok(raw) = String::from_utf8(raw) else {
            continue;
        };
        // a recording keeps a token that was half a character as U+FFFD
        if raw.contains('\u{fffd}') && !reply.text.contains('\u{fffd}') {
            continue;
        }
        let alt = clean(&raw, kind, formula_model);
        if alt.is_empty()
            || alt.len() > MAX_TEXT
            || alt == text
            || alts.iter().any(|a| a.text == alt)
        {
            continue;
        }
        let mut confs = token_conf.clone();
        confs[at] = (p.clamp(0.0, 1.0) * 100.0).round() as u8;
        alts.push(Alt {
            text: alt,
            conf: mean(&confs),
        });
    }
    let mut token_conf = token_conf;
    if reply.truncated {
        // cut off by the token cap: the end of the reading is unsure
        conf = conf.min(DOUBTED);
        if let Some(last) = token_conf.last_mut() {
            *last = (*last).min(DOUBTED);
        }
    }
    let mut reading = Reading {
        text,
        conf,
        token_conf,
        alts,
        ms: reply.model_ms.unwrap_or(ms),
    };
    if kind != RegionKind::Code && has_empty_formula(&reply.text) {
        // The model saw a formula and could not read it; the cleanup took the empty `$ $` out,
        // so the text reads on as if nothing stood there.
        crate::guard::unsure(&mut reading);
    }
    Ok(reading)
}

/// [`interpret`] for the reply to `job`, followed by the check of the reading against the
/// crop's size ([`crate::guard`]). This is what a backend calls: [`interpret`] alone gives an
/// unchecked reading, in which an answer instead of a transcription can pass as sure.
pub fn interpret_crop(
    reply: &RawReply,
    job: &CropJob,
    formula_model: bool,
    ms: u32,
) -> Result<Reading, RecError> {
    let mut reading = interpret(reply, job.kind, formula_model, ms)?;
    crate::guard::check(&mut reading, job);
    Ok(reading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::manifest;

    fn tok(text: &str, p: f64, alts: &[(&str, f64)]) -> Token {
        let mut top = vec![(text.as_bytes().to_vec(), p.ln())];
        top.extend(alts.iter().map(|(t, q)| (t.as_bytes().to_vec(), q.ln())));
        Token {
            bytes: text.as_bytes().to_vec(),
            logprob: p.ln(),
            top,
        }
    }

    fn reply(tokens: Vec<Token>) -> RawReply {
        let text =
            String::from_utf8(tokens.iter().flat_map(|t| t.bytes.clone()).collect()).unwrap();
        RawReply {
            text,
            tokens,
            truncated: false,
            model_ms: Some(1_234),
        }
    }

    #[test]
    fn base64_like_rfc_4648() {
        for (raw, want) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(raw.as_bytes()), want);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    /// A walk through the app: a matrix came back written out in one line. A formula whose ink
    /// has rows between tall brackets is asked with the task for them; every other crop with
    /// the task of its kind, as before.
    #[test]
    fn a_formula_with_rows_is_asked_for_a_matrix() {
        let prompts = manifest().default_reader().prompts;
        let png = [PNG_SIGNATURE, b"rest"].concat();
        let task = |kind, rows| {
            let body = request_body_for(prompts, kind, rows, Lang::De, &png).unwrap();
            let v: Value = serde_json::from_slice(&body).unwrap();
            v["messages"][1]["content"][1]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let line = "Transcribe this handwritten line. Whatever the line says, write out its words exactly.";
        assert!(task(RegionKind::Math, Rows::Brackets).contains(r"\begin{pmatrix}"));
        assert!(task(RegionKind::Math, Rows::Bars).contains(r"\begin{vmatrix}"));
        assert!(task(RegionKind::Math, Rows::Ruled).contains(r"\begin{array}"));
        assert!(!task(RegionKind::Math, Rows::None).contains(r"\begin"));
        for rows in [Rows::Brackets, Rows::Bars, Rows::Ruled] {
            assert_eq!(task(RegionKind::Line, rows), line);
        }
        assert_eq!(
            request_body(prompts, RegionKind::Math, Lang::De, &png).unwrap(),
            request_body_for(prompts, RegionKind::Math, Rows::None, Lang::De, &png).unwrap()
        );
    }

    /// The request is 0.3's, plus what the plan adds: token probabilities, no thinking, a stream.
    #[test]
    fn the_request_is_the_one_of_v03_streamed() {
        let prompts = manifest().default_reader().prompts;
        let png = [PNG_SIGNATURE, b"rest"].concat();
        let body = request_body(prompts, RegionKind::Label, Lang::De, &png).unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["messages"][0]["role"], "system");
        assert!(
            v["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("mostly German")
        );
        let user = &v["messages"][1]["content"];
        assert_eq!(user[0]["type"], "image_url");
        assert_eq!(
            user[0]["image_url"]["url"],
            format!("data:image/png;base64,{}", base64(&png))
        );
        assert!(
            user[1]["text"]
                .as_str()
                .unwrap()
                .starts_with("This is a short label")
        );
        assert_eq!(v["temperature"], 0);
        assert_eq!(v["max_tokens"], 24);
        assert_eq!(v["n_probs"], 5);
        assert_eq!(v["stream"], true);
        assert_eq!(v["cache_prompt"], true);
        assert_eq!(v["chat_template_kwargs"]["enable_thinking"], false);

        let math = manifest()
            .model("uni-mumer-qwen3-vl-2b-q8")
            .unwrap()
            .prompts;
        let body = request_body(math, RegionKind::Math, Lang::De, &png).unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            v["messages"].as_array().unwrap().len(),
            1,
            "no system message"
        );
        assert_eq!(
            v["messages"][0]["content"][0]["type"], "image_url",
            "the image first"
        );
        assert!(request_body(math, RegionKind::Line, Lang::De, &png).is_err());
    }

    #[test]
    fn a_crop_that_is_no_png_is_refused() {
        let prompts = manifest().default_reader().prompts;
        assert!(request_body(prompts, RegionKind::Line, Lang::De, b"GIF89a").is_err());
        let huge = [PNG_SIGNATURE, &vec![0u8; MAX_PNG][..]].concat();
        assert!(request_body(prompts, RegionKind::Line, Lang::De, &huge).is_err());
    }

    /// The chunks llama-server (commit e73bdeb) sent for one crop, shortened.
    #[test]
    fn collects_a_recorded_stream() {
        let events: [&str; 5] = [
            r#"{"choices":[{"finish_reason":null,"index":0,"delta":{"role":"assistant","content":null}}],"object":"chat.completion.chunk"}"#,
            r#"{"choices":[{"finish_reason":null,"index":0,"delta":{"content":"9"},"logprobs":{"content":[{"id":24,"token":"9","bytes":[57],"logprob":-0.32371214032173157,"top_logprobs":[{"id":24,"token":"9","bytes":[57],"logprob":-0.32371214032173157},{"id":15,"token":"0","bytes":[48],"logprob":-1.915385127067566},{"id":3346,"token":"go","bytes":[103,111],"logprob":-3.300152540206909}]}]}}]}"#,
            r#"{"choices":[{"finish_reason":null,"index":0,"delta":{"content":"0"},"logprobs":{"content":[{"id":15,"token":"0","bytes":[48],"logprob":-0.009937685914337635,"top_logprobs":[{"id":15,"token":"0","bytes":[48],"logprob":-0.009937685914337635},{"id":78,"token":"o","bytes":[111],"logprob":-4.683868885040283}]}]}}]}"#,
            r#"{"choices":[{"finish_reason":"stop","index":0,"delta":{}}],"timings":{"cache_n":0,"prompt_n":88,"prompt_ms":3549.879,"predicted_n":3,"predicted_ms":268.676}}"#,
            "[DONE]",
        ];
        let mut c = ReplyCollector::default();
        for e in events {
            assert!(!c.is_done());
            c.event(e.as_bytes()).unwrap();
        }
        assert!(c.is_done());
        let raw = c.finish();
        assert_eq!(raw.text, "90");
        assert_eq!(raw.tokens.len(), 2);
        assert_eq!(raw.model_ms, Some(3_818));
        assert!(!raw.truncated);

        let reading = interpret(&raw, RegionKind::Label, false, 9).unwrap();
        assert_eq!(reading.text, "90");
        assert_eq!(reading.token_conf, [72, 99]);
        assert_eq!(reading.conf, 86);
        assert_eq!(reading.ms, 3_818);
        assert!(is_uncertain(&reading), "one token is below the threshold");
        // "0" (15 %) instead of the unsure "9"; "go" (4 %) is below the floor
        assert_eq!(
            reading.alts,
            [Alt {
                text: "00".into(),
                conf: 57
            }]
        );
    }

    #[test]
    fn stream_errors_and_floods_are_refused() {
        let mut c = ReplyCollector::default();
        assert!(c.event(b"not json").is_err());
        assert!(c.event(br#"{"error":{"code":500,"message":"x"}}"#).is_err());
        let mut c = ReplyCollector::default();
        let long = format!(
            r#"{{"choices":[{{"delta":{{"content":"{}"}}}}]}}"#,
            "x".repeat(10_000)
        );
        c.event(long.as_bytes()).unwrap();
        assert_eq!(c.event(long.as_bytes()), Err(HttpError::TooLarge));
    }

    /// Replies of the default reader to crops of the golden set and to synthetic matrices: every
    /// one was right and unsure, because the model wavered between two ways to write the same.
    #[test]
    fn another_way_to_write_the_same_is_no_doubt() {
        let conf = |kind, tokens: Vec<Token>| {
            let reading = interpret(&reply(tokens), kind, false, 5).unwrap();
            (reading.token_conf[0], is_uncertain(&reading))
        };
        let rest = |t: &str| tok(t, 0.99, &[]);
        // The same word in other pieces, longer or as long.
        let word = vec![tok("Kult", 0.74, &[("Kultur", 0.26)]), rest("ur ist")];
        assert_eq!(conf(RegionKind::Line, word), (100, false));
        // A formula after one dollar sign or after two, a space before a letter.
        let dollars = |p, tops: &[(&str, f64)]| {
            vec![
                tok("$\\", p, tops),
                rest("begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}$"),
            ]
        };
        let style = dollars(0.54, &[("$$\\", 0.40), ("$A", 0.05)]);
        assert_eq!(conf(RegionKind::Math, style), (94, false));
        // Only dollar signs: what would follow is not said.
        let open = dollars(0.54, &[("$$", 0.30), ("$", 0.10), ("$A", 0.06)]);
        assert_eq!(conf(RegionKind::Math, open), (90, false));
        let other = dollars(0.54, &[("$$", 0.20), ("$A", 0.26)]);
        assert_eq!(conf(RegionKind::Math, other), (68, true));
        let double = vec![tok("$", 0.54, &[("$$", 0.40)]), rest("x + 1$")];
        assert_eq!(conf(RegionKind::Math, double), (94, false));
        let space = vec![tok("A", 0.68, &[(" A", 0.32)]), rest(" = 1")];
        assert_eq!(conf(RegionKind::Math, space), (100, false));
        let math = vec![tok("$", 0.53, &[("P", 0.47)]), rest("P(A)$")];
        assert_eq!(conf(RegionKind::Math, math), (100, false));
    }

    /// What says something else still counts, whatever stands around it.
    #[test]
    fn a_runner_up_that_reads_on_differently_is_a_doubt() {
        let conf = |kind, tokens: Vec<Token>| {
            let reading = interpret(&reply(tokens), kind, false, 5).unwrap();
            (reading.token_conf[0], is_uncertain(&reading))
        };
        let rest = |t: &str| tok(t, 0.99, &[]);
        // Another letter, also behind a dollar sign.
        let letter = vec![tok("q", 0.6, &[("$9", 0.4)]), rest("_0")];
        assert_eq!(conf(RegionKind::Math, letter), (60, true));
        // The runner-up opens a command the reading does not have: a lost overline.
        let line = vec![tok("$", 0.7, &[("$\\", 0.3)]), rest("A \\land B$")];
        assert_eq!(conf(RegionKind::Math, line), (70, true));
        // The same, or a formula in other signs, with the dollar sign apart: what follows it is
        // not known.
        for (first, other) in [("A", "$"), (" }", " "), ("$", " ")] {
            let open = vec![tok(first, 0.52, &[(other, 0.45)]), rest(" = B$")];
            assert_eq!(conf(RegionKind::Math, open), (52, true), "{first}");
        }
        // The formula ends here or goes on.
        let closed = vec![tok("$x", 0.99, &[]), tok("$", 0.6, &[(" ", 0.4)])];
        let reading = interpret(&reply(closed), RegionKind::Math, false, 5).unwrap();
        assert_eq!(reading.token_conf, [99, 60]);
        // The space behind a command keeps it from becoming another one.
        let command = vec![
            tok("a \\", 0.99, &[]),
            tok("ne", 0.6, &[("neg", 0.4)]),
            rest(" g"),
        ];
        let reading = interpret(&reply(command), RegionKind::Math, false, 5).unwrap();
        assert_eq!(reading.token_conf, [99, 60, 99]);
        let command = vec![
            tok("a \\ne", 0.99, &[]),
            tok(" g", 0.6, &[("g", 0.4)]),
            rest(" + 1"),
        ];
        let reading = interpret(&reply(command), RegionKind::Math, false, 5).unwrap();
        assert_eq!(reading.token_conf, [99, 60, 99]);
        // It is the start of the token, or the reply would end here.
        let shorter = vec![tok("range", 0.55, &[("ran", 0.45)]), rest("(A) = 2")];
        assert_eq!(conf(RegionKind::Math, shorter), (55, true));
        let end = vec![tok("x", 0.7, &[("", 0.3)]), rest(" + 1")];
        assert_eq!(conf(RegionKind::Math, end), (70, true));
        // In text a space is one: the model wrote a zero as a space and a 0.
        let zero = vec![tok(" O", 0.55, &[(" ", 0.45)]), rest(" bis Typ 3")];
        assert_eq!(conf(RegionKind::Line, zero), (55, true));
        // So is a dollar sign in text and in code.
        let price = vec![tok("$", 0.55, &[(" pro", 0.4)]), rest(" pro Stück")];
        assert_eq!(conf(RegionKind::Line, price), (55, true));
        let code = vec![tok("scope", 0.6, &[("$scope", 0.4)]), rest(" = 1;")];
        assert_eq!(conf(RegionKind::Code, code), (60, true));
        // Probabilities that are no numbers say nothing.
        let mut broken = vec![tok("x", 0.5, &[("x", 0.5), (" x", 0.5)]), rest(" = 1")];
        assert_eq!(conf(RegionKind::Math, broken.clone()), (100, false));
        broken[0].top.last_mut().unwrap().1 = f64::NAN;
        assert_eq!(conf(RegionKind::Math, broken.clone()), (50, true));
        broken[0].logprob = f64::NAN;
        assert_eq!(conf(RegionKind::Math, broken), (0, true));
        // The threshold is 80.
        for (p, unsure) in [(0.79, true), (0.80, false)] {
            let one = vec![tok("x", p, &[("y", 1.0 - p)]), rest(" = 1")];
            assert_eq!(conf(RegionKind::Math, one).1, unsure, "{p}");
        }
    }

    #[test]
    fn a_sure_reading_has_no_alternatives() {
        let r = reply(vec![
            tok("Hallo", 0.99, &[("Hello", 0.009)]),
            tok(" Welt", 0.97, &[]),
        ]);
        let reading = interpret(&r, RegionKind::Line, false, 5).unwrap();
        assert_eq!((reading.text.as_str(), reading.conf), ("Hallo Welt", 98));
        assert!(reading.alts.is_empty());
        assert!(!is_uncertain(&reading));
    }

    #[test]
    fn alternatives_are_cleaned_distinct_and_at_most_three() {
        let r = reply(vec![
            tok("$", 0.99, &[]),
            tok(
                "q",
                0.5,
                &[("9", 0.3), ("g", 0.1), ("Q", 0.06), ("p", 0.01)],
            ),
            tok("_0", 0.6, &[("_o", 0.3), ("_{0}", 0.08)]),
            tok("$", 0.99, &[]),
        ]);
        let reading = interpret(&r, RegionKind::Label, false, 5).unwrap();
        assert_eq!(reading.text, "$q_0$");
        let texts: Vec<&str> = reading.alts.iter().map(|a| a.text.as_str()).collect();
        // by probability of the runner-up, the earlier position first on a tie
        assert_eq!(texts, ["$9_0$", "$q_o$", "$g_0$"]);
        assert!(reading.alts.iter().all(|a| a.conf < reading.conf + 10));
        assert!(is_uncertain(&reading));
    }

    /// Runners-up of another shape would leave the following tokens hanging.
    #[test]
    fn a_runner_up_of_another_shape_is_no_alternative() {
        let r = reply(vec![
            tok("REST maps to ", 0.99, &[]),
            tok("UR", 0.5, &[("URLs", 0.2), ("U", 0.2), ("OR", 0.06)]),
            tok("Ls", 0.99, &[]),
        ]);
        let reading = interpret(&r, RegionKind::Line, false, 5).unwrap();
        let texts: Vec<&str> = reading.alts.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(texts, ["REST maps to ORLs"], "not URLsLs, not ULs");

        let r = reply(vec![
            tok("$", 0.99, &[]),
            tok("\\", 0.5, &[("x", 0.2), ("$", 0.15), ("\\ ", 0.1)]),
            tok("lambda", 0.99, &[]),
            tok("$", 0.99, &[]),
        ]);
        assert!(
            interpret(&r, RegionKind::Math, false, 5)
                .unwrap()
                .alts
                .is_empty()
        );
        assert!(swappable(b" Welt", b" Wald") && swappable(b"q", b"9") && swappable(b"_0", b"_o"));
        assert!(!swappable(b" a", b"a") && !swappable(b"x", b"$") && !swappable(b"a", b" "));
    }

    #[test]
    fn an_alternative_that_cleans_to_the_same_text_is_dropped() {
        // "Antwort:" and "Answer:" are both stripped as a preamble
        let r = reply(vec![
            tok("Antwort", 0.6, &[("Answer", 0.3)]),
            tok(": x y", 0.99, &[]),
        ]);
        let reading = interpret(&r, RegionKind::Line, false, 5).unwrap();
        assert_eq!(reading.text, "x y");
        assert!(reading.alts.is_empty());
    }

    /// A runner-up that is half a UTF-8 character cannot stand alone.
    #[test]
    fn broken_utf8_is_no_alternative() {
        let mut t = tok("ä", 0.5, &[]);
        t.top.push((vec![0xc3], 0.4f64.ln()));
        let reading = interpret(&reply(vec![t]), RegionKind::Line, false, 5).unwrap();
        assert!(reading.alts.is_empty());
    }

    #[test]
    fn none_and_empty_are_unusable() {
        for text in ["NONE", "", "  ", "```\n```"] {
            let r = RawReply {
                text: text.into(),
                ..RawReply::default()
            };
            assert_eq!(
                interpret(&r, RegionKind::Line, false, 5),
                Err(RecError::Unusable)
            );
        }
    }

    /// Issue 110: a formula with nothing in it is no reading. Within a sentence the cleanup
    /// takes it out; what is left says less than the ink and is unsure.
    #[test]
    fn a_formula_with_nothing_in_it_leaves_an_unsure_reading_or_none() {
        let read = |text: &str| {
            let r = reply(vec![tok(text, 0.99, &[])]);
            interpret(&r, RegionKind::Line, false, 5)
        };
        for text in ["$ $", "$$", "$$ $$", r"$\quad$", r"\( \)"] {
            assert_eq!(read(text), Err(RecError::Unusable), "{text}");
        }
        for text in [
            "Sei $ $ eine Menge",
            "Sei $$ eine Menge",
            r"Sei \( \) eine Menge",
        ] {
            let reading = read(text).unwrap();
            assert_eq!(reading.text, "Sei eine Menge");
            assert!(is_uncertain(&reading), "{text}");
        }
        for text in ["Sei $M$ eine Menge", "$$x$$", r"5\$ und 7\$$x$", "$-$"] {
            assert!(!is_uncertain(&read(text).unwrap()), "{text}");
        }
    }

    #[test]
    fn no_probabilities_and_cut_off_replies_are_unsure() {
        let r = RawReply {
            text: "Hallo".into(),
            ..RawReply::default()
        };
        let reading = interpret(&r, RegionKind::Line, false, 7).unwrap();
        assert_eq!((reading.conf, reading.ms), (0, 7));
        assert!(is_uncertain(&reading));

        let mut r = reply(vec![tok("Hallo", 0.99, &[])]);
        r.truncated = true;
        let reading = interpret(&r, RegionKind::Line, false, 5).unwrap();
        assert_eq!(reading.conf, 74);
        assert!(is_uncertain(&reading));
    }

    #[test]
    fn a_formula_model_s_reply_is_one_formula() {
        let r = RawReply {
            text: "x ^ { 2 } + 1".into(),
            ..RawReply::default()
        };
        assert_eq!(
            interpret(&r, RegionKind::Math, true, 5).unwrap().text,
            "$x^{2}+1$"
        );
    }

    /// Regression (golden page, 62 lines through the whole core): the alphabet
    /// `\Sigma = \{0, 1\}` came back as `\sum = \{0,1\}`, and `A \land 1 = A` with the raw
    /// sign, which pdfLaTeX cannot set in a formula.
    #[test]
    fn a_reading_has_its_signs_as_commands_and_sigma_as_a_letter() {
        let read = |text: &str, kind| {
            let r = RawReply {
                text: text.into(),
                ..RawReply::default()
            };
            interpret(&r, kind, false, 5).unwrap().text
        };
        assert_eq!(
            read(r"$\sum = \{0,1\}$", RegionKind::Math),
            r"$\Sigma = \{0,1\}$"
        );
        assert_eq!(read("A ∧ 1 = A", RegionKind::Math), r"A \land 1 = A");
        assert_eq!(
            read(r"$\sum_{i=1}^{n} a_i b_i$", RegionKind::Math),
            r"$\sum_{i=1}^{n} a_i b_i$",
            "a sum stays a sum"
        );
        assert_eq!(
            read(r"Es gilt $w ∈ \sum^*$ für Σ.", RegionKind::Line),
            r"Es gilt $w \in \Sigma^*$ für Σ."
        );
    }
}
