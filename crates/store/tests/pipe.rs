//! Opening files of a backup: a pipe or a link swapped in after a look is refused, never
//! waited on or followed. In its own test binary, because it starts `mkfifo` processes, and a
//! child process holds the database locks of other tests for a moment.

#![cfg(unix)]

use std::fs;
use std::io;

use paigares_store::backup::hash_file;

/// Review finding S4: a pipe swapped in between the look and the open blocked the open
/// forever; it is refused now, and so is a link.
#[test]
fn a_pipe_swapped_in_never_blocks() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("blob");
    fs::write(&path, b"bytes").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let swapper = {
        let (stop, dir, path) = (stop.clone(), dir.path().to_path_buf(), path.clone());
        std::thread::spawn(move || {
            let mut n = 0u64;
            while !stop.load(Ordering::SeqCst) {
                let next = dir.join(format!("next-{n}"));
                if n.is_multiple_of(2) {
                    let ok = std::process::Command::new("mkfifo")
                        .arg(&next)
                        .status()
                        .unwrap()
                        .success();
                    assert!(ok);
                } else {
                    fs::write(&next, b"bytes").unwrap();
                }
                fs::rename(&next, &path).unwrap();
                n += 1;
            }
        })
    };
    let (tx, rx) = mpsc::channel();
    {
        let path = path.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(2) {
                let r = hash_file(&path);
                if let Err(e) = &r {
                    assert_eq!(e.kind(), io::ErrorKind::InvalidInput, "{e}");
                }
            }
            let _ = tx.send(());
        });
    }
    let finished = rx.recv_timeout(Duration::from_secs(10)).is_ok();
    stop.store(true, Ordering::SeqCst);
    swapper.join().unwrap();
    // A reader stuck on a pipe stays stuck; the test fails without waiting for it.
    assert!(finished, "hashing blocked on a pipe");
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(dir.path().join("none"), &link).unwrap();
    assert_eq!(
        hash_file(&link).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
}
