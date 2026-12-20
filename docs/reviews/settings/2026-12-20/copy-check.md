# Copy check of Koppeln (pair), 20 December 2026

Source of the text: shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1` (`pair-identity`, `pair-show`, `pair-section-ready`, `pair-done`, `pair-code-wrong`, `pair-unreachable`) read in screen order, German and English, checked against `packages/i18n/messages/{de,en}.json`. No browser was used. Rule: a content word of four letters or more that appears three times or more, each less than four lines after the previous one. Demo names ("Zuhause", "Linux") are mock data.

## Result by area (before)
| Area | German | English |
| --- | --- | --- |
| Verbinden, identity step (12 lines) | no stutter by the rule | no stutter |
| Gerät koppeln (sheet, 9 lines) | no stutter | no stutter |
| Heimserver section (13 lines) | **stutter**: Gerät (lines 3, 4, 6), gekoppelt (6, 9, 12), Trennen (7, 10, 13) | **stutter**: device (3, 4, 6), paired (6, 9, 12), Unpair (7, 10, 13) |

## Findings
1. **Defect (copy).** Heimserver section: "Gerät koppeln…", "Geräte", "Dieses Gerät, gekoppelt am 10.11.2026" put the term Gerät in three lines in a row, and every row repeats "gekoppelt am". `de.json` `device_paired`, `device_this_paired`; `en.json` the same keys (`pair-section-ready-412x915-paigares-dark.png`).
2. **Cosmetic.** "Trennen" / "Unpair" repeats in each row. It is the row action of a list and carries the device name in its accessible name, so it stays. Not a finding to fix; listed because the rule flags it.
3. **Cosmetic, near miss.** Verbinden, identity step: the address `127.0.0.1:8795` appears four times in 12 lines (field, hint example, card, button) and "verbunden/verbinden" in lines 2, 7, 11, 12 with gaps of 5, 4, 1, so the rule does not fire but it reads as a stutter (`pair-identity-1280x800-paigares-light.png`).
4. **Cosmetic.** Two verbs for one concept: the new device "verbindet" (Mit Heimserver verbinden, Verbunden mit …), the old one "koppelt" (Gerät koppeln, gekoppelt am). `pair_show_used` in the spec says "ist verbunden". Both are in the glossary spec, so keep, but do not mix them in one sentence.
5. **Cosmetic.** `pair_show_hint` says "Einstellungen › Heimserver" but the row on the new device is "Mit Heimserver verbinden…"; name the row.

## Before and after
| Where | Before (de) | After (de) |
| --- | --- | --- |
| heading above the list | Geräte | Gekoppelt |
| own device meta | Dieses Gerät, gekoppelt am 10.11.2026 | Dieses Gerät, 10.11.2026 |
| other device meta | gekoppelt am 08.12.2026 | 08.12.2026 |
| address hint | Zum Beispiel http://127.0.0.1:8795. Du kannst … | Zum Beispiel https://zuhause.example.ts.net. Du kannst … |
| card note | Danach hast du sie auf jedem verbundenen Gerät. | Danach hast du sie auf jedem Gerät. |
| primary button | Verbinden mit Zuhause (127.0.0.1:8795) | Verbinden mit Zuhause |
| sheet hint | … Einstellungen › Heimserver und gib Adresse und Code ein. | … Einstellungen › Heimserver › Mit Heimserver verbinden und gib Adresse und Code ein, oder füge den Koppel-Link ein. |

| Where | Before (en) | After (en) |
| --- | --- | --- |
| heading above the list | Devices | Paired |
| own device meta | This device, paired on 10.11.2026 | This device, 10.11.2026 |
| other device meta | paired on 08.12.2026 | 08.12.2026 |
| address hint | For example http://127.0.0.1:8795. You can … | For example https://home.example.ts.net. You can … |
| card note | After that you have them on every connected device. | After that you have them on every device. |
| primary button | Connect to Zuhause (127.0.0.1:8795) | Connect to Zuhause |

The host stays in the card, one line above the button. The Test 2 loopback address (spec, "As built") then no longer shows in the hint; if the owner wants it kept, keep it in the hint and drop it from the button only.

## Re-check of the rewrite
Scripted on the same line order: Heimserver section DE no stutter except "Trennen" (finding 2, kept); Verbinden DE no stutter. EN: "Pair device…", "Paired" and "Unpair" are three forms of one word in lines 3 to 7 (gaps 1, 3); this is the same word family the rule only catches by form, so a reader may still see it. If so, use "Linked" for the heading (glossary change needed) or accept.
Parity: both catalogues carry the same keys; the English `pair_show_*` keys match the German ones.
