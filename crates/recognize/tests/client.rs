//! The reader's HTTP client against a llama-server stand-in inside the test process: streamed
//! replies, cancelling, timeouts and every way a reply can go wrong.

use std::thread;
use std::time::{Duration, Instant};

use paigares_model::CancelToken;
use paigares_model::{Lang, RegionKind};
use paigares_recognize::chat::{ask, interpret, request_body};
use paigares_recognize::http::{Endpoint, HttpError};
use paigares_recognize::manifest::manifest;
use paigares_testkit::fake_llama::{FakeLlama, Script, Turn, tok};

/// A PNG as far as the client checks.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really";

fn body(kind: RegionKind) -> Vec<u8> {
    request_body(manifest().default_reader().prompts, kind, Lang::De, PNG).unwrap()
}

fn soon(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

#[test]
fn a_streamed_reply_becomes_a_reading_with_confidence_and_alternatives() {
    let turn = Turn::reply(vec![
        tok("Sei "),
        tok("$"),
        tok("q").p(0.55).alt("9", 0.3).alt("g", 0.02),
        tok("_0"),
        tok("$"),
        tok(" der"),
        tok(" Start").p(0.9),
    ]);
    let fake = FakeLlama::tcp(Script::new(vec![turn]), None);
    let endpoint = Endpoint::Tcp(fake.addr());
    let raw = ask(
        &endpoint,
        None,
        &body(RegionKind::Line),
        soon(10_000),
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(raw.text, "Sei $q_0$ der Start");
    assert_eq!(raw.tokens.len(), 7);
    assert_eq!(raw.model_ms, Some(42));
    let reading = interpret(&raw, RegionKind::Line, false, 0).unwrap();
    assert_eq!(reading.text, "Sei $q_0$ der Start");
    assert_eq!(reading.token_conf, [99, 99, 55, 99, 99, 99, 90]);
    assert_eq!(reading.conf, 91);
    assert_eq!(reading.alts.len(), 1);
    assert_eq!(reading.alts[0].text, "Sei $9_0$ der Start");
    assert!(paigares_recognize::is_uncertain(&reading));
    // the request was the streamed one with token probabilities and the image
    let log = fake.log();
    assert!(
        log[0].starts_with("chat 0 auth=none stream=true n_probs=true image=true"),
        "{log:?}"
    );
    assert_eq!(log[1], "done 0");
}

#[cfg(unix)]
#[test]
fn the_same_over_a_unix_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("llama.sock");
    let fake = FakeLlama::unix(&socket, Script::new(vec![Turn::text("Hallo Welt")]));
    let raw = ask(
        &Endpoint::Unix(socket),
        None,
        &body(RegionKind::Line),
        soon(10_000),
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(raw.text, "Hallo Welt");
    fake.wait_for("done 0");
}

#[test]
fn a_reply_cut_by_the_token_cap_is_marked() {
    let turn = Turn::Reply {
        tokens: vec![tok("abc")],
        token_ms: 0,
        finish: "length".into(),
    };
    let fake = FakeLlama::tcp(Script::new(vec![turn]), None);
    let raw = ask(
        &Endpoint::Tcp(fake.addr()),
        None,
        &body(RegionKind::Line),
        soon(10_000),
        &CancelToken::new(),
    )
    .unwrap();
    assert!(raw.truncated);
    assert!(paigares_recognize::is_uncertain(
        &interpret(&raw, RegionKind::Line, false, 0).unwrap()
    ));
}

/// Cancelling closes the connection, and the server notices: that is what stops the model.
#[test]
fn cancel_closes_the_socket() {
    let fake = FakeLlama::tcp(Script::new(vec![Turn::Hang]), None);
    let endpoint = Endpoint::Tcp(fake.addr());
    let cancel = CancelToken::new();
    let from_outside = cancel.clone();
    let canceller = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        from_outside.cancel();
    });
    let t0 = Instant::now();
    let err = ask(
        &endpoint,
        None,
        &body(RegionKind::Line),
        soon(30_000),
        &cancel,
    )
    .unwrap_err();
    assert_eq!(err, HttpError::Cancelled);
    assert!(
        t0.elapsed() < Duration::from_secs(5),
        "cancel does not wait for the deadline"
    );
    canceller.join().unwrap();
    fake.wait_for("closed 0");

    // already cancelled: no connection at all
    let err = ask(
        &endpoint,
        None,
        &body(RegionKind::Line),
        soon(30_000),
        &cancel,
    )
    .unwrap_err();
    assert_eq!(err, HttpError::Cancelled);
    assert_eq!(
        fake.log().iter().filter(|l| l.starts_with("chat")).count(),
        1
    );
}

