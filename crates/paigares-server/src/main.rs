//! paigares: handwritten notes -> LaTeX.
//!
//!     paigares            starts Paigares in its own window
//!     paigares setup      downloads the recognition models (once, ~5 GB; --small: ~3 GB)
//!     paigares check      shows what was found and what is missing
//!     paigares --hub      runs as the home server other devices sync with
//!     paigares pair       shows a code to pair a device with the running home server
//!     paigares devices    lists the devices and browsers paired with it
//!     paigares remove X   removes device number X, or the browser with id X

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use paigares_server::export;
use paigares_server::launch::{self, Config, Paths, mem_gb, running_paigares};
use paigares_server::models;
use serde_json::{Value, json};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Command {
    Run,
    Setup,
    Check,
    Pair,
    Devices,
    Remove,
}

#[derive(Parser, Debug)]
#[command(name = "paigares", version, about = "Handwriting → LaTeX, locally.")]
struct Args {
    #[arg(value_enum, default_value = "run")]
    command: Command,
    /// for remove: a device number or a browser id (see `paigares devices`)
    #[arg(hide = true)]
    target: Option<String>,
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
    /// with --hub: run the models there too, for devices without them, and allow writing in a
    /// browser (without it the server only keeps the notebooks and shows them)
    #[arg(long)]
    ai: bool,
    /// with --hub: no models, only sync and the read-only pages
    #[arg(long, conflicts_with = "ai")]
    no_ai: bool,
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
        let ai = if cfg.flag("ai") { "reads handwriting for the devices" } else { "sync only, no models (--ai adds them)" };
        println!("Sync:          home server, {ai}; devices pair with `paigares pair`");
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
fn open_window(url: &str, data_home: &Path) -> Option<std::process::Child> {
    let wanted = std::env::var("PAIGARES_BROWSER").ok();
    for name in wanted.iter().map(String::as_str).chain(BROWSERS) {
        let Some(exe) = export::which(name) else { continue };
        let profile = window_profile(data_home);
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

async fn cmd_run(cfg: &Config, args: &Args) -> Result<(), String> {
    let port = cfg.port("port");
    let hub = cfg.flag("hub");
    if running_paigares(port).await {
        // started a second time: just show the one that runs
        let url = format!("http://127.0.0.1:{port}/");
        println!("Paigares is already running: {url}");
        if !args.no_window
            && let Some(mut w) = open_window(&url, &cfg.paths.data_home)
        {
            let _ = w.wait();
        }
        return Ok(());
    }
    let running = launch::start(cfg, find_static(args.static_dir.as_deref()), VERSION).await?;
    let url = running.url.clone();
    println!("Paigares is running: {url}   (notebooks in {})", running.data.display());
    if hub {
        let port = running.port;
        println!("  home server: devices reach it on port {port} (e.g. over Tailscale); pair one with `paigares pair`");
        if running.ai {
            println!("  it reads handwriting for the devices, and its pages can be written on in a browser");
        } else {
            println!("  it keeps the notebooks and shows them (read only); --ai adds the models");
        }
    }
    for (role, m) in &running.models {
        if matches!(m.state(), models::State::Missing | models::State::Error) {
            println!("  {role}: {}", m.detail());
        }
    }
    let window = if args.no_window || hub { None } else { open_window(&url, &cfg.paths.data_home) };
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
    running.stop().await;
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

/// Ask the running home server which devices and browsers are paired.
async fn cmd_devices(cfg: &Config) -> Result<(), String> {
    let v = home_server(cfg, reqwest::Method::GET, "/api/sync/devices").await?;
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let (devices, browsers) = (list("devices"), list("browsers"));
    if devices.is_empty() && browsers.is_empty() {
        println!("Nothing paired yet: `paigares pair` shows a code.");
    }
    for d in devices {
        println!("device {:>3}  {:<28} seen {}", d["device"], d["name"].as_str().unwrap_or(""), d["seen"].as_str().unwrap_or(""));
    }
    for b in browsers {
        println!("browser {}  {:<26} seen {}", b["id"].as_str().unwrap_or(""), b["name"].as_str().unwrap_or(""), b["seen"].as_str().unwrap_or(""));
    }
    Ok(())
}

/// Remove a device (by its number) or a browser (by its id) from the running home server.
async fn cmd_remove(cfg: &Config, target: Option<&str>) -> Result<(), String> {
    let t = target.ok_or("which one? `paigares remove 3` for device 3, or a browser's id; `paigares devices` lists them")?;
    let path = if t.bytes().all(|b| b.is_ascii_digit()) { format!("/api/sync/devices/{t}") } else { format!("/api/sync/browsers/{t}") };
    home_server(cfg, reqwest::Method::DELETE, &path).await?;
    println!("Removed {t}. It can sync again only after pairing anew.");
    Ok(())
}

/// A request to the home server running on this computer.
async fn home_server(cfg: &Config, method: reqwest::Method, path: &str) -> Result<Value, String> {
    let port = cfg.port("port");
    let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().map_err(|e| e.to_string())?;
    let r = http
        .request(method, format!("http://127.0.0.1:{port}{path}"))
        .send()
        .await
        .map_err(|_| format!("no Paigares home server is running on port {port}: start it with `paigares --hub`"))?;
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(v["error"].as_str().unwrap_or("the server refused").to_owned());
    }
    Ok(v)
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let paths = Paths::desktop();
    let moves = launch::move_old_folders(&paths);
    let mut cfg = Config::load(paths);
    if cfg.follow_moves(&moves)
        && let Err(e) = cfg.save()
    {
        eprintln!("Could not update {}: {e}", cfg.paths.config_file.display());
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
    if args.ai {
        cfg.set("ai", json!(true));
    }
    if args.no_ai {
        cfg.set("ai", json!(false));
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
        Command::Devices => cmd_devices(&cfg).await,
        Command::Remove => cmd_remove(&cfg, args.target.as_deref()).await,
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
