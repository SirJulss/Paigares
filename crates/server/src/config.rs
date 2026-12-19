//! `paigares.toml`: the server configuration.
//!
//! ```toml
//! [server]
//! listen = "unix:/run/paigares/paigares.sock"     # or a loopback address, port != 8765
//! data_dir = "/data"                              # the server's data, incl. its instance id
//! name = "Paigares"                               # shown in the apps when they pair
//! tls_listen = ""                                 # WireGuard only, e.g. "10.8.0.1:8443"; never 0.0.0.0
//! trust_tailscale_headers = false                 # the tailscale compose profile sets true
//! [web]
//! mode = "auto"                                   # off | view | edit | auto (edit when reading is on)
//! [recognition]
//! mode = "off"                                    # off = mode (b), on = mode (a)
//! grace_s = 120
//! idle_unload_s = 600
//! ```
//!
//! The file is `/data/paigares.toml` unless `--config` names another. A missing default file
//! means all defaults; a missing `--config` file is an error. Every key can be overridden with
//! `PAIGARES_<SECTION>_<KEY>`, for example `PAIGARES_SERVER_LISTEN=127.0.0.1:8795`. Unknown keys,
//! in the file or in the environment, are errors, so a typo never goes unnoticed.

use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use paigares_model::{RecognitionMode, WebMode};
use serde::Deserialize;

/// Where the configuration file is when `--config` is not given.
pub const DEFAULT_PATH: &str = "/data/paigares.toml";

/// The port of Paigares 0.3; 1.0 must not take it, so both can run side by side.
pub const V03_PORT: u16 = 8765;

/// The whole configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[server]`.
    pub server: ServerConfig,
    /// `[web]`.
    pub web: WebConfig,
    /// `[recognition]`.
    pub recognition: RecognitionConfig,
}

/// `[server]`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    /// The main listener: a unix socket (for the tailscale sidecar) or a loopback address.
    pub listen: Listen,
    /// Optional TLS listener on a WireGuard address with a self-signed certificate.
    #[serde(deserialize_with = "optional_addr")]
    pub tls_listen: Option<SocketAddr>,
    /// Trust Tailscale identity headers. Only allowed on a unix socket listener.
    pub trust_tailscale_headers: bool,
    /// Where the server keeps its data: the instance id now, the database and blobs later.
    pub data_dir: PathBuf,
    /// The server's name, which the apps show when they pair (`Verbinden mit <Name>`).
    pub name: String,
}

/// The longest server name, in characters.
pub const NAME_MAX_CHARS: usize = 64;

impl Default for ServerConfig {
    fn default() -> ServerConfig {
        ServerConfig {
            listen: Listen::Unix(PathBuf::from("/run/paigares/paigares.sock")),
            tls_listen: None,
            trust_tailscale_headers: false,
            data_dir: PathBuf::from("/data"),
            name: "Paigares".to_owned(),
        }
    }
}

/// `[web]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebConfig {
    /// What the web UI offers; `auto` is edit in mode (a) and view in mode (b).
    pub mode: WebMode,
}

/// `[recognition]`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecognitionConfig {
    /// `off`: mode (b), the server only syncs. `on`: mode (a), the server also reads.
    pub mode: RecognitionMode,
    /// Seconds to wait before reading regions that devices left unread.
    pub grace_s: u32,
    /// Seconds of idleness before models are unloaded.
    pub idle_unload_s: u32,
}

impl Default for RecognitionConfig {
    fn default() -> RecognitionConfig {
        RecognitionConfig {
            mode: RecognitionMode::Off,
            grace_s: 120,
            idle_unload_s: 600,
        }
    }
}

/// A listener address: `unix:<path>` or `<ip>:<port>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listen {
    /// A unix domain socket.
    Unix(PathBuf),
    /// A TCP address.
    Tcp(SocketAddr),
}

impl Listen {
    /// Parses `unix:<path>` or a socket address.
    pub fn parse(s: &str) -> Result<Listen, String> {
        if let Some(path) = s.strip_prefix("unix:") {
            if path.is_empty() {
                return Err("`unix:` needs a socket path".to_owned());
            }
            return Ok(Listen::Unix(PathBuf::from(path)));
        }
        s.parse::<SocketAddr>()
            .map(Listen::Tcp)
            .map_err(|_| format!("{s:?} is neither `unix:<path>` nor `<ip>:<port>`"))
    }
}

