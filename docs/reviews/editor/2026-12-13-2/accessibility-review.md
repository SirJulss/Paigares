# accessibility-review: editor (fresh round, loop 1)
WCAG 2.2 AA with the profile's AAA touch target. Evidence: axe-core (tags wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) on 12 editor states at 412x915 (touch) and 1280x800, light and dark, on this build (loop-1/axe.json): 48 of 48 analysed, 0 serious or critical. Metrics: smallest target 48 on touch sizes and 40 with a mouse at 1280x800 (the profile's mouse-only value; with touch emulation the e2e shows 48), smallest text 12 (shortcut hints in menus) and 14 elsewhere, no overflow. e2e: the seven inks keep 48 px targets at 360 px; popovers and the page indicator stay inside the page edges.
- Names (2.5.3): every icon button has an aria-label that starts with its visible text; expanded Zurück is "Theoretische Informatik, zurück". The screen is the main landmark with a hidden h1 "Vorlesung 8"; the error state has a visible H1.
- Keyboard: 1 to 4, E, L; Esc closes popovers, menus and the sheet and returns focus; G moves focus into the overview; focus ring visible in the shots with keyboard use.
- Colour: the contrast gate runs in CI; the pressed states carry a background and, for ⋮ with the Lasso, the description "Lasso ist an"; the finger toggle is a checkbox with a visible box; the selected ink has a ring. Meaning does not rest on colour alone. Dark highlighter band dark by design (E8).
- Motion: reduced motion honoured; nothing animates at rest.
- Gestures: pinch, two- and three-finger taps have visible substitutes (Ansicht zoom, Rückgängig, Wiederholen).
- Status: the toast is announced and waits for the pen; the error state names what is safe.

Findings
none
