//! A small blocking HTTP/1.1 client for one purpose: talking to the llama-server this machine
//! runs, over a unix socket or loopback TCP (ADR-0012). One request per connection, the reply
//! is read as it streams in, and cancelling closes the socket, which is how llama-server learns
//! that it can stop computing.
//!
//! Written by hand because that is all it has to do: no TLS, no proxies, no redirects, no
//! connection pool. Every size is capped, since the peer is a child process that may have been
//! replaced or may misbehave.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use paigares_model::CancelToken;

/// How often a blocked read or write looks at the cancel token and the deadline.
const TICK: Duration = Duration::from_millis(25);
/// Most bytes of status line plus headers.
const MAX_HEAD: usize = 16 * 1024;
/// Most header lines.
const MAX_HEADERS: usize = 64;
/// How long connecting over loopback TCP may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Where the server listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// A unix socket.
    #[cfg(unix)]
    Unix(PathBuf),
    /// A TCP port; the supervisor only ever uses loopback.
    Tcp(SocketAddr),
}

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HttpError {
    /// The cancel token fired; the socket is closed.
    #[error("cancelled")]
    Cancelled,
    /// The deadline passed; the socket is closed.
    #[error("timed out")]
    Timeout,
    /// Nothing listens there.
    #[error("cannot connect: {0}")]
    Connect(String),
    /// The connection broke.
    #[error("connection failed: {0}")]
    Io(String),
    /// The peer does not speak the HTTP this client understands.
    #[error("bad reply: {0}")]
    Protocol(&'static str),
    /// The reply is larger than the caller allows.
    #[error("the reply is too large")]
    TooLarge,
}

enum Stream {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Stream {
    fn connect(endpoint: &Endpoint) -> io::Result<Stream> {
        let stream = match endpoint {
            #[cfg(unix)]
            Endpoint::Unix(path) => Stream::Unix(UnixStream::connect(path)?),
            Endpoint::Tcp(addr) => {
                // Unencrypted and without a server identity: this client is for a server on
                // this machine only.
                if !addr.ip().is_loopback() {
                    return Err(io::Error::other("only loopback addresses are allowed"));
                }
                let tcp = TcpStream::connect_timeout(addr, CONNECT_TIMEOUT)?;
                let _ = tcp.set_nodelay(true);
                Stream::Tcp(tcp)
            }
        };
        match &stream {
            #[cfg(unix)]
            Stream::Unix(s) => {
                s.set_read_timeout(Some(TICK))?;
                s.set_write_timeout(Some(TICK))?;
            }
            Stream::Tcp(s) => {
                s.set_read_timeout(Some(TICK))?;
                s.set_write_timeout(Some(TICK))?;
            }
        }
        Ok(stream)
    }

    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.read(buf),
            Stream::Tcp(s) => s.read(buf),
        }
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.write(buf),
            Stream::Tcp(s) => s.write(buf),
        }
    }

    fn shutdown(&self) {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => drop(s.shutdown(std::net::Shutdown::Both)),
            Stream::Tcp(s) => drop(s.shutdown(std::net::Shutdown::Both)),
        }
    }
}