impl fmt::Display for Listen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Listen::Unix(path) => write!(f, "unix:{}", path.display()),
            Listen::Tcp(addr) => write!(f, "{addr}"),
        }
    }
}

impl<'de> Deserialize<'de> for Listen {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Listen, D::Error> {
        let s = String::deserialize(d)?;
        Listen::parse(&s).map_err(serde::de::Error::custom)
    }
}

fn optional_addr<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SocketAddr>, D::Error> {
    let s = String::deserialize(d)?;
    if s.is_empty() {
        return Ok(None);
    }
    s.parse()
        .map(Some)
        .map_err(|_| serde::de::Error::custom(format!("{s:?} is not an `<ip>:<port>` address")))
}

/// What kind of value a key takes, for parsing environment overrides.
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Bool,
    Int,
}

/// Every key, for the environment overrides.
const KEYS: &[(&str, &str, Kind)] = &[
    ("server", "listen", Kind::Text),
    ("server", "tls_listen", Kind::Text),
    ("server", "trust_tailscale_headers", Kind::Bool),
    ("server", "data_dir", Kind::Text),
    ("server", "name", Kind::Text),
    ("web", "mode", Kind::Text),
    ("recognition", "mode", Kind::Text),
    ("recognition", "grace_s", Kind::Int),
    ("recognition", "idle_unload_s", Kind::Int),
];

/// The environment variable that overrides `section.key`.
pub fn env_name(section: &str, key: &str) -> String {
    format!("PAIGARES_{}_{}", section.to_uppercase(), key.to_uppercase())
}

/// Why the configuration cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file cannot be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file or an override is not valid TOML for this configuration.
    #[error("invalid configuration: {0}")]
    Parse(#[from] toml::de::Error),
    /// An environment override is unknown or has the wrong type.
    #[error("environment variable {var}: {reason}")]
    Env {
        /// The variable.
        var: String,
        /// What is wrong.
        reason: String,
    },
    /// The values contradict a rule.
    #[error("{0}")]
    Invalid(String),
}

impl Config {
    /// Loads the configuration: the file (`path`, or [`DEFAULT_PATH`] if it exists), then the
    /// `PAIGARES_<SECTION>_<KEY>` overrides from `env`, then the checks of [`Config::validate`].
    pub fn load(
        path: Option<&Path>,
        env: &BTreeMap<String, String>,
    ) -> Result<Config, ConfigError> {
        let text = match path {
            Some(path) => std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
                path: path.to_owned(),
                source,
            })?,
            None => match std::fs::read_to_string(DEFAULT_PATH) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(source) => {
                    return Err(ConfigError::Read {
                        path: PathBuf::from(DEFAULT_PATH),
                        source,
                    });
                }
            },
        };
        Config::from_toml(&text, env)
    }

    /// Parses TOML text, applies the environment overrides and validates.
    pub fn from_toml(text: &str, env: &BTreeMap<String, String>) -> Result<Config, ConfigError> {
        let mut table: toml::Table = toml::from_str(text)?;
        apply_env(&mut table, env)?;
        let config: Config = toml::Value::Table(table).try_into()?;
        config.validate()?;
        Ok(config)
    }

    /// Checks the rules the plan sets for listeners, and the server's name and data directory.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let invalid = |msg: String| Err(ConfigError::Invalid(msg));
        let name = &self.server.name;
        if name.trim().is_empty()
            || name.chars().count() > NAME_MAX_CHARS
            || name.chars().any(char::is_control)
        {
            return invalid(format!(
                "server.name = {name:?}: use 1 to {NAME_MAX_CHARS} characters without line breaks"
            ));
        }
        if self.server.data_dir.as_os_str().is_empty() {
            return invalid(
                "server.data_dir is empty: name the directory for the server's data".to_owned(),
            );
        }
        if let Listen::Tcp(addr) = self.server.listen {
            // Loopback only, without TLS (owner's decision of 19 December 2026); `bind`
            // checks it again on the address it binds.
            if !crate::loopback_only(addr.ip()) {
                return invalid(format!(
                    "server.listen = {addr}: use a unix socket or a loopback address \
                     (127.0.0.0/8, ::1); reach the server through tailscale serve or \
                     WireGuard (tls_listen)"
                ));
            }
            if addr.port() == V03_PORT {
                return invalid(format!(
                    "server.listen = {addr}: port {V03_PORT} belongs to Paigares 0.3"
                ));
            }
            if self.server.trust_tailscale_headers {
                return invalid(
                    "server.trust_tailscale_headers needs a unix socket listener: identity \
                     headers are only trusted from the tailscale sidecar"
                        .to_owned(),
                );
            }
        }
        if let Some(addr) = self.server.tls_listen {
            if addr.ip().is_unspecified() {
                return invalid(format!(
                    "server.tls_listen = {addr}: use the WireGuard address, never 0.0.0.0 or ::"
                ));
            }
            return invalid(format!(
                "server.tls_listen = {addr}: TLS on a WireGuard address is not built yet \
                 (milestone M2); leave it empty"
            ));
        }
        Ok(())
    }

    /// The effective web mode: `auto` resolved by the recognition mode.
    pub fn web_mode(&self) -> WebMode {
        self.web.mode.resolve(self.recognition.mode)
    }
}

