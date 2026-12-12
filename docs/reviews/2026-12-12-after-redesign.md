# Schönheitsbewertung: nach dem Umbau

12.12.2026, drei Durchgänge des Schönheitsbewerters (`.claude/agents/schoenheitsbewerter.md`) nach
der Ausgangslage in `2026-12-12-baseline.md`.

**Grundlage:**
- Im letzten Satz 44 Screenshots, aufgenommen mit `tools/beauty-shots.mjs` auf phone 412×915,
  tablet-upright 800×1280, tablet-lying 1280×800 und desktop 1920×1080.
- Bildschirme: home, notebook, menu, pen, pencil, notebook-settings, trash, settings, help, dazu
  home und notebook im Dunkelmodus.

## Ergebnis des dritten Durchgangs

| Bildschirm | Zu viel? | Minimalismus | Gesamtwirkung | Praktikabilität |
|---|---|---|---|---|
| home | Nein | 8 | 7–9 | 8 |
| notebook | Nein | 8–9 | 8–9 | 8 |
| pen | Nein | 8 | 8 | 8 |
| menu · phone | Nein | 6 | 6 | 5 |
| menu · tablet, desktop | Nein | 7 | 6–7 | 7–8 |
| notebook-settings | Nein | 8 | 7 | 8 |
| trash | Nein | 8 | 7 | 7 |
| settings | Nein | 8 | 8 | 8 |
| help | Nein | 7 | 7 | 7–8 |

In der Ausgangslage stand überall „Ja“. Das Menü auf dem Handy hatte Praktikabilität 1, das Heft
auf dem Handy 2.

**Harte Messwerte (alle Viewports):**
- Nichts scrollt seitlich, keine Leiste läuft über, keine Fehler auf der Seite.
- Alle Ziele auf Touch-Geräten sind mindestens 44 × 44 px. Die Ausnahme sind die Randmarken: Sie
  haben auf Touch-Geräten eine unsichtbare Fläche von 44 px.
- Alle Bedienelemente haben Namen.

## Nach dem dritten Durchgang behoben (noch nicht neu bewertet)

Diese Befunde des dritten Durchgangs sind umgesetzt:
- **Bleistift auf dem Handy:** Ein aktiver Bleistift oder ein aktives Lasso erscheint markiert in der
  Leiste. Füller und Bleistift haben verschiedene Symbole (Feder und Stift).
- **Menü auf dem Handy:**
  - Seitenwechsel, Suche, LaTeX-Seite, die Wahl Preview · LaTeX source · PDF sowie Bleistift und
    Lasso bleiben unten im Blatt angeheftet, nur der Rest darüber scrollt.
  - „Notebook settings…“ und „Insert PDF pages“ stehen wieder nebeneinander.
- **Karten:** Auf dem Handy sind sie kompakt, auf dem Tablet steht die Datumszeile unten auf einer
  Linie.
- **Wahl der Seite:** „Show“ ist eine Auswahl mit Zustand. Der Schalter daneben heißt „Hide / Show
  the LaTeX side“.
- **Papierkorb:** Er kann endgültig löschen, mit Rückfrage. Der Hinweis auf den Ordner ist weg.

## Offen

- Die Zustände beim Koppeln (koppelt gerade, Fehler, gekoppelt) und eine leere Startseite sind
  nicht im Satz. Dafür braucht der Lauf einen zweiten Server.
- Auf dem Handy gibt es auf der Startseite keine Suche.
- Auf Tablets und dem Desktop ist Text unter 12 px übrig: die Zweitzeilen der Checkboxen und die
  Abschnittsüberschriften der Menüs.
