---
name: schoenheit
description: Beauty review of the Paigares interface. Takes screenshots on phone, tablet and desktop, measures them, and has the independent schoenheitsbewerter agent rate minimalism, overall impression and practicality, always asking "Ist zu viel auf dem Bildschirm?". Use after UI changes, before committing UI work, or when the user asks for a Schönheitsbewertung or how a screen looks.
argument-hint: "[screen ...] (home, notebook, menu, pen; default all)"
---

# Schönheitsbewertung

1. Make sure a Paigares server is running with a few notebooks in it.
   - If none is running, start one with an empty data folder: `target/release/paigares --no-window --data <scratch>/beauty-data --port 8795` (after `cargo build --release`).
   - Fill it with `node tools/screenshots.mjs http://127.0.0.1:8795 <scratch>/beauty-readme <slides.pdf>`. The README images it writes go to the scratch folder, not to `docs/`.
2. Take the screens: `node tools/beauty-shots.mjs http://127.0.0.1:8795 <scratch>/beauty $ARGUMENTS`.
3. Let the rater judge them without your own opinion in the prompt.
   - Spawn the `schoenheitsbewerter` agent with the folder path, and nothing else beyond which change was just made.
   - If that agent type is not available yet (agents load at session start), spawn a general-purpose agent. Its prompt is the body of `.claude/agents/schoenheitsbewerter.md`, followed by the folder path.
4. Give the user the report as it came back, in German, with the five most important changes on top. Don't soften the verdict on "Ist zu viel auf dem Bildschirm?".
5. Stop the server if you started it.
