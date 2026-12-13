//! # paigares-core
//!
//! One Rust core holds all data, logic and derived state (plan "Architektur", architecture §1).
//! It runs inside every Tauri app (role device), inside the home server (role hub) and later in a
//! browser worker (feature `web`, wasm32). The Svelte UI is only a view: it reaches the core
//! through one typed `Backend` interface (Tauri IPC in the apps, a WebSocket in browsers).
//!
//! What grows here, milestone by milestone:
//! - doc actors: one main replica per open document plus a session replica (its own Loro peer)
//!   per window or browser tab, so undo stays per session and two windows never collide;
//! - every feature as a `Command` or `Query` from `paigares-model`, with its handler here;
//!   `app` and `server` contain no business logic;
//! - the derive pipeline: geometry kernel → blocks → AST, the search index and thumbnails;
//! - routing of recognition jobs (this device, the home server, or a desktop with models);
//! - the sync client (device) and the rooms, access control and `hub_seq` feed (hub).

use paigares_model::capabilities::{Capabilities, Limits, RecognitionCaps, TypesetCaps, WebCaps};
use paigares_model::{ApiError, CoreRole, ErrorCode, RecognitionMode, WebMode};

/// The core of one process.
#[derive(Debug)]
pub struct Core {
    role: CoreRole,
}

impl Core {
    /// A core in the given role.
    pub fn new(role: CoreRole) -> Core {
        Core { role }
    }

    /// Device or hub.
    pub fn role(&self) -> CoreRole {
        self.role
    }

    /// What this core can do right now.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            protocol: paigares_model::PROTOCOL,
            role: self.role,
            user: None,
            input: None,
            web: WebCaps { mode: WebMode::Off },
            recognition: RecognitionCaps {
                mode: RecognitionMode::Off,
                accepts_device_pages: false,
                kernel: paigares_geom::KERNEL,
                models: Vec::new(),
                backend: None,
                queue: None,
            },
            typeset: TypesetCaps::default(),
            storage: None,
            limits: Limits::default(),
            models_mirror: false,
            features: Default::default(),
        }
    }

    /// Runs a command or query by name with JSON arguments. The typed `api!` list replaces this
    /// in M1; until then every name is unknown.
    pub fn call(
        &self,
        name: &str,
        _args: &serde_json::Value,
    ) -> Result<serde_json::Value, ApiError> {
        Err(ApiError::new(ErrorCode::NotImplemented)
            .with_key("error.unknown_command")
            .with_param("command", name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_of_a_fresh_core() {
        let core = Core::new(CoreRole::Device);
        let caps = core.capabilities();
        assert_eq!(caps.protocol, paigares_model::PROTOCOL);
        assert_eq!(caps.role, CoreRole::Device);
        assert_eq!(caps.recognition.kernel, paigares_geom::KERNEL);
    }

    #[test]
    fn unknown_commands_fail_with_a_code() {
        let core = Core::new(CoreRole::Hub);
        let err = core
            .call("strokes.add", &serde_json::Value::Null)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::NotImplemented);
        assert_eq!(err.msg_key, "error.unknown_command");
    }
}
