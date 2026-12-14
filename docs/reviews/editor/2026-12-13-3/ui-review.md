# UI review (ui-design-review:ui-review, without UXKIN): Editor, loop 0 of the confirming round

Reviewed: 11 states at 412x915, 800x1280, 1280x800 and R1, light and dark, German and English. UXKIN was unreachable, so no comparison with other products (the spec says the same).

## What was checked

- Hierarchy and clarity: the page is the largest thing on every size (page share 0.93, 0.956, 0.93, 0.948). The bar has one active tool, shown by a tinted background and an ink dot. With Ansicht gone the right end of the bar holds only ⋮, so nothing competes with the tools.
- Layout and spacing: the groups Zurück, Stifte, Radierer/Lasso/Rückgängig and ⋮ are separated by gaps, not rules. Stift 1 starts at the same x in short and long course names (e2e). The page has equal desk on both sides (e2e at six widths).
- Consistency: ⋮ starts with Seitenübersicht and the zoom row at every width; on the phone Lasso and Einfügen come first as the spec says. No shadow is visible in the dark shots; radii were not measured by the tool.
- Copy: short, German "du", verbs on buttons.
- Generic AI look: none (no gradient, glow, glass, emoji, cards).
- Accessibility and touch: see accessibility-review.md.
- Loading, empty, error: blank lecture, error state with retry and the toast states exist; there is no loading spinner over the page, as specified.
- Platform: bottom bar and a docked selection toolbar in thumb reach on the phone, top bar on tablet and desktop.

## Findings

1. On 800x1280, 1280x800 and R1 the undo toast opens at the top of the page and covers the first lines of handwriting for up to 10 s; on the phone it opens at the bottom. Position differs by width class, and on the wide sizes it is the place the pen most often writes. Not cosmetic.
2. In ⋮ on the phone the "Seitenbreite" label starts about 4 px to the right of the other rows' text (x 179 against 175 at 412x915); at 1280x800 the rows are aligned. Cosmetic.

Not new defects: the selection icon for "Auf Seite verschieben…", the Seitenbreite row as label between two icons, the adjacent trash entries, the R1 default zoom. They were rated by the owner's decision of 13 December 2026 and are open issues.
