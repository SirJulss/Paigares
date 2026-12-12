//! Compile the exported .tex to PDF with whatever TeX is installed: latexmk, pdflatex or tectonic.
//! With the pixel font (MinecrafTeX) it needs LuaLaTeX.
//!
//! Ported from server/export.py.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

pub const ENGINES: [&str; 4] = ["latexmk", "pdflatex", "lualatex", "tectonic"];
/// compile_pdf's time limit in Python.
pub const TIMEOUT: Duration = Duration::from_secs(240);

/// Python's shutil.which: the first executable `name` on PATH.
/// On Windows also `name`.exe and the other endings in PATHEXT.
pub fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') || name.contains(std::path::MAIN_SEPARATOR) {
        let p = PathBuf::from(name);
        return is_executable(&p).then_some(p);
    }
    // no PATH at all: the system's default, as Python takes it from confstr("CS_PATH")
    let path = std::env::var_os("PATH").unwrap_or_else(|| "/bin:/usr/bin".into());
    if path.is_empty() {
        return None;
    }
    let names = exe_names(name);
    std::env::split_paths(&path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| is_executable(p))
}

#[cfg(windows)]
fn exe_names(name: &str) -> Vec<String> {
    if Path::new(name).extension().is_some() {
        return vec![name.to_owned()];
    }
    let ext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    ext.split(';').filter(|e| !e.is_empty()).map(|e| format!("{name}{}", e.to_ascii_lowercase())).collect()
}

#[cfg(not(windows))]
fn exe_names(name: &str) -> Vec<String> {
    vec![name.to_owned()]
}

/// There, not a folder, and executable for us (os.access(p, X_OK)).
#[cfg(unix)]
pub(crate) fn is_executable(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return false };
    // SAFETY: access() only reads the NUL-terminated path it is given.
    p.exists() && !p.is_dir() && unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
}

/// There and not a folder (Windows has no executable bit).
#[cfg(not(unix))]
pub(crate) fn is_executable(p: &Path) -> bool {
    p.is_file()
}

/// Where each TeX program is (None: not installed).
pub fn engines() -> HashMap<&'static str, Option<PathBuf>> {
    ENGINES.iter().map(|name| (*name, which(name))).collect()
}

/// The program compile_pdf would use; lua: the document needs LuaLaTeX.
pub fn engine_name(lua: bool) -> Option<&'static str> {
    let e = engines();
    let has = |name: &str| e.get(name).is_some_and(Option::is_some);
    if lua {
        return has("lualatex").then_some("lualatex");
    }
    ["latexmk", "pdflatex", "tectonic"].into_iter().find(|name| has(name) && (*name != "latexmk" || has("pdflatex")))
}

/// The MinecrafTeX package and fonts, under the web UI's static folder.
pub fn pixel_dir(static_dir: &Path) -> PathBuf {
    static_dir.join("vendor").join("minecraftex")
}

/// What has to go next to a .tex that uses the pixel font (app.py's pixel_files): its .sty files,
/// then its .ttf files, each sorted. Nothing for other documents.
pub fn pixel_files(tex: &str, static_dir: &Path) -> Vec<PathBuf> {
    if !tex.contains("{minecraftex}") {
        return Vec::new();
    }
    let dir = pixel_dir(static_dir);
    let mut out = ending_in(&dir, ".sty");
    out.extend(ending_in(&dir, ".ttf"));
    out
}

/// The files in dir whose names end in suffix, sorted (Path.glob("*.sty")).
fn ending_in(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(suffix))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

/// Build in a scratch folder (no aux files next to the notes), copy the PDF back on success.
/// -> {ok, engine, pdf} or {ok: false, engine, log}; without any TeX {ok: false, log}.
///
/// The build runs as a task of its own: like the Python, it finishes and writes the PDF even when
/// whoever asked for it is gone (a closed connection).
pub async fn compile_pdf(tex_path: &Path, lua: bool, static_dir: &Path, timeout: Duration) -> Value {
    let Some(name) = engine_name(lua) else {
        return json!({"ok": false, "log": "No LaTeX found. Install TeX Live (see README) or tectonic."});
    };
    let (tex_path, static_dir) = (tex_path.to_path_buf(), static_dir.to_path_buf());
    let job = tokio::spawn(async move { build(name, &tex_path, lua, &static_dir, timeout).await });
    match job.await {
        Ok(Ok(v)) => v,
        // Python lets file errors escape (a 500 for the UI); here they are the log, like a TeX error
        Ok(Err(e)) => json!({"ok": false, "engine": name, "log": e.to_string()}),
        Err(e) => json!({"ok": false, "engine": name, "log": e.to_string()}),
    }
}

