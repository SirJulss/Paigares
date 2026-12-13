//! Types of the HTTP API: the unauthenticated hello and the error envelope shared by REST and
//! RPC (`{"error": {code, msg_key, params, request_id, retryable}}`).
//!
//! Errors carry a code and parameters, never UI text: the UI translates `msg_key` (de, en).

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::Id;

/// The answer of `GET /api/v1/hello` (no authentication). Apps call it before pairing to show
/// `Verbinden mit <Name> (<Host>)` and to check that they are compatible (architecture §7:
/// `{server, version, protocol, min_client, instance, name, auth, time}`, plus `kernel`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ServerHello {
    /// Always `"paigares"`.
    pub server: String,
    /// Server version (semver).
    pub version: String,
    /// Protocol version.
    pub protocol: u16,
    /// Oldest app version the server accepts (semver). Raised before a migration runs.
    pub min_client: String,
    /// The server installation: created on its first start and kept with its data, so an app
    /// notices when a name now points at another server.
    pub instance: Id,
    /// The name the owner gave the server (`server.name`).
    pub name: String,
    /// Version of the segmentation kernel the server runs.
    pub kernel: u16,
    /// How a client may sign in.
    pub auth: Vec<AuthMethod>,
    /// The server's clock when it answered, in ms since the Unix epoch, for the clock offset.
    pub time: u64,
}

impl ServerHello {
    /// The value of [`ServerHello::server`].
    pub const SERVER: &'static str = "paigares";
}

/// A way to sign in to a home server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AuthMethod {
    /// A 256-bit device token (apps).
    Token,
    /// An 8-character pairing code or QR code.
    Pairing,
    /// Tailscale identity headers, only behind `tailscale serve` on the unix socket.
    Tailscale,
}

/// The body of every error response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ErrorEnvelope {
    /// The error.
    pub error: ApiError,
}

/// An API error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ApiError {
    /// What went wrong.
    pub code: ErrorCode,
    /// Message key for the UI, `error.<code>` unless a more specific message exists.
    pub msg_key: String,
    /// Values for the message.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, ErrorParam>,
    /// Id of the request in the server log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Whether the same request may succeed later.
    pub retryable: bool,
}

impl ApiError {
    /// An error with the default message key and retry hint of `code`.
    pub fn new(code: ErrorCode) -> ApiError {
        ApiError {
            code,
            msg_key: format!("error.{}", code.as_str()),
            params: BTreeMap::new(),
            request_id: None,
            retryable: code.retryable(),
        }
    }

    /// Sets a more specific message key.
    pub fn with_key(mut self, msg_key: impl Into<String>) -> ApiError {
        self.msg_key = msg_key.into();
        self
    }

    /// Adds a message parameter.
    pub fn with_param(mut self, name: impl Into<String>, value: impl Into<ErrorParam>) -> ApiError {
        self.params.insert(name.into(), value.into());
        self
    }

    /// Wraps the error for the response body.
    pub fn into_envelope(self) -> ErrorEnvelope {
        ErrorEnvelope { error: self }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.code.as_str(), self.msg_key)
    }
}

impl std::error::Error for ApiError {}

/// A value for an error message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ErrorParam {
    /// A number.
    Int(i64),
    /// A text.
    Text(String),
}

impl From<i64> for ErrorParam {
    fn from(v: i64) -> ErrorParam {
        ErrorParam::Int(v)
    }
}

impl From<i32> for ErrorParam {
    fn from(v: i32) -> ErrorParam {
        ErrorParam::Int(v.into())
    }
}

impl From<u32> for ErrorParam {
    fn from(v: u32) -> ErrorParam {
        ErrorParam::Int(v.into())
    }
}

