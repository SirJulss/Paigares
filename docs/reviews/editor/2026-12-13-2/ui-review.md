# ui-review: editor (fresh round, loop 1)
Without UXKIN (unreachable). Reviewed all 12 states at 412x915, 800x1280, 1280x800 and R1, light and dark, from loop-1/shots.

Hierarchy and layout: one bar, one page; the paper owns 93 to 95.6 % of the window. The bar groups course name and pens | eraser, lasso, undo | Ansicht, ⋮ with clear gaps; Stift 1 sits at a fixed x. The page has equal desk margins left and right. Popovers anchor to their tool and leave the bar visible; the selection toolbar sits above the selection on expanded and below an upper-half selection on the phone, within reach of the thumb. Dark: flat popovers without shadow, a visible paper edge, teal pressed states, a dark olive highlighter band by design (E8).
Consistency: one icon set (Lucide), one stroke weight; Ansicht is the eye and Auf Seite verschieben the file-input icon, as the spec says. Type sizes 12 to 20 across the screen, at most 3 per state; radii and shadows as the system.
States: ready, blank (no empty-state art), redo, pen, eraser, selection, Ansicht, ⋮, overview, toast, endless and error are all captured and look finished. The error state is a centred message with one primary button.
Noted, not a finding: on medium and expanded the toast sits top centre over the page, as docs/design/ux-design-system.md fixes (compact: above the bottom bar). It covers about 50 px of paper for 10 s and never the bar; it was named by both raters in loop 0 and stays a decided design question for the owner.

Findings
none
