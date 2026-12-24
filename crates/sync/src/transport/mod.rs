//! The network side of a device: where its home server is ([`Target`]), HTTP requests to it
//! ([`request`]) and the sync connection that carries the frames of [`crate::Client`]
//! ([`spawn`]). ADR-0046 names the libraries.
//!
//! **Which connections are allowed** (plan, "Loopback ohne TLS", 19 December 2026): plain
//! `http://` and `ws://` only to a loopback address (127.0.0.0/8, ::1) or a Unix socket; every
//! other address needs TLS. A name is resolved once, here; the rule is checked on the resolved
//! address, never on the name, and every later connection goes to exactly that address, so a
//! second lookup that answers differently (DNS rebinding) reaches nothing.
//!
//! **TLS** is for the home server's own certificate (WireGuard, `tls_listen`): the device pins
//! its SHA-256 fingerprint from the pairing link and accepts that certificate and no other.
//! There is no root store; `https://` without a fingerprint is refused before any connection.
//! Test 2 runs on loopback only; the TLS path is built and tested so that the rule above has
//! no gap to fill later.

mod http;
mod session;
mod tls;

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

pub use http::{PIECE_TIMEOUT, Response, bring_piece, fetch_piece, request};
pub use session::{Connect, Device, Link, LinkStatus, LinkWaker, Timing, spawn};

/// The port of `http://` without one.
pub const HTTP_PORT: u16 = 80;
/// The port of `https://` without one.
pub const HTTPS_PORT: u16 = 443;
/// Longest wait for a connection to open (TCP, TLS and the WebSocket upgrade together).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest wait for the answer of one HTTP request.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Largest HTTP answer read; the home server's answers are small JSON.
pub const RESPONSE_MAX: usize = 1024 * 1024;
/// Most addresses of one name that are kept and tried.
pub const ADDRESSES_MAX: usize = 8;
/// Longest address a person may type.
pub const ADDRESS_MAX: usize = 300;

/// The SHA-256 fingerprint of a certificate (its DER encoding).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint(pub [u8; 32]);

impl Fingerprint {
    /// Reads 64 hex digits; colons, spaces and dashes between them do not matter.
    pub fn parse(text: &str) -> Option<Fingerprint> {
        let mut out = [0u8; 32];
        let mut n = 0usize;
        for c in text.chars() {
            if matches!(c, ':' | ' ' | '-') {
                continue;
            }
            let digit = u8::try_from(c.to_digit(16)?).ok()?;
            if n >= 64 {
                return None;
            }
            out[n / 2] = (out[n / 2] << 4) | digit;
            n += 1;
        }
        (n == 64).then_some(Fingerprint(out))
    }

    /// The fingerprint of a certificate in DER.
    pub fn of(der: &[u8]) -> Fingerprint {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(der);
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        Fingerprint(out)
    }
}

impl fmt::Display for Fingerprint {
    /// 64 upper-case hex digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02X}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({self})")
    }
}

/// Why a connection or request did not happen.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The text is not an address.
    #[error("not an address")]
    Address,
    /// Plain HTTP to an address that is not loopback: refused before any connection.
    #[error("plain HTTP is only for loopback addresses")]
    Insecure,
    /// Plain HTTP beside a fingerprint to pin, which contradicts itself: refused before any
    /// connection.
    #[error("plain HTTP cannot be checked against a fingerprint")]
    PlainWithPin,
    /// TLS without a fingerprint to pin: refused before any connection.
    #[error("the server's certificate needs a fingerprint")]
    Certificate,
    /// The server's certificate is not the pinned one.
    #[error("the server's certificate does not match the fingerprint")]
    Fingerprint,
    /// No answer: the name does not resolve, the connection is refused or times out.
    #[error("the server is not reachable: {0}")]
    Unreachable(String),
    /// The server answered something that is not the protocol (HTTP or WebSocket).
    #[error("the server answered outside the protocol: {0}")]
    Protocol(String),
    /// The upgrade to the sync connection was refused with this HTTP status.
    #[error("the server refused the connection with status {status}")]
    Refused {
        /// The HTTP status.
        status: u16,
        /// `Retry-After` in seconds, when the server named one.
        retry_after: Option<u64>,
    },
}

