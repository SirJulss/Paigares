//! A stand-in for llama.cpp's `llama-server`, so the reader's HTTP client and its child-process
//! supervisor are tested without a model: `/health` that answers 503 while "loading", and
//! `/v1/chat/completions` that streams scripted tokens with their probabilities in the chunk
//! format of llama-server (commit e73bdeb).
//!
//! It runs inside a test ([`FakeLlama`]) or as the binary `fake-llama-server`, which takes
//! llama-server's arguments and reads its script from the file given as the model (`-m`).
//! Only `std`: this library stays on `ink` and `model`.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// One token of a scripted reply.
#[derive(Clone, Debug, PartialEq)]
pub struct Tok {
    /// The token's text.
    pub text: String,
    /// Its probability.
    pub p: f64,
    /// Runners-up with their probabilities.
    pub alts: Vec<(String, f64)>,
}

/// A token the model is sure of.
pub fn tok(text: &str) -> Tok {
    Tok {
        text: text.into(),
        p: 0.99,
        alts: Vec::new(),
    }
}

impl Tok {
    /// The same token with another probability.
    pub fn p(mut self, p: f64) -> Tok {
        self.p = p;
        self
    }

    /// Adds a runner-up.
    pub fn alt(mut self, text: &str, p: f64) -> Tok {
        self.alts.push((text.into(), p));
        self
    }
}

/// What the server does with one chat request.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// Streams the tokens, pausing `token_ms` before each, and ends with `finish`
    /// (`stop` or `length`).
    Reply {
        /// The tokens.
        tokens: Vec<Tok>,
        /// Pause before each token in ms.
        token_ms: u64,
        /// The finish reason.
        finish: String,
    },
    /// Answers with this HTTP status and a JSON error.
    Status(u16),
    /// Sends one token and then nothing, until the client closes the connection.
    Hang,
    /// Sends one token and dies: the binary exits, the in-process server drops the connection.
    Crash,
    /// Like `Crash` in the first process started on a script; later processes skip this turn.
    /// A crash that a restart cures.
    CrashOnce,
    /// Answers 200 with a stream that is not what llama-server sends.
    Garbage,
}

impl Turn {
    /// A reply of these tokens, ended with `stop`.
    pub fn reply(tokens: Vec<Tok>) -> Turn {
        Turn::Reply {
            tokens,
            token_ms: 0,
            finish: "stop".into(),
        }
    }

    /// A reply of one sure token per word of `text`.
    pub fn text(text: &str) -> Turn {
        Turn::reply(text.split_inclusive(' ').map(tok).collect())
    }
}

/// The behaviour of a fake server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    /// `/health` answers 503 for this long after the start.
    pub load_ms: u64,
    /// The binary exits with code 3 on its first this many starts.
    pub fail_starts: u32,
    /// One turn per chat request; the last one repeats. No turns: every reply is `NONE`.
    pub turns: Vec<Turn>,
}

