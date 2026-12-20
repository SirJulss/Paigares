//! `fake-llama-server`: takes the arguments the reader's supervisor gives llama-server and
//! behaves as the script in the "model" file says (`paigares_testkit::fake_llama`). It appends
//! what happens to `<model>.log`, where a test reads it.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::exit;

use paigares_testkit::fake_llama::{Listener, Script, serve};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let Some(model) = value("-m").map(PathBuf::from) else {
        eprintln!("fake-llama-server: no -m");
        exit(2);
    };
    let log_path = PathBuf::from(format!("{}.log", model.display()));
    let log = move |line: String| {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = writeln!(f, "{line}");
        }
    };
    let script = match fs::read_to_string(&model)
        .map_err(|e| e.to_string())
        .and_then(|t| Script::parse(&t))
    {
        Ok(script) => script,
        Err(e) => {
            eprintln!("fake-llama-server: {e}");
            exit(2);
        }
    };
    // how often this "model" was started, across processes
    let counter = PathBuf::from(format!("{}.starts", model.display()));
    let starts: u32 = fs::read_to_string(&counter)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let _ = fs::write(&counter, (starts + 1).to_string());
    let threads = value("-t").unwrap_or_default();
    let key = std::env::var("LLAMA_API_KEY").ok();
    log(format!(
        "start {} pid={} threads={threads} key={} args={}",
        starts + 1,
        std::process::id(),
        key.is_some(),
        args.join(" ")
    ));
    if starts < script.fail_starts {
        log(format!("exit {}", starts + 1));
        exit(3);
    }
    let host = value("--host").unwrap_or_else(|| "127.0.0.1".into());
    let listener = if host.contains('/') {
        #[cfg(unix)]
        {
            Listener::Unix(
                std::os::unix::net::UnixListener::bind(&host).expect("the socket path is free"),
            )
        }
        #[cfg(not(unix))]
        {
            eprintln!("fake-llama-server: no unix sockets here");
            exit(2);
        }
    } else {
        let port: u16 = value("--port").and_then(|p| p.parse().ok()).unwrap_or(8080);
        Listener::Tcp(TcpListener::bind((host.as_str(), port)).expect("the port is free"))
    };
    serve(listener, script, starts + 1, key, log, || exit(9));
}