/// How names become addresses. The system's resolver outside tests.
pub trait Resolve {
    /// Every address of `host`.
    fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;
}

/// The system's resolver (`getaddrinfo`); it blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemResolver;

impl Resolve for SystemResolver {
    fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        use std::net::ToSocketAddrs;
        Ok((host, 0).to_socket_addrs()?.map(|a| a.ip()).collect())
    }
}

/// Whether an address is loopback: 127.0.0.0/8 or ::1. An IPv4-mapped IPv6 address counts as
/// its IPv4 address.
pub fn is_loopback(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.is_loopback(),
            None => v6.is_loopback(),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    /// Plain TCP to loopback addresses.
    Plain(Vec<SocketAddr>),
    /// TLS to these addresses, for this name, with this certificate.
    Tls {
        addrs: Vec<SocketAddr>,
        name: String,
        pin: Fingerprint,
    },
    /// A Unix socket (the command line and tests; no form takes one).
    #[cfg(unix)]
    Unix(PathBuf),
}

/// A home server's address, resolved and checked: every connection made from it goes to an
/// address the check saw (a name such as `localhost` has two, `::1` and `127.0.0.1`; they are
/// tried in the resolver's order), never to one looked up later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    kind: Kind,
    /// The `Host` of requests: the resolved address for loopback, the typed name for TLS.
    authority: String,
    /// The address as a person reads it, with its scheme: `http://127.0.0.1:8795`.
    shown: String,
}

/// An address as typed, split up.
struct Typed<'a> {
    /// `Some(true)` for `https://` and `wss://`, `Some(false)` for `http://` and `ws://`.
    tls: Option<bool>,
    host: &'a str,
    /// The host was written in brackets (IPv6).
    bracketed: bool,
    port: Option<u16>,
}

fn split(address: &str) -> Option<Typed<'_>> {
    let text = address.trim();
    if text.is_empty() || text.len() > ADDRESS_MAX {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let (tls, rest) = if lower.starts_with("https://") || lower.starts_with("wss://") {
        (Some(true), &text[text.find("://")? + 3..])
    } else if lower.starts_with("http://") || lower.starts_with("ws://") {
        (Some(false), &text[text.find("://")? + 3..])
    } else if text.contains("://") {
        return None;
    } else {
        (None, text)
    };
    // One trailing slash is how browsers show an address; a path names something else.
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ', '\\']) {
        return None;
    }
    let (host, bracketed, port) = if let Some(inner) = rest.strip_prefix('[') {
        let (host, tail) = inner.split_once(']')?;
        let port = match tail {
            "" => None,
            _ => Some(tail.strip_prefix(':')?),
        };
        (host, true, port)
    } else {
        match rest.rsplit_once(':') {
            Some((host, port)) => (host, false, Some(port)),
            None => (rest, false, None),
        }
    };
    let port = match port {
        Some(p) => Some(p.parse::<u16>().ok().filter(|p| *p != 0)?),
        None => None,
    };
    let host_ok = if bracketed {
        host.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            && !host.starts_with(['-', '.'])
    };
    host_ok.then_some(Typed {
        tls,
        host,
        bracketed,
        port,
    })
}