fn apply_env(table: &mut toml::Table, env: &BTreeMap<String, String>) -> Result<(), ConfigError> {
    // Variables of our sections must name a known key; anything else (PAIGARES_LOG, ...) is not
    // an override and is left alone.
    let prefixes = ["server", "web", "recognition"].map(|s| env_name(s, ""));
    for var in env.keys() {
        let is_override = prefixes.iter().any(|p| var.starts_with(p.as_str()));
        let known = KEYS.iter().any(|(s, k, _)| env_name(s, k) == *var);
        if is_override && !known {
            return Err(ConfigError::Env {
                var: var.clone(),
                reason: "no such setting".to_owned(),
            });
        }
    }
    for &(section, key, kind) in KEYS {
        let var = env_name(section, key);
        let Some(raw) = env.get(&var) else { continue };
        let value = match kind {
            Kind::Text => toml::Value::String(raw.clone()),
            Kind::Bool => match raw.as_str() {
                "true" | "1" => toml::Value::Boolean(true),
                "false" | "0" => toml::Value::Boolean(false),
                _ => {
                    return Err(ConfigError::Env {
                        var,
                        reason: format!("expected true or false, got {raw:?}"),
                    });
                }
            },
            Kind::Int => match raw.parse::<u32>() {
                Ok(n) => toml::Value::Integer(i64::from(n)),
                Err(_) => {
                    return Err(ConfigError::Env {
                        var,
                        reason: format!("expected a whole number, got {raw:?}"),
                    });
                }
            },
        };
        let entry = table
            .entry(section)
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        let Some(section_table) = entry.as_table_mut() else {
            return Err(ConfigError::Invalid(format!("[{section}] must be a table")));
        };
        section_table.insert(key.to_owned(), value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn defaults_follow_the_plan() {
        let c = Config::from_toml("", &env(&[])).unwrap();
        assert_eq!(
            c.server.listen,
            Listen::Unix(PathBuf::from("/run/paigares/paigares.sock"))
        );
        assert_eq!(c.server.tls_listen, None);
        assert!(!c.server.trust_tailscale_headers);
        assert_eq!(c.server.data_dir, PathBuf::from("/data"));
        assert_eq!(c.server.name, "Paigares");
        assert_eq!(c.web.mode, WebMode::Auto);
        assert_eq!(c.recognition.mode, RecognitionMode::Off);
        assert_eq!(c.recognition.grace_s, 120);
        assert_eq!(c.recognition.idle_unload_s, 600);
        assert_eq!(c.web_mode(), WebMode::View);
    }

    #[test]
    fn name_and_data_dir_rules() {
        let c = Config::from_toml(
            "[server]\nname = \"Heimserver\"\n",
            &env(&[("PAIGARES_SERVER_DATA_DIR", "/srv/paigares")]),
        )
        .unwrap();
        assert_eq!(c.server.name, "Heimserver");
        assert_eq!(c.server.data_dir, PathBuf::from("/srv/paigares"));

        let long = "x".repeat(NAME_MAX_CHARS + 1);
        for bad in ["", "   ", "two\nlines", long.as_str()] {
            let text = format!("[server]\nname = {bad:?}\n");
            assert!(
                matches!(
                    Config::from_toml(&text, &env(&[])),
                    Err(ConfigError::Invalid(_))
                ),
                "{bad:?} was accepted"
            );
        }
        assert!(matches!(
            Config::from_toml("[server]\ndata_dir = \"\"\n", &env(&[])),
            Err(ConfigError::Invalid(_))
        ));
    }

    #[test]
    fn reads_the_file() {
        let text = r#"
            [server]
            listen = "127.0.0.1:8795"
            [web]
            mode = "edit"
            [recognition]
            mode = "on"
            grace_s = 30
        "#;
        let c = Config::from_toml(text, &env(&[])).unwrap();
        assert_eq!(
            c.server.listen,
            Listen::Tcp("127.0.0.1:8795".parse().unwrap())
        );
        assert_eq!(c.web.mode, WebMode::Edit);
        assert_eq!(c.recognition.mode, RecognitionMode::On);
        assert_eq!(c.recognition.grace_s, 30);
        assert_eq!(c.recognition.idle_unload_s, 600);
    }

    #[test]
    fn environment_overrides_the_file() {
        let text = "[recognition]\nmode = \"off\"\n";
        let c = Config::from_toml(
            text,
            &env(&[
                ("PAIGARES_RECOGNITION_MODE", "on"),
                ("PAIGARES_RECOGNITION_IDLE_UNLOAD_S", "60"),
                ("PAIGARES_SERVER_LISTEN", "[::1]:9000"),
                ("PAIGARES_LOG", "unrelated"),
            ]),
        )
        .unwrap();
        assert_eq!(c.recognition.mode, RecognitionMode::On);
        assert_eq!(c.recognition.idle_unload_s, 60);
        assert_eq!(c.server.listen, Listen::Tcp("[::1]:9000".parse().unwrap()));
        assert_eq!(c.web_mode(), WebMode::Edit);
    }

    #[test]
    fn typos_are_errors() {
        assert!(matches!(
            Config::from_toml("[server]\nlisten_on = \"x\"\n", &env(&[])),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            Config::from_toml("", &env(&[("PAIGARES_SERVER_LISTN", "x")])),
            Err(ConfigError::Env { .. })
        ));
        assert!(matches!(
            Config::from_toml("", &env(&[("PAIGARES_RECOGNITION_GRACE_S", "soon")])),
            Err(ConfigError::Env { .. })
        ));
        assert!(matches!(
            Config::from_toml("[web]\nmode = \"public\"\n", &env(&[])),
            Err(ConfigError::Parse(_))
        ));
    }

    #[test]
    fn listener_rules() {
        let err = |text: &str| match Config::from_toml(text, &env(&[])) {
            Err(ConfigError::Invalid(msg)) => msg,
            other => panic!("expected a rule violation, got {other:?}"),
        };
        assert!(err("[server]\nlisten = \"0.0.0.0:8795\"\n").contains("loopback"));
        assert!(err("[server]\nlisten = \"[::]:8795\"\n").contains("loopback"));
        assert!(err("[server]\nlisten = \"192.168.1.5:8795\"\n").contains("loopback"));
        assert!(err("[server]\nlisten = \"[::ffff:10.0.0.1]:8795\"\n").contains("loopback"));
        // Names are never resolved here: `localhost` is not an address.
        assert!(matches!(
            Config::from_toml("[server]\nlisten = \"localhost:8795\"\n", &env(&[])),
            Err(ConfigError::Parse(_))
        ));
        for ok in [
            "127.0.0.1:8795",
            "127.0.0.2:8795",
            "[::1]:8795",
            "[::ffff:127.0.0.1]:8795",
        ] {
            let text = format!("[server]\nlisten = \"{ok}\"\n");
            assert!(Config::from_toml(&text, &env(&[])).is_ok(), "{ok}");
        }
        assert!(err("[server]\nlisten = \"127.0.0.1:8765\"\n").contains("0.3"));
        assert!(
            err("[server]\nlisten = \"127.0.0.1:8795\"\ntrust_tailscale_headers = true\n")
                .contains("unix socket")
        );
        assert!(err("[server]\ntls_listen = \"0.0.0.0:8443\"\n").contains("never 0.0.0.0"));
        assert!(err("[server]\ntls_listen = \"10.8.0.1:8443\"\n").contains("not built yet"));
        // Header trust on the unix socket is the intended setup.
        let ok = Config::from_toml("[server]\ntrust_tailscale_headers = true\n", &env(&[]));
        assert!(ok.is_ok());
    }

    #[test]
    fn load_reads_a_named_file_and_fails_when_it_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("paigares.toml");
        std::fs::write(&path, "[recognition]\ngrace_s = 5\n").unwrap();
        let c = Config::load(Some(&path), &env(&[])).unwrap();
        assert_eq!(c.recognition.grace_s, 5);
        let missing = dir.path().join("missing.toml");
        assert!(matches!(
            Config::load(Some(&missing), &env(&[])),
            Err(ConfigError::Read { .. })
        ));
    }
}