/// A timeout of a blocking socket call: `WouldBlock` on unix, `TimedOut` on Windows.
fn is_tick(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

/// The connection with its read buffer, deadline and cancel token.
struct Wire {
    stream: Stream,
    buf: Vec<u8>,
    pos: usize,
    deadline: Instant,
    cancel: CancelToken,
}

impl Wire {
    /// `Err` when the request is cancelled or late. Closes the socket first, so the server
    /// stops working on the request.
    fn check(&self) -> Result<(), HttpError> {
        if self.cancel.is_cancelled() {
            self.stream.shutdown();
            return Err(HttpError::Cancelled);
        }
        if Instant::now() >= self.deadline {
            self.stream.shutdown();
            return Err(HttpError::Timeout);
        }
        Ok(())
    }

    fn write_all(&mut self, mut data: &[u8]) -> Result<(), HttpError> {
        while !data.is_empty() {
            self.check()?;
            match self.stream.write(data) {
                Ok(0) => return Err(HttpError::Io("the server closed the connection".into())),
                Ok(n) => data = &data[n..],
                Err(e) if is_tick(&e) || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(HttpError::Io(e.to_string())),
            }
        }
        Ok(())
    }

    /// Reads more bytes into the buffer; `Ok(0)` is the end of the stream.
    fn fill(&mut self) -> Result<usize, HttpError> {
        if self.pos > 0 && self.pos == self.buf.len() {
            self.buf.clear();
            self.pos = 0;
        }
        let mut chunk = [0u8; 8 * 1024];
        loop {
            self.check()?;
            match self.stream.read(&mut chunk) {
                Ok(n) => {
                    self.buf.extend_from_slice(&chunk[..n]);
                    return Ok(n);
                }
                Err(e) if is_tick(&e) || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(HttpError::Io(e.to_string())),
            }
        }
    }

    /// One line without its line break, at most `max` bytes long. `Ok(None)` at a clean end
    /// of the stream.
    fn line(&mut self, max: usize) -> Result<Option<Vec<u8>>, HttpError> {
        loop {
            if let Some(k) = self.buf[self.pos..].iter().position(|b| *b == b'\n') {
                let mut line = self.buf[self.pos..self.pos + k].to_vec();
                self.pos += k + 1;
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if line.len() > max {
                    return Err(HttpError::Protocol("a line is too long"));
                }
                return Ok(Some(line));
            }
            if self.buf.len() - self.pos > max {
                return Err(HttpError::Protocol("a line is too long"));
            }
            if self.fill()? == 0 {
                return if self.pos == self.buf.len() {
                    Ok(None)
                } else {
                    Err(HttpError::Io(
                        "the reply ends in the middle of a line".into(),
                    ))
                };
            }
        }
    }

    /// Moves up to `want` buffered or fresh bytes into `out`; `Ok(0)` is the end of the stream.
    fn take(&mut self, want: usize, out: &mut Vec<u8>) -> Result<usize, HttpError> {
        if self.pos == self.buf.len() && self.fill()? == 0 {
            return Ok(0);
        }
        let n = want.min(self.buf.len() - self.pos);
        out.extend_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// How the body is framed.
enum Framing {
    /// `Content-Length`: this many bytes are left.
    Length(u64),
    /// `Transfer-Encoding: chunked`: bytes left in the current chunk; `None` before a size line.
    Chunked(Option<u64>),
    /// Until the server closes the connection.
    Close,
    /// Everything was read.
    Done,
}

/// A reply whose body is read piece by piece.
pub struct Response {
    /// The status code.
    pub status: u16,
    wire: Wire,
    framing: Framing,
    read: u64,
    max_body: u64,
}

impl std::fmt::Debug for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl Response {
    /// Appends the next piece of the body to `out`. `Ok(false)` once the body is complete.
    /// Cancelling or passing the deadline closes the socket and returns the matching error.
    pub fn read_some(&mut self, out: &mut Vec<u8>) -> Result<bool, HttpError> {
        let before = out.len();
        let more = self.read_framed(out)?;
        self.read += (out.len() - before) as u64;
        if self.read > self.max_body {
            self.wire.stream.shutdown();
            return Err(HttpError::TooLarge);
        }
        Ok(more)
    }

    fn read_framed(&mut self, out: &mut Vec<u8>) -> Result<bool, HttpError> {
        let early = || HttpError::Io("the server closed the connection early".into());
        match &mut self.framing {
            Framing::Done => Ok(false),
            Framing::Close => {
                if self.wire.take(usize::MAX, out)? == 0 {
                    self.framing = Framing::Done;
                    return Ok(false);
                }
                Ok(true)
            }
            Framing::Length(left) => {
                if *left == 0 {
                    self.framing = Framing::Done;
                    return Ok(false);
                }
                let want = usize::try_from(*left).unwrap_or(usize::MAX);
                let n = self.wire.take(want, out)?;
                if n == 0 {
                    return Err(early());
                }
                *left -= n as u64;
                Ok(true)
            }
            Framing::Chunked(left) => {
                let size = match *left {
                    Some(size) => size,
                    None => {
                        let line = self.wire.line(64)?.ok_or_else(early)?;
                        let text = std::str::from_utf8(&line).unwrap_or("");
                        // chunk extensions after ';' are allowed and ignored
                        let digits = text.split(';').next().unwrap_or("").trim();
                        let ok = !digits.is_empty()
                            && digits.len() <= 12
                            && digits.bytes().all(|b| b.is_ascii_hexdigit());
                        if !ok {
                            return Err(HttpError::Protocol("a chunk size is not a hex number"));
                        }
                        let size = u64::from_str_radix(digits, 16)
                            .map_err(|_| HttpError::Protocol("a chunk size is not a hex number"))?;
                        if size == 0 {
                            // trailers up to the empty line; none are used
                            for _ in 0..MAX_HEADERS {
                                match self.wire.line(MAX_HEAD)? {
                                    Some(l) if !l.is_empty() => {}
                                    _ => break,
                                }
                            }
                            self.framing = Framing::Done;
                            return Ok(false);
                        }
                        size
                    }
                };
                let want = usize::try_from(size).unwrap_or(usize::MAX);
                let n = self.wire.take(want, out)?;
                if n == 0 {
                    return Err(early());
                }
                let rest = size - n as u64;
                if rest == 0 {
                    let end = self.wire.line(2)?.ok_or_else(early)?;
                    if !end.is_empty() {
                        return Err(HttpError::Protocol(
                            "a chunk does not end with a line break",
                        ));
                    }
                    self.framing = Framing::Chunked(None);
                } else {
                    self.framing = Framing::Chunked(Some(rest));
                }
                Ok(true)
            }
        }
    }

    /// Reads the rest of the body.
    pub fn read_all(mut self) -> Result<Vec<u8>, HttpError> {
        let mut out = Vec::new();
        while self.read_some(&mut out)? {}
        Ok(out)
    }

    /// Closes the connection without reading the rest.
    pub fn close(self) {
        self.wire.stream.shutdown();
    }
}

/// One request.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// `GET` or `POST`.
    pub method: &'a str,
    /// The path, starting with `/`.
    pub path: &'a str,
    /// A JSON body.
    pub body: Option<&'a [u8]>,
    /// A bearer token for the `Authorization` header.
    pub bearer: Option<&'a str>,
    /// Most body bytes the caller accepts.
    pub max_body: u64,
}

/// Sends a request and returns once the status line and headers are read. The whole exchange,
/// including reading the body later, has to finish by `deadline`.
pub fn send(
    endpoint: &Endpoint,
    request: Request<'_>,
    deadline: Instant,
    cancel: &CancelToken,
) -> Result<Response, HttpError> {
    if cancel.is_cancelled() {
        return Err(HttpError::Cancelled);
    }
    let token_ok = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic());
    let line_ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic());
    if !line_ok(request.method)
        || !line_ok(request.path)
        || !request.path.starts_with('/')
        || !request.bearer.is_none_or(token_ok)
    {
        return Err(HttpError::Protocol(
            "the request line or token has a forbidden character",
        ));
    }
    let stream = Stream::connect(endpoint).map_err(|e| HttpError::Connect(e.to_string()))?;
    let mut wire = Wire {
        stream,
        buf: Vec::new(),
        pos: 0,
        deadline,
        cancel: cancel.clone(),
    };

    let mut head = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\nConnection: close\r\n",
        request.method, request.path
    );
    if let Some(token) = request.bearer {
        head.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    if let Some(body) = request.body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    head.push_str("\r\n");
    wire.write_all(head.as_bytes())?;
    if let Some(body) = request.body {
        wire.write_all(body)?;
    }

    let early = || HttpError::Io("the server closed the connection before answering".into());
    let status_line = wire.line(MAX_HEAD)?.ok_or_else(early)?;
    let status_line =
        std::str::from_utf8(&status_line).map_err(|_| HttpError::Protocol("no status line"))?;
    let mut parts = status_line.splitn(3, ' ');
    let (version, code) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(HttpError::Protocol("no status line"));
    }
    let status = match code.parse::<u16>() {
        Ok(status) if code.len() == 3 && (100..600).contains(&status) => status,
        _ => return Err(HttpError::Protocol("no status code")),
    };

    let (mut length, mut chunked, mut head_bytes) = (None::<u64>, false, status_line.len());
    let mut headers = 0;
    loop {
        let line = wire.line(MAX_HEAD)?.ok_or_else(early)?;
        if line.is_empty() {
            break;
        }
        headers += 1;
        head_bytes += line.len();
        if headers > MAX_HEADERS || head_bytes > MAX_HEAD {
            return Err(HttpError::Protocol("too many headers"));
        }
        let line = String::from_utf8_lossy(&line);
        let Some((name, value)) = line.split_once(':') else {
            return Err(HttpError::Protocol("a header has no colon"));
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            let n: u64 = value
                .parse()
                .map_err(|_| HttpError::Protocol("Content-Length is no number"))?;
            if length.is_some_and(|old| old != n) {
                return Err(HttpError::Protocol("two different Content-Length headers"));
            }
            length = Some(n);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            if !value.eq_ignore_ascii_case("chunked") {
                return Err(HttpError::Protocol("an unknown Transfer-Encoding"));
            }
            chunked = true;
        }
    }
    if status < 200 {
        // 100 Continue and friends are never asked for
        return Err(HttpError::Protocol("an interim status"));
    }
    let framing = match (chunked, length) {
        (true, _) => Framing::Chunked(None),
        (false, Some(n)) if n > request.max_body => {
            wire.stream.shutdown();
            return Err(HttpError::TooLarge);
        }
        (false, Some(n)) => Framing::Length(n),
        (false, None) => Framing::Close,
    };
    Ok(Response {
        status,
        wire,
        framing,
        read: 0,
        max_body: request.max_body,
    })
}

