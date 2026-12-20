//! One HTTP/1.1 request to the home server on a connection of its own: `hello`, pairing and
//! the device list. The answers are small JSON; anything larger than [`RESPONSE_MAX`] is cut
//! off as a protocol error.

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Bytes;
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HOST, RETRY_AFTER, USER_AGENT};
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
        request = request.header(CONTENT_TYPE, "application/json");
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
        let body = Limited::new(response.into_body(), RESPONSE_MAX)
            .collect()
            .await
            .map_err(|e| protocol(&e))?
            .to_bytes()
            .to_vec();
        Ok(Response {
            status,
            body,
            retry_after,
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
