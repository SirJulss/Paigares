fn main() {
    // the UI is built into the app (src/lib.rs): rebuild when it changes
    println!("cargo:rerun-if-changed=../../static");
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&["open_external"])))
        .expect("tauri build");
}
