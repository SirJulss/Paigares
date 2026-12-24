//! The reader's child-process supervisor and its client against the binary `fake-llama-server`:
//! start, health, a streamed reading, crash and restart, the circuit breaker, pen-session
//! threads, timeouts and cleanup. This is what CI runs instead of a model.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use paigares_model::CancelToken;
use paigares_model::{Lang, RegionHash, RegionKind};
use paigares_recognize::supervisor::{ServerConfig, ServerState, Transport};
use paigares_recognize::{
    CropJob, JobEvent, JobPriority, LlamaRecognizer, RecError, Recognizer, Scheduler,
    SchedulerConfig, block_on, manifest,
};
use paigares_testkit::fake_llama::{Script, Turn, tok};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-llama-server");
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really";

struct Setup {
    dir: tempfile::TempDir,
    reader: LlamaRecognizer,
}

fn config(dir: &Path, script: &Script) -> ServerConfig {
    let model = dir.join("model.gguf");
    fs::write(&model, script.to_text()).unwrap();
    let mmproj = dir.join("mmproj.gguf");
    fs::write(&mmproj, b"x").unwrap();
    let args = manifest().default_reader().llama_args();
    let mut cfg = ServerConfig::new(PathBuf::from(FAKE), model, mmproj, args, dir.join("run"));
    cfg.cores = 8;
    cfg.start_timeout = Duration::from_secs(20);
    cfg
}

fn setup_with(script: Script, change: impl FnOnce(&mut ServerConfig)) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path(), &script);
    change(&mut cfg);
    let spec = manifest().default_reader();
    let reader = LlamaRecognizer::with_server(cfg, spec.id(), spec.prompts.clone(), false);
    Setup { dir, reader }
}

fn setup(script: Script) -> Setup {
    setup_with(script, |_| {})
}

