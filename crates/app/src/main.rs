// No extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // SAFETY: the first statement of `main`, before Tauri, GTK, WebKit or any other thread starts.
    #[cfg(target_os = "linux")]
    #[allow(unsafe_code)]
    unsafe {
        paigares_app_lib::prepare_webkit_env();
    }
    paigares_app_lib::run();
}
