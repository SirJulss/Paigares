// Generates the plugin's permission files, one per command.
const COMMANDS: &[&str] = &["subscribe", "unsubscribe", "status", "now", "set_enabled"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
