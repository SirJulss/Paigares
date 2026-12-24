//! One HTTP/1.1 request to the home server on a connection of its own: `hello`, pairing, the
//! device list, and one piece of a blob ([`crate::blob`]). The answers are small JSON, cut off
//! as a protocol error above [`RESPONSE_MAX`]; the answer to a piece may be as large as a
//! piece.

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Bytes;
use hyper::header::{
    AUTHORIZATION, CONTENT_RANGE, CONTENT_TYPE, HOST, RANGE, RETRY_AFTER, USER_AGENT,
};
use hyper_util::rt::TokioIo;

use super::{REQUEST_TIMEOUT, RESPONSE_MAX, Target, TransportError};

/// An HTTP answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The body.
    pub body: Vec<u8>,
    /// `Retry-After` in seconds.
    pub retry_after: Option<u64>,
    /// `Content-Range`, as sent.
    pub content_range: Option<String>,
}

/// What a request carries beyond its path.
#[derive(Clone, Debug, Default)]
pub(crate) struct Carried {
    /// JSON, when `bytes` is false.
    pub body: Option<Vec<u8>>,
    /// The body is a piece of a blob, not JSON.
    pub bytes: bool,
    /// `Range`.
    pub range: Option<String>,
    /// `Content-Range`.
    pub content_range: Option<String>,
    /// Most bytes of the answer.
    pub response_max: usize,
}

/// What a request sends as `User-Agent`: the product and its version, nothing of the device.
pub(crate) fn user_agent() -> String {
    format!("paigares/{}", env!("CARGO_PKG_VERSION"))
}

pub(crate) async fn send(
    target: &Target,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Vec<u8>>,
) -> Result<Response, TransportError> {
    let carried = Carried {
        body,
        response_max: RESPONSE_MAX,
        ..Carried::default()
    };
    send_carried(target, method, path, token, carried).await
}

pub(crate) async fn send_carried(
    target: &Target,
    method: &str,
    path: &str,
    token: Option<&str>,
    carried: Carried,
) -> Result<Response, TransportError> {
    let Carried {
        body,
        bytes,
        range,
        content_range,
        response_max,
    } = carried;
    let protocol = |e: &dyn std::fmt::Display| TransportError::Protocol(e.to_string());
    let stream = target.open().await?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| protocol(&e))?;
    let mut request = hyper::Request::builder()
        .method(method)
        .uri(path)
        .header(HOST, target.authority())
        .header(USER_AGENT, user_agent());
    if let Some(token) = token {
        request = request.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    if body.is_some() {
        let kind = if bytes {
            "application/octet-stream"
        } else {
            "application/json"
        };
        request = request.header(CONTENT_TYPE, kind);
    }
    if let Some(range) = range {
        request = request.header(RANGE, range);
    }
    if let Some(range) = content_range {
        request = request.header(CONTENT_RANGE, range);
    }
    let request = request
        .body(Full::new(Bytes::from(body.unwrap_or_default())))
        .map_err(|e| protocol(&e))?;
    let exchange = async {
        let response = sender.send_request(request).await.map_err(|e| {
            if e.is_parse() {
                protocol(&e)
            } else {
                TransportError::Unreachable(e.to_string())
            }
        })?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok());
        let content_range = response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = Limited::new(response.into_body(), response_max)
            .collect()
            .await
            .map_err(|e| protocol(&e))?
            .to_bytes()
            .to_vec();
        Ok(Response {
            status,
            body,
            retry_after,
            content_range,
        })
    };
    // The connection is driven here, next to the exchange. A server that closes right after
    // its answer ends the connection first; the answer is then already read.
    tokio::pin!(exchange);
    tokio::pin!(connection);
    let mut closed = false;
    loop {
        tokio::select! {
            answer = &mut exchange => return answer,
            ended = &mut connection, if !closed => {
                closed = true;
                if let Err(e) = ended {
                    return Err(if e.is_parse() {
                        protocol(&e)
                    } else {
                        TransportError::Unreachable(e.to_string())
                    });
                }
            }
        }
    }
}

/// Sends one request and reads its answer. Blocks for at most [`REQUEST_TIMEOUT`] plus the time
/// to connect; call it off any thread that must stay responsive. `path` starts with `/`,
/// `token` is the device token, `body` is JSON.
pub fn request(
    target: &Target,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Vec<u8>>,
) -> Result<Response, TransportError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| TransportError::Unreachable(e.to_string()))?;
    runtime.block_on(async {
        match tokio::time::timeout(REQUEST_TIMEOUT, send(target, method, path, token, body)).await {
            Ok(answer) => answer,
            Err(_) => Err(TransportError::Unreachable("timed out".into())),
        }
    })
}

/// How long one piece of a blob may take, to connect aside: a piece is up to 4 MiB, and a
/// phone on a weak link is no reason to start over.
pub const PIECE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

fn blocking(
    target: &Target,
    method: &str,
    path: &str,
    token: &str,
    carried: Carried,
) -> Result<Response, TransportError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| TransportError::Unreachable(e.to_string()))?;
    runtime.block_on(async {
        let sent = send_carried(target, method, path, Some(token), carried);
        match tokio::time::timeout(PIECE_TIMEOUT, sent).await {
            Ok(answer) => answer,
            Err(_) => Err(TransportError::Unreachable("timed out".into())),
        }
    })
}

/// Asks for the piece of a blob that starts at byte `from` (`GET <path>` with `Range`). The
/// answer holds at most one piece; its `content_range` says which bytes and the size of the
/// whole. Blocks like [`request`], for at most [`PIECE_TIMEOUT`].
pub fn fetch_piece(
    target: &Target,
    path: &str,
    token: &str,
    from: u64,
) -> Result<Response, TransportError> {
    let carried = Carried {
        range: Some(format!("bytes={from}-")),
        // The piece, or the envelope of an error.
        response_max: crate::blob::BLOB_PIECE_BYTES + 1024,
        ..Carried::default()
    };
    blocking(target, "GET", path, token, carried)
}

/// Brings one piece of a blob of `size` bytes, starting at byte `from` (`PUT <path>` with
/// `Content-Range`). Blocks like [`request`], for at most [`PIECE_TIMEOUT`].
pub fn bring_piece(
    target: &Target,
    path: &str,
    token: &str,
    from: u64,
    size: u64,
    piece: Vec<u8>,
) -> Result<Response, TransportError> {
    let content_range = if piece.is_empty() {
        format!("bytes */{size}")
    } else {
        format!("bytes {from}-{}/{size}", from + piece.len() as u64 - 1)
    };
    let carried = Carried {
        body: Some(piece),
        bytes: true,
        content_range: Some(content_range),
        response_max: RESPONSE_MAX,
        ..Carried::default()
    };
    blocking(target, "PUT", path, token, carried)
}