impl Setup {
    fn log(&self) -> Vec<String> {
        let text = fs::read_to_string(self.dir.path().join("model.gguf.log")).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    fn starts(&self) -> Vec<String> {
        self.log()
            .into_iter()
            .filter(|l| l.starts_with("start "))
            .collect()
    }
}

fn job(n: u8) -> CropJob {
    let spec = manifest().default_reader();
    CropJob {
        region: RegionHash([n; 16]),
        kind: RegionKind::Line,
        lang: Lang::De,
        model: spec.id().to_string(),
        prompt: spec.prompts.version,
        png: PNG.to_vec(),
        rows: Default::default(),
    }
}

fn read(reader: &LlamaRecognizer, n: u8) -> Result<String, RecError> {
    block_on(reader.read(job(n), CancelToken::new())).map(|r| r.text)
}

fn alive(pid: u32) -> bool {
    // A child that ended but was never waited for (the forgotten reader of the orphan test)
    // still has a process entry: it counts as gone.
    #[cfg(target_os = "linux")]
    if let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) {
        return stat
            .rsplit(')')
            .next()
            .is_some_and(|rest| !rest.trim_start().starts_with('Z'));
    }
    // `kill -0` only asks whether the process exists
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn wait_gone(pid: u32) {
    let t0 = Instant::now();
    while alive(pid) {
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "process {pid} is still there"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn starts_the_server_reads_and_stops_it() {
    let turn = Turn::reply(vec![tok("Hallo "), tok("Welt").p(0.6).alt("Wald", 0.3)]);
    let s = setup(Script {
        load_ms: 1_500,
        fail_starts: 0,
        turns: vec![turn],
    });
    assert_eq!(s.reader.state(), ServerState::Stopped);
    let reading = block_on(s.reader.read(job(1), CancelToken::new())).unwrap();
    assert_eq!(reading.text, "Hallo Welt");
    assert_eq!(reading.token_conf, [99, 60]);
    assert_eq!(reading.alts[0].text, "Hallo Wald");
    assert_eq!(reading.ms, 42, "llama-server's own timings");
    assert_eq!(s.reader.state(), ServerState::Ready);
    assert_eq!(read(&s.reader, 2).unwrap(), "Hallo Welt");
    assert_eq!(
        s.reader.supervisor().starts(),
        1,
        "one server for both crops"
    );

    let log = s.log();
    let start = &s.starts()[0];
    // not in a pen session: all 8 cores; then the manifest's flags
    assert!(start.contains(" threads=8 "), "{start}");
    assert!(start.contains(" key=false "), "{start}");
    for flag in [
        "-np 1",
        "-c 4096",
        "--no-webui",
        "--poll 0",
        "--prio -1",
        "--reasoning off",
        "--cache-ram 0",
        "--image-max-tokens 1024",
    ] {
        assert!(start.contains(flag), "{flag} in {start}");
    }
    assert!(
        start.contains(&format!(
            "--host {}",
            s.dir.path().join("run/llama.sock").display()
        )),
        "{start}"
    );
    assert!(
        log.iter().any(|l| l == "health 503"),
        "waited while the model loaded: {log:?}"
    );
    assert!(
        log.iter()
            .any(|l| l.starts_with("chat 0 auth=none stream=true n_probs=true image=true"))
    );

    let pid = s.reader.supervisor().pid().unwrap();
    assert!(alive(pid));
    // nice 10 (ADR-0012): field 19 of /proc/<pid>/stat
    #[cfg(target_os = "linux")]
    {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let after_name: Vec<&str> = stat
            .rsplit(')')
            .next()
            .unwrap()
            .split_whitespace()
            .collect();
        assert_eq!(after_name[16], "10", "nice value in {stat}");
    }
    s.reader.stop();
    wait_gone(pid);
    assert_eq!(s.reader.state(), ServerState::Stopped);
    assert!(!s.dir.path().join("run/llama.sock").exists());
    // the next crop starts it again
    assert_eq!(read(&s.reader, 3).unwrap(), "Hallo Welt");
    let pid = s.reader.supervisor().pid().unwrap();
    drop(s.reader);
    wait_gone(pid);
}

/// llama-server loads its CPU backends from its own directory and from the one it runs in, so it
/// never runs in ours, which may be a folder of downloads. Paths that were relative to ours
/// still work.
#[cfg(target_os = "linux")]
#[test]
fn the_server_runs_in_the_directory_of_its_binary() {
    let here = std::env::current_dir().unwrap();
    let up: PathBuf = here.components().skip(1).map(|_| "..").collect();
    let s = setup_with(Script::new(vec![Turn::text("da")]), |cfg| {
        for path in [&mut cfg.model, &mut cfg.mmproj, &mut cfg.run_dir] {
            *path = up.join(path.strip_prefix("/").unwrap());
            assert!(path.is_relative());
        }
    });
    assert_eq!(read(&s.reader, 1).unwrap(), "da");
    let pid = s.reader.supervisor().pid().unwrap();
    let home = fs::canonicalize(Path::new(FAKE).parent().unwrap()).unwrap();
    assert_ne!(home, here);
    assert_eq!(fs::read_link(format!("/proc/{pid}/cwd")).unwrap(), home);
}

/// The server dies in the middle of a reply: that crop fails, the next one gets a new server.
#[test]
fn a_crashed_server_is_started_again() {
    let s = setup(Script::new(vec![Turn::CrashOnce, Turn::text("wieder da")]));
    let err = read(&s.reader, 1).unwrap_err();
    assert!(
        matches!(&err, RecError::Backend(m) if m.contains("connection")),
        "{err:?}"
    );
    let crashed = s.reader.supervisor().pid();
    // A process on its way out may answer once more before it is gone; like the scheduler,
    // try again.
    let mut tries = 0;
    let text = loop {
        match read(&s.reader, 1) {
            Ok(text) => break text,
            Err(e) if tries == 2 => panic!("{e:?}"),
            Err(_) => tries += 1,
        }
    };
    assert_eq!(text, "wieder da");
    assert_eq!(s.reader.supervisor().starts(), 2);
    assert_ne!(s.reader.supervisor().pid(), crashed);
    assert!(s.log().iter().any(|l| l == "crash 0"), "{:?}", s.log());
}

/// The scheduler's retries carry a crop over a crash: the server of the first try dies, the
/// retry gets a new server.
#[test]
fn a_retry_survives_a_crash() {
    // start 1 exits while starting; start 2 serves the reply
    let s = setup(Script {
        load_ms: 0,
        fail_starts: 1,
        turns: vec![Turn::text("gelesen")],
    });
    let reader = Arc::new(s.reader);
    let (tx, rx) = channel();
    let tx = std::sync::Mutex::new(tx);
    let cfg = SchedulerConfig {
        retry_base: Duration::from_millis(20),
        ..SchedulerConfig::default()
    };
    let scheduler = Scheduler::with_config(reader.clone(), cfg, move |e| {
        let _ = tx.lock().unwrap().send(e);
    });
    scheduler.submit(job(7), JobPriority::Visible);
    let mut started = 0;
    let reading = loop {
        match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
            JobEvent::Started(_) => started += 1,
            JobEvent::Read(_, reading) => break reading,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(reading.text, "gelesen");
    assert_eq!(started, 2, "one try and one retry");
    assert_eq!(reader.supervisor().starts(), 2);
}

/// Issue 143: a server that did not start four times used up the three tries of the first crop,
/// which ended as "Nicht lesbar" although nobody had looked at it.
#[test]
fn a_server_that_does_not_start_costs_no_crop_a_try() {
    let s = setup(Script {
        load_ms: 0,
        fail_starts: 4,
        turns: vec![Turn::text("eins"), Turn::text("zwei")],
    });
    let reader = Arc::new(s.reader);
    let (tx, rx) = channel();
    let tx = std::sync::Mutex::new(tx);
    let cfg = SchedulerConfig {
        retry_base: Duration::from_millis(10),
        unavailable_pause: Duration::from_millis(10),
        ..SchedulerConfig::default()
    };
    let scheduler = Scheduler::with_config(reader.clone(), cfg, move |e| {
        let _ = tx.lock().unwrap().send(e);
    });
    scheduler.submit(job(1), JobPriority::Visible);
    scheduler.submit(job(2), JobPriority::Visible);
    let mut texts = Vec::new();
    while texts.len() < 2 {
        match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
            JobEvent::Started(_) => {}
            JobEvent::Read(_, reading) => texts.push(reading.text),
            other => panic!("{other:?}"),
        }
    }
    texts.sort();
    assert_eq!(texts, ["eins", "zwei"]);
    assert_eq!(reader.supervisor().starts(), 5);
}

#[test]
fn a_server_that_never_starts_opens_the_breaker() {
    let s = setup(Script {
        load_ms: 0,
        fail_starts: 99,
        turns: vec![],
    });
    for n in 0..5 {
        let err = read(&s.reader, n).unwrap_err();
        assert!(
            matches!(&err, RecError::Unavailable(m) if m.contains("exited while starting")),
            "{err:?}"
        );
    }
    let err = read(&s.reader, 9).unwrap_err();
    assert!(
        matches!(&err, RecError::Unavailable(m) if m.contains("keeps failing")),
        "{err:?}"
    );
    assert_eq!(
        s.reader.supervisor().starts(),
        5,
        "no sixth start within the minute"
    );
    assert!(matches!(s.reader.state(), ServerState::Failed(_)));
}

#[test]
fn a_pen_session_halves_the_threads_from_the_next_crop_on() {
    let s = setup(Script::new(vec![Turn::text("a")]));
    read(&s.reader, 1).unwrap();
    let first = s.reader.supervisor().pid().unwrap();
    s.reader.pen_session(true);
    assert_eq!(
        s.reader.supervisor().pid(),
        Some(first),
        "nothing happens until a crop is read"
    );
    read(&s.reader, 2).unwrap();
    read(&s.reader, 3).unwrap();
    s.reader.pen_session(false);
    read(&s.reader, 4).unwrap();
    let threads: Vec<bool> = s
        .starts()
        .iter()
        .map(|l| l.contains(" threads=4 "))
        .collect();
    assert_eq!(
        threads,
        [false, true, false],
        "8 cores, 4 during the pen session: {:?}",
        s.starts()
    );
    wait_gone(first);
}

#[test]
fn cancelling_while_the_model_loads_keeps_the_server_for_the_next_crop() {
    let s = setup(Script {
        load_ms: 3_000,
        fail_starts: 0,
        turns: vec![Turn::text("da")],
    });
    let cancel = CancelToken::new();
    let from_outside = cancel.clone();
    let canceller = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        from_outside.cancel();
    });
    assert_eq!(
        block_on(s.reader.read(job(1), cancel)),
        Err(RecError::Cancelled)
    );
    canceller.join().unwrap();
    assert_eq!(read(&s.reader, 2).unwrap(), "da");
    assert_eq!(s.reader.supervisor().starts(), 1);
}

#[test]
fn a_hanging_server_times_out_and_the_timeout_grows() {
    let dir = tempfile::tempdir().unwrap();
    let script = Script::new(vec![Turn::text("schnell"), Turn::Hang]);
    let cfg = config(dir.path(), &script);
    let spec = manifest().default_reader();
    let reader = LlamaRecognizer::with_server(cfg, spec.id(), spec.prompts.clone(), false)
        .with_base_timeout(Duration::from_millis(250));
    let line = RegionKind::Line;
    // nothing measured yet: generous, so a slow first crop is not taken for a hung server
    assert_eq!(reader.timeout(line), Duration::from_millis(2_000));
    assert_eq!(read(&reader, 1).unwrap(), "schnell");
    // once it has read: the table's value, or three times what that took
    let measured = reader.timeout(line);
    assert!(measured >= Duration::from_millis(250) && measured < Duration::from_millis(2_000));
    let t0 = Instant::now();
    assert_eq!(read(&reader, 2), Err(RecError::Timeout));
    assert!(t0.elapsed() >= measured);
    assert!(t0.elapsed() < Duration::from_secs(15));
    assert_eq!(
        reader.timeout(line),
        (measured * 2).min(Duration::from_millis(2_000)),
        "doubled"
    );
    // the server noticed that the connection was closed
    let log_path = dir.path().join("model.gguf.log");
    let t0 = Instant::now();
    while !fs::read_to_string(&log_path)
        .unwrap_or_default()
        .contains("closed 1")
    {
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "the server never saw the close"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn over_tcp_the_key_is_in_the_environment_not_in_the_arguments() {
    let s = setup_with(Script::new(vec![Turn::text("tcp")]), |cfg| {
        cfg.transport = Transport::Tcp
    });
    assert_eq!(read(&s.reader, 1).unwrap(), "tcp");
    let start = &s.starts()[0];
    assert!(start.contains(" key=true "), "{start}");
    assert!(start.contains("--host 127.0.0.1 --port "), "{start}");
    assert!(!start.contains("--api-key"), "{start}");
    assert!(
        s.log().iter().any(|l| l.starts_with("chat 0 auth=ok")),
        "{:?}",
        s.log()
    );
}

#[test]
fn jobs_for_another_model_or_prompt_are_refused_without_a_start() {
    let s = setup(Script::new(vec![]));
    let mut other = job(1);
    other.model = "some-other-model".into();
    assert!(matches!(
        block_on(s.reader.read(other, CancelToken::new())),
        Err(RecError::Backend(_))
    ));
    let mut stale = job(1);
    stale.prompt += 1;
    assert!(matches!(
        block_on(s.reader.read(stale, CancelToken::new())),
        Err(RecError::Backend(_))
    ));
    let mut no_png = job(1);
    no_png.png = b"GIF89a".to_vec();
    assert!(matches!(
        block_on(s.reader.read(no_png, CancelToken::new())),
        Err(RecError::Backend(_))
    ));
    assert_eq!(s.reader.supervisor().starts(), 0);
    // "NONE" is the model saying that nothing readable is written
    assert_eq!(read(&s.reader, 1), Err(RecError::Unusable));
}

/// Two threads reading at once take turns on the one slot; a waiting read can be cancelled.
#[test]
fn concurrent_reads_take_turns() {
    let slow = Turn::Reply {
        tokens: vec![tok("a"), tok("b")],
        token_ms: 150,
        finish: "stop".into(),
    };
    let s = setup(Script::new(vec![slow]));
    let reader = Arc::new(s.reader);
    read(&reader, 1).unwrap();
    let first = {
        let reader = reader.clone();
        thread::spawn(move || read(&reader, 2))
    };
    thread::sleep(Duration::from_millis(50));
    let cancel = CancelToken::new();
    cancel.cancel();
    // the slot is taken, and this job is cancelled: it never reaches the server
    assert_eq!(
        block_on(reader.read(job(3), cancel)),
        Err(RecError::Cancelled)
    );
    assert_eq!(read(&reader, 4).unwrap(), "ab");
    assert_eq!(first.join().unwrap().unwrap(), "ab");
    let log = fs::read_to_string(s.dir.path().join("model.gguf.log")).unwrap();
    let events: Vec<&str> = log
        .lines()
        .filter(|l| l.starts_with("chat") || l.starts_with("done"))
        .map(|l| &l[..6])
        .collect();
    assert_eq!(
        events,
        ["chat 0", "done 0", "chat 1", "done 1", "chat 2", "done 2"],
        "one after the other"
    );
}

/// A server that is alive but never answers is killed once even the longest timeout passed,
/// and the next crop gets a new one.
#[test]
fn a_stuck_server_is_restarted() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path(), &Script::new(vec![Turn::Hang]));
    let spec = manifest().default_reader();
    // nothing measured yet, so the first crop already gets the longest timeout: 8 x 60 ms
    let reader = LlamaRecognizer::with_server(cfg, spec.id(), spec.prompts.clone(), false)
        .with_base_timeout(Duration::from_millis(60));
    assert_eq!(read(&reader, 1), Err(RecError::Timeout));
    let stuck = reader.supervisor().pid();
    assert_eq!(stuck, None, "the stuck server was killed");
    assert_eq!(read(&reader, 2), Err(RecError::Timeout));
    assert_eq!(
        reader.supervisor().starts(),
        2,
        "a new server for the next crop"
    );
}

/// A server that has run longer than the start timeout and misses one health check after a
/// broken reply is waited for, not killed.
#[test]
fn an_old_server_that_misses_one_health_check_is_kept() {
    let s = setup_with(Script::new(vec![Turn::text("da")]), |cfg| {
        cfg.start_timeout = Duration::from_secs(4);
    });
    read(&s.reader, 1).unwrap();
    let pid = s.reader.supervisor().pid().unwrap();
    thread::sleep(Duration::from_millis(4_100));
    let signal = |name: &str| {
        let ok = std::process::Command::new("kill")
            .args([name, &pid.to_string()])
            .status()
            .unwrap();
        assert!(ok.success());
    };
    // frozen: the next health check runs into its 2 s limit
    signal("-STOP");
    s.reader.supervisor().suspect();
    let thaw = thread::spawn(move || {
        thread::sleep(Duration::from_millis(2_500));
        let _ = std::process::Command::new("kill")
            .args(["-CONT", &pid.to_string()])
            .status();
    });
    assert_eq!(read(&s.reader, 2).unwrap(), "da");
    thaw.join().unwrap();
    assert_eq!(s.reader.supervisor().pid(), Some(pid));
    assert_eq!(s.reader.supervisor().starts(), 1);
}

/// Issue 122: a server that keeps failing said `off`, like the choice "Aus". One failure is a
/// hiccup; from the second in a row on the state says how it fails, also while the next try
/// starts, until a crop is read.
#[test]
fn the_reader_status_says_that_the_server_keeps_failing() {
    use paigares_model::reading::{ReaderFailure, ReaderStatus};
    let s = setup(Script {
        load_ms: 0,
        fail_starts: 2,
        turns: vec![Turn::text("x")],
    });
    let ready = ReaderStatus::Ready {
        model: manifest().default_reader().id().to_string(),
        server: false,
    };
    read(&s.reader, 1).unwrap_err();
    assert_eq!(s.reader.reader_status(), ready, "the retry may cure it");
    read(&s.reader, 1).unwrap_err();
    let failing = ReaderStatus::Failing {
        reason: ReaderFailure::Exit { code: 3 },
    };
    assert_eq!(s.reader.reader_status(), failing);
    assert_eq!(read(&s.reader, 1).unwrap(), "x");
    assert_eq!(s.reader.reader_status(), ready);
}

/// A server that comes up and dies with every crop is failing too: that it starts says nothing.
#[test]
fn a_server_that_dies_with_every_crop_keeps_failing() {
    use paigares_model::reading::{ReaderFailure, ReaderStatus};
    let s = setup(Script::new(vec![Turn::Crash]));
    for _ in 0..4 {
        read(&s.reader, 1).unwrap_err();
    }
    let failing = ReaderStatus::Failing {
        reason: ReaderFailure::Exit { code: 9 },
    };
    assert_eq!(s.reader.reader_status(), failing);
}

/// The program was removed while the app ran.
#[test]
fn the_reader_status_says_that_the_server_is_missing() {
    use paigares_model::reading::ReaderStatus;
    let s = setup_with(Script::new(vec![Turn::text("x")]), |cfg| {
        cfg.binary = PathBuf::from("/nowhere/llama-server");
    });
    assert_eq!(s.reader.reader_status(), ReaderStatus::NoRuntime);
}

#[test]
fn the_reader_status_follows_files_and_server() {
    use paigares_model::reading::ReaderStatus;
    let s = setup(Script::new(vec![Turn::text("x")]));
    let model = manifest().default_reader().id().to_string();
    let ready = ReaderStatus::Ready {
        model: model.clone(),
        server: false,
    };
    assert_eq!(
        s.reader.reader_status(),
        ready,
        "files there; the server starts with the first crop"
    );
    read(&s.reader, 1).unwrap();
    assert_eq!(s.reader.reader_status(), ready);
    fs::remove_file(s.dir.path().join("mmproj.gguf")).unwrap();
    assert_eq!(
        s.reader.reader_status(),
        ReaderStatus::NoModel {
            model,
            size: 0,
            error: None
        }
    );
    s.reader.stop();
    // without its files the reader is not available, and that is not the crop's fault
    assert!(matches!(read(&s.reader, 2), Err(RecError::Unavailable(_))));
}

/// A server left behind by a killed app is stopped before a new one starts.
#[cfg(target_os = "linux")]
#[test]
fn an_orphaned_server_is_reaped() {
    let dir = tempfile::tempdir().unwrap();
    let script = Script::new(vec![Turn::text("x")]);
    let spec = manifest().default_reader();
    let first = LlamaRecognizer::with_server(
        config(dir.path(), &script),
        spec.id(),
        spec.prompts.clone(),
        false,
    );
    read(&first, 1).unwrap();
    let orphan = first.supervisor().pid().unwrap();
    // the app "dies" without stopping its child
    std::mem::forget(first);
    assert!(alive(orphan));
    let second = LlamaRecognizer::with_server(
        config(dir.path(), &script),
        spec.id(),
        spec.prompts.clone(),
        false,
    );
    read(&second, 2).unwrap();
    wait_gone(orphan);
    assert_ne!(second.supervisor().pid(), Some(orphan));
}