impl Target {
    /// Resolves and checks an address as a person types it: `http://127.0.0.1:8795`,
    /// `https://name`, or without a scheme (then plain for a loopback address and TLS for any
    /// other). `pin` is the certificate's fingerprint from the pairing link.
    ///
    /// Blocks while the name resolves. Answers [`TransportError::Insecure`] for plain HTTP to
    /// an address that is not loopback, [`TransportError::PlainWithPin`] for plain HTTP with a
    /// fingerprint and [`TransportError::Certificate`] for TLS without one, all before any
    /// connection.
    pub fn resolve(
        address: &str,
        pin: Option<Fingerprint>,
        resolver: &dyn Resolve,
    ) -> Result<Target, TransportError> {
        let typed = split(address).ok_or(TransportError::Address)?;
        let ips = match typed.host.parse::<IpAddr>() {
            Ok(ip) => vec![ip],
            Err(_) => resolver
                .resolve(typed.host)
                .map_err(|e| TransportError::Unreachable(e.kind().to_string()))?,
        };
        if ips.is_empty() {
            return Err(TransportError::Unreachable("no address".into()));
        }
        // A name with a loopback address and another one is not loopback: which of them a
        // connection would reach is not ours to guess.
        let loopback = ips.iter().all(|ip| is_loopback(*ip));
        // Without a scheme: plain for loopback, TLS for anything else, and TLS whenever a
        // fingerprint came along. A fingerprint is never dropped for a plain connection.
        let tls = match typed.tls {
            // `http://` beside a fingerprint contradicts itself: refused, or whoever holds the
            // port would be shown and joined without the check the link asked for.
            Some(false) if pin.is_some() => return Err(TransportError::PlainWithPin),
            Some(tls) => tls,
            None => !loopback || pin.is_some(),
        };
        let port = typed
            .port
            .unwrap_or(if tls { HTTPS_PORT } else { HTTP_PORT });
        let addrs: Vec<SocketAddr> = ips
            .iter()
            .take(ADDRESSES_MAX)
            .map(|ip| SocketAddr::new(*ip, port))
            .collect();
        let host = if typed.bracketed {
            format!("[{}]", typed.host)
        } else {
            typed.host.to_ascii_lowercase()
        };
        if !tls {
            if !loopback {
                return Err(TransportError::Insecure);
            }
            // The server answers only to a `Host` that names it on loopback: a typed address
            // does, and for a name `localhost` is the one the server takes.
            let literal = typed.host.parse::<IpAddr>().is_ok();
            let authority = if literal {
                addrs[0].to_string()
            } else {
                format!("localhost:{port}")
            };
            let shown = if literal {
                format!("http://{authority}")
            } else {
                format!("http://{host}:{port}")
            };
            return Ok(Target {
                kind: Kind::Plain(addrs),
                authority,
                shown,
            });
        }
        let pin = pin.ok_or(TransportError::Certificate)?;
        let authority = if port == HTTPS_PORT {
            host.clone()
        } else {
            format!("{host}:{port}")
        };
        let shown = format!("https://{authority}");
        Ok(Target {
            kind: Kind::Tls {
                addrs,
                name: typed.host.to_ascii_lowercase(),
                pin,
            },
            authority,
            shown,
        })
    }

    /// A home server on a Unix socket: the command line and tests.
    #[cfg(unix)]
    pub fn unix(path: impl Into<PathBuf>) -> Target {
        let path = path.into();
        Target {
            shown: format!("unix:{}", path.display()),
            kind: Kind::Unix(path),
            // The server takes `localhost` as its own name.
            authority: "localhost".to_owned(),
        }
    }

    /// The address as a person reads it and may type it again: scheme, host and port.
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// Host and port, as in the `Host` header.
    pub fn authority(&self) -> &str {
        &self.authority
    }

    /// Whether the connection is encrypted and pinned.
    pub fn pin(&self) -> Option<Fingerprint> {
        match &self.kind {
            Kind::Tls { pin, .. } => Some(*pin),
            _ => None,
        }
    }

    /// The addresses connections go to, in the order they are tried; empty for a Unix socket.
    pub fn addrs(&self) -> &[SocketAddr] {
        match &self.kind {
            Kind::Plain(addrs) | Kind::Tls { addrs, .. } => addrs,
            #[cfg(unix)]
            Kind::Unix(_) => &[],
        }
    }

