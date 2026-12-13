//! What a core can do. A device core reports its input hardware and local recognition; the home
//! server reports it on `GET /api/v1/capabilities` (authenticated) and pushes it in `Welcome`
//! when its digest changes. The UI hides actions whose capability is missing.
//!
//! Example as served by a home server in mode (a):
//!
//! ```json
//! { "protocol": 1, "role": "hub",
//!   "user": {"id": "01JF8ZQ3M5V0D6Y4B2T9K7R1HC", "name": "Anna", "admin": true},
//!   "web": {"mode": "edit"},
//!   "recognition": {"mode": "on", "accepts_device_pages": true, "kernel": 1,
//!     "models": [{"id": "qwen3.5-2b-q8", "role": "reader", "rank": 90}],
//!     "backend": {"kind": "llama-server", "accel": "vulkan", "slots": 2},
//!     "queue": {"depth": 12, "oldest_s": 8, "eta_s": 30}},
//!   "typeset": {"engines": ["typst"], "latex": {"available": true, "engines": ["pdflatex", "lualatex"]}},
//!   "storage": {"quota_bytes": 21474836480, "used_bytes": 1830000000},
//!   "limits": {"ws_frame": 262144, "update_batch": 4194304, "blob_max": 536870912, "upload_chunk": 4194304},
//!   "models_mirror": true, "features": ["sharing", "presence", "history", "search", "backup"] }
//! ```

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::enums::{Accel, CoreRole, Feature, RecognitionMode, WebMode};
use crate::id::UserId;

/// What a core (device or hub) can do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Capabilities {
    /// The protocol version, see [`crate::PROTOCOL`].
    pub protocol: u16,
    /// Device or hub.
    pub role: CoreRole,
    /// The signed-in person, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<UserSummary>,
    /// Pen and touch hardware; devices only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<InputCaps>,
    /// What the web UI offers.
    pub web: WebCaps,
    /// Who reads handwriting and how.
    pub recognition: RecognitionCaps,
    /// PDF and LaTeX engines.
    pub typeset: TypesetCaps,
    /// Quota and usage; servers only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<StorageCaps>,
    /// Size limits for frames, updates and blobs.
    pub limits: Limits,
    /// The server mirrors model downloads for its users.
    #[serde(default)]
    pub models_mirror: bool,
    /// Optional features.
    #[serde(default)]
    pub features: BTreeSet<Feature>,
}

/// The signed-in person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UserSummary {
    /// Account id.
    pub id: UserId,
    /// Display name.
    pub name: String,
    /// Server administrator.
    pub admin: bool,
}

/// Pen and touch hardware of a device, as far as the input layer can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InputCaps {
    /// A pen has been seen.
    pub pen: bool,
    /// The pen reports pressure.
    pub pressure: bool,
    /// The pen reports tilt.
    pub tilt: bool,
    /// The pen has an eraser end.
    pub eraser: bool,
    /// The pen has a side button.
    pub barrel: bool,
    /// The screen takes touch.
    pub touch: bool,
}

/// What the web UI offers. `mode` is effective: `auto` is already resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WebCaps {
    /// Off, view or edit.
    pub mode: WebMode,
}

/// Who reads handwriting and how.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RecognitionCaps {
    /// Whether this core reads (on a server: mode a).
    pub mode: RecognitionMode,
    /// The server also reads pages of devices set to "Heimserver".
    #[serde(default)]
    pub accepts_device_pages: bool,
    /// Version of the segmentation kernel. A client with an older kernel writes no readings.
    pub kernel: u16,
    /// Installed models.
    #[serde(default)]
    pub models: Vec<ModelInfo>,
    /// The backend, when one is configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<BackendInfo>,
    /// The reading queue, when this core reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<QueueInfo>,
}

/// An installed recognition model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelInfo {
    /// Manifest id, for example `qwen3.5-2b-q8`.
    pub id: String,
    /// What the model reads.
    pub role: ModelRole,
    /// Rank from the manifest: a reading of a higher-ranked model is shown first.
    pub rank: u8,
    /// Trained on non-commercial data: opt-in only, never bundled.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nc_trained: bool,
}

/// What a model reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ModelRole {
    /// Lines, cells, labels and code.
    Reader,
    /// Formula specialist.
    Math,
}

/// A recognition backend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BackendInfo {
    /// For example `llama-server`.
    pub kind: String,
    /// Hardware.
    pub accel: Accel,
    /// Parallel jobs: 1 on CPU, 2-4 on GPU.
    pub slots: u16,
}

/// The reading queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QueueInfo {
    /// Jobs waiting.
    pub depth: u32,
    /// Age of the oldest waiting job in s.
    pub oldest_s: u32,
    /// Estimated time to drain the queue in s.
    pub eta_s: u32,
}

