# Accessibility review: settings (WCAG 2.2 AA, second loop)
Method: code, shots, metrics, and the e2e spec read (not run). No browser, screen reader or axe run: speech output, focus on the new `#reading` target and the live line need a live check.
Issues open: 0 critical, 0 major, 3 minor.

## First loop, rechecked
| First loop | Now |
| --- | --- |
| After a refused save the radio stays checked, wrong state for AT (major) | **fixed**: optimistic change, then `#showPrefs()` re-applies the stored value (lib/app.svelte.ts:270-290); `checked={option.value === value}` (Segmented.svelte:29) follows. e2e/tests/settings.spec.ts:297-360 asserts it for radios, switch, select, pen kind, colour and slider. Not run here |
| Alert does not name the setting | **partly**: it renders under the control (`error(key)`); text still generic (de.json:551); minor |
| "Gesten" heading vs fieldsets | **open**, minor |

## Findings
| # | Issue | WCAG | Sev | Fix |
| --- | --- | --- | --- | --- |
| 1 | Heading outline: "Gesten" is h3, its neighbours are legends | 1.3.1 | Minor | one pattern for the groups under "Schreiben" (Settings.svelte:~294) |
| 2 | Save alert is generic | 3.3.1 | Minor | name the setting in the text |
| 3 | The reader line is `aria-live="polite"` and also holds a model id; a change of state speaks "Dieses Gerät liest mit qwen3-vl-2b-q4." | 4.1.3 | Minor | shorter statement, id out of the live line (Settings.svelte:417) |

## Keyboard
| Element | Tab | Enter/Space | Esc | Arrows |
| --- | --- | --- | --- | --- |
| Segmented controls | one stop each (native radios) | select | n/a | move choice |
| Group `#reading` | `tabindex=-1` target for the panel's link, Tab skips it | n/a | n/a | n/a |
| Theme select | one stop | opens | closes | choose |
| Stift, Textmarker rows | button, `aria-expanded`, `aria-controls` | toggle | folds and returns focus to the row (:121-135) | n/a |
| Colours, slider | in order | n/a | fold | slider arrows |
| Switches | one stop each (`role=switch`) | toggle | n/a | n/a |
Header is sticky with scroll padding so focus never hides under it.

## Screen reader (from code)
Appearance group "Hell oder dunkel" (hidden legend) with System / Hell / Dunkel; colours by name; width with `aria-valuetext` "0,5 mm"; failures `role="alert"`; "Handschrift lesen" group with a described-by line.

## Targets and contrast
Smallest target 48 on touch sizes, 40 at 1280 (all 48 settings shots); smallest font 14. Contrast not recomputed (CI gate); light and dark shots show a visible selected segment (teal text on a teal tint) and focus ring; the selected-segment text on tint is a place to measure live (settings-ready-412x915-paigares-light, settings-ready-1280x800-paigares-dark).
Priority: 3, then 1.

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
