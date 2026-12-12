//! Settings and start-up, shared by the `paigares` command and the app.
//!
//! On a computer the settings live in ~/.config/paigares/config.json, the program's data (models,
//! logs, llama.cpp) in ~/.local/share/paigares and the notebooks in ~/Paigares. On a phone the app
//! keeps all of it in its own folder ([`Paths::under`]).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use paigares_core::replica::{Replica, Role};
use paigares_core::store::Store;
use serde_json::{Map, Value, json};

use crate::app::{AppState, router};
use crate::models::{self, Model};
use crate::recognize::Recognizer;
use crate::sync_api::Devices;
use crate::sync_client::SyncClient;

const NAME: &str = "paigares";

pub fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map_or_else(|| home().join(fallback), PathBuf::from)
}

/// Where settings, program data and notebooks go.
#[derive(Clone, Debug)]
pub struct Paths {
    pub config_file: PathBuf,
    /// models, logs, llama.cpp, the window's browser profile
    pub data_home: PathBuf,
    /// the notebooks, unless the settings say otherwise
    pub notebooks: PathBuf,
}

impl Paths {
    /// A computer's: XDG folders and ~/Paigares.
    pub fn desktop() -> Paths {
        Paths {
            config_file: xdg("XDG_CONFIG_HOME", ".config").join(NAME).join("config.json"),
            data_home: xdg("XDG_DATA_HOME", ".local/share").join(NAME),
            notebooks: home().join("Paigares"),
        }
    }

    /// Everything in one folder (an app's own folder on a phone).
    pub fn under(dir: &Path) -> Paths {
        Paths { config_file: dir.join("config.json"), data_home: dir.to_path_buf(), notebooks: dir.join("Paigares") }
    }
}

/// Paigares used to be called Kladde. Its folders (settings, program data, notebooks) are moved to
/// the new names once, when the new one does not exist yet. Returns the moves, old -> new, of every
/// old folder that is gone now, so that saved paths into them can be pointed at the new place.
pub fn move_old_folders(paths: &Paths) -> Vec<(PathBuf, PathBuf)> {
    let pairs = [
        (xdg("XDG_CONFIG_HOME", ".config").join("kladde"), paths.config_file.parent().map(Path::to_path_buf).unwrap_or_default()),
        (xdg("XDG_DATA_HOME", ".local/share").join("kladde"), paths.data_home.clone()),
        (home().join("Kladde"), paths.notebooks.clone()),
    ];
    let mut gone = Vec::new();
    for (old, new) in pairs {
        if old.is_dir() && !new.exists() {
            match std::fs::rename(&old, &new) {
                Ok(()) => println!("Moved {} to {}", old.display(), new.display()),
                Err(e) => eprintln!("Could not move {} to {}: {e}", old.display(), new.display()),
            }
        }
        if !old.exists() && new.exists() {
            gone.push((old, new));
        }
    }
    gone
}

fn defaults(paths: &Paths) -> Map<String, Value> {
    let Value::Object(m) = json!({
        "port": 8765, "text_port": 8781, "math_port": 8782, "size": "standard", "math": true,
        "data": paths.notebooks.display().to_string(), "models": paths.data_home.join("models").display().to_string(),
        "llama_server": null, "gpu": true, "llama_args": [], "hub": false, "ai": false, "listen": null,
    }) else {
        unreachable!()
    };
    m
}

/// The settings: what config.json says over the defaults. Only what differs from the defaults is
/// written back.
pub struct Config {
    pub map: Map<String, Value>,
    pub paths: Paths,
}