async fn build(name: &'static str, tex_path: &Path, lua: bool, static_dir: &Path, timeout: Duration) -> io::Result<Value> {
    let tmp = tempfile::Builder::new().prefix("paigares-").tempdir()?;
    let dir = tmp.path();
    tokio::fs::copy(tex_path, dir.join("doc.tex")).await?;
    if lua {
        // MinecrafTeX: its package and fonts go next to the document (fontpath=./)
        let pix = pixel_dir(static_dir);
        for extra in ending_in(&pix, ".sty").into_iter().chain(ending_in(&pix, ".ttf")) {
            tokio::fs::copy(&extra, dir.join(extra.file_name().unwrap_or_default())).await?;
        }
    }
    let base = ["-interaction=nonstopmode", "-halt-on-error", "-no-shell-escape"];
    let cmd: Vec<String> = match name {
        "latexmk" => {
            let pdflatex = format!("-pdflatex=pdflatex {} %O %S", base.join(" "));
            ["latexmk", "-pdf", "-quiet", &pdflatex, "doc.tex"].map(String::from).to_vec()
        }
        "tectonic" => ["tectonic", "--keep-logs", "doc.tex"].map(String::from).to_vec(),
        engine => [engine].into_iter().chain(base).chain(["doc.tex"]).map(String::from).collect(),
    };
    let Some((exit_ok, out)) = run(&cmd, dir, timeout).await? else {
        let log = format!("{name} gave up after {:.0} s.", timeout.as_secs_f64());
        return Ok(json!({"ok": false, "engine": name, "log": log}));
    };
    let ok = exit_ok && dir.join("doc.pdf").is_file();
    let log_file = dir.join("doc.log");
    let log = if log_file.is_file() { String::from_utf8_lossy(&tokio::fs::read(&log_file).await?).into_owned() } else { out };
    if !ok {
        return Ok(json!({"ok": false, "engine": name, "log": error_excerpt(&log, 14)}));
    }
    let pdf = tex_path.with_extension("pdf");
    tokio::fs::copy(dir.join("doc.pdf"), &pdf).await?;
    Ok(json!({"ok": true, "engine": name, "pdf": pdf.to_string_lossy()}))
}

