# Polish, loop 2: Koppeln (pair), 20 December 2026

After the second rating. Both raters gave the same scores: on the phone Minimalismus 8, Gesamtwirkung light 8 and dark 8, Praktikabilität 7; at 800, 1280 and R1 Minimalismus 8, Gesamtwirkung 7 and 7, Praktikabilität 7. The bar is 8. This loop fixes what held Praktikabilität and Gesamtwirkung down and nothing else. It is not rated here; the next loop shoots and rates the result. `docs/screens/pair.md`, "As built in Test 2", has the behaviour as it is now.

Files: `packages/ui/src/screens/Pair.svelte`, `components/PairSheet.svelte`, `components/HomeServer.svelte`, `components/Button.svelte`, `lib/server.ts` with its test, `actions/icons.ts`, `packages/i18n/messages/{de,en}.json`, `packages/i18n/glossary.json`, `e2e/tests/pair.spec.ts`, `tools/beauty-shots/states.mjs`, `docs/screens/{pair,settings}.md`, `docs/runbooks/invite-classmate.md`, `docs/plan.md`.

## 1. Layout shift at 800, 1280 and R1

| What moved | Change |
| --- | --- |
| The form's button changed its width with every label (Heimserver prüfen, Prüft …, Mit Zuhause verbinden, Erneut versuchen, Verbindet …). | One width in every state: at least the code field's width (320 px) from 600 px up, so it lines up with the field above it; full width on phones as before. The e2e test measures the button at 800 and 1280 px in ready, checking, answered and connecting, and the page layout (now with the button's width) across ready, answered, mistakes and no answer. |
| "Prüft …" and "Verbindet …" were only words. | A turning ring (Lucide `loader-circle`) stands beside the words while a call runs; with reduced motion it stands still. Nothing shows before 100 ms, as before. |
| In Gerät koppeln, Schließen moved when the main button changed between Koppel-Link kopieren, Neuen Code zeigen and Erneut versuchen. | The main action is one button whose label and action follow the phase. All its labels stand in one cell and only the current one is seen and named, so it is always as wide as the widest label and Schließen keeps its place. The e2e test compares both buttons' boxes while loading, with the code, after expiry and with no code. |
| Koppel-Link kopieren looked ready while the code was still loading. | While loading it is `aria-disabled` with a quiet fill (`accent-soft`, muted text) and does nothing; the e2e test checks it. |

## 2. The https dead end

The raters asked for the next step and a how-to, for example `tailscale serve`. In Test 2 that way does not work yet: the home server listens on loopback only and answers only a loopback `Host`, and the app takes `https://` only with a certificate pinned by the pairing link, which `tailscale serve` does not give (plan, 20.12.2026, "App-Sync, TLS"). Naming it would lead into a second dead end, so the app names the step that works today.

| Where | Change |
| --- | --- |
| The address error for a non-loopback `http://` address | "Diese Adresse braucht https://. Verbinde vorerst Paigares auf dem Computer des Heimservers, dort mit http://127.0.0.1." It stays an error of the field (danger colour, `aria-invalid`). |
| Gerät koppeln on a loopback home server | A warning instead of the grey footnote: the warning fill and sign, "Vorerst kann sich nur Paigares auf diesem Computer verbinden." in label weight, then the one sentence for other devices: "Andere Geräte kommen über Tailscale mit https:// dazu, sobald eine spätere Version von Paigares das annimmt." |
| The how-to | The app opens no links (no opener capability, and the window refuses other pages), so it names the step itself. The details for the owner are a new section of `docs/runbooks/invite-classmate.md`, "Your own other devices in Test 2": why Tailscale does not work yet, the same computer as in Test 2, an SSH tunnel from a second computer (`ssh -N -L 8795:127.0.0.1:8795 …`, marked as not yet tried on hardware), and phones waiting for SP-TAILNET. |

## 3. Hints

- One line above the two fields: "Adresse und Code zeigt ein verbundenes Gerät unter Einstellungen › Heimserver › Weiteres Gerät koppeln, den ersten Code `paigares pair` auf dem Heimserver." The command is in the code face; the line is in the hints' size, two lines at 1280 px.
- Under Code only "8 Zeichen, gilt 10 Minuten."; under Adresse the example and the pairing link.
- "Einstellungen › Heimserver" is held together by non-breaking spaces in every message that names it (the intro, the hint of Gerät koppeln, the done page). The glossary's rule "home server, never server alone" now accepts a non-breaking space between the two words, since "Settings › Home server" needs one in English.
- The reserved space under each field stays: with the hints shorter, the line no longer takes the hint's height but that of its longest fixed messages, which stand hidden in the same grid cell (out of the accessibility tree). So the fields still never jump, at every width and in both languages.
- The repeated "Deine Notizen sind auf diesem Gerät sicher." is gone from the sheet's error state; the validity line stays empty there.

## 4. Device list

- No Trennen in the rows. A row is one target with a chevron, like the entry rows: its button holds the name and covers the row, its accessible name says what a tap does („Android“ trennen), and the meta line is its description (the first try put name and meta into the button with an `aria-label`, and axe reported `label-content-name-mismatch`). A tap opens the existing named dialog with Abbrechen focused.
- The own row is "Dieses Gerät" with "Linux, seit 10.11.2026" under it, and leaves the home server in its own words: "Dieses Gerät von Zuhause trennen?", "Von Zuhause trennen", and "Dieses Gerät ist von Zuhause getrennt." in the live region.
- One verb pair: this device *verbindet* itself with the home server, another device is *gekoppelt*. "Gerät koppeln…" is now "Weiteres Gerät koppeln" (English "Pair another device"), with the chevron of its sibling row and no ellipsis; the dialog has the same title.

## 5. Offline section

- The status line names the last sync: "Zuhause ist gerade nicht erreichbar, zuletzt synchronisiert 11:55. Paigares versucht es weiter, deine Notizen sind auf diesem Gerät sicher."
- Erneut versuchen is a quiet text action under it, since Paigares retries by itself.
- The paired devices stay listed, read-only, without chevrons. The core asks the home server for the list each time and has none without a connection, so the UI keeps the list it last received for this pairing in the web view's storage and shows that; leaving the home server or being removed forgets it (plan line "Koppeln, Geräteliste ohne Verbindung"). A device that never listed its devices still says "Ohne Verbindung zum Heimserver ist die Geräteliste nicht da." The beauty shot `pair-offline` opens the connected section first, as a device does before it goes offline.

## 6. No answer marks the address

`pair.unreachable` now marks the address field like `pair.insecure`: `aria-invalid`, the red border, and focus on it when the form was sent; a check on leaving the field keeps focus where it went, as before. Editing the address clears the mark. The e2e test checks both.

## Kept as the raters asked

Bottom sheets with full-width buttons on phones, the named destructive confirmation, the wrong code staying selected with the tries left, the reserved lines, the skeletons, and the identity line before connecting, now worded so it does not read as already running: "Heimserver „Zuhause“ antwortet. Beim Verbinden werden 7 Kurse hochgeladen. Danach hast du sie auf jedem Gerät."

## Checks

`pnpm run build`, `test`, `check`, `lint`, `i18n:check`, the behave audit (no count rose), and `e2e/tests/pair.spec.ts` with `settings.spec.ts` in Chromium (38 passed).
