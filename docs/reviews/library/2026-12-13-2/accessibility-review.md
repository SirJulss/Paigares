# Accessibility review: Bibliothek, loop 1 of the fresh round (13 December 2026)

Standard: WCAG 2.2 AA, AAA target size on touch and pen (profile).

## Automated
axe-core (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) on the built dist of this round at 412x915 (touch) and 1280x800 (mouse), light and dark, states ready, empty, create, create from the menu, menu, loading, error: 28 runs, no violation of any impact. Output: loop-1/axe.txt, script loop-1/axe.cjs. The e2e axe tests (light, dark) and the 360x800 target tests of library.spec pass.

## Structure
One `main` named by the h1; the error is `role="alert"`; the list is a `ul` of links; the count line is `aria-live="polite"`; the loading frame is `aria-busy`; the first-start form region is named "Kurs anlegen". Menu is `role="menu"`; Esc returns focus to the opener (e2e).

## Targets
Smallest target 48 px at 412, 800 and R1 (touch), 40 px at 1280 (mouse), in every shot. Smallest text 14 px at rest, 12 px only for the menu shortcut hint with a mouse.

## Contrast and colour
House theme contrast gate is part of CI. Meaning is not carried by colour alone.

## Not verified
Screen reader speech and 200 % text zoom were not run.

## Findings
None.
