# Änderungen

Wichtige Änderungen an Paigares, neueste zuerst: die deutsche Fassung von `CHANGELOG.md`, mit denselben Versionen und Abschnitten. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionen folgen [Semantic Versioning](https://semver.org/lang/de/spec/v2.0.0.html). Jeder Pull Request, den Nutzer bemerken, ergänzt unter Unreleased eine Zeile hier und in `CHANGELOG.md`; CI prüft beides, außer der Pull Request trägt das Label `no-changelog`. Die Release-Notizen zeigen beide Fassungen. Paigares 0.3 führt seine eigene Geschichte auf dem Branch `v0.3`.

## [Unreleased]

### Hinzugefügt

- Gerüst des Neubaus: der Rust-Workspace, der Svelte-Workspace, die Theme-Daten mit ihrem Kontrast-Gate, die CI-Spuren, Testversionen als CI-Artefakte, der Release-Workflow und die Compose-Datei des Heimservers.
- Test 1 (Schreiben und Speichern): Kurse (Bibliothek), Kurs, Editor, Einstellungen und Papierkorb, auf Deutsch und Englisch, im Hausthema hell und dunkel.
- Kurse mit Vorlesungen: Du legst einen Kurs an und bekommst Vorlesung 1 mit ihrer ersten Seite, ergänzt und benennst Vorlesungen um, stellst das Papier zwischen Kariert 5 mm, Liniert, Punkte oder Blanko, A4 oder endlos um und siehst alle Seiten einer Vorlesung in einer Seitenübersicht.
- Schreiben mit einem Stift, der dem Druck folgt: Füller, Kugelschreiber, Bleistift und Marker in sieben Tinten und fünf Markerfarben; der erste Punkt erscheint innerhalb eines Bildes, und ein Strich sieht gleich aus, wenn du den Stift hebst.
- Zwei Radierer (ganzer Strich und genau) und ein Lasso, um Striche zu markieren, zu verschieben, zu skalieren, umzufärben und zu löschen oder auf eine andere Seite zu legen.
- Rückgängig und Wiederholen über alle Seiten und Kurse eines Fensters (200 Schritte), mit Strg+Z, Strg+Umschalt+Z und einem Zwei-Finger-Tipp; Rückgängig macht nie rückgängig, was ein anderes Fenster derselben App zuletzt geschrieben hat.
- Jeder Strich liegt auf dem Gerät, bevor die App ihn als geschrieben meldet; 100 `kill -9` während des Schreibens verloren keinen gespeicherten Strich und beschädigten kein Dokument.
- Papierkorb für Kurse, Vorlesungen und Seiten mit 30 Tagen zum Wiederherstellen, ein Hinweis mit Rückgängig nach dem Löschen und eine Rückfrage vor „Endgültig löschen“.
- Handballenerkennung: Solange du mit dem Stift arbeitest, ignoriert die App Berührungen nahe der schreibenden Hand; ein Finger scrollt, Zwei- und Drei-Finger-Tipps machen rückgängig und wiederholen.
- Die App öffnet die letzte Seite wieder, wenn du innerhalb von 2 Stunden zurückkommst.
- Linux: Ein Helfer liest Druck, Neigung, das Radierer-Ende und die Stifttasten aus GTK, mit Pointer Events als Rückfall; in den Einstellungen schaltest du ihn aus.
- Der Kurs zeigt seine Vorlesungen als Kacheln mit Seitenvorschau: die neueste Vorlesung als Reihe ihrer letzten Seiten, jede ältere als Kachel mit ihrer ersten Seite und einem Stapel für weitere Seiten. Eine Kachel öffnet die Seite, die du zuletzt gelesen hast, sonst die letzte Seite mit Tinte. Pfeiltasten, Pos1 und Ende bewegen dich zwischen den Kacheln.
- Antwortet der Linux-Stifthelfer dreimal nicht oder hört er mitten in einem Strich auf zu antworten, schaltet die App ihn aus (im zweiten Fall beim Abheben des Stifts) und zeigt einen Hinweis: Der Rest dieses Strichs bleibt erhalten, und du schreibst ohne Druck und Neigung weiter, bis du die App neu startest.
- Der Editor zeigt einen Fehlerzustand mit Überschrift und „Erneut versuchen“, wenn sich eine Vorlesung nicht öffnen lässt.
- Dein Datenordner und seine Datenbank sind unter Linux nur für dein Konto lesbar, auch die Dateien, die SQLite daneben anlegt.
- Der Editor zeigt die Seite mittig, wenn sie in die Fensterbreite passt; stärker herangezoomt scrollt die Seite zur Seite. Die Seitenanzeige sitzt in der oberen Ecke der Seite, und Tinte, die du schreibst, während eine Seite noch lädt, bleibt auf dem Bildschirm.
- Eine Vorlesung, in der du geschrieben hast, ohne zu scrollen, öffnet sich beim nächsten Start wieder.
- Ein Sprachwechsel wartet, bis jeder Strich gespeichert ist: Solange Paigares ein Speichern wiederholt, bleibt das Fenster in seiner Sprache, und kein wartender Strich geht verloren.
- Linux: Die Seite zerfällt nicht mehr in verschobene Stücke, wo das Malen von WebKitGTK auf der GPU scheitert, wie auf einer Intel Iris Xe. Auf jedem Linux-Rechner lässt die App WebKitGTK jetzt auf der CPU malen, die GPU setzt das Bild weiter zusammen; mit `WEBKIT_SKIA_ENABLE_CPU_RENDERING=0` malt wieder die GPU.
- Ein Stiftkontakt, dessen Ende verloren geht, friert den Editor nicht ein: Der nächste Druck schließt ihn, seine Tinte bleibt erhalten, und ein Fenster, das den Fokus verliert, beendet den Strich und speichert ihn.
- Datumsangaben lauten auf Englisch „6 Dec 2026“; Deutsch bleibt bei „06.12.2026“. Stiftzusammenfassungen auf Englisch lauten „Highlighter, yellow“.
- Die Kursliste und der Papierkorb passen auf Handys: Meldungen stehen direkt unter dem Titel, und im Papierkorb bekommen „Wiederherstellen“ und das Zeilenmenü eine eigene Zeile unter dem Namen. Die Einstellungen zeigen Titel und Zurück-Taste, während die Daten laden, die Kursliste Titel, Menü und einen Platzhalter.
- Klare Symbole für Lasso, die beiden Papierkorb-Einträge, „Auf Seite verschieben“ und den Bleistift; das Stift-Menü zeigt seine sieben Farben in einer Reihe. Marker-Punkte zeigen auf dunklem Papier die helle Farbe, die Bänder auf der Seite bleiben dunkel und satt, damit jede Tinte ihren Kontrast hält.
- Im Editor stehen Zoom und Seitenübersicht bei jeder Fenstergröße im Menü ⋮; die Leiste hat keinen Knopf „Ansicht“, bis die Reinschrift-Ansichten kommen.
- Hinweise (Toasts) stehen auf jedem Screen und jeder Fenstergröße unten mittig, auf dem Handy über der unteren Leiste; der Hinweis nach „Seite in den Papierkorb“ verdeckt so nicht mehr den Anfang der Seite. Im Menü ⋮ des Editors steht „Vorlesung in den Papierkorb“ jetzt zuletzt hinter einem eigenen Trennstrich, weg von „Seite in den Papierkorb“, und Seitenbreite zeigt ihr Tastenkürzel.
- Strg+Z im Papier-Menü macht die Papieränderung rückgängig, und Esc im Umbenennen-Feld des Kurses behält den alten Namen.
- Rückgängig, gedrückt während der Stift aufliegt, nimmt den Strich zurück, der gerade geschrieben wird, nie den Schritt davor. Eine Seite, die aus dem Papierkorb zurückkommt, zeigt ihre Tinte sofort, der Hinweis auf fehlgeschlagenes Speichern kommt beim Weiterschreiben wieder, und eine Änderung, die sich nicht speichern ließ, sagt das, statt die Notizen sicher zu nennen.
- Ein Strich, den du gleich nach dem Rückgängig des ersten Strichs einer Seite schreibst, bleibt erhalten und bekommt seine Seite wieder.
- Linux-Stifthelfer: Ein Tipp mit dem Stift auf die Leiste, ein Menü oder einen Dialog zeichnet und radiert nichts, und sobald der Stift den Bildschirm verlassen hat, scrollen deine Finger wieder.
- Eine Seite mit mehr als 10.000 Strichen lässt sich wieder öffnen.
- Der Hinweis mit „Rückgängig“ nach dem Verschieben in den Papierkorb stellt genau das Verschobene wieder her, auch wenn du dazwischen etwas anderes getan hast; vorher nahm er den neuesten Schritt zurück.
- Nach einem Rückgängig, das in einen anderen Kurs führt, zeigt der Kurs-Bildschirm diesen Kurs mit Namen, Vorlesungen und Aktionen.
- Gezoomt zeigt die Seite keine dünne Papierlinie mehr durch Striche und Raster. Sie lief unter WebKitGTK unter Linux an den Kanten der Tintenkacheln entlang; die Kacheln liegen jetzt bei jedem Zoom und jeder Bildschirmskalierung 1:1 auf ganzen Bildschirmpixeln.
- Die Zeile der neuesten Vorlesung folgt der neuesten Vorlesung, wenn sie wechselt, und ein Strich, der noch auf sein Speichern wartete, erscheint auf der Seite, wenn du die Vorlesung wieder öffnest, sobald er gespeichert ist.
- Import von Notizen aus Paigares 0.3: `paigares import-v03 <Ordner> --data <Datenordner> --report <Datei>` übernimmt jedes Notizbuch als Kurs mit seinen Seiten, Strichen, PDF-Hintergründen und dem Papierkorb, ohne 0.3 zu ändern, und prüft das Ergebnis Strich für Strich und Seite für Seite. Jedes Notizbuch kommt nur einmal: ein weiterer Lauf bringt nur neue Notizbücher und nie zurück, was du gelöscht hast; der Bericht nennt jede Abweichung mit der Nummer von Notizbuch, Seite und Strich, nie mit Notizinhalt.