impl Config {
    pub fn load(paths: Paths) -> Config {
        let mut cfg = defaults(&paths);
        if let Ok(Value::Object(saved)) = std::fs::read(&paths.config_file).map_err(|_| ()).and_then(|b| serde_json::from_slice(&b).map_err(|_| ())) {
            cfg.extend(saved);
        }
        if let Some(Value::String(s)) = cfg.get("size") {
            let s = models::size_name(s).to_owned(); // written as the new name on the next save
            cfg.insert("size".into(), json!(s));
        }
        Config { map: cfg, paths }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let d = defaults(&self.paths);
        let keep: Map<String, Value> = self.map.iter().filter(|(k, v)| d.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        let f = &self.paths.config_file;
        std::fs::create_dir_all(f.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(f, serde_json::to_string_pretty(&keep).unwrap_or_default())
    }

    /// Saved paths that point into a folder [`move_old_folders`] moved now point to its new place.
    pub fn follow_moves(&mut self, moves: &[(PathBuf, PathBuf)]) -> bool {
        let mut changed = false;
        for v in self.map.values_mut() {
            let Value::String(s) = v else { continue };
            let path = match s.strip_prefix("~/") {
                Some(rest) => home().join(rest),
                None => PathBuf::from(&*s),
            };
            if let Some(p) = moves.iter().find_map(|(old, new)| path.strip_prefix(old).ok().map(|rest| new.join(rest))) {
                *s = p.display().to_string();
                changed = true;
            }
        }
        changed
    }

    pub fn str(&self, k: &str) -> String {
        self.map.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
    }

    pub fn path(&self, k: &str) -> PathBuf {
        let s = self.str(k);
        match s.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => PathBuf::from(s),
        }
    }

    pub fn port(&self, k: &str) -> u16 {
        self.map.get(k).and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()).unwrap_or(8765)
    }

    pub fn flag(&self, k: &str) -> bool {
        self.map.get(k).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set(&mut self, k: &str, v: Value) {
        self.map.insert(k.into(), v);
    }

    pub fn llama_server(&self) -> Option<PathBuf> {
        self.map.get("llama_server").and_then(Value::as_str).map(PathBuf::from)
    }

    pub fn model_paths(&self, role: models::Role) -> Option<(PathBuf, PathBuf)> {
        let f = models::model_files(role, &self.str("size"))?;
        let d = self.path("models");
        Some((d.join(f.model), d.join(f.mmproj)))
    }
}

/// Total memory in GB, 0 where unknown.
pub fn mem_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("MemTotal:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map_or(0.0, |kb| kb / f64::from(1 << 20))
}

/// Is a Paigares answering on this port of this computer?
pub async fn running_paigares(port: u16) -> bool {
    let Ok(http) = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(1)).build() else { return false };
    match http.get(format!("http://127.0.0.1:{port}/api/status")).send().await {
        Ok(r) => r.json::<Value>().await.is_ok_and(|v| v.get("models").is_some()),
        Err(_) => false,
    }
}

