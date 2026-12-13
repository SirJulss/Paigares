// Generates the plugin's permission files. The commands arrive with the helper (SP-PEN-LINUX).
const COMMANDS: &[&str] = &[];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
