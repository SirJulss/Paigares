//! A window asks its page before it closes (issue 19): strokes whose save is tried again live only
//! in the page, and so does the one under the pen. The page answers at once, with the return value
//! of [`ASK`], whether the window may go. While it keeps the window it saves, asks the person if
//! that takes too long, and closes the window itself (`packages/ui/src/lib/closing.svelte.ts`).
//!
//! A page that hangs answers nothing, and its window can still be closed: a second request closes
//! it, and without one it closes after [`SILENT`].

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::{CloseRequestApi, Manager, Runtime, Window};

/// Fires the page's `CLOSE_EVENT`; `true` when the page keeps the window for now.
const ASK: &str = "!dispatchEvent(new Event('paigares:close', { cancelable: true }))";
/// A page that has not answered after this long hangs. It answers before it saves anything, so
/// this is not the time a save may take.
pub const SILENT: Duration = Duration::from_secs(5);
/// Two requests closer than this are one press of the person (a double click on the X).
pub const ONE_PRESS: Duration = Duration::from_millis(500);

/// What a close request leads to.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// The page is asked; the window stays until it answers.
    Ask,
    /// The page was asked a moment ago.
    Wait,
    /// The page did not answer the request before this one: the window closes without it.
    Close,
}

/// The windows whose page has been asked and has not answered, and since when.
#[derive(Default)]
pub struct Closing(Mutex<HashMap<String, Instant>>);

impl Closing {
    /// `window` is to close.
    pub fn request(&self, window: &str, now: Instant) -> Step {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match asked.get(window) {
            None => {
                asked.insert(window.to_owned(), now);
                Step::Ask
            }
            Some(since) if now.duration_since(*since) < ONE_PRESS => Step::Wait,
            Some(_) => {
                asked.remove(window);
                Step::Close
            }
        }
    }

    /// Ends the question asked at `since`. False when it is over already: answered, or given up.
    pub fn over(&self, window: &str, since: Instant) -> bool {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let open = asked.get(window) == Some(&since);
        if open {
            asked.remove(window);
        }
        open
    }
}

/// Answers a close request of `window`: it stays open until its page has answered.
pub(crate) fn requested<R: Runtime>(window: &Window<R>, api: &CloseRequestApi) {
    let now = Instant::now();
    match window.state::<Closing>().request(window.label(), now) {
        Step::Close => {}
        Step::Wait => api.prevent_close(),
        Step::Ask => {
            if ask(window, now) {
                api.prevent_close();
            } else {
                window.state::<Closing>().over(window.label(), now);
            }
        }
    }
}

/// Asks the page of `window`; false when it cannot be asked.
fn ask<R: Runtime>(window: &Window<R>, since: Instant) -> bool {
    let Some(page) = window.get_webview_window(window.label()) else {
        return false;
    };
    let close = |window: &Window<R>| {
        let _ = window.destroy();
    };
    let answering = window.clone();
    let answered = page.eval_with_callback(ASK, move |keep| {
        if answering.state::<Closing>().over(answering.label(), since) && keep != "true" {
            close(&answering);
        }
    });
    let silent = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SILENT);
        if silent.state::<Closing>().over(silent.label(), since) {
            close(&silent);
        }
    });
    answered.is_ok()
}

/// "Quit" (Cmd+Q) in Tauri's default menu ends the process and asks no window. This one closes the
/// windows as their red button does, so each of them asks its page; the app ends with the last.
#[cfg(target_os = "macos")]
pub(crate) fn quit_asks<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    use tauri::menu::{Menu, MenuItem};
    const QUIT: &str = "quit";
    builder
        .menu(|app| {
            let menu = Menu::default(app)?;
            let items = menu.items()?;
            if let Some(own) = items.first().and_then(|item| item.as_submenu()) {
                own.remove_at(own.items()?.len().saturating_sub(1))?;
                let name = format!("Quit {}", app.package_info().name);
                own.append(&MenuItem::with_id(app, QUIT, name, true, Some("Cmd+Q"))?)?;
            }
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id() == QUIT {
                for window in app.webview_windows().values() {
                    let _ = window.close();
                }
            }
        })
}
