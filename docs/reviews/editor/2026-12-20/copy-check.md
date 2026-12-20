# Copy check: editor (German and English)

Source: rendered texts in screen order from `editor-pen-r1`, `editor-marker-r1`, `editor-ready-412x915`; i18n keys only to read the English (`packages/i18n/messages/en.json`).
Rule: a content word of 4+ letters that appears 3 times within runs of fewer than 4 lines.

## Rendered order (DE / EN)
Zurück, Theoretische Informatik (back, course) / Stift / Textmarker / Radierer / Lasso / Rückgängig / Mehr.
Popover Stift: Stiftart / Füller, Kugelschreiber, Bleistift / Farbe / Breite 0,5 mm.
Popover Textmarker: Farbe / Breite 5 mm.
EN: Pen type / Fountain pen, Ballpoint, Pencil / Colour / Width.

## Findings
1. COSMETIC: German "Stift" returns in the bar ("Stift"), the popover heading ("Stiftart") and the tooltip ("Stift anpassen"). On screen only the first two are visible together, and they mean different things (the tool, its type), so it is a near miss, not a stutter. `editor-pen-r1-paigares-light.png`.
2. COSMETIC: German "Füller" (pen type) is the tool name and also a description in the aria text "Füller, Tinte"; EN "Fountain pen, Ink". Fine on screen; read aloud the pen says its type twice with the tool. Fix: the description could say only the colour ("Stift, Füller, Blau").
3. COSMETIC: unit written "0,5 mm" in German and "0.5 mm" in English, both with a normal space; check the space is non-breaking so "0,5" and "mm" never split at 412 px. `editor-pen-412x915-paigares-light.png`.

## Result
No stutter in the three editor areas (bar, Stift popover, Textmarker popover). Rewrite not needed. After the checks above, the text still shows no stutter.

Counts: defects 0, cosmetic 3.
