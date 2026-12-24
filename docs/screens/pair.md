# Screen: Koppeln (Pair)

| Field | Value |
| --- | --- |
| Id | `pair` |
| Milestone | Test 2 (27 December 2026) |
| Scope tier | v1 (plan, "Umfang": "Dein Konto am Heimserver, Geräte koppeln"); Test 2 builds the code and link flow and the device list with Trennen (owner's decision of 20 December 2026) |
| Spec status | built for Test 2 (pull request after #53); the section "As built in Test 2" lists where the build differs from the text below |
| Beauty tier | rare (bar 8): every action is R (ADR-0036) |
| Depends on | `settings` (the section "Heimserver" lives there and gets a pointer from `settings.md`); the home server's pairing endpoints (sync and server branches) |

## As built in Test 2

The build follows this spec. Where the spec was silent, contradicted itself or asked for something Test 2 does not have, the plainest option was taken (plan, 20.12.2026):

- **Courses block:** the identity line (below) says how many courses will be uploaded; the switch per course (`local_only`) is not built, because the data model has no `local_only` yet (issue #61). Every course is uploaded.
- **Editing the code keeps the identity line.** Only a changed address removes it (it belongs to the address). Otherwise criterion 3's four taps would need a fifth: type the address, see the card, type the code, check again.
- **Device rows say "seit 19.12.2026"** under the heading "Gekoppelt", not "zuletzt am": the home server does not record when a device was last seen (plan, "Heimserver, Konto und Geräte"). The key `device_last_seen` is not used. "Geräte" and "gekoppelt am" in every row put the same words into three lines in a row (copy check of 20 December 2026). The own row is named "Dieses Gerät" with its platform in the meta line ("Linux, seit 10.11.2026"). After a revoke, focus moves to the next row, else to the heading "Gekoppelt".
- **Tapping a device row asks; no Trennen button in the rows** (polish loop 2; this replaces the Trennen at the end of every row). A row is one target of 72 dp on every width, with a chevron at its end like the entry rows above it: its button holds the name and covers the whole row, its accessible name says what a tap does („Android“ trennen), and the meta line is its description. The tap opens the named dialog of the table above. The own row leaves the home server in its own words: "Dieses Gerät von Zuhause trennen?", the body "Dieses Gerät synchronisiert danach nicht mehr. Deine Notizen bleiben auf ihm. Du kannst es wieder verbinden.", the danger button "Von Zuhause trennen", and the live region "Dieses Gerät ist von Zuhause getrennt.".
- **One verb pair:** this device *verbindet* itself with the home server (Mit Heimserver verbinden, Verbunden mit Zuhause, Von Zuhause trennen); another device is *gekoppelt* (Weiteres Gerät koppeln, Gekoppelt, „Android“ trennen). The entry row and the surface are called "Weiteres Gerät koppeln" (English "Pair another device").
- **`sheet.codeUsed` is not built:** it needs the push of open question 7. The surface shows the code until it expires; the device list shows the new device the next time it loads.
- **Registry places:** the buttons of the Verbinden form carry the place `row`, like the form controls of Einstellungen, and are not counted. The registry gate allows only M and L actions as counted controls at rest, and these are R; an exception would need the owner's decision. Controls at rest on Verbinden by the counting rule: 1 (‹).
- **Offline, removed, outdated:** the section has one status line for each (`server_status_offline`, `server_status_revoked` with Mit Heimserver verbinden, `server_status_outdated`). A device the home server removed, or an app it finds too old, also gets one toast on whatever screen is open; nothing else about the home server shows outside Einstellungen (plan, P7).
- **Offline keeps the list** (polish loop 2): the status line names the last sync ("Zuhause ist gerade nicht erreichbar, zuletzt synchronisiert 11:55. Paigares versucht es weiter, …"), Erneut versuchen is a quiet text action under it (Paigares retries by itself), and the paired devices stay listed, read-only, without chevrons. The core asks the home server for the list each time and has none without a connection, so the UI keeps the list it last received for this pairing (address and device id) in the web view's storage, next to the theme, and shows that one; leaving the home server or being removed forgets it. Without such a list (the device never listed its devices) the section says "Ohne Verbindung zum Heimserver ist die Geräteliste nicht da.". The beauty shot `pair-offline` therefore opens the connected section first.
- **One line above the fields says where both come from** (polish loop 2, `pair_intro`): "Adresse und Code zeigt ein verbundenes Gerät unter Einstellungen › Heimserver › Weiteres Gerät koppeln, den ersten Code `paigares pair` auf dem Heimserver." The command is set in the code face; "Einstellungen › Heimserver" is held together by non-breaking spaces here and in every other message that names it. The address hint keeps the example and the link: "Zum Beispiel https://zuhause.example.ts.net. Du kannst auch den Koppel-Link einfügen." The loopback address of Test 2 is not the example: on another device it cannot connect.
- **The https dead end names the next step.** In Test 2 no other device can reach the home server over `https://` yet: it listens on loopback only and answers only a loopback `Host`, and the app takes TLS only with a pinned certificate (plan, 20.12.2026, "App-Sync, TLS"), which `tailscale serve` does not give. So the step named is the one that works. A non-loopback `http://` address gets `error_pair_https`: "Diese Adresse braucht https://. Verbinde vorerst Paigares auf dem Computer des Heimservers, dort mit http://127.0.0.1." The app opens no links (no opener capability is granted, and the window refuses other pages), so it names the step itself; `docs/runbooks/invite-classmate.md`, section "Your own other devices in Test 2", has the details for the owner, an SSH tunnel from another computer among them.
- **Weiteres Gerät koppeln on a loopback home server** (Test 2 runs it on 127.0.0.1) shows a warning under the address, not a grey footnote: the warning fill and sign, then "Vorerst kann sich nur Paigares auf diesem Computer verbinden." in label weight (`pair_show_local`) and "Andere Geräte kommen über Tailscale mit https:// dazu, sobald eine spätere Version von Paigares das annimmt." (`pair_show_local_next`). The hint names both ways in: address and code, or the pairing link (`pair_show_paste_hint`).
- **No identity card: an identity line.** Who answered shows in the address field's own line, in place of its hint: "Heimserver „Zuhause“ antwortet." in label weight, then the courses sentence, which says what connecting will do ("Beim Verbinden werden 7 Kurse hochgeladen.", `pair_identity_upload`), so it does not read as already running. The address shows once, in the field, in one face; the primary button says "Mit Zuhause verbinden" without the host (`action_pair_connect`). A card inserted between the code field and the button moved the button under a pointer heading for it (UX audit of 20 December 2026). The fingerprint lines of WireGuard-TLS will need room again; that is not Test 2.
- **No message block.** A failure of the home server itself (`pair.unreachable`, `pair.failed`, `pair.version`, and with WireGuard-TLS `pair.certificate` and `pair.fingerprint`) shows in the same address line in the danger colour, without a heading: "Keine Antwort von http://127.0.0.1:8795. Deine Notizen sind auf diesem Gerät sicher. Prüfe die Adresse und den Heimserver." names the address that was tried, and `error_pair_failed` names the home server ("Das Verbinden mit Zuhause hat nicht geklappt."), so the page still says what Erneut versuchen retries. The page's one button then says Erneut versuchen.
- **No answer marks the address** (polish loop 2): `pair.unreachable` makes the address the field with the mistake, as `pair.insecure` does: `aria-invalid`, the red border, and focus on it when the form was sent (a check on leaving the field keeps focus where it went). Editing the address clears it.
- **Every line under a field keeps one height.** Hint, mistake, answer or failure share one grid cell; the hint stays in it, hidden, while something covers it, and the longest fixed messages of that line stand in the cell too, hidden and out of the accessibility tree (under the address: no answer from an address as long as the example, the https message, an answer with seven courses; under the code: the rate limit, a wrong code with "Noch 3 Versuche.", a used code). So the line is as tall as its longest message at every width and in both languages, and nothing on the page moves between ready, checking, answered, a mistake and a failure. Only an address or a home server name far longer than the example can make its line taller.
- **The wait lives in the button.** `form.checking` and `form.submitting` have no visible status line: after 100 ms the button says "Prüft …" or "Verbindet …" beside a turning ring (Lucide `loader-circle`; it stands still with reduced motion) and carries `aria-disabled` (it keeps focus, a press does nothing). The button keeps one width in every state: at least the code field's width (320 px) from 600 px up, the full width below. The visually hidden polite live region says "Paigares prüft den Heimserver.", who answered, a failure that shows where focus is not, "Paigares verbindet." and "Verbunden mit Name".
- **A check that fails on leaving the address keeps focus** where the user went (the code field); the live region says why. Only a sent form moves focus to the field with the mistake.
- **The code hint** is only "8 Zeichen, gilt 10 Minuten."; where a code comes from is the line above the fields. A code is always needed, also for the first device (open question 2), so the field stays. Both fields carry `aria-required`. The rate-limit message adds that the new code has 16 characters.
- **A field with a mistake has one outline:** while it has focus, the focus ring takes the danger colour and the border is the plain one.
- **Done** adds one line: "Das läuft im Hintergrund weiter. Dieses Gerät steht jetzt unter Einstellungen › Heimserver."
- **Weiteres Gerät koppeln is a centred dialog from 600 px up,** like the revoke dialog, and stays a bottom sheet below; both are as tall as their content. The full-height slide-over of this spec left three quarters of its height empty. The surface keeps one frame in every phase (the hint, the code's place, the address, the validity line and the buttons), so loading, code, expired and no code have the same height. Buttons: Schließen, then the main action, at the end of the row; on phones the main action on top. The main action is one button whose label and action follow the phase (Koppel-Link kopieren, Neuen Code zeigen, Erneut versuchen); all its labels stand in one cell and only the current one is seen and named, so it is as wide as the widest and Schließen never moves. While the code loads it is Koppel-Link kopieren with `aria-disabled` and a quiet fill (`accent-soft`), so it does not look pressable.
- **Koppel-Link kopieren confirms inside the dialog,** not with a toast: a toast lives in the page, which a modal dialog makes inert and covers. For 2 s the button says "Koppel-Link kopiert", and the dialog's own polite live region says it; the same region says "Der Code ist abgelaufen." and that no code came.
- **No code (`sheet.error`)** says "Gerade kam kein Code vom Heimserver." in the code's place, with Erneut versuchen; the validity line stays empty (the reassurance there repeated what the section says). "Ohne Verbindung zum Heimserver" contradicted the line "Verbunden mit Zuhause" behind the dialog.
- **Erneut versuchen is a primary button in the form and the dialog**, and in the section when its status could not load; in the offline section it is a quiet text action (above).
- **Entry rows:** "Mit Heimserver verbinden" and "Weiteres Gerät koppeln" both have a chevron and no ellipsis, the second although it opens a dialog, so the two sibling rows look alike (polish loop 2).
- **Mock states** use `&server=` next to `?mock=demo`: `ok`, `offline`, `revoked`, `unreachable`, `codewrong`, `codeexpired`, `codeused`, `ratelimit`, `shortcode` (`tools/beauty-shots/states.mjs` has the list of shots).

## Job

Once per device, and again after a reinstall: the student connects a new device to their own home server, or shows a code on a connected device so another one can join. Keyboard and mouse on R1 in Test 2; pen and finger work the same. Expanded and medium; compact must work but has no scanner in Test 2.

The spec covers three surfaces that belong together:

1. **Verbinden** (the new device): a page, route `#/pair`.
2. **Gerät koppeln** (the connected device): a slide-over (expanded, medium) or bottom sheet (compact) that shows the code.
3. **Heimserver** (section of Einstellungen): status line, the two entry rows and the device list.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** Verbinden is the Form pattern as a wizard (plan: "Settings; Assistent"). It stays one page with three states instead of three pages, so the way back is always one `‹`. Gerät koppeln is a surface (surfaces: a code to read plus two actions is a slide-over or sheet, never a page). Heimserver is a section of the Settings pattern.
- **Anatomy of Verbinden, top to bottom** (one column capped at the page width):
  1. Header: `‹ Zurück` (to Einstellungen), H1 "Mit Heimserver verbinden". Nothing is saved before the last button, so `‹` is also the way to cancel; there is no second "Abbrechen".
  2. Two fields: "Adresse" and "Code", each with a visible label and a helper line (never a placeholder). The address field also takes the whole pairing link (`paigares://pair?s=…&c=…&fp=…`): pasted, it fills address and code and keeps the fingerprint out of sight until the identity card shows it.
  3. **Identity card** (state 2), directly under the fields: "Heimserver „Name“", the address, and, only with WireGuard-TLS (not in Test 2, so not built then), the SHA-256 fingerprint in groups of four (Atkinson Hyperlegible Mono, one line per 16 characters). It appears when the address field loses focus or a link is pasted, after `GET /api/v1/hello` answered. Editing address or code removes the card again.
  4. The device's name is not asked here: it defaults to the platform ("Linux", "Windows", "Android"; never the host name, which can hold a real name). Renaming lives in the device row of the list (conditional on open question 5).
  5. **Courses block** (only when this device holds courses): the heading "7 Kurse werden hochgeladen", one hint line, one row per course with its name, meta line and a switch (on). A switch that is off keeps that course `local_only`. When the device holds no course but the home server does: one line "Die Kurse deines Heimservers kommen auf dieses Gerät."
  6. One primary button. Its label follows the state: "Heimserver prüfen" before the card (Enter in either field also runs it), then "Verbinden mit Name (Adresse)" (plan, screen table).
- **State 3, done:** the form is replaced by "Verbunden mit Name", one line ("7 Kurse werden hochgeladen." or "Dein Heimserver hält N Kurse.") and the primary "Zu den Kursen". `‹` still works and leaves for Einstellungen.
- **Anatomy of Gerät koppeln:** title "Gerät koppeln"; one instruction line; the code in groups of four, two groups normally and four while the home server is flooded with wrong codes (`--type-h2`, Atkinson Hyperlegible Mono, selectable; the screen shows the characters as the home server sends them, and the server's alphabet is its business); the home server's address as a selectable line next to the code (so the new device can type both); the line "Gilt bis 14:32"; buttons "Koppel-Link kopieren" and "Schließen". After the code expires or is used, the code is replaced by the matching message, and "Neuen Code zeigen" joins the buttons. Three controls at most.
- **Anatomy of the section Heimserver in Einstellungen** (rows of the Settings pattern, `data-place="row"`):
  - not connected: a text line "Nicht verbunden. Deine Notizen sind auf diesem Gerät." and one row "Mit Heimserver verbinden…" (opens `#/pair`);
  - connected: a text line "Verbunden mit Name, zuletzt synchronisiert 14:02" and one row "Gerät koppeln…" (opens the slide-over); then the heading "Geräte" and one row per device: name (label), meta line "zuletzt am 19.12.2026", for the own device the word "Dieses Gerät" in the meta line, and the button "Trennen" at the row's end.
  - The device list shows fewer than 50 rows by design (E3: a count line only, no pager).
- **Narrow line:** below 600 px the page margin is 16 px, the primary button sits at the foot, full width, in thumb reach, and the form scrolls above it; with the on-screen keyboard open the fields stay on screen. The slide-over becomes a bottom sheet, the buttons full width, one under the other. Device rows put "Trennen" on its own line under the meta line (as the Papierkorb rows do).
- **Left out in Test 2:** the QR code and the camera scan (the Android app waits; a code nobody can scan is a dead feature, and a QR renderer is a dependency without a need yet), Tailscale and WireGuard set-up help, the account and people screens (plan: collaboration comes after v1.0), the admin's first-start setup code and any account screen (the first account is made with the server CLI).
- **Page share:** not applicable.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-form`, `ui-ux-passive` and `ui-ux-dialog`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Verbinden | `form.ready` | page opens | the two empty fields; the primary "Heimserver prüfen"; focus in the address field |
| | `field.invalid` | on-blur, on-submit | under the field and `aria-invalid`: empty address, not a valid address, `http://` ("Paigares verbindet nur über https://, außer mit diesem Gerät."), code not 8 or 16 characters of the code alphabet (checked in the form, and the server answers `error.pair_code_malformed` at once without counting a try); cleared on the next keystroke |
| | `form.checking` | on-async, after 100 ms | the line "Paigares prüft den Heimserver." (`role="status"`) under the address field; the fields stay editable; nothing before 100 ms |
| | `form.identity` | hello answered | the identity card; the primary changes its label; focus stays where it was |
| | `form.submitting` | on-submit | the button stays and shows the line "Paigares verbindet."; a second press does nothing; the fields are read-only |
| | `pair.codeWrong` | server answers wrong code | under the code field: "Der Code stimmt nicht. Prüfe ihn auf dem anderen Gerät." and, when the server sends `tries_left` (only below 5), "Noch 3 Versuche."; the code field is selected for retyping |
| | `pair.codeExpired` | server answers expired | under the code field: "Der Code ist abgelaufen. Zeige auf dem anderen Gerät einen neuen Code." |
| | `pair.codeUsed` | server answers used | under the code field: "Der Code wurde schon benutzt. Zeige auf dem anderen Gerät einen neuen Code." |
| | `pair.rateLimited` | `429 error.pair_rate_limited`: the home server's shared budget of 100 wrong codes in 10 minutes is spent (by anyone, plan line "Heimserver, Koppel-Codes") | under the code field: "Gerade kommen zu viele falsche Codes an. Zeige auf dem anderen Gerät einen neuen Code." The new code is then 16 characters long and works at once; the code field keeps the address and takes the longer code. No retry button and no countdown |
| | `pair.unreachable` | hello or connect: no answer, timeout, DNS | a message block in place of the card: heading "Der Heimserver ist nicht erreichbar", the sentence "Deine Notizen sind auf diesem Gerät sicher. Prüfe Adresse und Netz.", and Erneut versuchen; the fields keep their content. Stays until dismissed or retried (errors do not time out). |
| | `pair.insecure` | `http://` or `ws://` to an address that does not resolve to loopback | handled as `field.invalid` above with "Paigares verbindet nur über https://, außer mit diesem Gerät."; no connection attempt. A loopback address (the resolved IP is in 127.0.0.0/8 or ::1) is accepted over `http://`; the name "localhost" alone does not count. The app resolves the name once, checks that IP, and connects to exactly that IP (no second lookup, so DNS rebinding cannot land elsewhere). Test 2's address field takes addresses only; a Unix socket is not enterable in the form (it is for the CLI and tests) |
| | `pair.certificate` (only with WireGuard-TLS, not in Test 2) | self-signed certificate and no fingerprint | message block: "Der Heimserver hat ein eigenes Zertifikat. Füge den Koppel-Link vom anderen Gerät ein, damit Paigares es prüfen kann." |
| | `pair.fingerprint` (only with WireGuard-TLS, not in Test 2) | certificate differs from the link's fingerprint | message block: "Das Zertifikat passt nicht zum Fingerabdruck im Koppel-Link. Paigares hat nicht verbunden." No way to override; the way out is a new link. |
| | `pair.version` | `min_client` or `protocol` mismatch | message block: "Dieser Heimserver braucht ein neueres Paigares. Aktualisiere Paigares." when this app is below `min_client`, else "Dieser Heimserver ist älter als dieses Paigares. Aktualisiere den Heimserver." |
| | `pair.failed` | connect failed after the card (network cut, server error) | message block: "Das Verbinden hat nicht geklappt. Es wurde nichts geändert." with Erneut versuchen |
| | `pair.done` | connected | state 3; the title moves focus to the H1 of the done state; the live region says "Verbunden mit Name" |
| Gerät koppeln | `sheet.loading` | code requested, after 100 ms | the sheet with a skeleton line where the code goes |
| | `sheet.ready` | code received | the code, the validity line, the two buttons; focus on the code (selectable) |
| | `sheet.codeExpired` | the expiry time passes (one timer set to that time, no countdown) | the code gives way to "Der Code ist abgelaufen."; "Neuen Code zeigen" appears and takes focus |
| | `sheet.codeUsed` | the home server reports the device joined (needs a push, open question 7) | "„Laptop“ ist verbunden." (live region); "Neuen Code zeigen" and "Schließen" |
| | `sheet.error` | no code (home server unreachable, offline) | "Ohne Verbindung zum Heimserver gibt es keinen Code. Deine Notizen sind auf diesem Gerät sicher." with Erneut versuchen |
| Device row | `dialog.confirm` | Trennen | a dialog that names the device (irreversible, E1): "„Laptop“ trennen?", body "Das Gerät kann sich danach nicht mehr synchronisieren. Seine Notizen bleiben auf ihm. Du kannst es neu koppeln.", buttons Abbrechen (focused) and „Laptop“ trennen (danger colour) |
| | `dialog.error` | revoke failed | the message inside the dialog, which stays open |
| | `action.done` | revoked | the row goes; focus moves to the next row, else to the heading "Geräte"; live region "„Laptop“ ist getrennt." No toast needed. |
| Own device | `dialog.confirm` | Trennen on the own row | same dialog, text "„Dieses Gerät“ trennen?", body "Dieses Gerät synchronisiert danach nicht mehr. Deine Notizen bleiben auf ihm." |

Rules to check: nothing here appears while the pen is down; the home server's name, address and fingerprint reach the screen only as text nodes; a pairing link only fills the form and never connects by itself (plan, threat table: deep links fill only this screen).

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools were not connected in this session, so no real product journey was opened (ui-compare: no screens described that nobody saw). Platform conventions only: devices of one owner are usually paired with a short-lived code or a link copied from the first device, and the new device shows what it is about to join. Paigares takes the short code with a copy link, shows what it connects to (name, address, fingerprint) before it connects, and keeps the code valid only 10 minutes; wrong codes count against one budget of the home server, not against a single code (plan line "Heimserver, Koppel-Codes"). It does not take a QR in Test 2.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

What Paigares does differently, and why: see the paragraph above; it rests on conventions, not on a product I looked at.

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages; `verbs`, `labels`, `errors`. Proposed keys only; `packages/i18n` does not change in this pull request.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `pair_title` | Mit Heimserver verbinden | Connect to home server | H1 and row label with … in the section |
| `pair_address_label` | Adresse | Address | the H1 already names the home server (no stutter) | |
| `pair_address_hint` | Zum Beispiel https://heimserver.example.ts.net. Du kannst auch den Koppel-Link einfügen. | For example https://homeserver.example.ts.net. You can also paste the pairing link. | helper |
| `pair_code_label` | Code | Code | |
| `pair_code_hint` | Der Code von einem schon verbundenen Gerät. Gilt 10 Minuten. | The code from a device that is already connected. Valid for 10 minutes. | helper; 8 characters, or 16 while the home server is flooded |
| `action_pair_check` | Heimserver prüfen | Check home server | primary before the card |
| `action_pair_connect` | Verbinden mit {name} ({host}) | Connect to {name} ({host}) | primary after the card; the plan's wording |
| `pair_checking` | Paigares prüft den Heimserver. | Paigares is checking the home server. | status |
| `pair_connecting` | Paigares verbindet. | Paigares is connecting. | status |
| `pair_identity_title` | Heimserver „{name}“ | Home server “{name}” | card heading |
| `pair_identity_fingerprint` | Fingerabdruck | Fingerprint | label; conditional on WireGuard-TLS, not in Test 2 |
| `pair_courses_title` | {count} Kurse werden hochgeladen | {count} courses will be uploaded | plural; one: "1 Kurs wird hochgeladen" |
| `pair_courses_hint` | Ausgeschaltete Kurse bleiben nur auf diesem Gerät. | Courses you switch off stay on this device only. | |
| `pair_courses_from_server` | Die Kurse deines Heimservers kommen auf dieses Gerät. | The courses on your home server will come to this device. | |
| `pair_done_title` | Verbunden mit {name} | Connected to {name} | |
| `pair_done_upload` | {count} Kurse werden hochgeladen. | {count} courses are being uploaded. | plural |
| `action_pair_done` | Zu den Kursen | Go to courses | |
| `error_pair_address_required` | Gib die Adresse deines Heimservers ein. | Enter the address of your home server. | |
| `error_pair_https` | Paigares verbindet nur über https://, außer mit diesem Gerät. | Paigares connects only over https://, except to this device. | shown for non-loopback `http://` |
| `error_pair_link` | Dieser Koppel-Link ist fehlerhaft. Zeige auf dem anderen Gerät einen neuen an. | This pairing link is broken. Show a new one on the other device. | a link with `http://` and a fingerprint |
| `error_pair_code_length` | Der Code hat 8 oder 16 Zeichen aus Buchstaben und Ziffern. | The code has 8 or 16 letters and digits. | also for `error.pair_code_malformed` |
| `error_pair_code_wrong` | Der Code stimmt nicht. Prüfe ihn auf dem anderen Gerät. | The code is wrong. Check it on the other device. | |
| `pair_tries_left` | Noch {count} Versuche. | {count} tries left. | plural |
| `error_pair_code_expired` | Der Code ist abgelaufen. Zeige auf dem anderen Gerät einen neuen Code. | The code has expired. Show a new code on the other device. | |
| `error_pair_code_used` | Der Code wurde schon benutzt. Zeige auf dem anderen Gerät einen neuen Code. | The code has already been used. Show a new code on the other device. | |
| `error_pair_rate` | Gerade kommen zu viele falsche Codes an. Zeige auf dem anderen Gerät einen neuen Code. | Too many wrong codes are arriving right now. Show a new code on the other device. | the new code has 16 characters and is never held back |
| `pair_unreachable_title` | Der Heimserver ist nicht erreichbar | The home server can’t be reached | |
| `pair_unreachable_body` | Deine Notizen sind auf diesem Gerät sicher. Prüfe Adresse und Netz. | Your notes are safe on this device. Check the address and the network. | |
| `error_pair_certificate` | Der Heimserver hat ein eigenes Zertifikat. Füge den Koppel-Link vom anderen Gerät ein, damit Paigares es prüfen kann. | The home server has its own certificate. Paste the pairing link from the other device so Paigares can check it. | conditional on WireGuard-TLS, not in Test 2 |
| `error_pair_fingerprint` | Das Zertifikat passt nicht zum Fingerabdruck im Koppel-Link. Paigares hat nicht verbunden. | The certificate does not match the fingerprint in the pairing link. Paigares did not connect. | conditional on WireGuard-TLS, not in Test 2 |
| `error_pair_version_app` | Dieser Heimserver braucht ein neueres Paigares. Aktualisiere Paigares. | This home server needs a newer Paigares. Update Paigares. | app below `min_client` |
| `error_pair_version_server` | Dieser Heimserver ist älter als dieses Paigares. Aktualisiere den Heimserver. | This home server is older than this Paigares. Update the home server. | server below the app's protocol |
| `error_pair_failed` | Das Verbinden hat nicht geklappt. Es wurde nichts geändert. | Connecting did not work. Nothing was changed. | |
| `action_retry` | Erneut versuchen | Try again | existing key, reused |
| `pair_show_title` | Gerät koppeln | Pair device | glossary term |
| `pair_show_hint` | Öffne auf dem neuen Gerät Einstellungen › Heimserver und gib Adresse und Code ein. | On the new device, open Settings › Home server and enter the address and the code. | the address is shown next to the code |
| `pair_show_valid` | Gilt bis {time} | Valid until {time} | |
| `pair_show_expired` | Der Code ist abgelaufen. | The code has expired. | |
| `pair_show_used` | „{name}“ ist verbunden. | “{name}” is connected. | live region |
| `pair_show_error` | Ohne Verbindung zum Heimserver gibt es keinen Code. Deine Notizen sind auf diesem Gerät sicher. | Without a connection to the home server there is no code. Your notes are safe on this device. | |
| `action_pair_link_copy` | Koppel-Link kopieren | Copy pairing link | |
| `toast_pair_link_copied` | Koppel-Link kopiert. | Pairing link copied. | |
| `action_pair_code_new` | Neuen Code zeigen | Show new code | |
| `action_close` | Schließen | Close | existing key if present |
| `server_title` | Heimserver | Home server | section heading |
| `server_none` | Nicht verbunden. Deine Notizen sind auf diesem Gerät. | Not connected. Your notes are on this device. | |
| `server_status` | Verbunden mit {name}, zuletzt synchronisiert {time} | Connected to {name}, last synced {time} | no middle dot |
| `devices_title` | Geräte | Devices | |
| `device_this` | Dieses Gerät | This device | meta line |
| `device_last_seen` | zuletzt am {date} | last seen {date} | |
| `action_device_revoke` | Trennen | Unpair | row button; accessible name "„{name}“ trennen" |
| `device_revoke_title` | „{name}“ trennen? | Unpair “{name}”? | |
| `device_revoke_body` | Das Gerät kann sich danach nicht mehr synchronisieren. Seine Notizen bleiben auf ihm. Du kannst es neu koppeln. | The device can no longer sync afterwards. Its notes stay on it. You can pair it again. | |
| `device_revoke_this_body` | Dieses Gerät synchronisiert danach nicht mehr. Deine Notizen bleiben auf ihm. | This device will no longer sync. Your notes stay on it. | |
| `device_revoke_confirm` | „{name}“ trennen | Unpair “{name}” | danger button names the item |
| `device_revoked` | „{name}“ ist getrennt. | “{name}” is unpaired. | live region |

Checks: du-form; every button starts with a verb; no middle dots; "Heimserver" and "Gerät koppeln" from the glossary; "Server" never stands alone; no exclamation marks, no "Bitte". The glossary has no term for the end of a pairing: request to add `unpair` ("trennen", "Unpair") to `packages/i18n/glossary.json` in the pull request that builds the screen.

## Registry actions

Every control comes from the action registry (ADR-0022). Frequency on this screen: M several times a minute, L every lecture, W weekly, R rarely.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | R | header | header | header | on `#/pair` |
| `server.connect` | Mit Heimserver verbinden… / Connect to home server… | server | – | R | row (Einstellungen) | row | row | not connected |
| `pair.check` | Heimserver prüfen / Check home server | search-check | Enter in a field | R | content (foot) | content | content | no card yet |
| `pair.connect` | Verbinden mit … / Connect to … | link | Enter in a field | R | content (foot) | content | content | card shown, no error |
| `pair.retry` | Erneut versuchen / Try again | rotate-cw | – | R | content | content | content | after `pair.unreachable`, `pair.failed`, `sheet.error` |
| `pair.done` | Zu den Kursen / Go to courses | arrow-right | – | R | content (foot) | content | content | state 3 |
| `device.pair` | Gerät koppeln… / Pair device… | monitor-smartphone | – | R | row | row | row | connected |
| `pair.link.copy` | Koppel-Link kopieren / Copy pairing link | copy | – | R | context | context | context | code shown |
| `pair.code.new` | Neuen Code zeigen / Show new code | refresh-cw | – | R | context | context | context | code expired or used |
| `pair.close` | Schließen / Close | x | Esc | R | context | context | context | slide-over open |
| `device.revoke` | Trennen / Unpair | unplug | – | R | row | row | row | connected, per device |

`ux-design-system.md` gives `device.pair` the icon `qr-code`; Test 2 shows no QR, so the action uses `monitor-smartphone` until the QR returns. Every icon named here must be in the sprite (`cargo xtask sprite`); a missing one is added in the build pull request. The device rows' "Trennen" and the dialog's two buttons are content of a row and a dialog.

| Width class | Controls at rest (counting rule) | Budget |
| --- | --- | --- |
| Compact, Verbinden | ‹ and the one primary = 2 (fields, switches and the identity card are form content) | ≤ 8 |
| Medium, Verbinden | same | ≤ 12 |
| Expanded, Verbinden | same | ≤ 12 |
| Gerät koppeln (context surface) | Koppel-Link kopieren, Schließen; plus Neuen Code zeigen after expiry = 2 to 3 | ≤ 6 |
| Device rows in Einstellungen | rows of the Settings pattern, `data-place="row"`, not counted (as in `settings.md`) | |

Gestures: none. Every action has a button; the shortcuts are Enter in a field and Esc.

## States

Every state is captured by `tools/beauty-shots` v2 with demo data (`?mock=…` names are proposals for the mock backend).

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Verbinden, empty | `#/pair` | `pair-ready` |
| Identity card with courses | `#/pair?mock=server`, address typed | `pair-identity` |
| Checking | `?mock=server&latency=1500` | `pair-checking` |
| Wrong code | `?mock=codewrong` | `pair-code-wrong` |
| Code expired | `?mock=codeexpired` | `pair-code-expired` |
| Rate limited | `?mock=ratelimit` | `pair-rate-limited` |
| Home server unreachable | `?mock=fail` | `pair-unreachable` |
| Done | successful connect in the mock | `pair-done` |
| Gerät koppeln, code shown | Einstellungen › Gerät koppeln | `pair-show` |
| Gerät koppeln, expired and used | `?mock=codeexpired`, `?mock=codeused` | `pair-show-expired`, `pair-show-used` |
| Gerät koppeln, error | `?mock=offline` | `pair-show-error` |
| Section Heimserver, not connected | `#/settings`, mock `server=none` | `pair-section-none` |
| Section Heimserver, connected with 3 devices | `#/settings`, mock `server=ok` | `pair-section-ready` |
| Revoke dialog | Trennen on a row | `pair-revoke` |
| Loading | `latency=1500` on the section and the sheet | `pair-loading` |
| Offline | the sheet and the check with the network cut: `pair.unreachable`, `sheet.error` | `pair-offline` |
| Dark theme | every state above in `paigares-dark` | `*-dark` |

## Acceptance criteria

1. Given a connected device, when the student opens Einstellungen › Heimserver › Gerät koppeln, then the code, its validity time and the two buttons show within 3 steps from the library (⋮, Einstellungen, Gerät koppeln).
2. Given a pairing link pasted into the address field, then address and code are filled, the identity card shows name, address and, for a pinned certificate, the fingerprint, and nothing connects until the primary button is pressed.
3. Given a new device with 7 courses, when the student pairs, then the courses block says "7 Kurse werden hochgeladen"; a course whose switch is off stays `local_only` and is not uploaded. A new device is paired in at most 4 taps from the library (⋮, Einstellungen, Mit Heimserver verbinden, Verbinden mit …) plus typing.
4. With keyboard alone the whole flow works: Tab order is `‹`, address, code, switches, primary; Enter in a field runs the primary; Esc in the slide-over closes it and returns focus to "Gerät koppeln…".
5. A wrong code shows "Der Code stimmt nicht…" under the code field, keeps the address, selects the code and does not reveal whether the address was right; a malformed code is answered in the form without a request; an expired code, a used code and the home server's wait (429) each show their own message with the way out (a new code on the other device, which is 16 characters during the wait and pairs at once).
6. If the home server is not reachable, nothing is changed on the device, the fields keep their content and the message says the notes are safe; Erneut versuchen repeats the call.
7. A non-loopback `http://` address (a LAN address, a public name, a name resolving to a non-loopback IP) is refused in the form before any request with `error_pair_https`; `http://127.0.0.1` and `http://[::1]` connect. The app resolves a name once, checks the resolved IP, and connects to exactly that IP, so a second lookup cannot land elsewhere (DNS rebinding). Test cases: `localhost` resolving to 127.0.0.1 is accepted; a name resolving to a non-loopback IP over `http://` is refused; a name that resolves to loopback at the check and elsewhere at a second lookup never reaches the second address. With WireGuard-TLS (not in Test 2): a certificate that is not trusted and has no fingerprint, or does not match it, never connects.
8. A screen reader announces: the status lines ("Paigares prüft den Heimserver.") and results ("Verbunden mit Name", "„Laptop“ ist verbunden.") through one polite live region; each error is tied to its field with `aria-describedby`; the code is announced character by character in groups of four; the revoke dialog names the device.
9. Trennen opens a dialog that names the device with Abbrechen focused; after the revoke the row is gone and the next row has focus; a revoked device's next sync call fails with a message that offers Mit Heimserver verbinden… (sync group, not this screen).
10. The code expiry runs on a single timer set to the expiry time; with the slide-over closed or the page left no timer remains (budget row 12).
11. At 360, 412, 800, 1280 and 1920 px nothing scrolls sideways; targets are 48 dp on touch and pen and 40 px with a mouse only; axe finds nothing serious or critical, light and dark.

## Performance

Budget rows: 5 (opening the slide-over and the page p95 ≤ 100 ms to the next paint, with the code arriving after the request); 12 (no timer or animation frame at rest, apart from the one expiry timer while the code is on screen). The pairing round trips are not on a budget row; they are covered by the server's own tests.

## Beauty round

Filled in after the round; evidence in `docs/reviews/pair/<date>/`. Tier: rare, bar 8 (ADR-0036); the screen never blocks a release and open findings become issues.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 20 December 2026 | 1 | rare (8) | 8 | 7 | 7 | 7 | Nein | fail | `docs/reviews/pair/2026-12-20/` |
| 20 December 2026 | 2 | rare (8) | 8 | 7 | 7 | 7 | Nein | fail | `polish-1.md` |
| 20 December 2026 | 3 | rare (8) | 8 | 8 | 8 | 7 | Nein | pass (rare, not blocked; issues #80 to #83) | `polish-2.md`, `decision.md` |

## Changes to other specs

Needed in the build pull request, not made here: `settings.md` gains the section "Heimserver" (status line, the two entry rows, and the device list if open question 5 is answered yes) and a pointer to this spec; the section is not counted against its controls at rest (rows).

## Skills run

Before a screen (CLAUDE.md §4): page-patterns (Form as wizard, Settings section), surfaces (slide-over for the code, dialog for Trennen), ui-ux with ui-ux-form, ui-ux-passive and ui-ux-dialog, ui-compare (no UXKIN tools, so conventions only), ux-copy and unslop on the DE and EN texts. Changes: the address label shortened to "Adresse" (stutter with the H1), the primary's label changes instead of a disabled button, Trennen's dialog focuses Abbrechen.

## Open questions

1. **Loopback in Test 2 (decided by the owner, 19 December 2026).** `http://` and `ws://` are allowed for loopback only: the check uses the resolved IP address (127.0.0.0/8, ::1) or a Unix socket (CLI and tests only; the form takes addresses only), never the name "localhost" alone; every other address needs TLS, also in the home network. The code change comes with a test and a `/security-review` because it touches sync and pairing. See `pair.insecure` and acceptance criterion 7.
2. **The first device and the account (decided by the owner, 19 December 2026).** The first account is created with the server CLI (`paigares user add`), which prints a normal pairing code. The app has no account screen.
3. **QR code and scanner.** Options: (a) none in Test 2 (this spec); (b) show the QR on the connected device, scan comes with Android; (c) both. Recommendation: (a); the plan's "QR scannen" returns with the Android app, together with the renderer's ADR.
4. **"Mit Heimserver verbinden" on the first start of the library.** The UX design puts it as a secondary action in the empty state. Options: keep it in Einstellungen only (4 taps); or add it to the empty state as a second R action at rest (needs an entry in `REST_EXCEPTIONS` and changes a frequent screen, bar 9). Recommendation: Einstellungen only for Test 2, and watch the owner's test.
5. **Device list and Trennen in Test 2 (decided by the owner, 20 December 2026: yes, in Test 2).** Everything in this spec about the device list, the dialog and the keys `devices_*`, `device_*` and `action_device_revoke` is conditional on this answer. The plan names revoking per device (threat table) but does not put it into Test 2. Options: include it (this spec; the server needs the endpoint anyway for lost devices); leave the list out and let the CLI revoke. Recommendation: include; the list is also the only place that shows the pairing worked. Not decided.
6. **Wording of "Trennen".** The plan says "widerrufen" in the threat table and `.ux-profile.md` says "revoke a device". Recommendation: "Trennen" in the UI, because "Zugriff widerrufen" reads like an account term.
7. **A "device joined" push.** `sheet.codeUsed` and the live message need the home server to tell the showing device that its code was used. Neither the plan nor the architecture lists such an event. Ask the sync and server agents; without it the sheet shows the code until it expires and the device list updates on its next load.