/// PDF and LaTeX engines.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TypesetCaps {
    /// In-process PDF engines.
    pub engines: Vec<TypesetEngine>,
    /// The sandboxed TeX container (`latexd`), server only.
    pub latex: LatexCaps,
}

/// An in-process PDF engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TypesetEngine {
    /// Typst, embedded in every app and the server.
    Typst,
}

/// The TeX container.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LatexCaps {
    /// `latexd` is reachable.
    pub available: bool,
    /// Engines it runs.
    #[serde(default)]
    pub engines: Vec<LatexEngine>,
}

/// A TeX engine in the container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum LatexEngine {
    /// pdfLaTeX.
    Pdflatex,
    /// LuaLaTeX.
    Lualatex,
}

/// Quota and usage of the signed-in person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StorageCaps {
    /// Quota in bytes.
    pub quota_bytes: u64,
    /// Used bytes.
    pub used_bytes: u64,
}

/// Size limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Limits {
    /// Largest WebSocket frame in bytes.
    pub ws_frame: u32,
    /// Largest update batch in bytes.
    pub update_batch: u32,
    /// Largest blob in bytes.
    pub blob_max: u64,
    /// Chunk size of resumable uploads in bytes.
    pub upload_chunk: u32,
}

impl Default for Limits {
    /// The defaults of the architecture: 256 KiB frames, 4 MiB batches and chunks, 512 MiB blobs.
    fn default() -> Limits {
        Limits {
            ws_frame: 256 * 1024,
            update_batch: 4 * 1024 * 1024,
            blob_max: 512 * 1024 * 1024,
            upload_chunk: 4 * 1024 * 1024,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"{ "protocol": 1, "role": "hub",
      "user": {"id": "01JF8ZQ3M5V0D6Y4B2T9K7R1HC", "name": "Anna", "admin": true},
      "web": {"mode": "edit"},
      "recognition": {"mode": "on", "accepts_device_pages": true, "kernel": 1,
        "models": [{"id": "qwen3.5-2b-q8", "role": "reader", "rank": 90},
                   {"id": "uni-mumer-qwen3vl-2b-q8", "role": "math", "rank": 95, "nc_trained": true}],
        "backend": {"kind": "llama-server", "accel": "vulkan", "slots": 2},
        "queue": {"depth": 12, "oldest_s": 8, "eta_s": 30}},
      "typeset": {"engines": ["typst"], "latex": {"available": true, "engines": ["pdflatex", "lualatex"]}},
      "storage": {"quota_bytes": 21474836480, "used_bytes": 1830000000},
      "limits": {"ws_frame": 262144, "update_batch": 4194304, "blob_max": 536870912, "upload_chunk": 4194304},
      "models_mirror": true, "features": ["sharing", "presence", "history", "search", "backup"] }"#;

    #[test]
    fn parses_the_architecture_example() {
        let caps: Capabilities = serde_json::from_str(EXAMPLE).unwrap();
        assert_eq!(caps.role, CoreRole::Hub);
        assert_eq!(caps.user.as_ref().unwrap().name, "Anna");
        assert_eq!(caps.recognition.models.len(), 2);
        assert!(caps.recognition.models[1].nc_trained);
        assert_eq!(caps.limits, Limits::default());
        assert_eq!(caps.storage.unwrap().quota_bytes, 20 * 1024 * 1024 * 1024);
        assert!(caps.features.contains(&Feature::Backup));
        // And back: the round trip keeps every value.
        let again: Capabilities =
            serde_json::from_str(&serde_json::to_string(&caps).unwrap()).unwrap();
        assert_eq!(again, caps);
    }

    #[test]
    fn a_minimal_device_core() {
        let caps = Capabilities {
            protocol: crate::PROTOCOL,
            role: CoreRole::Device,
            user: None,
            input: Some(InputCaps {
                pen: true,
                pressure: true,
                ..InputCaps::default()
            }),
            web: WebCaps { mode: WebMode::Off },
            recognition: RecognitionCaps {
                mode: RecognitionMode::Off,
                accepts_device_pages: false,
                kernel: 1,
                models: Vec::new(),
                backend: None,
                queue: None,
            },
            typeset: TypesetCaps::default(),
            storage: None,
            limits: Limits::default(),
            models_mirror: false,
            features: BTreeSet::new(),
        };
        let json = serde_json::to_value(&caps).unwrap();
        assert!(json.get("user").is_none());
        assert!(json.get("storage").is_none());
        assert_eq!(json["input"]["pressure"], true);
    }
}
