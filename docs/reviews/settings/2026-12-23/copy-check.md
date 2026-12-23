# Copy check: settings (rendered German and English, second loop)
German from shots (settings-ready, -pen, -marker, -reading, -error, -loading at 412x915 and 1280x800); English from `en.json`.
Screen order: Einstellungen / Darstellung / System Hell Dunkel / Helles Thema / Paigares Hell / Sprache / System Deutsch English / Schreiben / Stift, Füller, Tinte / Textmarker, Gelb / Gesten / Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt / Stift umdrehen oder Seitentaste drücken radiert / Schreibhand / Rechts Links / Die Auswahlleiste erscheint auf der Seite der freien Hand. / Mit dem Finger schreiben / Automatisch Immer / Ein Finger schreibt, bis Paigares einen Stift erkennt. Danach scrollen Finger nur. / Handschrift lesen / Automatisch Dieses Gerät Aus / Dieses Gerät liest mit qwen3-vl-2b-q4. / Heimserver / Nicht verbunden. Deine Notizen sind auf diesem Gerät sicher.

## Stutter test
- "Finger": Fingern, Finger, Finger, Finger in 7 lines. **cosmetic**
- "Stift": Stift, Stift umdrehen, Stift, Stiftart in the pen path; acceptable (distinct jobs).
- "Gerät": "Dieses Gerät" (option), "liest Dieses Gerät", "auf diesem Gerät" (Heimserver) in 3 adjacent lines at the end. **cosmetic**
- "Schreib-": Schreiben, Schreibhand, schreiben, schreibt, 4 times. **cosmetic**

## First loop, rechecked
- Language hint "Paigares lädt neu …": **fixed**, gone.
- Finger hint repeats "Finger": **open** (de.json:301).
- `gesture_taps` two outcomes in one label: **open** (de.json:304); en "Two-finger tap undoes, three-finger tap redoes" reads better.
- Save error not naming the setting: **partly fixed**; it appears under its control, wording is the same (de.json:551).
- "Hell/Dunkel" repeated across mode, "Helles Thema", "Paigares Hell": different controls, acceptable.

## Findings
1. **cosmetic** Finger, Schreib-, Gerät repeat as above. After: "Finger / Schreiben, Scrollen / Schreibt, bis ein Stift erkannt wird. Danach scrollt er nur." and "Handschrift lesen / Automatisch, Auf diesem Gerät, Aus".
2. **cosmetic** "Dieses Gerät liest mit qwen3-vl-2b-q4." prints a model id; say "Dieses Gerät liest deine Handschrift." and keep the id for a detail line.
3. **cosmetic** "Automatisch" has no explanation (device or Heimserver?).
4. **cosmetic** `gesture_taps`: "Tippen mit zwei und drei Fingern" as the label, the outcome as hint.
5. **cosmetic** Save error generic: "Der Stift ließ sich nicht speichern." for the pen rows.
English: "Write with finger", "A finger writes until Paigares detects a pen" fine. No exclamation marks, "Bitte", "OK": pass. Verb-first for buttons: "Erneut versuchen" pass.

## Error and load
"Die Einstellungen ließen sich nicht laden / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen" (settings-error-412x915-paigares-light): says what, what is safe, the way out. pass

Before and after: "Mit dem Finger schreiben / Automatisch, Immer" becomes "Finger / Schreiben, Scrollen".
Open: 0 defects, 5 cosmetic.

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
