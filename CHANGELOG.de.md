# Änderungen

Wichtige Änderungen an Paigares, neueste zuerst: die deutsche Fassung von `CHANGELOG.md`, mit denselben Versionen und Abschnitten. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionen folgen [Semantic Versioning](https://semver.org/lang/de/spec/v2.0.0.html). Jeder Pull Request, den Nutzer bemerken, ergänzt unter Unreleased eine Zeile hier und in `CHANGELOG.md`; CI prüft beides, außer der Pull Request trägt das Label `no-changelog`. Die Release-Notizen zeigen beide Fassungen. Paigares 0.3 führt seine eigene Geschichte auf dem Branch `v0.3`.

## [Unreleased]

### Hinzugefügt

- Gerüst des Neubaus: der Rust-Workspace, der Svelte-Workspace, die Theme-Daten mit ihrem Kontrast-Gate, die CI-Spuren, Testversionen als CI-Artefakte, der Release-Workflow und die Compose-Datei des Heimservers.
- Test 1 (Schreiben und Speichern): Kurse (Bibliothek), Kurs, Editor, Einstellungen und Papierkorb, auf Deutsch und Englisch, im Hausthema hell und dunkel.
- Kurse mit Vorlesungen: Du legst einen Kurs an und bekommst Vorlesung 1 mit ihrer ersten Seite, ergänzt und benennst Vorlesungen um, stellst das Papier zwischen Kariert 5 mm, Liniert, Punkte oder Blanko, A4 oder endlos um und siehst alle Seiten einer Vorlesung in einer Seitenübersicht.
- Schreiben mit einem Stift, der dem Druck folgt: Füller, Kugelschreiber, Bleistift und Marker in acht Tinten und fünf Markerfarben; der erste Punkt erscheint innerhalb eines Bildes, und ein Strich sieht gleich aus, wenn du den Stift hebst.
- Zwei Radierer (ganzer Strich und genau) und ein Lasso, um Striche zu markieren, zu verschieben, zu skalieren, umzufärben und zu löschen oder auf eine andere Seite zu legen.
- Rückgängig und Wiederholen über alle Seiten und Kurse eines Fensters (200 Schritte), mit Strg+Z, Strg+Umschalt+Z und einem Zwei-Finger-Tipp; Rückgängig macht nie rückgängig, was ein anderes Fenster derselben App zuletzt geschrieben hat.
- Jeder Strich liegt auf dem Gerät, bevor die App ihn als geschrieben meldet; 100 `kill -9` während des Schreibens verloren keinen gespeicherten Strich und beschädigten kein Dokument.
- Papierkorb für Kurse, Vorlesungen und Seiten mit 30 Tagen zum Wiederherstellen, ein Hinweis mit Rückgängig nach dem Löschen und eine Rückfrage vor „Endgültig löschen“.
- Handballenerkennung: Solange du mit dem Stift arbeitest, ignoriert die App Berührungen nahe der schreibenden Hand; ein Finger scrollt, Zwei- und Drei-Finger-Tipps machen rückgängig und wiederholen.
- Die App öffnet die letzte Seite wieder, wenn du innerhalb von 2 Stunden zurückkommst.
- Linux: Ein Helfer liest Druck, Neigung, das Radierer-Ende und die Stifttasten aus GTK, mit Pointer Events als Rückfall; in den Einstellungen schaltest du ihn aus.
- Der Kurs zeigt seine Vorlesungen als Kacheln mit Seitenvorschau: die neueste Vorlesung als Reihe ihrer letzten Seiten, jede ältere als Kachel mit ihrer ersten Seite und einem Stapel für weitere Seiten. Eine Kachel öffnet die Seite, die du zuletzt gelesen hast, sonst die letzte Seite mit Tinte. Pfeiltasten, Pos1 und Ende bewegen dich zwischen den Kacheln.
- Ein Hinweis, wenn der Linux-Stifthelfer nicht verfügbar ist (er hat dreimal nicht reagiert): Du schreibst ohne Druck und Neigung weiter, bis du die App neu startest.
- Der Editor zeigt einen Fehlerzustand mit Überschrift und „Erneut versuchen“, wenn sich eine Vorlesung nicht öffnen lässt.
- Dein Bibliotheksordner und seine Datenbank sind unter Linux nur für dein Konto lesbar, auch die Dateien, die SQLite daneben anlegt.

### Geändert

- Die Seite steht im Editor mittig und mit gleichen Rändern links und rechts, bei jedem Zoom und jeder Fenstergröße; die Seitenanzeige sitzt in der oberen Ecke der Seite.
- Datumsangaben lauten auf Englisch „6 Dec 2026“; Deutsch bleibt bei „06.12.2026“.
- Bibliothek und Papierkorb passen auf Handys: Meldungen stehen direkt unter dem Titel, und im Papierkorb bekommen „Wiederherstellen“ und das Zeilenmenü eine eigene Zeile unter dem Namen.
- Klarere Symbole für Lasso, Ansicht, die beiden Papierkorb-Einträge, „Auf Seite verschieben“ und den Bleistift.
- Marker-Punkte und Farbfelder in der Leiste und in den Einstellungen zeigen auch auf dunklem Papier die helle Farbe; die Bänder auf der Seite bleiben dunkel, damit jede Tinte ihren Kontrast hält.
- Auf dunklem Papier sind die Marker-Bänder satter, damit du Gelb, Grün, Blau, Rosa und Orange besser unterscheidest.
- Einstellungen und Bibliothek zeigen ihren Titel und die Zurück-Taste sofort, während die Daten laden, und das Stift-Menü zeigt seine sieben Farben in einer Reihe.

### Behoben

- Tinte, die du schreibst, während eine Seite noch lädt, bleibt auf dem Bildschirm.
- Eine Vorlesung, in der du geschrieben hast, ohne zu scrollen, öffnet sich beim nächsten Start wieder.
- Ein Stiftkontakt, dessen Ende verloren geht, friert den Editor nicht mehr ein: Der nächste Druck schließt ihn, seine Tinte bleibt erhalten, und ein Fenster, das den Fokus verliert, beendet den Strich und speichert ihn.
- Strg+Z im Papier-Menü macht die Papieränderung rückgängig, und Esc im Umbenennen-Feld des Kurses behält den alten Namen.
- Stiftzusammenfassungen auf Englisch lauten „Highlighter, yellow“ statt mit großgeschriebener Farbe.
