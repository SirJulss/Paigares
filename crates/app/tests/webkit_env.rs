//! On R1 (Intel Iris Xe, WebKitGTK 2.54.4, niri) WebKitGTK's painting on the GPU drew the
//! editor's page in shifted and doubled pieces as soon as a canvas changed (14 December 2026).
//! The app has WebKitGTK paint on the CPU, while the GPU still composites, unless the
//! environment already chose.

use std::ffi::OsString;

use paigares_app_lib::{WEBKIT_CPU_PAINTING_ENV, webkit_env_defaults};

#[test]
fn webkit_paints_on_the_cpu_unless_the_environment_chose() {
    assert_eq!(WEBKIT_CPU_PAINTING_ENV, "WEBKIT_SKIA_ENABLE_CPU_RENDERING");
    assert_eq!(
        webkit_env_defaults(|_| None),
        vec![(WEBKIT_CPU_PAINTING_ENV, "1")]
    );

    // A person who wants the GPU to paint keeps it: WebKitGTK reads "0" as "off".
    let gpu = |name: &str| (name == WEBKIT_CPU_PAINTING_ENV).then(|| OsString::from("0"));
    assert!(webkit_env_defaults(gpu).is_empty());

    // Other variables, the DMA-BUF switch among them, do not matter.
    let other =
        |name: &str| (name == "WEBKIT_DISABLE_DMABUF_RENDERER").then(|| OsString::from("1"));
    assert_eq!(
        webkit_env_defaults(other),
        vec![(WEBKIT_CPU_PAINTING_ENV, "1")]
    );
}
