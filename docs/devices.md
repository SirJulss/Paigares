# Reference devices

The devices R1 to R8 that budgets and acceptance runs refer to (plan, "Geräte und Rollen"). The owner decided on 13.12.2026 that there are no fixed models: Paigares has to run everywhere, and these devices are where it is measured.

## Roles

| Id | Device | Role | Tests on it | If it is missing |
| --- | --- | --- | --- | --- |
| R1 | The owner's Linux convertible with CachyOS and niri; Fedora GNOME and KDE from live USB | The main device for writing; local recognition in mode (b) | Camera latency, GTK helper, 90-minute replay, energy (RAPL), local recognition budget (rows 10 and 19) | – |
| R2 | The owner's Android phone | Reading, search, flashcards, board photos, small corrections | Start time, memory, camera round trip, finger-only tasks, battery, phone reader (row 17), board photo (row 20) | – |
| R3 | An Android tablet with an active pen | Writing on Android | Camera latency at its refresh rate, S Pen button, palm rejection, edge gestures | The owner borrows one for SP-INK-ANDROID, the M1 exit and the release |
| R4 | A 4 GB Android: an emulator on R7, plus a real 4 GB phone if there is one | Memory budget, low-memory kills, renderer loss | Nightly emulator suite (API 29 up to the current API) | Only the emulator |
| R5 | A Windows device with a pen | WebView2 with Delegated Ink Trail or `desynchronized` | Camera latency, pen buttons, forced colours | The owner borrows one for SP-INK-ANDROID and the release; in between, CI runners check that it works |
| R6 | macOS, mouse only, in CI | Build and mouse smoke test | `macos-15-intel` runner with WebdriverIO | – |
| R7 | The owner's home server, also the lab | Sync server, mode (a) worker, nightly lab | Recognition budget (row 10, assumes ≥ 8 threads), soak runs, emulators | –; with fewer than 8 threads, row 10 needs a GPU or R1 as the worker (ADR-0012) |
| R8 | An iPad with Pencil through the web UI | Browser target | Pen in Safari (SP-IPAD) | Playwright with WebKit stands in |

## Device data

`tools/devicecheck` writes these values itself on its first run on each device; the owner copies nothing by hand and only fills a cell the tool cannot read (for example the pen model). Until then the cells stay empty.

| Id | Exact model | OS and version | CPU | RAM | GPU | Refresh rate | Pen | Recorded |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R1 | | | | | | | | |
| R2 | | | | | | | | |
| R3 | | | | | | | | |
| R4 | | | | | | | | |
| R5 | | | | | | | | |
| R6 | | | | | | | | |
| R7 | | | | | | | | |
| R8 | | | | | | | | |

For R7 the tool also records whether KVM is available, which the Android emulators need.

## Where Paigares has to run

The owner's requirement of 13.12.2026:

| Platform | Versions and variants | How it is checked |
| --- | --- | --- |
| Linux | Wayland (niri, GNOME, KDE, Sway, Hyprland) and X11 | Distro containers in CI; the real app under tauri-driver in Fedora and Arch VMs in the lab; pen input on R1 (SP-PEN-LINUX covers Sway, Hyprland and X11 when the owner starts those sessions, otherwise they are tested without a pen in VMs) |
| Windows | 10 and 11 | Windows runners in CI; R5 for the pen |
| macOS | 13 and later | macOS runners in CI (R6) |
| Android | 10 and later, phones and tablets, with and without a pen | Emulators from API 29 to the current API in the lab; R2, R3, R4 |
| Browsers | Chromium, Firefox, Safari | Playwright with three engines; R8 for the iPad |

Camera latency and battery can only be measured on real hardware: always on the owner's devices, and on borrowed devices before the release.