fn hex(text: &str) -> String {
    let mut s = String::from("x");
    for b in text.bytes() {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn unhex(s: &str) -> Result<String, String> {
    let digits = s.strip_prefix('x').ok_or("a text must start with x")?;
    if digits.len() % 2 != 0 || !digits.is_ascii() {
        return Err(format!("bad hex: {s}"));
    }
    let bytes: Result<Vec<u8>, _> = (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16))
        .collect();
    String::from_utf8(bytes.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

impl Script {
    /// A script of these turns that is ready at once.
    pub fn new(turns: Vec<Turn>) -> Script {
        Script {
            load_ms: 0,
            fail_starts: 0,
            turns,
        }
    }

    /// The script as the text the binary reads from its model file.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "fake-llama 1\nload_ms {}\nfail_starts {}\n",
            self.load_ms, self.fail_starts
        );
        for turn in &self.turns {
            match turn {
                Turn::Reply {
                    tokens,
                    token_ms,
                    finish,
                } => {
                    let _ = writeln!(s, "turn reply {token_ms} {finish}");
                    for t in tokens {
                        let _ = write!(s, "tok {} {}", t.p, hex(&t.text));
                        for (text, p) in &t.alts {
                            let _ = write!(s, " {p} {}", hex(text));
                        }
                        s.push('\n');
                    }
                }
                Turn::Status(code) => {
                    let _ = writeln!(s, "turn status {code}");
                }
                Turn::Hang => s.push_str("turn hang\n"),
                Turn::Crash => s.push_str("turn crash\n"),
                Turn::CrashOnce => s.push_str("turn crash_once\n"),
                Turn::Garbage => s.push_str("turn garbage\n"),
            }
        }
        s
    }

    /// Reads a script back.
    pub fn parse(text: &str) -> Result<Script, String> {
        let mut lines = text.lines();
        if lines.next() != Some("fake-llama 1") {
            return Err("not a fake-llama script".into());
        }
        let mut script = Script::default();
        for line in lines {
            let words: Vec<&str> = line.split(' ').collect();
            let num = |i: usize| -> Result<u64, String> {
                words
                    .get(i)
                    .and_then(|w| w.parse().ok())
                    .ok_or(format!("bad line: {line}"))
            };
            match words[0] {
                "load_ms" => script.load_ms = num(1)?,
                "fail_starts" => script.fail_starts = num(1)? as u32,
                "turn" => script.turns.push(match *words.get(1).unwrap_or(&"") {
                    "reply" => Turn::Reply {
                        tokens: Vec::new(),
                        token_ms: num(2)?,
                        finish: words.get(3).unwrap_or(&"stop").to_string(),
                    },
                    "status" => Turn::Status(num(2)? as u16),
                    "hang" => Turn::Hang,
                    "crash" => Turn::Crash,
                    "crash_once" => Turn::CrashOnce,
                    "garbage" => Turn::Garbage,
                    _ => return Err(format!("bad line: {line}")),
                }),
                "tok" => {
                    let Some(Turn::Reply { tokens, .. }) = script.turns.last_mut() else {
                        return Err("a token outside a reply".into());
                    };
                    let pair = |i: usize| -> Result<(String, f64), String> {
                        let p = words
                            .get(i)
                            .and_then(|w| w.parse().ok())
                            .ok_or("bad probability")?;
                        Ok((unhex(words.get(i + 1).ok_or("a token without text")?)?, p))
                    };
                    let (text, p) = pair(1)?;
                    let alts: Result<Vec<_>, String> =
                        (3..words.len()).step_by(2).map(pair).collect();
                    tokens.push(Tok {
                        text,
                        p,
                        alts: alts?,
                    });
                }
                "" => {}
                _ => return Err(format!("bad line: {line}")),
            }
        }
        Ok(script)
    }
}

/// A JSON string literal.
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn prob_json(text: &str, p: f64) -> String {
    let bytes: Vec<String> = text.bytes().map(|b| b.to_string()).collect();
    format!(
        "{{\"id\":1,\"token\":{},\"bytes\":[{}],\"logprob\":{}}}",
        json_string(text),
        bytes.join(","),
        p.max(1e-12).ln()
    )
}

/// The stream chunk of one token, as llama-server writes it.
fn token_chunk(t: &Tok) -> String {
    let mut top = vec![prob_json(&t.text, t.p)];
    top.extend(t.alts.iter().map(|(text, p)| prob_json(text, *p)));
    let own = prob_json(&t.text, t.p);
    let own = &own[..own.len() - 1];
    format!(
        "{{\"choices\":[{{\"finish_reason\":null,\"index\":0,\"delta\":{{\"content\":{}}},\"logprobs\":{{\"content\":[{own},\"top_logprobs\":[{}]}}]}}}}],\"object\":\"chat.completion.chunk\"}}",
        json_string(&t.text),
        top.join(",")
    )
}

/// Either kind of connection.
trait Conn: Read + Write + Send {
    fn set_read_timeout(&self, t: Option<Duration>);
    fn close(&self);
}

impl Conn for TcpStream {
    fn set_read_timeout(&self, t: Option<Duration>) {
        let _ = TcpStream::set_read_timeout(self, t);
    }
    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

#[cfg(unix)]
impl Conn for UnixStream {
    fn set_read_timeout(&self, t: Option<Duration>) {
        let _ = UnixStream::set_read_timeout(self, t);
    }
    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

type Log = Arc<dyn Fn(String) + Send + Sync>;

/// Everything one server shares between its connections.
struct Server {
    script: Script,
    key: Option<String>,
    /// Which start of this script the process is, from 1.
    start_no: u32,
    started: Instant,
    chats: AtomicUsize,
    log: Log,
    /// What "the process dies" means here.
    die: Arc<dyn Fn() + Send + Sync>,
}

fn sse(conn: &mut dyn Conn, json: &str) -> io::Result<()> {
    let event = format!("data: {json}\n\n");
    write!(conn, "{:x}\r\n{event}\r\n", event.len())?;
    conn.flush()
}

const STREAM_HEAD: &str = "HTTP/1.1 200 OK\r\nServer: llama.cpp\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
const FIRST_CHUNK: &str = "{\"choices\":[{\"finish_reason\":null,\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":null}}],\"object\":\"chat.completion.chunk\"}";

