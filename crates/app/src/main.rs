// No extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    paigares_app_lib::prepare_webkit_env();
    paigares_app_lib::run();
}
