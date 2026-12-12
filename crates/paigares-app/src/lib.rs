//! Paigares as an app: the same server as the `paigares` command runs inside it, on this device
//! only (127.0.0.1), and the window shows its pages. The notebooks stay on the device and sync with
//! the home server once the device is paired (Settings, Sync).
//!
//! On a computer the app uses the same folders as the command (~/Paigares, ~/.config/paigares);
//! if a Paigares already runs there, the window shows that one. On a phone everything lives in the
//! app's own folder, and handwriting is read and LaTeX typeset by the home server.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use include_dir::{Dir, DirEntry, File, include_dir};
use paigares_server::launch::{self, Config, Paths, Running};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

/// The pen UI, built into the app.
static UI: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../static");

/// The server this app started (None: another Paigares on this computer was already running).
struct Server(Mutex<Option<Running>>);

fn ui_files<'a>(d: &'a Dir<'a>, out: &mut Vec<&'a File<'a>>) {
    for e in d.entries() {
        match e {
            DirEntry::Dir(d) => ui_files(d, out),
            DirEntry::File(f) => out.push(f),
        }
    }
}

/// The server serves the UI from a folder: the built-in files are written to `base`/ui/<hash> once
/// per version of them, and older versions removed.
fn unpack_ui(base: &Path) -> std::io::Result<PathBuf> {
    let mut all = vec![];
    ui_files(&UI, &mut all);
    let mut h = Sha256::new();
    for f in &all {
        h.update(f.path().to_string_lossy().as_bytes());
        h.update([0]);
        h.update(f.contents());
    }
    let root = base.join("ui");
    let dir = root.join(&hex::encode(h.finalize())[..16]);
    if dir.join("index.html").is_file() {
        return Ok(dir);
    }
    let tmp = root.join(format!(".unpacking-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    for f in &all {
        let p = tmp.join(f.path());
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(&p, f.contents())?;
    }
    if let Err(e) = fs::rename(&tmp, &dir) {
        let _ = fs::remove_dir_all(&tmp);
        if !dir.join("index.html").is_file() {
            return Err(e);
        }
    }
    for e in fs::read_dir(&root)?.flatten() {
        if e.path() != dir && !e.file_name().to_string_lossy().starts_with(".unpacking") {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    Ok(dir)
}

/// Load the settings, start the server (unless one runs already) -> the address of its pages.
fn start(app: &tauri::App) -> Result<Url, String> {
    let paths = if cfg!(mobile) {
        Paths::under(&app.path().app_data_dir().map_err(|e| e.to_string())?)
    } else {
        Paths::desktop()
    };
    #[cfg(desktop)]
    let moves = launch::move_old_folders(&paths);
    let mut cfg = Config::load(paths);
    #[cfg(desktop)]
    if cfg.follow_moves(&moves) {
        let _ = cfg.save();
    }
    // the app is a device; a home server runs as `paigares --hub` or in Docker
    cfg.set("hub", false.into());
    let port = cfg.port("port");
    let ui = unpack_ui(&cfg.paths.data_home).map_err(|e| format!("{}: {e}", cfg.paths.data_home.display()))?;
    let running = tauri::async_runtime::block_on(async {
        if cfg!(desktop) && launch::running_paigares(port).await {
            return Ok(None);
        }
        launch::start(&cfg, ui, env!("CARGO_PKG_VERSION")).await.map(Some)
    })?;
    let url = running.as_ref().map_or_else(|| format!("http://127.0.0.1:{port}/"), |r| r.url.clone());
    app.manage(Server(Mutex::new(running)));
    Url::parse(&format!("{url}?shell=app")).map_err(|e| e.to_string())
}

/// Open a link or a file of the notebook outside the app: in the browser, the PDF viewer, …
#[tauri::command]
fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    let u = Url::parse(&url).map_err(|e| e.to_string())?;
    if !matches!(u.scheme(), "http" | "https" | "mailto") {
        return Err(format!("not opened: {}", u.scheme()));
    }
    app.opener().open_url(u.as_str(), None::<&str>).map_err(|e| e.to_string())
}

/// A free name for `name` in `dir`: name.pdf, name (2).pdf, …
#[cfg(desktop)]
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    let (stem, ext) = (p.file_stem().map_or_else(|| "download".into(), |s| s.to_string_lossy().into_owned()), p.extension().map(|e| e.to_string_lossy().into_owned()));
    (1..1000)
        .map(|i| {
            let n = if i == 1 { stem.clone() } else { format!("{stem} ({i})") };
            dir.join(match &ext {
                Some(e) => format!("{n}.{e}"),
                None => n,
            })
        })
        .find(|c| !c.exists())
        .unwrap_or_else(|| dir.join(name))
}

fn window(app: &tauri::App, url: WebviewUrl, init: Option<String>) -> tauri::Result<()> {
    let mut b = WebviewWindowBuilder::new(app, "main", url);
    if let Some(js) = init {
        b = b.initialization_script(js);
    }
    #[cfg(desktop)]
    {
        let opener = app.handle().clone();
        b = b
            .title("Paigares")
            .inner_size(1280.0, 860.0)
            .min_inner_size(360.0, 480.0)
            // links that would open a new window go to the browser
            .on_new_window(move |url, _| {
                let _ = opener.opener().open_url(url.as_str(), None::<&str>);
                tauri::webview::NewWindowResponse::Deny
            })
            // downloads go to the Downloads folder and are opened from there
            .on_download(|webview, event| {
                match event {
                    tauri::webview::DownloadEvent::Requested { url, destination } => {
                        let dir = webview.app_handle().path().download_dir().unwrap_or_else(|_| launch::home());
                        let suggested = destination.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty());
                        let from_url = url.path_segments().and_then(|mut s| s.next_back().map(str::to_owned)).filter(|n| n.contains('.'));
                        let name = suggested.or(from_url).unwrap_or_else(|| "download".into());
                        *destination = free_name(&dir, &name);
                    }
                    tauri::webview::DownloadEvent::Finished { path: Some(p), success: true, .. } => {
                        let _ = webview.app_handle().opener().open_path(p.display().to_string(), None::<&str>);
                    }
                    _ => {}
                }
                true
            });
    }
    b.build().map(|_| ())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![open_external])
        .setup(|app| {
            // logging out or `kill`: quit properly, so the models are stopped too
            #[cfg(all(desktop, unix))]
            {
                let h = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let Ok(mut term) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) else { return };
                    tokio::select! {
                        _ = tokio::signal::ctrl_c() => {}
                        _ = term.recv() => {}
                    }
                    h.exit(0);
                });
            }
            match start(app) {
                Ok(url) => window(app, WebviewUrl::External(url), None)?,
                Err(why) => {
                    eprintln!("Paigares could not start: {why}");
                    let js = format!("window.__WHY__ = {};", serde_json::to_string(&why).unwrap_or_default());
                    window(app, WebviewUrl::App("index.html".into()), Some(js))?;
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Paigares: the window could not be made")
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(server) = app.try_state::<Server>()
                && let Some(running) = server.0.lock().unwrap_or_else(|e| e.into_inner()).take()
            {
                tauri::async_runtime::block_on(running.stop());
            }
        });
}
