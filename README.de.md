# Paigares

[English](README.md)

Paigares ist ein Notizbuch für Informatik-Vorlesungen samt Mathe, gebaut für den Stift. Du schreibst wie auf Papier, und Paigares speichert jeden Strich mit seiner Zeit. Aus der Handschrift entsteht eine Reinschrift in LaTeX mit Formeln, Tabellen, Diagrammen und Code; die Tinte bleibt das Original. Jede App arbeitet ohne Server, unter Linux, Windows, macOS und Android. Ein Heimserver, den du selbst betreibst, synchronisiert deine Geräte über Tailscale oder WireGuard und liest auf Wunsch die Handschrift mit offenen Modellen, nie über einen Cloud-Dienst.

## Stand

Pre-Alpha: das Gerüst eines Neubaus von Paigares 0.3 nach festem Plan; noch ist nichts davon bereit für die Vorlesung. Der Neubau erscheint in Releases: eine zuverlässige Basis 0.4 am 1. Januar 2027, danach alle ein bis zwei Wochen ein Update bis 1.0 Ende März 2027. Bis 1.0 installiert er sich als „Paigares Next“ neben Paigares 0.3, das auf dem Branch `v0.3` bleibt. Testversionen gibt es als CI-Artefakte des Workflows „Test builds“.

## Heimserver

Der Server läuft in Docker in einem von zwei Modi. In Modus (a) übernimmt er alles: Er synchronisiert, liefert die Web-Oberfläche zum Bearbeiten und liest die Handschrift mit llama.cpp. In Modus (b) synchronisiert er nur und liefert die Web-Oberfläche zum Ansehen, während jedes Gerät seine Handschrift selbst liest.

Zum Einrichten kopierst du `deploy/.env.example` nach `deploy/.env` und startest `deploy/compose.yaml`.

## Aus dem Quellcode bauen

Du brauchst rustup (es installiert die Rust-Version aus `rust-toolchain.toml`), Node 22 mit pnpm und für die Desktop-App die [Voraussetzungen von Tauri](https://v2.tauri.app/start/prerequisites/), unter Linux WebKitGTK 4.1.

```sh
git clone https://github.com/SirJulss/paigares.git
cd paigares

cargo test                      # der Rust-Workspace
cargo xtask themes --check      # Theme-Tokens und Kontrast-Gate
pnpm install
pnpm run build                  # die Svelte-Oberfläche und ihre Pakete
pnpm run test

# der Server, auf einem Loopback-Port statt seines Unix-Sockets, mit seinen Daten in target/
PAIGARES_SERVER_DATA_DIR=target/server-data cargo run -p paigares-server -- serve --listen 127.0.0.1:8795

# die App: erst der Dev-Server der Oberfläche, dann die Tauri-Hülle in einem zweiten Terminal
pnpm --filter @paigares/ui dev
cargo run -p paigares-app
```

## Plan und Entwürfe

- `docs/plan.md`: der Plan für 1.0. Wo Dokumente sich widersprechen, gilt er.
- `docs/design/`: die Entwürfe zu Architektur, Oberfläche, Prozess und Produkt sowie zwei Gegenprüfungen.
- `docs/adr/`: die Architekturentscheidungen.
- `.github/CONTRIBUTING.md` und `CLAUDE.md`: wie die Arbeit an diesem Repository abläuft.

## Lizenz

Paigares steht unter der MIT-Lizenz, siehe [LICENSE](LICENSE). Mitgelieferte Abhängigkeiten haben freizügige Lizenzen, bis auf wenige benannte Ausnahmen unter MPL-2.0; `deny.toml` nennt die erlaubten Lizenzen und jede Ausnahme. Ausnahmen, über die noch nicht entschieden ist, gelangen in kein Release.
