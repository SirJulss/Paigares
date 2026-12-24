//! `paigares-next --samples FILE.zip [--course NAME]`: writes handwriting samples for measuring
//! the reader (`paigares_core::Core::samples`) and ends, without a window. A command and not a
//! button: it is for a test, and the person who runs it decides who gets the file.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use paigares_core::{Core, SampleCounts};
use paigares_model::{CoreRole, ErrorCode};

const USAGE: &str = "usage: paigares-next --samples FILE.zip [--course NAME]";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    file: PathBuf,
    course: Option<String>,
}

/// `None` when the arguments do not start with `--samples` and the app starts as ever.
fn asked(mut args: impl Iterator<Item = OsString>) -> Option<Result<Asked, String>> {
    if args.next()? != "--samples" {
        return None;
    }
    let usage = || Err(USAGE.to_owned());
    let Some(file) = args.next().filter(|f| !f.is_empty()) else {
        return Some(usage());
    };
    let course = match (args.next(), args.next(), args.next()) {
        (None, ..) => None,
        (Some(flag), Some(name), None) if flag == "--course" => match name.into_string() {
            Ok(name) => Some(name),
            Err(_) => return Some(usage()),
        },
        _ => return Some(usage()),
    };
    Some(Ok(Asked {
        file: file.into(),
        course,
    }))
}

/// The platform's data directory of the app `id`, as Tauri answers it in `app_data_dir`.
fn platform_dir(id: &str) -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").filter(|h| !h.is_empty());
    let base = if cfg!(target_os = "macos") {
        PathBuf::from(home()?).join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| Some(PathBuf::from(home()?).join(".local/share")))?
    };
    Some(base.join(id))
}

/// Writes the samples of the library in `dir`.
fn write(dir: &Path, asked: &Asked) -> Result<SampleCounts, String> {
    // Opening would make an empty library where there is none.
    if !dir.join(paigares_core::DATABASE_FILE).is_file() {
        return Err(format!("there are no notes in {}", dir.display()));
    }
    let core = Core::open(CoreRole::Device, dir)
        .map_err(|e| format!("could not open the notes; close Paigares first ({e})"))?;
    let course = asked.course.as_deref();
    let (zip, counts) = core.samples(course).map_err(|e| match course {
        Some(name) if e.code == ErrorCode::NotFound => format!("there is no course \"{name}\""),
        _ => e.to_string(),
    })?;
    if counts.items == 0 {
        return Err(match course {
            Some(name) => format!("nothing is written in \"{name}\" yet"),
            None => "no line is confirmed or corrected yet; name a course with --course to get \
                     all of it"
                .to_owned(),
        });
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    // Handwriting is private: only its owner may read the file.
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&asked.file)
        .and_then(|mut f| f.write_all(&zip).and_then(|()| f.sync_all()))
        .map_err(|e| format!("could not write {}: {e}", asked.file.display()))?;
    Ok(counts)
}

/// Runs the command when the arguments ask for it; the exit code, or `None` to start the app.
pub fn run_if_asked() -> Option<i32> {
    let done = asked(std::env::args_os().skip(1))?.and_then(|asked| {
        let dir = match crate::data_dir_override(std::env::var_os(crate::DATA_DIR_ENV)) {
            Some(dir) => dir,
            None => platform_dir(&crate::context().config().identifier)
                .map(|dir| crate::library_dir(dir, cfg!(dev)))
                .ok_or("HOME is not set")?,
        };
        write(&dir, &asked).map(|counts| (asked.file, counts))
    });
    Some(match done {
        Ok((file, n)) => {
            println!(
                "{}: lines {}, confirmed or corrected {}, pages {}",
                file.display(),
                n.items,
                n.checked,
                n.pages
            );
            println!("Nothing was sent anywhere. The file holds what you wrote.");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(args: &[&str]) -> Option<Result<Asked, String>> {
        asked(args.iter().map(OsString::from))
    }

    #[test]
    fn only_the_samples_flag_keeps_the_app_from_starting() {
        assert!(of(&[]).is_none());
        // A deep link is how the desktop starts the app.
        assert!(of(&["paigares://pair?code=x"]).is_none());
        assert!(of(&["x.pdf", "--samples", "a.zip"]).is_none());
        let file = PathBuf::from("a.zip");
        assert_eq!(
            of(&["--samples", "a.zip"]),
            Some(Ok(Asked {
                file: file.clone(),
                course: None
            }))
        );
        assert_eq!(
            of(&["--samples", "a.zip", "--course", "Schriftproben"]),
            Some(Ok(Asked {
                file,
                course: Some("Schriftproben".into())
            }))
        );
        for wrong in [
            &["--samples"][..],
            &["--samples", "a.zip", "--course"],
            &["--samples", "a.zip", "b.zip"],
            &["--samples", "a.zip", "--course", "x", "y"],
        ] {
            assert_eq!(of(wrong), Some(Err(USAGE.to_owned())), "{wrong:?}");
        }
    }

    #[test]
    fn a_folder_without_notes_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let asked = Asked {
            file: dir.path().join("a.zip"),
            course: None,
        };
        let library = dir.path().join("library");
        assert!(write(&library, &asked).unwrap_err().contains("no notes"));
        assert!(!library.exists() && !asked.file.exists());
        // Notes, but nothing checked: no file, and the reason names the way out.
        drop(Core::open(CoreRole::Device, &library).unwrap());
        assert!(write(&library, &asked).unwrap_err().contains("--course"));
        assert!(!asked.file.exists());
    }
}
