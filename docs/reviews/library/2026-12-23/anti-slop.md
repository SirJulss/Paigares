# Anti-slop: library (round 2)
Checked: Library.svelte, CourseCreateForm.svelte (grep for gradient, backdrop, shadow, caps) and `shots-B/library-*` (`shots-B/`, all states, 4 sizes, 2 themes seen). Round 1 was clean; nothing changed that adds slop.
Result now: 0 defects, 0 cosmetic.
- Gradients, glass, glow: none. Only shadow is the edge highlight token; the dark shots show no drop shadow.
- Empty state: title, two lines, one button; no illustration, no emoji (`library-empty-412x915-paigares-light.png`).
- One accent fill, on the single primary button.
- Meta lines: plain grey text with commas, no pills, no middle dots.
- Drop hint: scrim, accent outline and one white pill; no icon or cloud.
- Caps: metrics `caps` empty. Banned words: none in the library keys.
- Structure kept: list frame, hairlines, chevrons are all there.
Verdict: clean.

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
