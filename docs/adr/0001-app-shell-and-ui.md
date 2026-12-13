# ADR-0001: App shell and UI

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Paigares runs on Linux (Wayland and X11), Windows 10 and 11, macOS 13 and later, Android 10 and later on phones and tablets, and in browsers through the home server's web UI. 0.3 already used Tauri 2, but with a static JavaScript UI whose `app.js` grew to 1,668 lines of global state. The owner fixed Tauri as the shell, and one UI should serve the apps and the browsers.

## Decision

- **Shell:** Tauri 2.13.1 (wry 0.58.2) on Linux, Windows, macOS and Android. The Tauri crate `crates/app` stays at most 1,000 lines and holds no business logic.
- **UI:** one Svelte 5.60.2 app in TypeScript 6.0.3 (pinned), built with Vite 8.4.2 in `packages/ui`. Every app embeds it, and the home server serves the same build to browsers. An own history router and runes for state; no SvelteKit and no server-side rendering.
- The UI reaches the core only through the typed `Backend` interface (ADR-0007).
- Android minSdk 29 (Android 10), which gesture-exclusion rects need.
- Tauri plugins: dialog, fs, clipboard-manager, single-instance, deep-link, opener. No shell plugin and no localhost plugin.

## Options considered

- **Tauri 2 with one web UI** (chosen): Rust core in-process, small installers, Kotlin plugins on Android.
- **Electron:** larger installers, no Rust core in-process, no Android.
- **Flutter:** the closest open-source peer (Saber) is GPL-3.0, and the web UI would need a second stack.
- **Tauri 3 with CEF:** not stable yet; it stays the last fallback of SP-PEN-LINUX (ADR-0002).

## Consequences

- One UI build serves apps and browsers; the web UI needs no second implementation.
- Linux depends on WebKitGTK, which drops pen pressure and the eraser. ADR-0002 adds a GTK helper; SP-PEN-LINUX decides whether it is enough.
- Android depends on the system WebView and wry; renderer crashes need ADR-0023.
- macOS gets mouse input only in v1 (R6, tested in CI).
- Version pins live in the plan's stack table. Raising one goes through Dependabot and CI; raising Loro also needs the doc-zoo test (ADR-0006).

## Links

- [Plan: Architektur (stack table)](../plan.md)
- [Architecture §1, §2, §14](../design/architecture.md)
- [Research: stack](../design/research/stack.md)