impl From<u64> for ErrorParam {
    /// Saturates at `i64::MAX`.
    fn from(v: u64) -> ErrorParam {
        ErrorParam::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<usize> for ErrorParam {
    /// Saturates at `i64::MAX`.
    fn from(v: usize) -> ErrorParam {
        ErrorParam::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<&str> for ErrorParam {
    fn from(v: &str) -> ErrorParam {
        ErrorParam::Text(v.to_owned())
    }
}

impl From<String> for ErrorParam {
    fn from(v: String) -> ErrorParam {
        ErrorParam::Text(v)
    }
}

/// Error codes of the API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ErrorCode {
    /// The request is malformed.
    BadRequest,
    /// No valid credentials.
    Unauthorized,
    /// The role does not allow this.
    Forbidden,
    /// No such thing, or not visible to this person.
    NotFound,
    /// The request conflicts with the current state.
    Conflict,
    /// The body is larger than the limits allow.
    PayloadTooLarge,
    /// A sync batch failed validation; the client rebases.
    Rejected,
    /// The app is older than `min_client`.
    UpgradeRequired,
    /// Too many requests; see `Retry-After`.
    RateLimited,
    /// An unexpected failure on the server.
    Internal,
    /// Not built yet.
    NotImplemented,
    /// A backend is down or the server is starting.
    Unavailable,
    /// The server's disk is full; devices keep everything locally.
    StorageFull,
    /// A code from a newer server.
    #[serde(other)]
    Unknown,
}

impl ErrorCode {
    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorCode::BadRequest => "bad_request",
            ErrorCode::Unauthorized => "unauthorized",
            ErrorCode::Forbidden => "forbidden",
            ErrorCode::NotFound => "not_found",
            ErrorCode::Conflict => "conflict",
            ErrorCode::PayloadTooLarge => "payload_too_large",
            ErrorCode::Rejected => "rejected",
            ErrorCode::UpgradeRequired => "upgrade_required",
            ErrorCode::RateLimited => "rate_limited",
            ErrorCode::Internal => "internal",
            ErrorCode::NotImplemented => "not_implemented",
            ErrorCode::Unavailable => "unavailable",
            ErrorCode::StorageFull => "storage_full",
            ErrorCode::Unknown => "unknown",
        }
    }

    /// The HTTP status for REST responses.
    pub const fn http_status(self) -> u16 {
        match self {
            ErrorCode::BadRequest => 400,
            ErrorCode::Unauthorized => 401,
            ErrorCode::Forbidden => 403,
            ErrorCode::NotFound => 404,
            ErrorCode::Conflict => 409,
            ErrorCode::PayloadTooLarge => 413,
            ErrorCode::Rejected => 422,
            ErrorCode::UpgradeRequired => 426,
            ErrorCode::RateLimited => 429,
            ErrorCode::Internal | ErrorCode::Unknown => 500,
            ErrorCode::NotImplemented => 501,
            ErrorCode::Unavailable => 503,
            ErrorCode::StorageFull => 507,
        }
    }

    /// Whether retrying the same request later can succeed.
    pub const fn retryable(self) -> bool {
        matches!(
            self,
            ErrorCode::RateLimited
                | ErrorCode::Internal
                | ErrorCode::Unavailable
                | ErrorCode::StorageFull
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_shape() {
        let err = ApiError::new(ErrorCode::RateLimited).with_param("retry_after_s", 30);
        let json = serde_json::to_value(err.clone().into_envelope()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"error": {
                "code": "rate_limited",
                "msg_key": "error.rate_limited",
                "params": {"retry_after_s": 30},
                "retryable": true
            }})
        );
        let back: ErrorEnvelope = serde_json::from_value(json).unwrap();
        assert_eq!(back.error, err);
    }

    #[test]
    fn wire_names_match_serde() {
        for code in [
            ErrorCode::BadRequest,
            ErrorCode::PayloadTooLarge,
            ErrorCode::UpgradeRequired,
            ErrorCode::StorageFull,
            ErrorCode::NotImplemented,
        ] {
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{}\"", code.as_str()));
        }
        assert_eq!(ErrorCode::StorageFull.http_status(), 507);
        assert!(!ErrorCode::Forbidden.retryable());
    }

    #[test]
    fn hello_shape() {
        let hello = ServerHello {
            server: ServerHello::SERVER.to_owned(),
            version: "0.4.0".to_owned(),
            protocol: 1,
            min_client: "0.4.0".to_owned(),
            instance: Id::from_u128(1),
            name: "Heimserver".to_owned(),
            kernel: 1,
            auth: vec![AuthMethod::Token, AuthMethod::Pairing],
            time: 1_765_584_000_000,
        };
        let json = serde_json::to_value(&hello).unwrap();
        assert_eq!(json["server"], "paigares");
        assert_eq!(json["instance"], "00000000000000000000000001");
        assert_eq!(json["name"], "Heimserver");
        assert_eq!(json["time"], 1_765_584_000_000_u64);
        assert_eq!(json["auth"], serde_json::json!(["token", "pairing"]));
        assert_eq!(serde_json::from_value::<ServerHello>(json).unwrap(), hello);
    }
}
