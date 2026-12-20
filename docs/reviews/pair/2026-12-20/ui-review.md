# UI review of Koppeln (pair), independent, 20 December 2026

Replaces the builder's own look. UXKIN tools were not connected (proxy refused), so no real products were compared; findings rest on the spec, `.ux-profile.md` and the shots. Material: 144 shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1` (412x915, 800x1280, 1280x800, R1; light and dark; 18 states), seen in part (identity, show, show-expired, show-error, section-none, section-ready, loading, revoke, done, insecure, rate-limited, code-wrong, unreachable, checking, offline, revoked). Not looked at one by one: the remaining R1 and 800x1280 variants of the same states.

**Purpose:** connect one's own device to one's own home server, or let another one in. **User:** the owner-student, rarely, once per device. **Main task:** get a second device to show the same courses.

## What works
Calm, one-column form, one primary per state, no decoration; every error says what is safe and one way out; the card names the server before anything connects; the code is the one big thing in the sheet. Tokens only, three weights, at most four sizes per shot.

## Must fix
1. **Defect.** Copy confirmation is lost. The toast sits under the modal sheet (`ToastHost.svelte` not in the top layer), so "Koppel-Link kopieren" gives no visible result. `PairSheet.svelte`. Fix: confirm inside the sheet (status line under the buttons or the button label for 2 s).
2. **Defect.** The address example is the loopback address and equals the value in the field (`pair-identity-1280x800-paigares-light.png`); on a real second device the flow dead-ends at "außer mit diesem Gerät" (`pair-insecure-1280x800-paigares-dark.png`) with no next step. Known for Test 2. Fix: example that differs from the value; add a line that the address is on the other device's Gerät koppeln.

## Should fix
3. **Defect (low).** The primary button shifts when a check starts (status line appears above it, `pair-checking-r1-paigares-light.png`) and again when the card appears between code field and button. Reserve the status line; keep the card's slot stable.
4. **Defect (low).** After a failed connect the card is replaced by the message, so the page no longer shows which server "Erneut versuchen" retries. Keep the card above the block, or name the server in the block.
5. **Cosmetic.** Identity step repeats the host in field, card and button (`pair-identity-*`); button "Verbinden mit Zuhause" would do.
6. **Cosmetic.** Slide-over from 600 px is full height with content in the top 40 %; below, empty paper (`pair-show-1280x800-paigares-light.png`, `pair-show-expired-800x1280-paigares-light.png`). A shorter panel or a right-aligned card would sit better; spec asks for slide-over.
7. **Cosmetic.** Heimserver is the last block of Einstellungen; at 412 px the entry is the last 60 px of a long scroll (`pair-section-none-412x915-paigares-light.png`).
8. **Cosmetic.** Phone device rows are three lines each; Trennen alone on a line under the date (`pair-section-ready-412x915-paigares-dark.png`). Spec mandated, matches Papierkorb.
9. **Cosmetic.** The Verbinden page is a 576 px column at the left of 1280 and 1920 px windows (`pair-checking-r1-paigares-light.png`): right half empty. Fine for a form; flagged for the wide R1 shot.
10. **Cosmetic.** Teal focus ring and red border both show on an invalid field (`pair-code-wrong-412x915-paigares-light.png`). Reads busy but not wrong.

## Checked, no finding
Hierarchy (H1 26, labels 16/500, helper 14); spacing on the 4/8 grid; dark theme: surfaces, danger coral and accent hold (`pair-rate-limited-412x915-paigares-dark.png`); the bottom sheet hugs its content (`pair-show-error-412x915-paigares-light.png`); done page is short and clear (`pair-done-1280x800-paigares-light.png`); loading shows a skeleton block, no spinner (`pair-loading-412x915-paigares-light.png`); no emoji, gradients or glass; touch targets 48 px, mouse 40 px (`metrics.json`).

## Not seen
`pair.failed`, version mismatch and a long tailnet host name have no shot; behaviour at the largest text size; any state at 375 px.

Which of these should `ui-polish` fix?
