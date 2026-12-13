# ux-audit, Papierkorb, loop 0 (fresh round, 13 December 2026)

Scope: `Trash.svelte` at the tree of commit a6b097a, 56 shots (7 states x 4 sizes x 2 themes), `docs/screens/trash.md`, `.ux-profile.md` (E7, E8 applied).

| Skill area | Result |
| --- | --- |
| typography | 3 sizes (14, 16, 26), 3 weights (400, 500, 600) on every shot, within E6. Nothing below 14 px. The slashed zero is E7, not a finding. |
| spacing | One left edge for title, count line, frame and the plain empty/error text. Phone rows take their own action line, 4 dp padding under the 48 dp targets. No uneven gaps seen. |
| colour-palette | Neutral chrome, petrol only on the text button, danger only on the destructive menu item and dialog button. No gradients, glass or glow. Dark has no shadow. |
| icon-buttons | Back, header ⋮ and row ⋮ are icon-only with real tooltips and verb-first labels ("Mehr zum Papierkorb", "Mehr zu „Vorlesung 8“"). No `title`. |
| keyboard | Row Wiederherstellen and row ⋮ reachable by Tab, tooltip on focus (e2e green). Menu focus goes to the first item, dialog focus to Abbrechen, Esc returns to the opening ⋮ (probed at 412 and 1280). |
| surfaces | Destructive actions use a named alertdialog (bottom sheet below 600 px, centred above). Restore is reversible with a toast and Rückgängig. Matches E1. |
| viewports | No overflow at 412x915, 800x1280, 1280x800, R1. Targets 48 dp touch, 40 px mouse. |
| loaders | Skeleton only after 100 ms, same row height as ready rows (e2e green). |
| empty-states | Heading plus one line that says how long things stay. No illustration. |
| verbs | "Wiederherstellen", "Endgültig löschen", "Papierkorb leeren", "Abbrechen", "Erneut versuchen". No OK. |
| errors | Says what happened, that notes are safe, one way out. |
| motion, reduced-motion, transitions | Not exercised by the shots. The behave audit reports no counts above the baseline. |

Findings: see the structured list. Two items:
1. The header and row menus render outside `<main>` and any landmark (axe `region`, moderate; no serious or critical).
2. The ready state shows one lecture only. The spec's ready state says "plus a trashed page" and the copy table lists "Seite 4, Vorlesung 3", but no shot shows a page row or a course row, so the two other row kinds have no rendered evidence in this round.
