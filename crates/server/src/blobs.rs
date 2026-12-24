//! The blob routes (`paigares_sync::blob`, ADR-0051): a paired device fetches and brings the
//! PDF files its documents show, in pieces, with its device token.
//!
//! The hub's lock is held only to check the token and to ask whether a course shows the blob;
//! every read and write of a file runs off it and off the async workers.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use paigares_core::{BlobSink, PartAppended};
use paigares_model::hub::DeviceAuth;
use paigares_model::{ApiError, ErrorCode, Hash};
use paigares_sync::blob::{
    BLOB_MAX_BYTES, BLOB_PART_AGE_MAX_S, BLOB_PARTS_BYTES_MAX, BLOB_PARTS_MAX, BLOB_PIECE_BYTES,
    BlobUpload, parse_content_range, parse_range,
};

use crate::{AppState, error_response, sync};

/// The largest body of an upload: one piece.
pub const UPLOAD_BODY_MAX: usize = BLOB_PIECE_BYTES;

/// Who asks, whether a course of the account shows the blob, and the blob store.
struct Asked {
    owner: String,
    referenced: bool,
    blobs: Arc<dyn BlobSink>,
}

fn internal(reason: impl ToString) -> ApiError {
    ApiError::new(ErrorCode::Internal).with_param("reason", reason.to_string())
}

/// Checks the token and looks the blob up, in one short visit to the hub.
async fn asked(
    state: &AppState,
    headers: &HeaderMap,
    hash: &str,
) -> Result<(Asked, Hash), ApiError> {
    let token = sync::bearer(headers)
        .ok_or_else(|| ApiError::new(ErrorCode::Unauthorized).with_key("error.token_missing"))?;
    // Checked after the token, so that a stranger learns nothing from the shape of a path.
    let parsed = Hash::parse(hash);
    state
        .sync()
        .with(move |s| {
            let who = s.store().device_auth(&DeviceAuth { token })?;
            let hash = parsed.map_err(|_| ApiError::new(ErrorCode::NotFound))?;
            let referenced = s.store().blob_referenced(&hash);
            let blobs = s
                .store()
                .blobs()
                .ok_or_else(|| ApiError::new(ErrorCode::NotImplemented))?;
            Ok((
                Asked {
                    owner: who.device.to_string(),
                    referenced,
                    blobs,
                },
                hash,
            ))
        })
        .await
        .and_then(|r| r)
}

/// Runs blocking file work off the async workers.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(internal)
        .and_then(|r| r)
}

/// `GET /api/v1/blobs/<hash>`: at most one piece of a blob a course of the account shows.
pub async fn download(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (asked, hash) = match asked(&state, &headers, &hash).await {
        Ok(a) => a,
        Err(e) => return error_response(e),
    };
    let range = match headers.get(RANGE) {
        None => Some((0, None)),
        Some(v) => v.to_str().ok().and_then(parse_range),
    };
    let Some((from, to)) = range else {
        return error_response(ApiError::new(ErrorCode::BadRequest).with_key("error.blob_range"));
    };
    let piece = blocking(move || {
        // A blob no document shows is not there for this device, whatever the disk holds.
        let size = match asked.blobs.size(&hash).map_err(internal)? {
            Some(size) if asked.referenced => size,
            _ => return Err(ApiError::new(ErrorCode::NotFound)),
        };
        // From the end on there is nothing left: an empty answer that names the size, so a
        // device that holds every byte already learns that it does.
        if from > size {
            return Err(ApiError::new(ErrorCode::BadRequest).with_key("error.blob_range"));
        }
        let wanted = to.map_or(u64::MAX, |to| to.saturating_sub(from).saturating_add(1));
        let len = wanted.min(size - from).min(BLOB_PIECE_BYTES as u64) as usize;
        let bytes = asked
            .blobs
            .read_at(&hash, from, len)
            .map_err(internal)?
            .ok_or_else(|| ApiError::new(ErrorCode::NotFound))?;
        Ok((bytes, size))
    })
    .await;
    match piece {
        Ok((bytes, size)) => {
            let range = if bytes.is_empty() {
                format!("bytes */{size}")
            } else {
                format!("bytes {from}-{}/{size}", from + bytes.len() as u64 - 1)
            };
            let status = if bytes.is_empty() {
                StatusCode::OK
            } else {
                StatusCode::PARTIAL_CONTENT
            };
            (
                status,
                [
                    (CONTENT_TYPE, "application/octet-stream".to_owned()),
                    (CONTENT_RANGE, range),
                ],
                bytes,
            )
                .into_response()
        }
        Err(e) => error_response(e),
    }
}