/// A started Paigares: the web server, and the models it started.
pub struct Running {
    pub url: String,
    pub port: u16,
    /// the notebooks folder
    pub data: PathBuf,
    pub hub: bool,
    /// a home server that runs the models (and can be written on in a browser)
    pub ai: bool,
    pub models: Vec<(&'static str, Arc<Model>)>,
    stop: tokio::sync::oneshot::Sender<()>,
    server: tokio::task::JoinHandle<()>,
}

impl Running {
    /// Stop serving, then stop the llama-servers that were started.
    pub async fn stop(self) {
        let _ = self.stop.send(());
        let _ = tokio::time::timeout(Duration::from_secs(5), self.server).await;
        for (_, m) in &self.models {
            m.stop().await;
        }
    }
}

/// Open the notebooks, start the models (where this computer has them) and serve the UI from
/// `ui` (the folder with index.html).
///
/// On a device the models run when llama-server or the text model's files are found. Otherwise (a
/// phone, a computer without them) a device paired with a home server has its handwriting read
/// there, if that server runs them.
///
/// A home server only keeps the notebooks of all devices and shows them, read only. With "ai" it
/// also runs the models: it reads handwriting for the devices, and its pages can be written on in
/// a browser too.
pub async fn start(cfg: &Config, ui: PathBuf, version: &str) -> Result<Running, String> {
    let port = cfg.port("port");
    let hub = cfg.flag("hub");
    let ai = cfg.flag("ai");
    let binary = models::find_llama_server(cfg.llama_server().as_deref());
    let text_files = cfg.model_paths(models::Role::Text).is_some_and(|(m, p)| m.is_file() && p.is_file());
    // a device can have its handwriting read by the home server though it has models itself
    let use_server = !hub && cfg.str("recognition") == "server";
    let mut list: Vec<(&'static str, Arc<Model>)> = vec![];
    if if hub { ai } else { binary.is_some() || text_files } {
        let mut extra: Vec<String> = if cfg.flag("gpu") { vec![] } else { vec!["-ngl".into(), "0".into()] };
        extra.extend(cfg.map.get("llama_args").and_then(Value::as_array).into_iter().flatten().map(|a| a.as_str().map_or_else(|| a.to_string(), str::to_owned)));
        let logs = cfg.paths.data_home.join("logs");
        for role in [models::Role::Text, models::Role::Math] {
            if role == models::Role::Math && !cfg.flag("math") {
                continue;
            }
            let (m, p) = cfg.model_paths(role).ok_or("unknown model size")?;
            let port_key = if role == models::Role::Text { "text_port" } else { "math_port" };
            let model = Arc::new(Model::new(role, m, p, cfg.port(port_key), binary.clone(), logs.join(format!("{role}.log")), extra.clone()));
            list.push((role.as_str(), model));
        }
        if !use_server {
            for (_, m) in &list {
                let m = m.clone();
                tokio::spawn(async move { m.start().await });
            }
        }
    }
    let recognizer = match list.iter().find(|(r, _)| *r == "text") {
        Some((_, text)) => {
            let math = list.iter().find(|(r, _)| *r == "math").map(|(_, m)| m.clone());
            Some(Arc::new(Recognizer::new(text.clone(), math)))
        }
        None => None,
    };

    let data = cfg.path("data");
    let store = Store::open(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    let replica = Arc::new(tokio::task::spawn_blocking(move || Replica::open(store)).await.map_err(|e| e.to_string())?.map_err(|e| format!("{}: {e}", data.display()))?);
    let (devices, client) = if hub {
        if replica.role() != Role::Hub {
            replica.set_role(Role::Hub, 0).map_err(|e| e.to_string())?;
        }
        let devices = Devices::open(replica.store.root.join(".sync").join("devices.json")).map_err(|e| e.to_string())?;
        (Some(Arc::new(devices)), None)
    } else {
        if replica.role() == Role::Hub {
            replica.set_role(Role::Alone, 0).map_err(|e| e.to_string())?;
        }
        let client = SyncClient::open(replica.clone()).map_err(|e| e.to_string())?;
        client.spawn();
        (None, Some(client))
    };
    let read_only = hub && !ai;
    let state = Arc::new(AppState {
        replica: replica.clone(),
        recognizer,
        models: list.clone(),
        devices,
        client,
        version: version.to_owned(),
        static_dir: ui,
        read_only,
        use_server: AtomicBool::new(use_server),
        config_file: Some(cfg.paths.config_file.clone()),
    });

    let listen = match cfg.map.get("listen").and_then(Value::as_str) {
        Some(l) => l.to_owned(),
        None if hub => format!("0.0.0.0:{port}"),
        None => format!("127.0.0.1:{port}"),
    };
    let addr: SocketAddr = listen.parse().map_err(|_| format!("not an address to listen on: {listen} (e.g. 0.0.0.0:8765)"))?;
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(_) if !hub && cfg.map.get("listen").is_none_or(Value::is_null) => {
            tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?
        }
        Err(e) => return Err(format!("cannot listen on {addr}: {e}")),
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (stop, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, router(state).into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(async move {
                let _ = stop_rx.await;
            })
            .await;
    });
    Ok(Running { url: format!("http://127.0.0.1:{port}/"), port, data: replica.store.root.clone(), hub, ai: hub && ai, models: list, stop, server })
}
