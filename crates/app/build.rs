fn main() {
    // The app's own commands; capabilities/default.json grants them to the main window.
    let manifest =
        tauri_build::AppManifest::new().commands(&["call", "call_bin", "subscribe", "unsubscribe"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("tauri build");
}