/// `GET /api/v1/blobs/<hash>/upload`: where this device's upload of the blob stands. "Stored"
/// is said only of a blob a course shows, so the answer does not tell whether some other
/// file is on the server.
pub async fn upload_state(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (asked, hash) = match asked(&state, &headers, &hash).await {
        Ok(a) => a,
        Err(e) => return error_response(e),
    };
    let stands = blocking(move || {
        let stored = asked.referenced && asked.blobs.size(&hash).map_err(internal)?.is_some();
        let offset = if stored {
            0
        } else {
            asked
                .blobs
                .part_len(&asked.owner, &hash)
                .map_err(internal)?
        };
        Ok(BlobUpload { stored, offset })
    })
    .await;
    match stands {
        Ok(stands) => Json(stands).into_response(),
        Err(e) => error_response(e),
    }
}

/// `POST /api/v1/blobs/<hash>/check`: a device asked for the blob, and its bytes were not what
/// the name says, or did not come. The server reads its copy again; a spoiled one counts as
/// missing from then on, so the next device that has a good copy brings it. Answers like
/// [`upload_state`]. What the device claims decides nothing: only the bytes here do.
///
/// One at a time, others are told to come back: a look costs the server the reading of a whole
/// file and the device a line, so many at once would take the threads every other request needs.
pub async fn check(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (asked, hash) = match asked(&state, &headers, &hash).await {
        Ok(a) => a,
        Err(e) => return error_response(e),
    };
    // A blob no document shows is not there for this device, whatever the disk holds.
    if !asked.referenced {
        return error_response(ApiError::new(ErrorCode::NotFound));
    }
    let Ok(turn) = state.blob_checks.clone().try_acquire_owned() else {
        return error_response(
            ApiError::new(ErrorCode::RateLimited).with_param("retry_after_s", 5),
        );
    };
    let stands = blocking(move || {
        // Held until the file is read, also when the device is gone by then.
        let _turn = turn;
        let stored = asked.blobs.check(&hash).map_err(internal)?;
        let offset = if stored {
            0
        } else {
            asked
                .blobs
                .part_len(&asked.owner, &hash)
                .map_err(internal)?
        };
        Ok(BlobUpload { stored, offset })
    })
    .await;
    match stands {
        Ok(stands) => Json(stands).into_response(),
        Err(e) => error_response(e),
    }
}

/// What an upload request ends in.
enum Took {
    /// The piece is in, or the blob is complete.
    Stands(BlobUpload),
    /// The piece does not start where the server's copy ends.
    Elsewhere(BlobUpload),
}

/// How long the body of an upload may take to arrive: a piece of 4 MiB at 20 kB/s and more.
pub const UPLOAD_BODY_TIMEOUT: Duration = Duration::from_secs(180);

