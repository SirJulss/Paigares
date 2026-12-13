# UX audit (vectorlab-ux-skills:ux-audit): Editor, loop 0 of the confirming round

Working set: `editor` at 412x915, 800x1280, 1280x800 and R1, light and dark, 11 states, German and English. Inputs: the shots, `metrics.json`, `docs/screens/editor.md`, `.ux-profile.md` (E2, E5, E6, E7, E8 apply).

| Skill | Result |
| --- | --- |
| page-patterns | Canvas exception E2, no panels in Test 1. Matches the spec. |
| surfaces | Pen and eraser are anchored non-modal popovers, the page overview is a slide-over (full screen on compact), trash goes through a 10 s undo toast (E1), no dialog. Pass. |
| icon-buttons | Every bar control is a square icon button with a tooltip (label and shortcut) and an aria-label. The bar has no Ansicht any more, so no labelled toolbar control is left. Pass. |
| keyboard | e2e covers 1 to 4, E, L, Ctrl+Z, G and Esc, and that V opens nothing. Focus rings visible in the shots. Pass. |
| viewports | No overflow at any size, page share 0.93 / 0.956 / 0.93 / 0.948, smallest target 48 (40 at 1280x800 only because that capture uses a mouse). Pass. |
| typography | At most 3 sizes in any state (12 only on a tooltip), weights 400 to 600. Pass. |
| spacing, colour-palette | Semantic tokens only (behave audit: no raw colours or px lengths). Dark paper has no shadow. Pass. |
| motion, reduced-motion | Nothing animated while idle; the shots are taken with reduced motion. Pass. |
| empty-states, loaders, errors, verbs | Error state names what happened, what is safe and one action (Erneut versuchen). No OK buttons. Pass. |

## Findings

1. The toast "Seite 1 liegt im Papierkorb." with Rückgängig sits at the top of the page on 800x1280, 1280x800 and R1 (x 225 to 575 at 800 wide), on top of the first lines of handwriting, while on the phone it sits at the bottom. It covers ink for up to 10 s on the sizes where the pen hand works near the top. Not cosmetic.
2. In ⋮ the page overview shows its shortcut (G) and Einstellungen shows Strg+, but the zoom row shows none (the spec lists Mod+-, Mod+0, Mod+=). Cosmetic, the tooltips of the two icons are the only place.

## Not findings

The removed Ansicht is a deliberate change of the spec (plan, "Ansicht bis Test 3"): 9 controls at rest on medium and expanded, 6 on compact. The selection icon for "Auf Seite verschieben…" and the ambiguity of the Seitenbreite row were rated and accepted in the owner's decision of 13 December 2026 and are open issues.
