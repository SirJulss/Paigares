# UI review: settings (second loop)
Purpose: set theme, language, pen, highlighter, gestures, hand, finger and reading; used rarely. About 15 of 48 shots viewed (ready, pen, marker, reading, loading, error; 412x915 light and dark, 800x1280, 1280x800).

## Works well
One column in a 776 px frame at 1280, h2 per section, sticky header, one framed card for Stift and Textmarker, equal segmented controls, switches at the row end, the pen editor opens in place (two columns at 1280 in settings-pen-1280x800-paigares-light), a skeleton in the ready layout, an error with a filled retry (settings-error-412x915-paigares-light).

## First loop, rechecked
Fixed: reader missing (now a group with a status line); the language hint; the phone pen editor fits one screen with its slider visible (settings-pen-412x915-paigares-light).
Open: the three group looks (partly unified), no pen preview, wrapping switch labels, segmented controls narrower than the select.

## Should fix (all cosmetic)
1. "Gesten", "Schreibhand", "Mit dem Finger schreiben" and "Handschrift lesen" now share one label style, but "Gesten" has extra space above and the others none; the four groups read as one run (settings-ready-412x915-paigares-light).
2. Switch labels wrap to two lines at 412 (same shot), so the rows are uneven.
3. No preview of the pen; summary "Füller, Tinte" without width.
4. At 1280 the segmented controls end after 120 to 300 px while the theme select spans the column (settings-ready-1280x800-paigares-dark); fine on its own, uneven as a column edge.
5. The reader line shows a model id in muted grey 14 px (settings-reading-412x915-paigares-light).
6. "Handschrift lesen" sits at the end of the long "Schreiben" section; on a phone it needs about two screens of scrolling.
7. The swatch inside the theme select (profile conflict, see ux-audit).

## States
Seen: ready, pen open, marker open, reading, loading, error. Not seen: reader off, no model, downloading, save refused, the Linux pen-helper row.
Accessibility, touch: 48 targets, visible focus (see the accessibility report).
No visual defects.
Open: 0 defects, 7 cosmetic items here.

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