    /// The same server at one of its addresses only: the one that answered. A plain target
    /// is then shown and addressed by that address, so what a device saves at pairing names
    /// no host that could later resolve to another loopback address. `None` when `addr` is
    /// not one of the checked addresses.
    pub fn only(&self, addr: SocketAddr) -> Option<Target> {
        if !self.addrs().contains(&addr) {
            return None;
        }
        Some(match &self.kind {
            Kind::Plain(_) => Target {
                kind: Kind::Plain(vec![addr]),
                authority: addr.to_string(),
                shown: format!("http://{addr}"),
            },
            Kind::Tls { name, pin, .. } => Target {
                kind: Kind::Tls {
                    addrs: vec![addr],
                    name: name.clone(),
                    pin: *pin,
                },
                authority: self.authority.clone(),
                shown: self.shown.clone(),
            },
            #[cfg(unix)]
            Kind::Unix(_) => return None,
        })
    }

    /// The first address connections go to; `None` for a Unix socket.
    pub fn addr(&self) -> Option<SocketAddr> {
        self.addrs().first().copied()
    }

    /// Opens a byte stream to the server: TCP, TLS with the pinned certificate, or the socket.
    pub(crate) async fn open(&self) -> Result<tls::Stream, TransportError> {
        // Each checked address in turn: the first that answers. `localhost` is `::1` before
        // `127.0.0.1` on most systems, and the server listens on one of them.
        async fn tcp(addrs: &[SocketAddr]) -> Result<tokio::net::TcpStream, TransportError> {
            let mut last = TransportError::Unreachable("no address".into());
            for addr in addrs {
                match tokio::net::TcpStream::connect(addr).await {
                    Ok(tcp) => {
                        let _ = tcp.set_nodelay(true);
                        return Ok(tcp);
                    }
                    Err(e) => last = TransportError::Unreachable(e.kind().to_string()),
                }
            }
            Err(last)
        }
        let opening = async {
            match &self.kind {
                Kind::Plain(addrs) => tcp(addrs).await.map(tls::Stream::Tcp),
                Kind::Tls { addrs, name, pin } => tls::connect(tcp(addrs).await?, name, *pin).await,
                #[cfg(unix)]
                Kind::Unix(path) => tokio::net::UnixStream::connect(path)
                    .await
                    .map(tls::Stream::Unix)
                    .map_err(|e| TransportError::Unreachable(e.kind().to_string())),
            }
        };
        match tokio::time::timeout(CONNECT_TIMEOUT, opening).await {
            Ok(stream) => stream,
            Err(_) => Err(TransportError::Unreachable("timed out".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::net::Ipv4Addr;

    use super::*;

    /// Answers the given addresses and counts the lookups.
    struct Fixed(Vec<Vec<IpAddr>>, Cell<usize>);

    impl Fixed {
        fn one(ips: &[&str]) -> Fixed {
            Fixed(
                vec![ips.iter().map(|i| i.parse().unwrap()).collect()],
                Cell::new(0),
            )
        }
    }

    impl Resolve for Fixed {
        fn resolve(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
            let n = self.1.get();
            self.1.set(n + 1);
            Ok(self.0[n.min(self.0.len() - 1)].clone())
        }
    }

    fn pin() -> Fingerprint {
        Fingerprint([7; 32])
    }

    #[test]
    fn plain_http_only_to_loopback_addresses() {
        let none = Fixed::one(&[]);
        for ok in [
            "http://127.0.0.1:8795",
            "http://127.9.9.9:1",
            "http://[::1]:8795",
            "ws://127.0.0.1:8795/",
            "HTTP://127.0.0.1:8795",
            "127.0.0.1:8795",
            "[::1]:8795",
            "http://[::ffff:127.0.0.1]:8795",
        ] {
            let t = Target::resolve(ok, None, &none).unwrap_or_else(|e| panic!("{ok}: {e}"));
            assert!(is_loopback(t.addr().unwrap().ip()), "{ok}");
            assert!(t.pin().is_none());
            assert!(t.shown().starts_with("http://"), "{ok}: {}", t.shown());
            // A link that says `http://` and carries a fingerprint is refused, not joined
            // without the check.
            if ok.contains("://") {
                assert_eq!(
                    Target::resolve(ok, Some(pin()), &none),
                    Err(TransportError::PlainWithPin),
                    "{ok}"
                );
            }
        }
        for refused in [
            "http://192.168.1.5:8795",
            "http://10.0.0.1",
            "ws://8.8.8.8:80",
            "http://0.0.0.0:8795",
            "http://[::]:8795",
            "http://[fe80::1]:8795",
            "http://[::ffff:10.0.0.1]:8795",
            "http://169.254.1.1:8795",
        ] {
            assert_eq!(
                Target::resolve(refused, None, &none),
                Err(TransportError::Insecure),
                "{refused}"
            );
            // A fingerprint does not make plain HTTP acceptable.
            assert_eq!(
                Target::resolve(refused, Some(pin()), &none),
                Err(TransportError::PlainWithPin),
                "{refused}"
            );
        }
        assert_eq!(none.1.get(), 0, "an address is never looked up");
    }

    #[test]
    fn the_rule_is_checked_on_the_resolved_address_not_on_the_name() {
        // `localhost` that resolves to loopback is accepted, and the target is the address.
        let home = Fixed::one(&["127.0.0.1"]);
        let t = Target::resolve("http://localhost:8795", None, &home).unwrap();
        assert_eq!(t.addr().unwrap(), "127.0.0.1:8795".parse().unwrap());
        // The server takes `localhost` as its own name, whatever the typed name was.
        assert_eq!(t.authority(), "localhost:8795");
        assert_eq!(t.shown(), "http://localhost:8795");
        let t = Target::resolve("Mein-Laptop.local:8795", None, &home).unwrap();
        assert_eq!(t.authority(), "localhost:8795");
        assert_eq!(t.shown(), "http://mein-laptop.local:8795");
        // Narrowed to the address that answered, it is named by that address from then on.
        let one = t.only("127.0.0.1:8795".parse().unwrap()).unwrap();
        assert_eq!(
            (one.shown(), one.authority()),
            ("http://127.0.0.1:8795", "127.0.0.1:8795")
        );
        assert_eq!(t.only("127.0.0.2:8795".parse().unwrap()), None);
        // Both loopback addresses of a name are kept, in the resolver's order.
        let both = Fixed::one(&["::1", "127.0.0.1"]);
        let t = Target::resolve("http://localhost:8795", None, &both).unwrap();
        assert_eq!(
            t.addrs(),
            [
                "[::1]:8795".parse().unwrap(),
                "127.0.0.1:8795".parse().unwrap()
            ]
        );
        // A name that calls itself localhost and resolves elsewhere is refused.
        let lie = Fixed::one(&["203.0.113.7"]);
        for name in ["http://localhost:8795", "http://localhost.example:8795"] {
            assert_eq!(
                Target::resolve(name, None, &lie),
                Err(TransportError::Insecure)
            );
        }
        // One address of several that is not loopback: refused.
        let mixed = Fixed::one(&["127.0.0.1", "203.0.113.7"]);
        assert_eq!(
            Target::resolve("http://both.example:8795", None, &mixed),
            Err(TransportError::Insecure)
        );
    }

    #[test]
    fn a_name_is_resolved_once_so_a_second_answer_reaches_nothing() {
        // Loopback at the check, elsewhere afterwards (DNS rebinding).
        let rebinding = Fixed(
            vec![
                vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
                vec!["203.0.113.7".parse().unwrap()],
            ],
            Cell::new(0),
        );
        let t = Target::resolve("http://rebind.example:8795", None, &rebinding).unwrap();
        assert_eq!(rebinding.1.get(), 1);
        // Everything a target does later uses the address it holds; it has no resolver.
        assert_eq!(t.addr().unwrap(), "127.0.0.1:8795".parse().unwrap());
        assert_eq!(t.clone().addr(), t.addr());
        assert_eq!(rebinding.1.get(), 1, "no second lookup");
    }

    #[test]
    fn tls_needs_a_fingerprint_and_keeps_the_name() {
        let lan = Fixed::one(&["10.8.0.1"]);
        assert_eq!(
            Target::resolve("https://heim.example", None, &lan),
            Err(TransportError::Certificate)
        );
        let t = Target::resolve("https://Heim.example", Some(pin()), &lan).unwrap();
        assert_eq!(t.addr().unwrap(), "10.8.0.1:443".parse().unwrap());
        assert_eq!(t.authority(), "heim.example");
        assert_eq!(t.shown(), "https://heim.example");
        assert_eq!(t.pin(), Some(pin()));
        // Without a scheme, an address that is not loopback means TLS.
        let t = Target::resolve("10.8.0.1:8443", Some(pin()), &lan).unwrap();
        assert_eq!(t.shown(), "https://10.8.0.1:8443");
        assert_eq!(
            Target::resolve("10.8.0.1:8443", None, &lan),
            Err(TransportError::Certificate)
        );
        // A fingerprint without a scheme means TLS, also for loopback: it is never dropped.
        let home = Fixed::one(&["127.0.0.1"]);
        for typed in ["heim.example:8443", "127.0.0.1:8443"] {
            let t = Target::resolve(typed, Some(pin()), &home).unwrap();
            assert_eq!(t.pin(), Some(pin()), "{typed}");
            assert!(t.shown().starts_with("https://"), "{typed}");
        }
        // TLS to loopback is allowed when asked for.
        let t = Target::resolve("https://127.0.0.1:8443", Some(pin()), &lan).unwrap();
        assert!(t.pin().is_some());
    }

    #[test]
    fn what_is_not_an_address_is_refused() {
        let none = Fixed::one(&["127.0.0.1"]);
        for junk in [
            "",
            "   ",
            "http://",
            "ftp://127.0.0.1",
            "http://127.0.0.1:8795/api",
            "http://user@127.0.0.1:8795",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:port",
            "http://[::1",
            "http://[not-v6]:80",
            "http://exa mple:80",
            "http://-bad.example",
            "http://127.0.0.1:8795?x=1",
            "paigares://pair?s=1",
        ] {
            assert_eq!(
                Target::resolve(junk, Some(pin()), &none),
                Err(TransportError::Address),
                "{junk:?}"
            );
        }
        assert_eq!(
            Target::resolve(&format!("http://{}", "a".repeat(400)), None, &none),
            Err(TransportError::Address)
        );
    }

    #[test]
    fn a_name_that_does_not_resolve_is_unreachable() {
        struct Fails;
        impl Resolve for Fails {
            fn resolve(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "no such host",
                ))
            }
        }
        assert!(matches!(
            Target::resolve("http://nowhere.example:1", None, &Fails),
            Err(TransportError::Unreachable(_))
        ));
        assert!(matches!(
            Target::resolve("http://empty.example:1", None, &Fixed::one(&[])),
            Err(TransportError::Unreachable(_))
        ));
    }

    #[test]
    fn fingerprints_read_and_print_hex() {
        let hex = "00112233445566778899AABBCCDDEEFF00112233445566778899AABBCCDDEEFF";
        let f = Fingerprint::parse(hex).unwrap();
        assert_eq!(f.to_string(), hex);
        let grouped = "0011:2233:4455:6677 8899-aabb-ccdd-eeff 00112233445566778899aabbccddeeff";
        assert_eq!(Fingerprint::parse(grouped), Some(f));
        for junk in [
            "",
            "00",
            &hex[1..],
            &format!("{hex}00"),
            &hex.replace('0', "g"),
        ] {
            assert_eq!(Fingerprint::parse(junk), None, "{junk:?}");
        }
        // SHA-256 of the empty input.
        assert_eq!(
            Fingerprint::of(b"").to_string(),
            "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855"
        );
    }
}
