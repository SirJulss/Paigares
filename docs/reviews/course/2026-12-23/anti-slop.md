# Anti-slop: course (round 2)
Checked Course.svelte, CourseTiles.svelte, LectureTile.svelte and `shots-B/course-*`. Result now: 0 defects, 1 cosmetic open.
- Gradients, blur, glow: none. Shadows: stack edges on tiles are hairlines; no shadow in dark.
- Metadata: grey text, no pills; no pastel boxes.
- Empty state: text only, no illustration (`course-empty-412x915-paigares-light.png`).
- Icons: notebook-pen on the main button from the one icon set; no emoji.
- Banned words and caps: none (metrics `caps` empty).
- Structure kept: grid has no frame by pattern; page previews supply the edge.
1. **cosmetic** The ✓ inside the rename field is a function, not decoration, but the profile allows only search and clear inside inputs (`.ux-profile.md` banned list). Open until the profile names it (Course.svelte:448-456).
Verdict: clean apart from the profile note.

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
