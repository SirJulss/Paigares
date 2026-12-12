//! paigares: handwritten notes -> LaTeX.
//!
//!     paigares            starts Paigares in its own window
//!     paigares setup      downloads the recognition models (once, ~5 GB; --small: ~3 GB)
//!     paigares check      shows what was found and what is missing
//!     paigares --hub      runs as the home server other devices sync with
//!     paigares pair       shows a code to pair a device with the running home server

use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use paigares_core::replica::{Replica, Role};
use paigares_core::store::Store;
use paigares_server::app::{AppState, router};
use paigares_server::export;
use paigares_server::models::{self, Model};
use paigares_server::recognize::Recognizer;
use paigares_server::sync_api::Devices;
use paigares_server::sync_client::SyncClient;
use serde_json::{Map, Value, json};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Command {
    Run,
    Setup,
    Check,
    Pair,
}

#[derive(Parser, Debug)]
#[command(name = "paigares", version, about = "Handwriting → LaTeX, locally.")]
struct Args {
    #[arg(value_enum, default_value = "run")]
    command: Command,
    #[arg(long)]
    port: Option<u16>,
    /// open no window, only start the server
    #[arg(long)]
    no_window: bool,
    /// folder for the notebooks (default ~/Paigares)
    #[arg(long)]
    data: Option<PathBuf>,
    /// folder for the models
    #[arg(long)]
    models: Option<PathBuf>,
    /// path to llama-server
    #[arg(long)]
    llama_server: Option<PathBuf>,
    /// standard (~5 GB) or small (~3 GB)
    #[arg(long, value_parser = parse_size)]
    size: Option<String>,
    /// short for --size small
    #[arg(long)]
    small: bool,
    #[arg(long, hide = true)]
    klein: bool,
    /// without the math model (saves ~2.5 GB of RAM)
    #[arg(long)]
    no_math: bool,
    /// run the models on the CPU only (no GPU)
    #[arg(long)]
    cpu: bool,
    #[arg(long)]
    text_port: Option<u16>,
    #[arg(long)]
    math_port: Option<u16>,
    /// be the home server: devices sync with it (it listens on all addresses, see --listen)
    #[arg(long)]
    hub: bool,
    /// address to listen on, e.g. 0.0.0.0:8765 or a Tailscale address (default: this computer only;
    /// with --hub: 0.0.0.0 and the port)
    #[arg(long)]
    listen: Option<String>,
    /// the UI's files (default: found next to the program)
    #[arg(long = "static")]
    static_dir: Option<PathBuf>,
}

fn parse_size(s: &str) -> Result<String, String> {
    let s = models::size_name(s);
    if models::sizes().any(|x| x == s) { Ok(s.to_owned()) } else { Err(format!("one of: {}", models::sizes().collect::<Vec<_>>().join(", "))) }
}

// ------------------------------------------------------------------ config

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
}

const NAME: &str = "paigares";

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map_or_else(|| home().join(fallback), PathBuf::from)
}

fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(NAME)
}

fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(NAME).join("config.json")
}