#[test]
fn the_deadline_closes_the_socket_too() {
    let fake = FakeLlama::tcp(Script::new(vec![Turn::Hang]), None);
    let t0 = Instant::now();
    let err = ask(
        &Endpoint::Tcp(fake.addr()),
        None,
        &body(RegionKind::Line),
        soon(150),
        &CancelToken::new(),
    )
    .unwrap_err();
    assert_eq!(err, HttpError::Timeout);
    assert!(t0.elapsed() >= Duration::from_millis(150));
    assert!(t0.elapsed() < Duration::from_secs(5));
    fake.wait_for("closed 0");
}

/// A slow reply that finishes in time is not cut off by the read tick.
#[test]
fn a_slow_stream_is_read_to_its_end() {
    let turn = Turn::Reply {
        tokens: vec![tok("a"), tok("b"), tok("c")],
        token_ms: 60,
        finish: "stop".into(),
    };
    let fake = FakeLlama::tcp(Script::new(vec![turn]), None);
    let raw = ask(
        &Endpoint::Tcp(fake.addr()),
        None,
        &body(RegionKind::Line),
        soon(10_000),
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(raw.text, "abc");
}

#[test]
fn errors_of_the_server_are_errors_not_readings() {
    let turns = vec![
        Turn::Status(500),
        Turn::Status(503),
        Turn::Status(400),
        Turn::Garbage,
        Turn::Crash,
    ];
    let fake = FakeLlama::tcp(Script::new(turns), None);
    let endpoint = Endpoint::Tcp(fake.addr());
    let ask_once = || {
        ask(
            &endpoint,
            None,
            &body(RegionKind::Line),
            soon(10_000),
            &CancelToken::new(),
        )
        .unwrap_err()
    };
    assert_eq!(
        ask_once(),
        HttpError::Io("llama-server answered HTTP 500".into())
    );
    assert!(matches!(ask_once(), HttpError::Io(m) if m.contains("503")));
    assert!(matches!(ask_once(), HttpError::Protocol(_)));
    // a stream that is not JSON
    assert!(matches!(
        ask_once(),
        HttpError::Protocol(_) | HttpError::Io(_)
    ));
    // the server dies after the first token: the stream ends early
    assert!(matches!(ask_once(), HttpError::Io(_)));
}

#[test]
fn the_api_key_is_sent_and_a_wrong_one_is_an_error() {
    let fake = FakeLlama::tcp(Script::new(vec![Turn::text("ok")]), Some("s3cret"));
    let endpoint = Endpoint::Tcp(fake.addr());
    let good = ask(
        &endpoint,
        Some("s3cret"),
        &body(RegionKind::Label),
        soon(10_000),
        &CancelToken::new(),
    );
    assert_eq!(good.unwrap().text, "ok");
    let bad = ask(
        &endpoint,
        Some("other"),
        &body(RegionKind::Label),
        soon(10_000),
        &CancelToken::new(),
    );
    assert_eq!(
        bad.unwrap_err(),
        HttpError::Protocol("llama-server refused the API key")
    );
    let log = fake.log();
    assert!(
        log.iter().any(|l| l.starts_with("chat 0 auth=ok")),
        "{log:?}"
    );
    assert!(
        log.iter().any(|l| l.starts_with("chat 1 auth=bad")),
        "{log:?}"
    );
}