fn plain(conn: &mut dyn Conn, status: u16, body: &str) -> io::Result<()> {
    write!(
        conn,
        "HTTP/1.1 {status} X\r\nServer: llama.cpp\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    conn.flush()
}

/// Waits until the client closes the connection; `true` if it did within a minute.
fn wait_for_close(conn: &mut dyn Conn) -> bool {
    conn.set_read_timeout(Some(Duration::from_millis(20)));
    let t0 = Instant::now();
    let mut buf = [0u8; 64];
    while t0.elapsed() < Duration::from_secs(60) {
        match conn.read(&mut buf) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return true,
        }
    }
    false
}

impl Server {
    fn handle(&self, conn: &mut dyn Conn) -> io::Result<()> {
        conn.set_read_timeout(Some(Duration::from_secs(10)));
        let mut data = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        let head_end = loop {
            if let Some(k) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                break k + 4;
            }
            let n = conn.read(&mut buf)?;
            if n == 0 || data.len() > 64 * 1024 {
                return Ok(());
            }
            data.extend_from_slice(&buf[..n]);
        };
        let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
        let header = |name: &str| {
            head.lines().skip(1).find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.eq_ignore_ascii_case(name).then(|| v.trim().to_string())
            })
        };
        let length: usize = header("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        while data.len() < head_end + length.min(32 << 20) {
            let n = conn.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            data.extend_from_slice(&buf[..n]);
        }
        let body = String::from_utf8_lossy(&data[head_end..]).into_owned();
        let request_line = head.lines().next().unwrap_or("");
        let auth = match (&self.key, header("authorization")) {
            (None, _) => "none",
            (Some(key), Some(got)) if got == format!("Bearer {key}") => "ok",
            (Some(_), _) => "bad",
        };

        if request_line.starts_with("GET /health ") {
            let loading = self.started.elapsed() < Duration::from_millis(self.script.load_ms);
            (self.log)(format!("health {}", if loading { 503 } else { 200 }));
            return if loading {
                plain(
                    conn,
                    503,
                    "{\"error\":{\"code\":503,\"message\":\"Loading model\",\"type\":\"unavailable_error\"}}",
                )
            } else {
                plain(conn, 200, "{\"status\":\"ok\"}")
            };
        }
        if !request_line.starts_with("POST /v1/chat/completions ") {
            return plain(
                conn,
                404,
                "{\"error\":{\"code\":404,\"message\":\"File Not Found\"}}",
            );
        }
        let n = self.chats.fetch_add(1, Ordering::SeqCst);
        (self.log)(format!(
            "chat {n} auth={auth} stream={} n_probs={} image={} bytes={}",
            body.contains("\"stream\":true"),
            body.contains("\"n_probs\":5"),
            body.contains("data:image/png;base64,"),
            body.len()
        ));
        if auth == "bad" {
            return plain(
                conn,
                401,
                "{\"error\":{\"code\":401,\"message\":\"Invalid API Key\"}}",
            );
        }
        let none = Turn::text("NONE");
        let later = self.start_no > 1;
        let turns: Vec<&Turn> = self
            .script
            .turns
            .iter()
            .filter(|t| !(later && **t == Turn::CrashOnce))
            .collect();
        let turn = turns.get(n).or(turns.last()).copied().unwrap_or(&none);
        match turn {
            Turn::Status(code) => plain(
                conn,
                *code,
                "{\"error\":{\"code\":500,\"message\":\"boom\"}}",
            ),
            Turn::Garbage => {
                conn.write_all(STREAM_HEAD.as_bytes())?;
                sse(conn, "{\"choices\":\"not a list\"")
            }
            Turn::Hang | Turn::Crash | Turn::CrashOnce => {
                conn.write_all(STREAM_HEAD.as_bytes())?;
                sse(conn, FIRST_CHUNK)?;
                sse(conn, &token_chunk(&tok("x")))?;
                if *turn != Turn::Hang {
                    (self.log)(format!("crash {n}"));
                    conn.close();
                    (self.die)();
                } else if wait_for_close(conn) {
                    (self.log)(format!("closed {n}"));
                }
                Ok(())
            }
            Turn::Reply {
                tokens,
                token_ms,
                finish,
            } => {
                conn.write_all(STREAM_HEAD.as_bytes())?;
                let sent = (|| -> io::Result<()> {
                    sse(conn, FIRST_CHUNK)?;
                    for t in tokens {
                        thread::sleep(Duration::from_millis(*token_ms));
                        sse(conn, &token_chunk(t))?;
                    }
                    sse(
                        conn,
                        &format!(
                            "{{\"choices\":[{{\"finish_reason\":\"{finish}\",\"index\":0,\"delta\":{{}}}}],\"object\":\"chat.completion.chunk\",\"timings\":{{\"cache_n\":0,\"prompt_n\":10,\"prompt_ms\":30.5,\"predicted_n\":{},\"predicted_ms\":11.5}}}}",
                            tokens.len()
                        ),
                    )
                })();
                // The reply counts as done once its last chunk is out. It is logged before
                // `[DONE]`: the client may close on reading that, and a test that reads the
                // log when its request returned must find the line.
                (self.log)(match sent {
                    Ok(()) => format!("done {n}"),
                    Err(_) => format!("closed {n}"),
                });
                if sent.is_ok() {
                    let _ = sse(conn, "[DONE]");
                    let _ = conn.write_all(b"0\r\n\r\n");
                    let _ = conn.flush();
                }
                Ok(())
            }
        }
    }
}

