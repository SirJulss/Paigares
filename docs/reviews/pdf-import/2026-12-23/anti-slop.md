# Anti-slop: pdf-import (round 2)
Checked PdfImportCard, DropHint, StatusCard, ToastHost and `shots-B/pdf-import-*`. Result now: 0 defects, 0 cosmetic.
- Drop hint: scrim, 2 px accent outline, one white pill; no dashed box, no cloud icon, no blur.
- Progress bar: 4 px, flat, `scaleX`; no stripes or shimmer.
- Error cards: text, an X and one button; no warning illustration, no sad face.
- Toast: dark flat surface with text links, no icon.
- Metadata: file name as plain text, no pills. Caps and banned words: none (metrics `caps` empty).
Verdict: clean.

## After this report

Changed after these reports: the choice of the course is a modal dialog over a dimmed list, the drop frame has a second line in the background colour (its contrast in the light theme was 1.25:1), the cards have Abbrechen beside their text, an error that only another file solves offers "PDF wählen…", and the result names the lecture.