/// Run a program in dir -> (exit code 0, its stdout then stderr), or None when it ran out of time.
/// Then it is killed together with what it started (latexmk runs pdflatex), so nothing keeps
/// working on a folder that is about to be removed.
async fn run(cmd: &[String], dir: &Path, timeout: Duration) -> io::Result<Option<(bool, String)>> {
    let mut child = tokio::process::Command::new(&cmd[0]);
    child
        .args(&cmd[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    child.process_group(0);
    let mut child = child.kill_on_drop(true).spawn()?;
    let pid = child.id();
    let mut so = child.stdout.take().ok_or_else(|| io::Error::other("no stdout"))?;
    let mut se = child.stderr.take().ok_or_else(|| io::Error::other("no stderr"))?;
    let done = tokio::time::timeout(timeout, async {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let (status, a, b) = tokio::join!(child.wait(), so.read_to_end(&mut out), se.read_to_end(&mut err));
        let (status, ..) = (status?, a?, b?);
        out.extend(err);
        Ok::<_, io::Error>((status.success(), String::from_utf8_lossy(&out).into_owned()))
    })
    .await;
    match done {
        Ok(r) => r.map(Some),
        Err(_) => {
            #[cfg(unix)]
            if let Some(pid) = pid {
                // SAFETY: killpg() has no memory effects; the group is the one our child leads.
                unsafe {
                    libc::killpg(pid as libc::pid_t, libc::SIGKILL);
                }
            }
            #[cfg(not(unix))]
            let _ = pid;
            let _ = child.kill().await;
            Ok(None)
        }
    }
}

/// Python's str.splitlines(): every line break Python knows, no empty last line.
fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&s[start..i]);
            start = i + c.len_utf8();
            if c == '\r' && chars.peek().is_some_and(|(_, n)| *n == '\n') {
                chars.next();
                start += 1;
            }
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// The first LaTeX error and the lines after it, or the end of the log.
pub fn error_excerpt(log: &str, lines: usize) -> String {
    let ls = splitlines(log);
    if let Some(i) = ls.iter().position(|l| l.starts_with('!')) {
        return ls[i..(i + lines).min(ls.len())].join("\n");
    }
    // ls[-lines:]; for 0 that is the whole log in Python
    let from = if lines == 0 { 0 } else { ls.len().saturating_sub(lines) };
    ls[from..].join("\n")
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn excerpts() {
        let log = "This is pdfTeX\r\n(doc.tex\n! Undefined control sequence.\nl.1 \\undefinedcmd\n\nmore";
        assert_eq!(error_excerpt(log, 14), "! Undefined control sequence.\nl.1 \\undefinedcmd\n\nmore");
        assert_eq!(error_excerpt(log, 2), "! Undefined control sequence.\nl.1 \\undefinedcmd");
        assert_eq!(error_excerpt("a\nb\nc\n", 2), "b\nc");
        assert_eq!(error_excerpt("a\nb\nc", 0), "a\nb\nc", "ls[-0:] is all of it");
        assert_eq!(error_excerpt("", 14), "");
        assert_eq!(splitlines("a\r\rb\x0cc\u{2028}d\n"), ["a", "", "b", "c", "d"]);
        assert_eq!(format!("{:.0}", 2.5f64), "2", "half to even, as Python formats");
    }

    #[test]
    fn finds_programs() {
        assert!(which("sh").is_some_and(|p| p.is_absolute()));
        assert_eq!(which("no-such-program-paigares"), None);
        assert_eq!(which("/bin/sh"), Some(PathBuf::from("/bin/sh")));
        assert_eq!(which("/etc/passwd"), None, "not executable");
        let e = engines();
        assert_eq!(e.len(), 4);
        match engine_name(false) {
            Some("latexmk") => assert!(e["pdflatex"].is_some(), "latexmk only with pdflatex"),
            Some(other) => assert!(e[other].is_some()),
            None => assert!(e["pdflatex"].is_none() && e["tectonic"].is_none()),
        }
        assert_eq!(engine_name(true).is_some(), e["lualatex"].is_some());
    }

    #[test]
    fn pixel_files_for_minecraftex_only() {
        let st = tempfile::tempdir().unwrap();
        let pix = pixel_dir(st.path());
        std::fs::create_dir_all(pix.join("d.sty")).unwrap();
        for f in ["b.sty", "c.ttf", "a.sty", "x.txt", "a.ttf"] {
            std::fs::write(pix.join(f), b"x").unwrap();
        }
        assert_eq!(pixel_files("\\documentclass{article}", st.path()), Vec::<PathBuf>::new());
        let names: Vec<PathBuf> = ["a.sty", "b.sty", "a.ttf", "c.ttf"].iter().map(|f| pix.join(f)).collect();
        assert_eq!(pixel_files("\\usepackage{minecraftex}", st.path()), names);
        assert_eq!(pix, st.path().join("vendor/minecraftex"));
    }

    /// The run is killed after the time limit, with the processes it started.
    #[tokio::test]
    async fn time_limit_kills_the_group() {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("pid");
        let cmd = ["sh", "-c", &format!("sleep 30 & echo $! > {pidfile:?}; wait")].map(String::from);
        let t0 = Instant::now();
        let r = run(&cmd, dir.path(), Duration::from_millis(500)).await.unwrap();
        assert_eq!(r, None);
        assert!(t0.elapsed() < Duration::from_secs(5));
        let grandchild: i32 = std::fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        // gone, or a zombie waiting for init to collect it
        let stat = std::fs::read_to_string(format!("/proc/{grandchild}/stat")).unwrap_or_default();
        let state = stat.rsplit(')').next().and_then(|r| r.split_whitespace().next());
        assert!(matches!(state, None | Some("Z")), "sleep was killed too: {stat}");
        let r = run(&["sh", "-c", "echo out; echo err >&2; exit 2"].map(String::from), dir.path(), TIMEOUT).await;
        assert_eq!(r.unwrap(), Some((false, "out\nerr\n".into())));
    }

    /// ServerTest.test_pdf, without the HTTP around it.
    #[tokio::test]
    async fn pdf() {
        if engine_name(false).is_none() {
            eprintln!("no TeX installed: skipped");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let tex = dir.path().join("notes.tex");
        std::fs::write(&tex, "\\documentclass{article}\\begin{document}Hello $x^2$\\end{document}\n").unwrap();
        let r = compile_pdf(&tex, false, dir.path(), TIMEOUT).await;
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["pdf"], dir.path().join("notes.pdf").to_string_lossy().as_ref());
        assert!(std::fs::read(dir.path().join("notes.pdf")).unwrap().starts_with(b"%PDF"));
        std::fs::write(&tex, "\\documentclass{article}\\begin{document}\\undefinedcmd\\end{document}").unwrap();
        let r = compile_pdf(&tex, false, dir.path(), TIMEOUT).await;
        assert_eq!((r["ok"].as_bool(), r.get("pdf")), (Some(false), None));
        assert!(r["log"].as_str().unwrap().contains("Undefined control sequence"), "{r}");
        assert_eq!(r["engine"], engine_name(false).unwrap());
        let r = compile_pdf(&dir.path().join("gone.tex"), false, dir.path(), TIMEOUT).await;
        assert_eq!(r["ok"], false);
    }
}
