// No extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Writes a file and ends, without a window: before anything of the app starts.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Some(end) = paigares_app_lib::samples::run_if_asked() {
        std::process::exit(end);
    }
    // SAFETY: before Tauri, GTK, WebKit or any other thread starts.
    #[cfg(target_os = "linux")]
    #[allow(unsafe_code)]
    unsafe {
        paigares_app_lib::prepare_webkit_env();
    }
    #[cfg(target_os = "linux")]
    if gtk::init().is_err() {
        eprintln!("{}", paigares_app_lib::NO_SCREEN);
        std::process::exit(1);
    }
    paigares_app_lib::run();
}
