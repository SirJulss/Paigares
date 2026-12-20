# UI review: editor

Purpose: write by pen in a lecture; the one thing: switch pen and highlighter and change their look with no detour. User: a student on R1 or a phone. Seen: shots at R1, 800, 412, light and dark (`bar-shots/2026-12-20`). Design system and profile read.

## Must fix
1. DEFECT: changing colour or width is a hidden gesture (tap the active tool again). No sign on either icon. `editor-ready-r1-paigares-light.png`. Fix: a small chevron or dot ring on the active tool, or a tooltip line "Nochmal drücken: Farbe und Breite".
2. DEFECT: slider unfilled track is about 2.1:1 in light. `editor-pen-r1-paigares-light.png`. Fix: use the strong border colour for the track.

## Should fix
3. COSMETIC: the popover has no title; it floats over the page with three unlabelled-looking blocks. Fine for a tool user, but the Textmarker popover (Farbe, Breite) looks the same as the Stift one without a cue about which it is. `editor-marker-r1-paigares-dark.png`. Fix: show the tool icon beside the first heading.
4. COSMETIC: width has no preview. Fix: a short stroke sample on the slider's right.
5. COSMETIC: on R1 the popover hides the title ink area; it hangs from the left edge of the Stift, with a 16 px gap and the page edge near. `editor-pen-r1-paigares-light.png`.
6. DEFECT (moved up in effect): the pressed tint that marks the active tool is about 1.2:1 against the bar (223 on 245 grey, light theme). The active tool is the main state of the screen and only the faint tint says which it is. `editor-ready-800x1280-paigares-light.png`. Fix: add a 2 px underline or a border in the accent colour.

## Nice to have
7. COSMETIC: Stiftart text-only here, icon plus text in Einstellungen.

## What works
The bar is calm: 5 to 7 controls, equal weight, the pen and the marker show their colour in a dot; the popover is short, with seven inks in one row on 412 px (`editor-pen-412x915-paigares-light.png`). Dark theme is consistent, no console errors, no overflow.

Counts: defects 3, cosmetic 4.