/// Where a fake server listens.
pub enum Listener {
    /// Loopback TCP.
    Tcp(TcpListener),
    /// A unix socket.
    #[cfg(unix)]
    Unix(UnixListener),
}

/// Serves `script` on `listener` until the process ends; a thread per connection. `start_no`
/// says which start of the script this is (1 for the first), `log` gets one line per event,
/// `die` is what a `Crash` turn does after dropping the connection.
pub fn serve(
    listener: Listener,
    script: Script,
    start_no: u32,
    key: Option<String>,
    log: impl Fn(String) + Send + Sync + 'static,
    die: impl Fn() + Send + Sync + 'static,
) {
    let server = Arc::new(Server {
        script,
        key,
        start_no,
        started: Instant::now(),
        chats: AtomicUsize::new(0),
        log: Arc::new(log),
        die: Arc::new(die),
    });
    let run = |server: Arc<Server>, mut conn: Box<dyn Conn>| {
        thread::spawn(move || {
            let _ = server.handle(conn.as_mut());
            conn.close();
        });
    };
    match listener {
        Listener::Tcp(l) => {
            for conn in l.incoming().flatten() {
                run(server.clone(), Box::new(conn));
            }
        }
        #[cfg(unix)]
        Listener::Unix(l) => {
            for conn in l.incoming().flatten() {
                run(server.clone(), Box::new(conn));
            }
        }
    }
}