/// `PUT /api/v1/blobs/<hash>`: one piece of a blob, at the place `Content-Range` names;
/// without the header the body is the whole blob. An empty body with
/// `Content-Range: bytes */<size>` brings nothing and finishes an upload whose bytes are all
/// here (the server stopped between the last piece and the check of the hash).
///
/// The token is checked before a byte of the body is read, and the body has
/// [`UPLOAD_BODY_TIMEOUT`] to arrive.
pub async fn upload(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (asked, hash) = match asked(&state, &headers, &hash).await {
        Ok(a) => a,
        Err(e) => return error_response(e),
    };
    let bad = || ApiError::new(ErrorCode::BadRequest).with_key("error.blob_range");
    let read = tokio::time::timeout(
        UPLOAD_BODY_TIMEOUT,
        axum::body::to_bytes(body, UPLOAD_BODY_MAX),
    );
    let body = match read.await {
        Ok(Ok(body)) => body,
        Ok(Err(_)) => {
            return error_response(
                ApiError::new(ErrorCode::PayloadTooLarge)
                    .with_key("error.blob_piece_too_large")
                    .with_param("max_bytes", UPLOAD_BODY_MAX as i64),
            );
        }
        Err(_) => {
            return error_response(
                ApiError::new(ErrorCode::BadRequest).with_key("error.blob_piece_slow"),
            );
        }
    };
    let len = body.len() as u64;
    // Where the piece starts (`None`: wherever the upload ends, for a request that only
    // finishes), the size of the whole, and whether the body is the whole.
    let (from, size, whole) = match headers.get(CONTENT_RANGE) {
        None => (Some(0), len, true),
        Some(v) => match v.to_str().ok().and_then(parse_content_range) {
            Some((Some((from, to)), size)) if (to - from).saturating_add(1) == len => {
                (Some(from), size, false)
            }
            Some((None, size)) if len == 0 => (None, size, false),
            _ => return error_response(bad()),
        },
    };
    if size > BLOB_MAX_BYTES {
        return error_response(
            ApiError::new(ErrorCode::PayloadTooLarge)
                .with_key("error.blob_too_large")
                .with_param("max_bytes", BLOB_MAX_BYTES as i64),
        );
    }
    let took = blocking(move || {
        let (blobs, owner) = (&asked.blobs, asked.owner.as_str());
        // Only a full disk is "storage full"; anything else that goes wrong is the server's.
        let storage = |e: paigares_core::BackingError| match e {
            paigares_core::BackingError::Full(reason) => ApiError::new(ErrorCode::StorageFull)
                .with_key("error.blob_no_room")
                .with_param("reason", reason),
            other => internal(other),
        };
        if whole {
            blobs.part_drop(owner, &hash).map_err(internal)?;
        }
        // What one device may leave unfinished is bounded in number, bytes and age.
        blobs
            .part_sweep(Duration::from_secs(BLOB_PART_AGE_MAX_S))
            .map_err(internal)?;
        let have = blobs.part_len(owner, &hash).map_err(internal)?;
        let from = from.unwrap_or(have);
        let elsewhere = |offset| {
            Ok(Took::Elsewhere(BlobUpload {
                stored: false,
                offset,
            }))
        };
        if have != from {
            return elsewhere(have);
        }
        // An empty piece of a file that has bytes brings nothing: it asks to finish. The
        // length check, the caps and the write are one step in the store, so the same piece
        // sent twice at once is appended once.
        let end = if len == 0 && size > 0 {
            have
        } else {
            let caps = Some((BLOB_PARTS_MAX, BLOB_PARTS_BYTES_MAX));
            match blobs
                .part_append(owner, &hash, from, &body, caps)
                .map_err(storage)?
            {
                PartAppended::Len(end) => end,
                PartAppended::OverCaps => {
                    return Err(ApiError::new(ErrorCode::RateLimited)
                        .with_key("error.blob_uploads_full")
                        .with_param("retry_after_s", 60));
                }
            }
        };
        if end != from + len {
            return elsewhere(end);
        }
        if end < size {
            return Ok(Took::Stands(BlobUpload {
                stored: false,
                offset: end,
            }));
        }
        if end > size {
            // More than the file it claims to be: never this blob.
            blobs.part_drop(owner, &hash).map_err(internal)?;
            return Err(ApiError::new(ErrorCode::Rejected).with_key("error.blob_hash"));
        }
        // All bytes are here: only bytes that hash to the name become the blob.
        if blobs.part_finish(owner, &hash).map_err(storage)? {
            Ok(Took::Stands(BlobUpload {
                stored: true,
                offset: size,
            }))
        } else {
            Err(ApiError::new(ErrorCode::Rejected).with_key("error.blob_hash"))
        }
    })
    .await;
    match took {
        Ok(Took::Stands(stands)) => Json(stands).into_response(),
        Ok(Took::Elsewhere(stands)) => (StatusCode::CONFLICT, Json(stands)).into_response(),
        Err(e) => error_response(e),
    }
}
