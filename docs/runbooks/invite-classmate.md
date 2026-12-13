# Runbook: invite a classmate to your home server

**Status:** draft from the plan (sections "Zusammenarbeit" and "Sicherheit"). A real classmate tests it in M7, and the result goes to `docs/research/m7-join/report.md`. UI labels are the plan's German terms; the join screen's final texts come from its screen spec.

**Who does what:** you are the owner and admin of the home server. Your classmate needs their own device, a Tailscale account and about 15 minutes. Count the steps of both of you; the M7 test measures that total.

Tailscale's own menus could not be checked while this was written (tailscale.com was not reachable), so the names of its menu items are given as "probably". Correct them after the first real run.

## Before you start

- The server runs in mode (a) or (b) behind `tailscale serve`, with MagicDNS and HTTPS certificates switched on in the tailnet (owner step 7 of the plan). Until M8 its tailnet name is `paigares-next`.
- Tell your classmate what this means for their data. Paigares has no end-to-end encryption: as the admin you can read everything on your server, and the sharing screen says so. Marks, study history, name and student id stay private towards other members, but they are stored on your server too.
- Tailscale's machine sharing gives your classmate access to this one machine, not to the rest of your tailnet. Your access rules (ACLs) should still allow the shared user only the server's HTTPS port.

## 1. Share the server in Tailscale (you)

1. In the Tailscale admin console, open the machine `paigares-next` and choose its sharing option (probably "Share…").
2. Send the share link to your classmate over a channel you both trust.

## 2. Invite the person in Paigares (you)

1. Einstellungen › Heimserver › Personen › **Einladen**.
2. Paigares shows a link and a QR code. The invitation holds a 128-bit token, is valid for 7 days, works once and can be revoked in the same list.
3. Hand it over: let your classmate scan the QR from your screen, or send the link.

## 3. Connect the device (your classmate)

1. Install Tailscale, sign in with your own account and accept the share link. The server now shows up in Tailscale's device list.
2. On Android, switch off any other VPN (for example the university's): Android runs only one VPN at a time.
3. Install Paigares from the project's GitHub releases. Until 1.0, releases install as "Paigares Next" with the id `io.github.sirjulss.paigares.dev`, next to Paigares 0.3.
4. In Paigares: **Mit Heimserver verbinden** → **QR scannen** (or open the invitation link) → check name and address → **Verbinden mit <Name> (<Host>)**. Paigares rejects every `http://` link.
5. The first connection shows "N Kurse werden hochgeladen" with a switch per course. Switch off every course that should not be on this server. Those stay `local_only` and never leave the device.

A browser works too: open the server's HTTPS address, which the invitation names, and sign in with the invitation. In mode (b) the browser shows courses read-only.

## 4. Share the course (you)

1. In the course: **⋮** → **Teilen** → type the name → **Einladen**. "Kann bearbeiten" is preselected; choose "Kann ansehen" for read-only access.
2. Your classmate finds the course under **Mit mir geteilt**.
3. On an exercise sheet, assign tasks with the Zuständig chip, so the page header shows "Lena, Aufgabe 2" while she writes.

## When it does not connect

The join screen checks whether the device can reach the server and names the cause. The texts below are drafts.

| Cause | The join screen says (draft) | What helps |
| --- | --- | --- |
| Tailscale is off on this device | "Tailscale ist auf diesem Gerät nicht verbunden." | Open Tailscale and connect |
| Another VPN is running (Android) | "Ein anderes VPN ist aktiv. Android erlaubt nur eins." | Switch the other VPN off while you sync |
| The share was not accepted, or was revoked | "Der Heimserver ist in deinem Tailscale nicht sichtbar." | Accept the share link; the owner checks the share |
| The server is off or restarting | "Der Heimserver antwortet nicht." | The owner checks the server (`docker compose ps`, `/livez`) |
| The campus network blocks UDP | No message: Tailscale falls back to a relay | Nothing to do; sync takes up to 5 s instead of 2 s (budget row 11) |
| The invitation expired, was used or revoked | "Diese Einladung gilt nicht mehr." | Ask for a new invitation |
| WireGuard setup: the certificate does not match the fingerprint from the QR | "Der Fingerabdruck passt nicht. Nicht verbinden." | Do not connect; compare the fingerprint with the owner |
| The app is older than the server allows (`min_client`) | "Aktualisiere Paigares, um zu synchronisieren." | Install the current release |
| Connected, but the course is missing | (no error) | The owner has not shared the course yet (step 4) |

## Ending access

- **Remove the person from a course:** **⋮** → **Teilen** → the person → remove. This is one of the few dialogs: it names the person and the course. Anything they wrote offline that their new role forbids becomes a private conflict copy in a course of their own.
- **Remove the account or a device:** Einstellungen › Heimserver › Personen. Revoking a device needs a named confirmation too.
- **Revoke the invitation** in the same list while it is still unused.
- **Stop the Tailscale share** in the admin console, so the device cannot reach the server any more.

Copies already on the classmate's devices stay readable there; the screen says so.

## After the M7 test

Write down in `docs/research/m7-join/report.md`: every step both of you took, where it stuck, which cause the join screen named, and how long it took. Fix this runbook and the join screen's texts from that.
