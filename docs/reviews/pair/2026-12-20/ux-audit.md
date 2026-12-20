# UX audit of Koppeln (pair), 20 December 2026

Scope: `packages/ui/src/screens/Pair.svelte`, `components/HomeServer.svelte`, `components/PairSheet.svelte`, `ConfirmDialog.svelte` (as used), `messages/{de,en}.json`; 144 shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1`.
Profile: `.ux-profile.md` (unsigned draft; E1, E3, E5, E7 applied). Install root: none in the repo (`.claude/skills` holds only `schoenheit`); domain skills taken from the plugin catalog.
Method: code and shots only. No browser run in this pass, so focus trap, focus restore and reduced motion are Unproven.

## Hard gate
1. Banned list: pass. No gradient, glow, glass or emoji. Dialog shadow is `--shadow-3` (0.08 alpha light, `none` dark, `themes.css:89,176`).
2. Surface choice: pass. Code is a slide-over / bottom sheet (`PairSheet.svelte`); revoke is a dialog by E1 (irreversible).
3. Single-field rename: n/a.
4. Destructive confirmation: pass. `pair-revoke-*`: title names the device, Abbrechen focused, danger button "„Android“ trennen".
5. Verb-first, no blame: pass. One cosmetic gap: "Zu den Kursen" is a destination, not a verb (see findings).
6. Validation on blur, clears on edit: pass in code (`addressBlur`, `addressInputChanged`, code `oninput`).
7. Motion: pass in code (`slide`/`rise` use transform and opacity; `prefers-reduced-motion` sets `animation: none`). Unproven in a browser.
8. Page pattern: pass. Spec names Form wizard / Settings / surface.
9. Overflow and targets: pass. `metrics.json`: overflow 0, smallest target 48 px touch and 40 px mouse, smallest font 14 px.
10. Visual finish: pass with notes. See `pair-identity-1280x800-paigares-light.png`: reads finished, hierarchy clear.

## Findings (ranked)
1. **Defect.** `pair.link.copy` shows its confirmation as a toast, but `ToastHost.svelte` is a fixed div with z-index, and the sheet is a modal `<dialog>` in the top layer. The toast is hidden behind the scrim and its live region sits in the inert page, so a sighted or screen-reader user gets no sign that the link was copied. Source: `PairSheet.svelte:copyLink`, `ToastHost.svelte:53`. No shot captures it; `e2e/tests/pair.spec.ts:223` only asserts DOM visibility. Fix idea: confirm inline in the sheet (button label or a status line).
2. **Defect.** On a second physical device nothing can connect: address hint and example are `http://127.0.0.1:8795`, and any other `http://` address is refused with "außer mit diesem Gerät" (`pair-insecure-*`). The error offers no way forward. Known (builder's note, plan "Loopback ohne TLS"); needs a sentence naming what the user can do instead.
3. **Defect (low).** The primary button moves when a check starts: the status line becomes visible above it in `.foot` (`pair-checking-r1-paigares-light.png`, button at y 405 vs 350 in `pair-insecure-1280x800-paigares-dark.png`). The button the user just pressed shifts about 36 px. Reserve the line.
4. **Defect (low).** Blur starts the check, and the card then inserts between code field and button, so the button jumps under a pointer that is heading for it. Same cause as 3 (`Pair.svelte` card block).
5. **Cosmetic.** The address helper repeats the field's own value ("Zum Beispiel http://127.0.0.1:8795" under `http://127.0.0.1:8795`), `pair-identity-*`.
6. **Cosmetic.** The host appears three times in the identity step: field, card, button label.
7. **Cosmetic.** Slide-over from 600 px is full height with the content in the top 40 % (`pair-show-1280x800-paigares-light.png`, `pair-show-expired-800x1280-paigares-light.png`). Spec asks for it; the builder already noted it.
8. **Cosmetic.** Phone device rows are 3 lines each (`pair-section-ready-412x915-paigares-dark.png`); spec-mandated.
9. **Cosmetic.** Focus ring (teal) and error border (red) stack on an invalid field (`pair-insecure-1280x800-paigares-dark.png`): two colours, mixed signal.
10. **Cosmetic.** The Verbinden page uses a 576 px column left-aligned in 1280/1920 windows; the right half is empty. Spec says one column.

## Domain skills
| skill | result | evidence |
| --- | --- | --- |
| colour-palette | pass | accent only on primary and links; 60-30-10 holds in `pair-identity-*` |
| typography | pass | 3 to 4 sizes per shot (`metrics.json`), 3 weights |
| spacing | pass | 4/8 tokens only in the three components |
| viewports | pass | no overflow at 412/800/1280/R1 |
| page-patterns | pass | wizard form, settings section |
| surfaces | pass | sheet for code, dialog for revoke |
| forms | pass | visible labels, helper lines, blur validation, button never disabled |
| keyboard | unproven | `showModal` traps and restores in code; no browser run |
| icon-buttons | pass | one icon button (‹) with label and shortcut |
| defaults | pass | device name defaults to platform; no extra field |
| verbs | pass with 1 cosmetic | "Zu den Kursen" |
| errors | pass | each error says what is safe and one way out, except finding 2 |
| labels | pass | no placeholders |
| loaders | pass | 100 ms delay in `Pair.svelte`, `PairSheet.svelte`; skeleton for the code |
| empty-states | n/a | no empty list (own device always present) |
| motion, transitions, reduced-motion | pass in code, unproven in browser | |
| anti-slop | see `anti-slop.md` | |

## Unproven
Focus trap and restore, reduced motion, toast occlusion (finding 1), 375 px shot (nearest is 412).
