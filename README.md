# Kladde

Ein Notizbuch für den Stift, das aus deiner Handschrift LaTeX macht. Du schreibst wie auf Papier.
Kladde erkennt nebenher Überschriften, Aufzählungen, Formeln, Tabellen und Automaten und setzt
daraus ein LaTeX-Dokument zusammen. Die Handschrift bleibt dabei immer gespeichert: Die
Erkennung ist eine Lesart deiner Seiten, kein Ersatz für sie.

Alles läuft auf deinem Rechner. Es gibt kein Konto und keine Cloud, und nach der Einrichtung
braucht Kladde kein Internet.

## Was Kladde kann

**Schreiben**
- Füller, Kugelschreiber, Bleistift und Textmarker, jeweils mit Farbe und Strichstärke.
  Der Füller reagiert auf Druck.
- Radierer für ganze Striche oder punktgenau. Das Radier-Ende oder die Seitentaste des Stifts
  radiert direkt. Durchkritzeln löscht ebenfalls.
- Lasso: Auswahl verschieben, an den Ecken skalieren, umfärben, kopieren, ausschneiden,
  duplizieren, auf eine andere Seite ziehen.
- Zoomen und Verschieben mit zwei Fingern, mit zwei Fingern tippen macht rückgängig, mit
  drei wiederholt. Die Hand darf auf dem Bildschirm liegen.
- Vorlagen kariert, liniert, gepunktet und blanko. Seiten im Format DIN A4 oder endlos:
  Eine endlose Seite wächst nach rechts und unten mit, solange du schreibst.
- Hell und dunkel, oder wie das System eingestellt ist.

**Verwalten**
- Beliebig viele Notizbücher mit beliebig vielen Seiten. Seitenübersicht zum Springen und
  Umsortieren.
- Speichert von selbst, nach jeder Änderung. Nur geänderte Seiten werden geschrieben, dicke
  Notizbücher speichern also genauso schnell wie dünne.
- PDF-Import: Vorlesungsfolien oder Übungsblätter als Seiten einfügen und darauf schreiben.
  Was du auf PDF-Seiten schreibst, landet nicht im LaTeX.
- Suche über Handschrift und importierte PDFs, in einem Notizbuch oder in allen.
  Sie verzeiht Tippfehler und Umlaute („Atomaten“ findet „Automaten“).
- Export als LaTeX (`.tex` und gesetztes PDF) und als Handschrift-PDF, das genau so aussieht
  wie deine Seiten.

**Erkennen**
- Text und Formeln liest je ein kleines Bildmodell (Qwen3-VL-2B und Uni-MuMER), das
  lokal über llama.cpp läuft. Das passiert im Hintergrund, während du weiterschreibst.
- Die Struktur kommt aus der Anordnung auf dem Blatt: Unterstrichenes wird Überschrift,
  Linienraster werden Tabellen (booktabs), Kreise mit Pfeilen werden Automaten (TikZ),
  ein Kasten um einen Satz wird umrahmt, „Def.“, „Satz“, „Beweis“ und Co. werden Umgebungen.
- Jede Lesung lässt sich am Rand antippen und korrigieren. Die Korrektur bleibt, bis du den
  Absatz neu schreibst.
- Bleistift und Textmarker sind nur für dich und tauchen im LaTeX nicht auf.
- Optional ein Pixel-Look für die Formeln mit [MinecrafTeX](https://github.com/ChattelionLuo/MinecrafTeX).

## Installation

Getestet unter Linux. Du brauchst Python 3.10 oder neuer und einen Chromium-Browser
(Chromium, Chrome, Brave, Edge oder Vivaldi) für das App-Fenster. Den Rest erledigt das
Installationsskript:

```bash
git clone https://github.com/SirJulss/kladde.git
```

```bash
cd kladde && ./install.sh
```

Das Skript erkennt Arch (auch CachyOS), Fedora und Debian/Ubuntu und

1. installiert die Pakete: Python, Compiler, Vulkan-Header, TeX Live (deutsch, TikZ, LuaLaTeX)
   und Chromium, falls kein Chromium-Browser da ist,
2. baut `llama-server` aus llama.cpp, mit Vulkan, wenn die Grafikkarte es kann, sonst nur für
   die CPU,
3. lädt die beiden Modelle (etwa 5 GB, mit `--klein` etwa 3 GB),
4. legt `kladde` in `~/.local/bin` und einen Eintrag ins App-Menü.

Es fragt vor jedem Schritt, der etwas installiert. Optionen:

| Option | Wirkung |
|---|---|
| `--yes` | nicht nachfragen |
| `--klein` | kleinere Modelle (~3 GB statt ~5 GB), etwas ungenauer |
| `--cpu` | Grafikkarte nicht benutzen |
| `--no-tex` | kein TeX Live (dann gibt es kein gesetztes PDF, LaTeX-Quelltext schon) |
| `--no-packages` | keine Systempakete anfassen |
| `--no-models` | Modelle später mit `kladde setup` laden |
| `--uninstall` | Programm, Modelle und Menüeintrag entfernen; deine Notizbücher bleiben |

Ohne das Skript geht es auch von Hand: `llama-server` irgendwo hinlegen, dann

```bash
python3 kladde.py setup --llama-server /pfad/zu/llama-server
```

```bash
python3 kladde.py
```

`kladde check` zeigt, was gefunden wurde und was fehlt.

## Starten

`kladde` im Terminal oder „Kladde“ im App-Menü. Es öffnet sich ein eigenes Fenster. Ein zweiter
Start holt das laufende Fenster nach vorn, statt Kladde doppelt zu starten.

| Befehl | Wirkung |
|---|---|
| `kladde` | Kladde im eigenen Fenster |
| `kladde --no-window` | nur den Server, dann `http://127.0.0.1:8765` im Browser öffnen |
| `kladde --no-math` | ohne Formelmodell, spart etwa 2,5 GB Arbeitsspeicher |
| `kladde --data ORDNER` | Notizbücher woanders ablegen |
| `kladde check` | Einrichtung prüfen |

Die Einstellungen liegen in `~/.config/kladde/config.json`, Programm und Modelle in
`~/.local/share/kladde/`.

## Bedienung

Ein Stift schreibt, ein Finger schiebt das Blatt. Wer mit dem Finger schreiben will, stellt
das in den Einstellungen um (Zahnrad oben rechts, „Dieser Rechner“).

Ein Tipp auf das aktive Werkzeug öffnet alle Farben und Stärken. Rechts daneben zeigt die
Vorschau, was Kladde gelesen hat; der Knopf mit dem Pfeil blendet sie aus, dann gehört der
ganze Bildschirm dem Blatt.

**Tastatur**

| Taste | Wirkung |
|---|---|
| `P` `M` `B` `E` `L` | Füller, Marker, Bleistift, Radierer, Lasso |
| `Strg+Z`, `Strg+Y` | rückgängig, wiederholen |
| `Strg+C`, `Strg+X`, `Strg+V`, `Strg+D` | Auswahl kopieren, ausschneiden, einfügen, duplizieren |
| `Entf` | Auswahl löschen |
| `Strg+F` | suchen |
| `Strg+Plus`, `Strg+Minus`, `Strg+0` | zoomen, Seitenbreite |
| `Strg+.` | Vorschau ein/aus |
| `Bild↑`, `Bild↓` | blättern |
| `Esc` | Auswahl aufheben, Fenster schließen |

**So liest Kladde deine Seiten.** Die Startseite zeigt das als Spickzettel. Kurz: Überschriften
unterstreichen oder größer schreiben, Aufzählungen mit Punkt, Strich, „1.“ oder „a)“,
Tabellen als Linienraster (mit oder ohne Rahmen), Automaten als Kreise mit Pfeilen
(Doppelkreis = Endzustand, Pfeil von außen = Start). Code, Formeln und Freihandskizzen
stellst du am Rand des Absatzes um, wenn Kladde sie falsch einordnet.