/// Paigares used to be called Kladde. Its folders (settings, program data, notebooks) are moved to
/// the new names once, when the new one does not exist yet. Returns the moves, old -> new, of every
/// old folder that is gone now, so that saved paths into them can be pointed at the new place.
fn move_old_folders() -> Vec<(PathBuf, PathBuf)> {
    let pairs = [
        (xdg("XDG_CONFIG_HOME", ".config").join("kladde"), config_file().parent().map(Path::to_path_buf).unwrap_or_default()),
        (xdg("XDG_DATA_HOME", ".local/share").join("kladde"), data_home()),
        (home().join("Kladde"), home().join("Paigares")),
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

fn defaults() -> Map<String, Value> {
    let Value::Object(m) = json!({
        "port": 8765, "text_port": 8781, "math_port": 8782, "size": "standard", "math": true,
        "data": home().join("Paigares").display().to_string(), "models": data_home().join("models").display().to_string(),
        "llama_server": null, "gpu": true, "llama_args": [], "hub": false, "listen": null,
    }) else {
        unreachable!()
    };
    m
}

struct Config(Map<String, Value>);

impl Config {
    fn load() -> Config {
        let mut cfg = defaults();
        if let Ok(Value::Object(saved)) = std::fs::read(config_file()).map_err(|_| ()).and_then(|b| serde_json::from_slice(&b).map_err(|_| ())) {
            cfg.extend(saved);
        }
        if let Some(Value::String(s)) = cfg.get("size") {
            let s = models::size_name(s).to_owned(); // written as the new name on the next save
            cfg.insert("size".into(), json!(s));
        }
        Config(cfg)
    }

    fn save(&self) -> std::io::Result<()> {
        let d = defaults();
        let keep: Map<String, Value> = self.0.iter().filter(|(k, v)| d.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        let f = config_file();
        std::fs::create_dir_all(f.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(f, serde_json::to_string_pretty(&keep).unwrap_or_default())
    }

    /// Saved paths that point into a folder [`move_old_folders`] moved now point to its new place.
    fn follow_moves(&mut self, moves: &[(PathBuf, PathBuf)]) -> bool {
        let mut changed = false;
        for v in self.0.values_mut() {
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

    fn str(&self, k: &str) -> String {
        self.0.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
    }

    fn path(&self, k: &str) -> PathBuf {
        let s = self.str(k);
        match s.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => PathBuf::from(s),
        }
    }

    fn port(&self, k: &str) -> u16 {
        self.0.get(k).and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()).unwrap_or(8765)
    }

    fn flag(&self, k: &str) -> bool {
        self.0.get(k).and_then(Value::as_bool).unwrap_or(false)
    }

    fn set(&mut self, k: &str, v: Value) {
        self.0.insert(k.into(), v);
    }

    fn llama_server(&self) -> Option<PathBuf> {
        self.0.get("llama_server").and_then(Value::as_str).map(PathBuf::from)
    }

    fn model_paths(&self, role: models::Role) -> Option<(PathBuf, PathBuf)> {
        let f = models::model_files(role, &self.str("size"))?;
        let d = self.path("models");
        Some((d.join(f.model), d.join(f.mmproj)))
    }
}

fn mem_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("MemTotal:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map_or(0.0, |kb| kb / f64::from(1 << 20))
}

// ------------------------------------------------------------------ setup: download the models

/// Resumable download with a progress line; the file only gets its name once it is complete.
async fn download(http: &reqwest::Client, url: &str, dest: &Path, size: u64) -> Result<(), String> {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if dest.metadata().is_ok_and(|m| m.len() == size) {
        println!("  ✓ {name} is already there");
        return Ok(());
    }
    let part = dest.with_file_name(format!("{name}.part"));
    let mut have = part.metadata().map_or(0, |m| m.len());
    let mut req = http.get(url).header("User-Agent", "paigares-setup");
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let mut r = req.send().await.map_err(|e| format!("{name}: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("{name}: the server answered {}", r.status()));
    }
    if have > 0 && r.status().as_u16() != 206 {
        have = 0;
    }
    let mut f = std::fs::OpenOptions::new().create(true).write(true).append(have > 0).truncate(have == 0).open(&part).map_err(|e| e.to_string())?;
    let (mut done, t0) = (have, Instant::now());
    let gb = |b: u64| b as f64 / f64::from(1 << 30);
    while let Some(chunk) = r.chunk().await.map_err(|e| format!("{name}: {e} (run setup again, it picks up where it stopped)"))? {
        f.write_all(&chunk).map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        let rate = (done - have) as f64 / t0.elapsed().as_secs_f64().max(0.1) / f64::from(1 << 20);
        print!("\r  {name}: {:.2} / {:.2} GB  ({rate:.1} MB/s)   ", gb(done), gb(size));
        let _ = std::io::stdout().flush();
    }
    println!();
    drop(f);
    let got = part.metadata().map_or(0, |m| m.len());
    if got != size {
        return Err(format!("  ✗ {name}: wrong size ({got} instead of {size}). Run `setup` again, it picks up where it stopped."));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

async fn cmd_setup(cfg: &mut Config, args: &Args) -> Result<(), String> {
    if args.small || args.klein {
        cfg.set("size", json!("small"));
    } else if args.size.is_none() && mem_gb() > 0.0 && mem_gb() < 12.0 && cfg.str("size") == "standard" {
        cfg.set("size", json!("small"));
        println!("{:.0} GB of RAM: using the small models (--size standard forces the large ones).", mem_gb());
    }
    if let Some(s) = &args.size {
        cfg.set("size", json!(s));
    }
    let d = cfg.path("models");
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let mut roles = vec![models::Role::Text];
    if cfg.flag("math") {
        roles.push(models::Role::Math);
    }
    let files: Vec<(String, String, u64)> = roles.iter().filter_map(|r| models::files_for(*r, &cfg.str("size"))).flatten().collect();
    let total: u64 = files.iter().map(|f| f.2).sum();
    println!("Downloading the models ({}, {:.1} GB) to {}", cfg.str("size"), total as f64 / f64::from(1 << 30), d.display());
    let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())?;
    for (url, name, size) in files {
        download(&http, &url, &d.join(name), size).await?;
    }
    cfg.save().map_err(|e| e.to_string())?;
    println!("Done.");
    cmd_check(cfg);
    Ok(())
}

fn cmd_check(cfg: &Config) {
    let mut good = true;
    let binary = models::find_llama_server(cfg.llama_server().as_deref());
    match &binary {
        Some(b) => println!("llama-server:  {}", b.display()),
        None => println!("llama-server:  ✗ not found (install.sh builds it, or install the llama.cpp package)"),
    }
    good &= binary.is_some();
    for role in [models::Role::Text, models::Role::Math] {
        let label = if role == models::Role::Text { "Text model:" } else { "Math model:" };
        if role == models::Role::Math && !cfg.flag("math") {
            println!("Math model:    off (--no-math)");
            continue;
        }
        let there = cfg.model_paths(role).filter(|(m, p)| m.is_file() && p.is_file());
        good &= there.is_some();
        match there {
            Some((m, _)) => println!("{label}    ✓ {}", m.file_name().unwrap_or_default().to_string_lossy()),
            None => println!("{label}    ✗ missing: paigares setup"),
        }
    }
    println!("LaTeX → PDF:   {}", export::engine_name(false).unwrap_or("– no TeX found (PDF export off; .tex still works)"));
    println!("Notebooks:     {}", cfg.path("data").display());
    println!(
        "Memory:        {:.1} GB RAM, models: {}, {}",
        mem_gb(),
        cfg.str("size"),
        if cfg.flag("gpu") { "GPU when possible" } else { "CPU only" }
    );
    if cfg.flag("hub") {
        println!("Sync:          home server (devices pair with `paigares pair`)");
    }
    if !good {
        println!("\nSomething is still missing, see above.");
    }
}

// ------------------------------------------------------------------ run

/// The UI's files: --static, PAIGARES_STATIC, next to the program (static/ or ../share/paigares/static),
/// or this source tree's.
fn find_static(arg: Option<&Path>) -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut candidates: Vec<PathBuf> = vec![];
    candidates.extend(arg.map(Path::to_path_buf));
    candidates.extend(std::env::var_os("PAIGARES_STATIC").map(PathBuf::from));
    if let Some(d) = &exe_dir {
        candidates.push(d.join("static"));
        candidates.push(d.join("../share/paigares/static"));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../static"));
    candidates.into_iter().find(|c| c.join("index.html").is_file()).map_or_else(|| PathBuf::from("static"), |c| std::fs::canonicalize(&c).unwrap_or(c))
}

const BROWSERS: [&str; 9] = [
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
    "brave",
    "brave-browser",
    "microsoft-edge-stable",
    "vivaldi-stable",
    "vivaldi",
];

/// The browser profile of the app window, which keeps its size and zoom. The German version called
/// it "fenster": that one is renamed, unless a window still has it open (then it is used as it is).
fn window_profile(base: &Path) -> PathBuf {
    let (profile, old) = (base.join("window"), base.join("fenster"));
    if old.is_dir() && !profile.exists() {
        if old.join("SingletonLock").symlink_metadata().is_ok() {
            return old;
        }
        if std::fs::rename(&old, &profile).is_err() {
            return old;
        }
    }
    let _ = std::fs::create_dir_all(&profile);
    profile
}

/// An app window without browser chrome (Chromium family), else a normal browser tab.
/// PAIGARES_BROWSER picks the browser, PAIGARES_BROWSER_ARGS adds flags (e.g. --ozone-platform=x11).
fn open_window(url: &str) -> Option<std::process::Child> {
    let wanted = std::env::var("PAIGARES_BROWSER").ok();
    for name in wanted.iter().map(String::as_str).chain(BROWSERS) {
        let Some(exe) = export::which(name) else { continue };
        let profile = window_profile(&data_home());
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(format!("--app={url}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(["--class=Paigares", "--name=paigares", "--no-first-run", "--no-default-browser-check", "--ozone-platform-hint=auto"])
            .args(["--enable-features=TouchpadOverscrollHistoryNavigation", "--disable-features=Translate"])
            .args(std::env::var("PAIGARES_BROWSER_ARGS").unwrap_or_default().split_whitespace())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        return cmd.spawn().ok();
    }
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(url).spawn();
    None
}

async fn running_paigares(port: u16) -> bool {
    let Ok(http) = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(1)).build() else { return false };
    match http.get(format!("http://127.0.0.1:{port}/api/status")).send().await {
        Ok(r) => r.json::<Value>().await.is_ok_and(|v| v.get("models").is_some()),
        Err(_) => false,
    }
}

async fn cmd_run(cfg: &Config, args: &Args) -> Result<(), String> {
    let port = cfg.port("port");
    let hub = cfg.flag("hub");
    if running_paigares(port).await {
        // started a second time: just show the one that runs
        let url = format!("http://127.0.0.1:{port}/");
        println!("Paigares is already running: {url}");
        if !args.no_window
            && let Some(mut w) = open_window(&url)
        {
            let _ = w.wait();
        }
        return Ok(());
    }
    let binary = models::find_llama_server(cfg.llama_server().as_deref());
    let mut extra: Vec<String> = if cfg.flag("gpu") { vec![] } else { vec!["-ngl".into(), "0".into()] };
    extra.extend(cfg.0.get("llama_args").and_then(Value::as_array).into_iter().flatten().map(|a| a.as_str().map_or_else(|| a.to_string(), str::to_owned)));
    let logs = data_home().join("logs");
    let mut list: Vec<(&'static str, Arc<Model>)> = vec![];
    for role in [models::Role::Text, models::Role::Math] {
        if role == models::Role::Math && !cfg.flag("math") {
            continue;
        }
        let (m, p) = cfg.model_paths(role).ok_or("unknown model size")?;
        let port_key = if role == models::Role::Text { "text_port" } else { "math_port" };
        let model = Arc::new(Model::new(role, m, p, cfg.port(port_key), binary.clone(), logs.join(format!("{role}.log")), extra.clone()));
        list.push((role.as_str(), model));
    }
    for (_, m) in &list {
        let m = m.clone();
        tokio::spawn(async move { m.start().await });
    }
    let text = list.iter().find(|(r, _)| *r == "text").map(|(_, m)| m.clone()).ok_or("no text model")?;
    let math = list.iter().find(|(r, _)| *r == "math").map(|(_, m)| m.clone());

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
    let state = Arc::new(AppState {
        replica: replica.clone(),
        recognizer: Some(Arc::new(Recognizer::new(text, math))),
        models: list.clone(),
        devices,
        client,
        version: VERSION.to_owned(),
        static_dir: find_static(args.static_dir.as_deref()),
    });

    let listen = match cfg.0.get("listen").and_then(Value::as_str) {
        Some(l) => l.to_owned(),
        None if hub => format!("0.0.0.0:{port}"),
        None => format!("127.0.0.1:{port}"),
    };
    let addr: SocketAddr = listen.parse().map_err(|_| format!("not an address to listen on: {listen} (e.g. 0.0.0.0:8765)"))?;
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(_) if !hub && cfg.0.get("listen").is_none_or(Value::is_null) => {
            tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?
        }
        Err(e) => return Err(format!("cannot listen on {addr}: {e}")),
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let url = format!("http://127.0.0.1:{port}/");
    println!("Paigares is running: {url}   (notebooks in {})", replica.store.root.display());
    if hub {
        println!("  home server: devices reach it on port {port} (e.g. over Tailscale); pair one with `paigares pair`");
    }
    for (role, m) in &list {
        if matches!(m.state(), models::State::Missing | models::State::Error) {
            println!("  {role}: {}", m.detail());
        }
    }

    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, router(state)).with_graceful_shutdown(async move {
            let _ = stop_rx.await;
        })
        .await;
    });
    let window = if args.no_window || hub { None } else { open_window(&url) };
    let window_closed = async move {
        match window {
            Some(mut w) => {
                let _ = tokio::task::spawn_blocking(move || w.wait()).await;
            }
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = shutdown_signal() => {}
        () = window_closed => {}
    }
    println!("Stopping Paigares …");
    let _ = stop_tx.send(());
    let _ = tokio::time::timeout(Duration::from_secs(5), server).await;
    for (_, m) in &list {
        m.stop().await;
    }
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Ask the running home server for a pairing code.
async fn cmd_pair(cfg: &Config) -> Result<(), String> {
    let port = cfg.port("port");
    let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().map_err(|e| e.to_string())?;
    let r = http
        .post(format!("http://127.0.0.1:{port}/api/sync/codes"))
        .send()
        .await
        .map_err(|_| format!("no Paigares home server is running on port {port}: start it with `paigares --hub`"))?;
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(v["error"].as_str().unwrap_or("the server refused").to_owned());
    }
    println!("Pairing code: {}", v["code"].as_str().unwrap_or("?"));
    println!("Enter it in the app on the new device (Settings → Sync), with this server's address.");
    println!("It works once, for {} minutes.", v["minutes"].as_u64().unwrap_or(10));
    Ok(())
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let moves = move_old_folders();
    let mut cfg = Config::load();
    if cfg.follow_moves(&moves)
        && let Err(e) = cfg.save()
    {
        eprintln!("Could not update {}: {e}", config_file().display());
    }
    if let Some(p) = args.port {
        cfg.set("port", json!(p));
    }
    if let Some(d) = &args.data {
        cfg.set("data", json!(std::path::absolute(d).unwrap_or_else(|_| d.clone())));
    }
    if let Some(d) = &args.models {
        cfg.set("models", json!(std::path::absolute(d).unwrap_or_else(|_| d.clone())));
    }
    if let Some(l) = &args.llama_server {
        cfg.set("llama_server", json!(l));
    }
    if let Some(s) = &args.size {
        cfg.set("size", json!(s));
    }
    if let Some(p) = args.text_port {
        cfg.set("text_port", json!(p));
    }
    if let Some(p) = args.math_port {
        cfg.set("math_port", json!(p));
    }
    if args.small || args.klein {
        cfg.set("size", json!("small"));
    }
    if args.no_math {
        cfg.set("math", json!(false));
    }
    if args.cpu {
        cfg.set("gpu", json!(false));
    }
    if args.hub {
        cfg.set("hub", json!(true));
    }
    if let Some(l) = &args.listen {
        cfg.set("listen", json!(l));
    }
    let r = match args.command {
        Command::Run => cmd_run(&cfg, &args).await,
        Command::Setup => cmd_setup(&mut cfg, &args).await,
        Command::Check => {
            cmd_check(&cfg);
            Ok(())
        }
        Command::Pair => cmd_pair(&cfg).await,
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
