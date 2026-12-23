# Walkthrough: settings core flows (second loop)
User: a student who writes in the app and wants to adjust it. Basis: shots and code; the rollback test in e2e/tests/settings.spec.ts was read, not run.

## A Change the theme
1 Reach the screen from the ⋮ menu of the library or editor ("Einstellungen…", also in the editor ⋮ in editor-more-1280x800-paigares-dark); the entry sits in the lower half of the menu. Not walked from the library here.
2 "Darstellung": System / Hell / Dunkel, then the field "Helles Thema" (only the tone in use is shown; with "System" both). Pick "Dunkel": the app switches, the field becomes "Dunkles Thema" (settings-ready-412x915-paigares-dark vs -light). Connect yes, progress yes.
3 The theme select lists names such as "Paigares Hell" with a small swatch (settings-ready-1280x800-paigares-dark). A native list, no preview of the paper beyond the swatch.
Pass 3/3. If the save is refused the control returns and an alert shows under it (lib/app.svelte.ts:270-290).

## B Change the Stift
1 Scroll to "Schreiben"; rows "Stift  Füller, Tinte" and "Textmarker  Gelb" (settings-ready-412x915-paigares-light). Notice yes.
2 Open "Stift": editor unfolds in the row, summary goes away, one row open at a time (settings-pen-412x915-paigares-light). Pick Stiftart, Farbe, Breite. The dot on the row follows. Progress: no stroke preview; the summary omits the width once folded. Partial.
3 Fold with the chevron or Esc; focus returns to the row. Pass.
The Textmarker closes the pen row when opened (settings-marker-412x915-paigares-dark), so the two cannot be compared.
Result 4/5.

## C Switch reading off
1 Scroll to the end of "Schreiben": "Handschrift lesen: Automatisch, Dieses Gerät, Aus" and a line "Dieses Gerät liest mit qwen3-vl-2b-q4." (settings-reading-412x915-paigares-light). Notice: weak, it is the last group, below hand and finger; a model id is not a plain statement. Right thing: yes.
2 Choose "Aus". The line becomes "Deine Handschrift wird nicht gelesen." (de.json:500). Progress yes. No shot of this state.
3 Back in the editor, the Reinschrift row says "Kein Gerät liest deine Handschrift gerade. Die Blöcke warten." with "Einstellungen öffnen": the cause is the student's own choice, but the text blames a device (de.json:691). Connect: weak, but the button leads back to this group with focus on it (TypesetPanel.svelte:954-958).
Result 2/3 clean.

## D Save fails (first loop's failing flow)
Pick a colour while the core refuses: the choice returns to the stored value and the alert appears under the pen rows (not live-checked). Pass in code. The alert says "Die Einstellung ließ sich nicht speichern." without naming the Stift; position names it.

## Findings
- **cosmetic** No pen preview; summary without width.
- **cosmetic** Reading group last; raw model id; "Automatisch" unexplained.
- **cosmetic** Panel text for "Aus" blames "Kein Gerät" (latex-panel).

## Acceptance criteria
1. The row summary shows kind, colour and width, or the editor shows a sample.
2. The reader line names the choice in words, not the model id.
3. State "Aus" gets its own wording in the Reinschrift.
Confirm with real users; no session was run.

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