## Deine Daten

Jedes Notizbuch ist ein Ordner in `~/Kladde`:

```
~/Kladde/<name>/notebook.json             Titel, Einstellungen, Reihenfolge der Seiten
~/Kladde/<name>/pages/<seite>.json        eine Datei pro Seite: alle Striche, Lesungen, Korrekturen
~/Kladde/<name>/pages/.geloescht/         gelöschte Seiten, zum Wiederherstellen
~/Kladde/<name>/files/<hash>.pdf          importierte PDFs
~/Kladde/<name>/<name>.tex, <name>.pdf    LaTeX-Export
~/Kladde/<name>/<name>-handschrift.pdf    Handschrift-Export
```

Jeder Strich ist eine Liste von Punkten mit Druck und Zeit, im JSON lesbar. Damit kannst du
deine Seiten später mit einem besseren Modell neu lesen lassen. Sichern heißt: den Ordner
`~/Kladde` kopieren. Dateien werden atomar geschrieben, ein Absturz mitten im Speichern
hinterlässt keine halbe Datei.

## Stift unter Linux

Kladde nimmt den Stift über Pointer Events des Browsers. Unter Wayland (niri, GNOME, KDE)
liefert Chromium Druck und Radier-Ende, wenn der Compositor das Tablet-Protokoll kann; das
können alle drei. Falls der Stift trotzdem nur wie eine Maus wirkt (kein Druck, Hand löst
Striche aus), hilft oft X11 über XWayland:

```bash
KLADDE_BROWSER_ARGS=--ozone-platform=x11 kladde
```

Einen bestimmten Browser wählst du mit `KLADDE_BROWSER=brave` (oder einem anderen Namen).

## Wenn etwas nicht geht

- **Es wird nichts erkannt.** `kladde check` sagt, ob `llama-server` und die Modelle gefunden
  werden. Die Protokolle der Modelle liegen in `~/.local/share/kladde/logs/`.
- **Die Erkennung ist langsam.** Ohne Grafikkarte braucht die erste Seite eine Weile, danach
  liest Kladde nur noch, was sich geändert hat. `--klein` oder `--no-math` entlasten
  schwache Rechner.
- **Kein PDF aus dem LaTeX.** TeX Live fehlt oder ein Paket fehlt; die Meldung steht im
  PDF-Reiter. Der LaTeX-Quelltext ist trotzdem da.
- **Verschlüsselte PDFs** lassen sich importieren und beschreiben. Im Handschrift-PDF werden sie
  als Bild eingebettet, weil sich verschlüsselte Seiten nicht übernehmen lassen.

## Entwicklung

Kein Build-Schritt: Der Server ist reines Python ohne Abhängigkeiten (`kladde.py`, `server/`),
die Oberfläche einfaches JavaScript (`static/`).

```bash
node --test tests/*.test.mjs
```

```bash
python3 -m unittest discover -s tests -p 'test_*.py'
```

`tools/e2e.mjs` fährt die ganze App mit Playwright durch (synthetische Handschrift aus
Hershey-Schriften, echte Modelle):

```bash
node tools/e2e.mjs http://127.0.0.1:8765 /tmp/kladde-e2e
```

## Lizenz

MIT, siehe [LICENSE](LICENSE). Mitgelieferte Fremdkomponenten und die Modelle haben eigene
Lizenzen, siehe [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