/// A fake llama-server inside the test process.
pub struct FakeLlama {
    addr: Option<SocketAddr>,
    log: Arc<Mutex<Vec<String>>>,
}

impl FakeLlama {
    fn spawn(
        listener: Listener,
        addr: Option<SocketAddr>,
        script: Script,
        key: Option<&str>,
    ) -> FakeLlama {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = log.clone();
        let key = key.map(str::to_string);
        thread::spawn(move || {
            serve(
                listener,
                script,
                1,
                key,
                move |line| sink.lock().unwrap().push(line),
                || {},
            );
        });
        FakeLlama { addr, log }
    }

    /// Starts a server on a free loopback port. With a `key`, chat requests need it as their
    /// bearer token.
    pub fn tcp(script: Script, key: Option<&str>) -> FakeLlama {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let addr = listener.local_addr().expect("an address");
        FakeLlama::spawn(Listener::Tcp(listener), Some(addr), script, key)
    }

    /// Starts a server on a unix socket at `path`.
    #[cfg(unix)]
    pub fn unix(path: &Path, script: Script) -> FakeLlama {
        let listener = UnixListener::bind(path).expect("a socket path");
        FakeLlama::spawn(Listener::Unix(listener), None, script, None)
    }

    /// The TCP address; panics for a unix socket.
    pub fn addr(&self) -> SocketAddr {
        self.addr.expect("a TCP server")
    }

    /// What the server logged so far.
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// Waits until a log line starts with `prefix`; panics after ten seconds.
    pub fn wait_for(&self, prefix: &str) {
        let t0 = Instant::now();
        while !self.log().iter().any(|l| l.starts_with(prefix)) {
            assert!(
                t0.elapsed() < Duration::from_secs(10),
                "no {prefix:?} in {:?}",
                self.log()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_survives_its_text_form() {
        let script = Script {
            load_ms: 150,
            fail_starts: 2,
            turns: vec![
                Turn::reply(vec![
                    tok("$q").p(0.5).alt("$9", 0.25).alt(" \"ä\\\n", 0.125),
                    tok("_0$"),
                ]),
                Turn::Reply {
                    tokens: vec![tok("a b")],
                    token_ms: 20,
                    finish: "length".into(),
                },
                Turn::Status(500),
                Turn::Hang,
                Turn::Crash,
                Turn::CrashOnce,
                Turn::Garbage,
                Turn::text("Hallo Welt"),
            ],
        };
        assert_eq!(Script::parse(&script.to_text()), Ok(script));
        assert!(Script::parse("something else").is_err());
        assert!(Script::parse("fake-llama 1\ntok 0.5 x41").is_err());
    }

    #[test]
    fn token_chunks_are_json_with_bytes_and_logprobs() {
        let chunk = token_chunk(&tok("a\"ä").p(0.5).alt("b", 0.25));
        assert!(chunk.contains(r#""delta":{"content":"a\"ä"}"#), "{chunk}");
        assert!(chunk.contains(r#""bytes":[97,34,195,164]"#), "{chunk}");
        assert!(
            chunk.contains(&format!("\"logprob\":{}", 0.5f64.ln())),
            "{chunk}"
        );
        assert!(
            chunk.contains(r#""top_logprobs":[{"id":1,"token":"a\"ä""#),
            "{chunk}"
        );
        assert_eq!(chunk.matches('{').count(), chunk.matches('}').count());
    }
}