/// Cuts a `text/event-stream` body into its `data:` payloads. Each `data:` line is one event,
/// as llama-server sends them; other fields and comments are skipped.
#[derive(Default)]
pub struct SseLines {
    buf: Vec<u8>,
}

impl SseLines {
    /// Most bytes of one event.
    const MAX_LINE: usize = 1 << 20;

    /// Adds body bytes and calls `on_data` for every complete `data:` line.
    pub fn feed(
        &mut self,
        bytes: &[u8],
        mut on_data: impl FnMut(&[u8]) -> Result<(), HttpError>,
    ) -> Result<(), HttpError> {
        self.buf.extend_from_slice(bytes);
        let mut start = 0;
        while let Some(k) = self.buf[start..].iter().position(|b| *b == b'\n') {
            let mut line = &self.buf[start..start + k];
            start += k + 1;
            if line.last() == Some(&b'\r') {
                line = &line[..line.len() - 1];
            }
            if let Some(data) = line.strip_prefix(b"data:") {
                on_data(data.strip_prefix(b" ").unwrap_or(data))?;
            }
        }
        self.buf.drain(..start);
        if self.buf.len() > Self::MAX_LINE {
            return Err(HttpError::Protocol("an event is too long"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    /// Serves `reply` to one connection after reading the request head, and returns what it read.
    fn one_shot(reply: Vec<u8>) -> (Endpoint, thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            // The whole request is read before the reply: closing a socket with unread data
            // resets the connection, and the client could lose the reply.
            let complete = |got: &[u8]| {
                let Some(head_end) = got.windows(4).position(|w| w == b"\r\n\r\n") else {
                    return false;
                };
                let head = String::from_utf8_lossy(&got[..head_end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                got.len() >= head_end + 4 + length
            };
            while !complete(&got) {
                let n = s.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
            }
            let _ = s.write_all(&reply);
            got
        });
        (Endpoint::Tcp(addr), handle)
    }

    fn get(reply: &[u8], max_body: u64) -> Result<(u16, Vec<u8>), HttpError> {
        let (endpoint, server) = one_shot(reply.to_vec());
        let request = Request {
            method: "GET",
            path: "/health",
            body: None,
            bearer: None,
            max_body,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let out = send(&endpoint, request, deadline, &CancelToken::new())
            .and_then(|r| Ok((r.status, r.read_all()?)));
        let _ = server.join();
        out
    }

    #[test]
    fn reads_the_three_framings() {
        let ok = get(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello", 100).unwrap();
        assert_eq!(ok, (200, b"hello".to_vec()));
        let chunked = get(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nhel\r\n2;x=y\r\nlo\r\n0\r\n\r\n",
            100,
        )
        .unwrap();
        assert_eq!(chunked, (200, b"hello".to_vec()));
        let close = get(b"HTTP/1.0 503 Loading\r\n\r\nwait", 100).unwrap();
        assert_eq!(close, (503, b"wait".to_vec()));
    }

    #[test]
    fn sends_a_plain_request() {
        let (endpoint, server) = one_shot(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec());
        let request = Request {
            method: "POST",
            path: "/v1/chat/completions",
            body: Some(b"{}"),
            bearer: Some("k3y"),
            max_body: 10,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let reply = send(&endpoint, request, deadline, &CancelToken::new()).unwrap();
        assert_eq!(reply.read_all().unwrap(), b"");
        let got = String::from_utf8(server.join().unwrap()).unwrap();
        assert!(
            got.starts_with("POST /v1/chat/completions HTTP/1.1\r\nHost: localhost\r\n"),
            "{got}"
        );
        assert!(got.contains("\r\nAuthorization: Bearer k3y\r\n"), "{got}");
        assert!(got.contains("\r\nContent-Length: 2\r\n"), "{got}");
        assert!(got.contains("\r\nConnection: close\r\n"), "{got}");
    }

    /// A path or token with a line break would let the caller's data add headers.
    #[test]
    fn refuses_line_breaks_in_the_request() {
        let endpoint = Endpoint::Tcp("127.0.0.1:9".parse().unwrap());
        let deadline = Instant::now() + Duration::from_secs(1);
        for (path, bearer) in [
            ("/a\r\nX: y", None),
            ("/a b", None),
            ("/a", Some("k\r\nX: y")),
            ("a", None),
        ] {
            let request = Request {
                method: "GET",
                path,
                body: None,
                bearer,
                max_body: 10,
            };
            let err = send(&endpoint, request, deadline, &CancelToken::new()).unwrap_err();
            assert!(
                matches!(err, HttpError::Protocol(_)),
                "{path:?} {bearer:?}: {err:?}"
            );
        }
    }

    #[test]
    fn refuses_hostile_replies() {
        let too_large = get(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\n", 100);
        assert_eq!(too_large, Err(HttpError::TooLarge));
        let mut endless = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for _ in 0..50 {
            endless.extend_from_slice(b"a\r\n0123456789\r\n");
        }
        assert_eq!(get(&endless, 100), Err(HttpError::TooLarge));
        let mut long_head = b"HTTP/1.1 200 OK\r\n".to_vec();
        long_head.extend(std::iter::repeat_n(b'x', 20_000));
        assert!(matches!(get(&long_head, 100), Err(HttpError::Protocol(_))));
        let mut many = b"HTTP/1.1 200 OK\r\n".to_vec();
        for i in 0..100 {
            many.extend_from_slice(format!("X-{i}: 1\r\n").as_bytes());
        }
        many.extend_from_slice(b"\r\n");
        assert!(matches!(get(&many, 100), Err(HttpError::Protocol(_))));
        for bad in [
            &b"SSH-2.0-OpenSSH\r\n\r\n"[..],
            b"HTTP/1.1 abc OK\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nContent-Length: -1\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffffff\r\n",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nabXX\r\n",
            b"HTTP/1.1 100 Continue\r\n\r\n",
        ] {
            let got = get(bad, 100);
            assert!(
                matches!(got, Err(HttpError::Protocol(_))),
                "{:?}: {got:?}",
                String::from_utf8_lossy(bad)
            );
        }
        let cut = get(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc", 100);
        assert!(matches!(cut, Err(HttpError::Io(_))), "{cut:?}");
        let cut = get(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nab",
            100,
        );
        assert!(matches!(cut, Err(HttpError::Io(_))), "{cut:?}");
    }

    #[test]
    fn only_loopback_is_dialled() {
        let request = Request {
            method: "GET",
            path: "/health",
            body: None,
            bearer: None,
            max_body: 10,
        };
        let deadline = Instant::now() + Duration::from_secs(1);
        for addr in ["192.0.2.1:80", "[2001:db8::1]:80", "0.0.0.0:80"] {
            let endpoint = Endpoint::Tcp(addr.parse().unwrap());
            let err = send(&endpoint, request, deadline, &CancelToken::new()).unwrap_err();
            assert_eq!(
                err,
                HttpError::Connect("only loopback addresses are allowed".into())
            );
        }
    }

    #[test]
    fn nothing_listening_is_a_connect_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let request = Request {
            method: "GET",
            path: "/health",
            body: None,
            bearer: None,
            max_body: 10,
        };
        let deadline = Instant::now() + Duration::from_secs(1);
        let err = send(&Endpoint::Tcp(addr), request, deadline, &CancelToken::new()).unwrap_err();
        assert!(matches!(err, HttpError::Connect(_)), "{err:?}");
    }

    #[test]
    fn sse_lines_are_cut_across_pieces() {
        let mut sse = SseLines::default();
        let mut got = Vec::new();
        let mut feed = |sse: &mut SseLines, bytes: &[u8]| {
            sse.feed(bytes, |d| {
                got.push(String::from_utf8(d.to_vec()).unwrap());
                Ok(())
            })
            .unwrap();
        };
        feed(&mut sse, b"data: {\"a\":");
        feed(
            &mut sse,
            b"1}\n\n: ping\nevent: x\ndata:two\r\n\r\ndata: [DO",
        );
        feed(&mut sse, b"NE]\n\n");
        assert_eq!(got, ["{\"a\":1}", "two", "[DONE]"]);
        let mut sse = SseLines::default();
        let long = vec![b'x'; SseLines::MAX_LINE + 2];
        assert!(sse.feed(&long, |_| Ok(())).is_err());
    }
}
