//! On R1 (Intel Iris Xe, WebKitGTK 2.54.4, niri) WebKitGTK's painting on the GPU drew the
//! editor's page in shifted and doubled pieces as soon as a canvas changed (14 December 2026).
//! The app has WebKitGTK paint on the CPU, while the GPU still composites, unless the
//! environment already chose.

use std::ffi::OsString;

use paigares_app_lib::{DATA_DIR_ENV, WEBKIT_CPU_PAINTING_ENV, webkit_env_defaults};

#[test]
fn webkit_paints_on_the_cpu_unless_the_environment_chose() {
    assert_eq!(WEBKIT_CPU_PAINTING_ENV, "WEBKIT_SKIA_ENABLE_CPU_RENDERING");
    assert_eq!(
        webkit_env_defaults(|_| None),
        vec![(WEBKIT_CPU_PAINTING_ENV, OsString::from("1"))]
    );

    // A person who wants the GPU to paint keeps it: WebKitGTK reads "0" as "off".
    let gpu = |name: &str| (name == WEBKIT_CPU_PAINTING_ENV).then(|| OsString::from("0"));
    assert!(webkit_env_defaults(gpu).is_empty());

    // Other variables, the DMA-BUF switch among them, do not matter.
    let other =
        |name: &str| (name == "WEBKIT_DISABLE_DMABUF_RENDERER").then(|| OsString::from("1"));
    assert_eq!(
        webkit_env_defaults(other),
        vec![(WEBKIT_CPU_PAINTING_ENV, OsString::from("1"))]
    );
}

/// A test run on the owner's computer wrote into the installed app's WebKit storage, because
/// `PAIGARES_DATA_DIR` moved only the library (14 December 2026).
#[test]
fn a_data_directory_takes_webkits_storage_along() {
    let dir = std::env::temp_dir().join("paigares-env-test");
    let named = dir.clone();
    let set = webkit_env_defaults(move |name| {
        (name == DATA_DIR_ENV).then(|| named.clone().into_os_string())
    });
    assert!(set.contains(&("XDG_DATA_HOME", dir.join("webkit-data").into_os_string())));
    assert!(set.contains(&("XDG_CACHE_HOME", dir.join("webkit-cache").into_os_string())));

    // An empty value counts as unset, as for the library.
    let empty = |name: &str| (name == DATA_DIR_ENV).then(OsString::new);
    assert!(
        webkit_env_defaults(empty)
            .iter()
            .all(|(name, _)| !name.starts_with("XDG_"))
    );
}
