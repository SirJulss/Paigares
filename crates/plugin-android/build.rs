// Generates the plugin's permission files. The Kotlin sources (android/) and their commands come
// with spikes SP-INK-ANDROID, SP-RENDERER and SP-LLAMA-ANDROID; then this adds `.android_path`.
const COMMANDS: &[&str] = &[];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
