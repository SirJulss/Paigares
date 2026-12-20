# Accessibility review: Koppeln (pair)

Standard: WCAG 2.1 AA, with the profile's 2.2 AA target and E5 (48 dp touch, 40 px mouse). Date: 20 December 2026.
Material: `Pair.svelte`, `HomeServer.svelte`, `PairSheet.svelte`, `ConfirmDialog.svelte`, `ToastHost.svelte`, shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1`, `metrics.json`. No browser or screen reader was run; behaviour below is read from code and marked "code". Automated axe results are in `e2e/tests/pair.spec.ts` (not re-run here).

## Summary
Issues: 7. Defects: 5 (2 major, 3 minor). Cosmetic: 2. Critical: 0.

## Findings (ranked)
| # | Severity | Kind | Issue | WCAG | Source | Fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Major | defect | The "Koppel-Link kopiert." toast lives in the page (fixed div, z-index), but Gerät koppeln is a modal `<dialog>` in the top layer; the page is inert, so the toast is covered and its live region is not exposed. Nobody hears or sees that the copy worked. Code | 4.1.3 Status messages | `PairSheet.svelte:copyLink`, `ToastHost.svelte` | Announce and show inside the dialog (own status line) |
| 2 | Major | defect | When the identity card appears (after blur or paste) nothing is announced: the only live text is the "checking" line, shown after 100 ms, and the button label changes silently. A screen reader user does not learn that a server answered. Code | 4.1.3 | `Pair.svelte` `status` derived (no identity case) | Put "Heimserver „Zuhause“ antwortet" into the status region |
| 3 | Minor | defect | Blur check fails with an address error and calls `addressInput.focus()`: focus is pulled back from the code field the user just reached by Tab. Code; ring visible in `pair-insecure-1280x800-paigares-dark.png` | 3.2.2 On input, 2.4.3 | `Pair.svelte` `fail()` | Show the error, keep focus; move focus only on submit |
| 4 | Minor | defect | Sheet expiry: `<p role="status">` is inserted with its text, which many readers skip; focus moves to "Neuen Code zeigen", so only the button is read. Code | 4.1.3 | `PairSheet.svelte` expired phase | Keep an empty status region in the sheet, fill it on expiry |
| 5 | Minor | defect | Both fields are required but nothing says so, and the code format (8 or 16 characters) is only told in an error. | 3.3.2 | `pair-identity-1280x800-paigares-light.png`, `pair_code_hint` | Add "8 Zeichen" to the code hint; `aria-required` |
| 6 | Cosmetic | cosmetic | Mouse targets are 40 px (AAA 44). Allowed by profile E5; passes 2.5.8 AA (24 px). | 2.5.5 | `metrics.json` `smallestTarget` 40 | none |
| 7 | Cosmetic | cosmetic | Focus lands on the Adresse field when the page opens, so a screen reader reads the label before the H1. Spec choice. Programmatic focus on the code `dd` shows a ring on a non-control. | 2.4.3 | `Pair.svelte` onMount, `PairSheet.svelte` | optional |

Passes seen: labels with `for`, helper text via `aria-describedby`, `aria-invalid`, error text beside colour, `role="alert"` on the failure block, `role="alertdialog"` with named title and Abbrechen focused, `aria-label` "„Android“ trennen" contains the visible word (2.5.3), live region for revoke exists from mount, code spoken character by character (`spokenCode`), reduced motion honoured, one `h1` then `h2`/`h3` in order.

## Colour contrast (computed from `packages/design/generated/themes.css`)
| Element | Foreground / background | Ratio | Needed | Pass |
| --- | --- | --- | --- | --- |
| Muted text, light | #5f6470 on #f5f5f4 | 5.43 | 4.5 | yes |
| Primary button, light | #ffffff on #2f6f6a | 5.83 | 4.5 | yes |
| Error text, light | #b3261e on #f5f5f4 | 5.99 | 4.5 | yes |
| Input border, light | #868b94 on #ffffff | 3.42 | 3 | yes |
| Muted text, dark | #b4b9c1 on #17181b | 9.00 | 4.5 | yes |
| Error text, dark | #f2766b on #25272c | 5.39 | 4.5 | yes |
| Accent link "Trennen", dark | #5fb3a9 on #1d1f23 | 6.69 | 4.5 | yes |
| Input border, dark | #6b7280 on #25272c | 3.09 | 3 | yes |
| Card border, both | 1.25 / 1.28 | n/a | decorative container | n/a |

## Keyboard (code)
| Element | Tab | Enter/Space | Esc |
| --- | --- | --- | --- |
| ‹, Adresse, Code, primary | in that order | Enter in a field runs the primary | none |
| Gerät koppeln… row | in section | opens sheet, focus on code | closes, focus back on row |
| Trennen | per row | opens dialog, Abbrechen focused | closes, focus back |

## Screen reader (expected, unproven)
Code in sheet: "K 7 Q M, 4 X P A" (good). Card: silent (finding 2). Copy: silent (finding 1). Wrong code: field focused, error read through describedby (good).

## Unproven
200 % zoom and 320 px reflow (nearest shot 412 px); on-screen keyboard with the sticky foot button; real VoiceOver/NVDA.
