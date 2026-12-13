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
