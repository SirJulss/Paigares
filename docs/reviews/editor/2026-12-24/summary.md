# Beauty round: Editor (`editor`), 24 December 2026

- Screen: `editor` (spec `docs/screens/editor.md`; the waiting slide in `docs/screens/pdf-import.md`)
- Date: 24 December 2026
- Change note: what a page says while the PDF of its slide is not on this device, and the question when the window closes while ink is not saved
- Loops: 2
- Tier: frequent screen, bar 9 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2
- The other reports of this folder are written by the agent that also made the changes; the raters are independent of it
- States: `editor-slide-wait`, `editor-slide-wait-server`, `editor-slide-wait-missing`, `editor-close-unsaved`; the rest of the editor was rated on 23 December and did not change

## Scores of loop 2, the last rating

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität. `rater-1.md` and `rater-2.md` hold the reports of this loop for this screen, unchanged.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 9/9/8/8 | 9/8/8/8 | Nein |
| 800x1280 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| 1280x800 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| R1 landscape | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |

Caps: none, in both loops. `metrics.json` belongs to the pictures after the last change: no overflow, no console error, nothing under 14 px, targets 48 px on touch and 40 px with a mouse, 6 (phone) and 9 controls at rest.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 9/9/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |
| 2 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 |

## What changed in the loops

- Before loop 1, found while the first pictures were taken: on phones the page was painted over the note, so nobody could read it; with two slides in view only one said why it is blank; ink written under the note was hidden by its ground.
- Loop 1 to 2: Weiterschreiben is the filled button and Trotzdem schließen the quieter one; the toast waits while the question is open; the note names the next step, stands on the paper without a ground, and a hairline marks the slide's place. The sentence for a file the home server does not have promises nothing, because a spoiled copy on the server counts as not there.

## Changed after the last rating, not rated again

Both raters named these; each is covered by a test that fails without it or by the copy check ([polish-2.md](polish-2.md)).

- The rules of the paper stop where the missing slide will lie.
- The notes say what to connect to what: the other device to the home server, this device under Einstellungen.
- The question has two sentences and does without "Fenster".

## Asked for and not done

- A link from the note to the connection with the home server (rater 2). A control on the page could be hit by the pen, so the note names Einstellungen in words.

## The points the last raters still name

1. "Die Folie wird vom Heimserver geladen." shows no progress, so a slow download and a stuck one look the same.
2. The question does not say why saving fails.
3. Uneven gaps between the tools at 1280x800 (known since 23 December).

They stand in issue 116.

## Decided by the owner or the plan, so not a finding

- Σ stands for the Reinschrift.
- A long course name breaks into two lines in the bar.
- A page with a slide is light in the dark theme as well, also while its slide is missing (plan: "Seiten mit Folien- oder Fotohintergrund sind immer hell").

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.

Result: pass (uncalibrated; written exception under the owner's decision of 20 December 2026 after two loops, see [decision.md](decision.md): no cap, no "zu viel", only cosmetic findings left, which become issues)
