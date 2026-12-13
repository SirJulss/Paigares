# Pen-first, finger-friendly, minimal UX: research brief for the Paigares rebuild

**How much is verified.** None of the outside facts in this brief were checked online during this run:
- The shared WebSearch budget for this turn (200 calls) was already used up when this brief started.
- Direct fetches failed because `www.w3.org` and `www.uxmatters.com` are not in the session's allowed network domains. They have to be allowed before anyone can re-check.

The outside facts below come from prior knowledge. Each has its canonical URL, but none was fetched in this run. Claims most likely to have changed since are marked †. Facts about the repo were read directly from the files. A follow-up message, or a higher `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION`, can check the † items.

## Findings

### 1. What today's Paigares already has (from the repo)
- **Pen input already works well** (`/home/user/kladde/static/js/sheet.js`):
  - Touch is ignored for 500 ms after the pen hovers or touches.
  - The eraser end (`buttons & 32`) and the barrel button (`button 2`) erase.
  - It uses coalesced and predicted events and a `desynchronized` canvas.
  - Scribbling over ink erases it. One finger pans, two fingers pinch, a two-finger tap undoes, a three-finger tap redoes.
  
  Keep this input behaviour and rebuild the controls around it.
- **A beauty round already exists** (`/home/user/kladde/.claude/agents/schoenheitsbewerter.md`, `/home/user/kladde/tools/beauty-shots.mjs`).
  - It measures four viewports for: number of controls, targets under 44 px, sideways scrolling, text under 12 px, and errors.
  - Its control budgets are 8 (phone), 14 (tablet) and 18 (desktop).
  - The last pass scored mostly 7–9. The phone menu scored 6/6/5.
  - Pairing states, the empty home screen, landscape phones and foldables were never captured (`/home/user/kladde/docs/reviews/2026-12-12-after-redesign.md`).
- **The writing screen is busy.** It has about 13 controls in the bar, three view tabs, and margin chips that stay visible next to every paragraph (`/home/user/kladde/docs/screenshots/notebook.png`).

### 2. How established apps fit a pen UI onto small screens
- **One row of tools; tap the active tool again to get its options** (Goodnotes, Notability, Samsung Notes †). Colour and width are not separate bar buttons. On phones the same row stays, with icons only †.
- **Saved pens (presets) beat settings.** Examples: Notability's Favorites (tool + colour + width) †, and Goodnotes' three colour and three width slots for each tool †. In a lecture you switch between 3–4 pens hundreds of times, but change their settings only a few times a semester.
- **Gestures speed up experts.**
  - Procreate set the convention: two-finger tap undoes, three-finger tap redoes, four-finger tap hides the interface. Its QuickMenu is a round (radial) menu with six actions the user picks † (https://help.procreate.com).
  - Nebo edits with gestures: scratching out erases, vertical strokes split or join words. The finger selects and scrolls † (https://www.nebo.app).
- **A palette at the pen tip.** Apple Pencil Pro (2024) opens a tool palette at the tip when squeezed. Pencil 2's double-tap switches between pen and eraser †. Pen barrel buttons reach web views as Pointer Events `button 2`, and the eraser end as `button 5`/`buttons 32` (https://www.w3.org/TR/pointerevents3/). So the same idea can work on Android, Windows and Linux.
- **Draw and hold to snap.** Holding the pen at the end of a stroke turns it into a clean line, box, circle or arrow (Apple Notes, Goodnotes, Notability †). This gives tidy flowcharts and UML diagrams without a shape toolbar.

### 3. Placement, size and menus
- **How people hold phones.** Hoober watched 1,333 phone users (https://www.uxmatters.com/mt/archives/2013/02/how-do-users-really-hold-mobile-devices.php):
  - 49% held the phone in one hand, 36% cradled it, 15% used two hands.
  - The thumb reaches the lower middle easily; the top corner on the far side is hardest.
  - Samsung's One UI turned this into a rule: the top of the screen is for viewing, the bottom for interaction †.
- **Android limits.** Android reserves the bottom gesture area and both side edges (back swipe). Apps targeting SDK 35 are drawn edge-to-edge on Android 15. So the bottom bar must add the system insets, and the app must not use edge swipes.
- **Minimum touch target sizes:**
  - Apple: 44×44 pt (https://developer.apple.com/design/human-interface-guidelines/accessibility).
  - Android: 48×48 dp (https://support.google.com/accessibility/android/answer/7101858).
  - WCAG 2.2: 44×44 CSS px at level AAA (2.5.5) and 24×24 at level AA (2.5.8) (https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html).
  - Nielsen Norman Group: about 1×1 cm (https://www.nngroup.com/articles/touch-target-size/).
- **Every gesture needs a visible button as well.**
  - WCAG 2.5.1 requires a one-finger alternative to multi-finger and path gestures (https://www.w3.org/WAI/WCAG22/Understanding/pointer-gestures.html).
  - WCAG 2.5.7 requires an alternative to dragging (https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html).
  - So Undo and Eraser stay visible, and "Move to page…" sits next to drag-and-drop.
- **Round (radial) menus.**
  - Pie menus were faster and caused fewer errors than lists (Callahan et al., CHI '88, https://doi.org/10.1145/57167.57182).
  - Marking menus let experts flick in a direction before the menu even appears. They stay accurate up to about 8 items and 2 levels (Kurtenbach & Buxton, CHI '93, https://doi.org/10.1145/169059.169426).
  - But they are invisible until opened, covered by the hand, and cut off at screen edges. Use them only as a shortcut, never as the only way to reach a tool.
- **Show only what is needed now (progressive disclosure).** Frequent actions are visible, rare ones sit one level down, and nothing is more than two levels deep (https://www.nngroup.com/articles/progressive-disclosure/).
- **Screen-width classes** (https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes):
  - narrow under 600 dp → bottom bar
  - medium 600–839 dp → top bar
  - wide 840 dp and more → top bar plus side panels
  
  Material 3 Expressive (2025) replaced the bottom app bar with docked and floating toolbars †.
- **Offline is normal, not an error,** for an app that keeps all data on the device (local-first, https://www.inkandswitch.com/local-first/). Show status only when data is at risk.
- **Popular themes fail contrast in places.** I computed WCAG contrast ratios from the official colour values:

  | Theme | Background | Colour | Contrast |
  |---|---|---|---|
  | Catppuccin Latte | `#eff1f5` | yellow `#df8e1d` | 2.3:1 |
  | Catppuccin Latte | `#eff1f5` | peach | 2.6:1 |
  | Catppuccin Latte | `#eff1f5` | green | 3.0:1 |
  | Catppuccin Latte | `#eff1f5` | overlay0 | 2.3:1 |
  | Catppuccin Latte | `#eff1f5` | subtext0 | 4.4:1 |
  | Catppuccin Mocha | base | overlay0 | 3.4:1 |
  | Gruvbox dark | `#282828` | gray `#928374` | 4.0:1 |
  | Gruvbox dark | `#282828` | red `#cc241d` | 2.7:1 |
  | Gruvbox light | `#fbf1c7` | gray | 3.2:1 |
  | Gruvbox light | `#fbf1c7` | yellow `#d79921` | 2.2:1 |

  WCAG asks for 4.5:1 for text and 3:1 for icons and graphics. Copied unchanged, these palettes fail that for captions, disabled controls and some ink colours. Both palettes are MIT-licensed (https://github.com/catppuccin/catppuccin, https://github.com/morhetz/gruvbox) †.

### 4. What lectures mean for the interface
The constant loop in a lecture is: write, switch pen, erase or undo, keep scrolling. Structured content (formula, code, function graph, flowchart, UML class, tree, graph, automaton, table) is inserted a few times per lecture. Export happens once.

So presets and Undo stay visible, inserting sits behind one "+", and everything else goes deeper. Paigares already knows the headings it recognized, so it can show a table of contents for free. That is a better way to navigate than page thumbnails.

## Recommendations for the rebuild

### P0: the interaction model for v1

| Form factor | Always visible while writing | Opens on demand |
|---|---|---|
| Phone upright (under 600 dp), 8 controls | Top: "‹ Title" (goes back) and an Ink/TeX switch. Bottom bar, above the gesture area: pen, highlighter, eraser, lasso, undo, ⋯ | The ⋯ sheet holds: insert, contents, search, export, notebook settings. Redo appears next to Undo only after an undo. Everything opens as a sheet from the bottom. |
| Phone sideways | The same 8 controls as a vertical bar on the thumb side | Same as upright |
| Tablet upright (600–839 dp), at most 12 | One top bar: ‹ Title, 4 presets, eraser, lasso, undo, +, Ink/TeX, search, ⋯ | Preset sheet, insert sheet, TeX as a bottom sheet, contents panel |
| Tablet sideways, convertible, desktop (840 dp and more), at most 12 | The same bar. The view switch has Ink · Split · TeX; Split is the default, with a draggable divider | Contents panel on the left, Ctrl+K command palette, right-click menu, "?" opens the shortcut list |

**Home screen on all sizes:** a search field, the notebooks, and New notebook (on phones, at the bottom where the thumb reaches). Import PDF and the trash sit under ⋯. A long press on a notebook opens its menu.

**Home server web interface:** it uses the same layouts by screen width. In sync-only (read-only) mode, the tools are replaced by Search, Contents and Export.

**Pen and finger:** the pen writes; fingers pan and zoom. A device that has never reported a pen starts in finger mode: one finger writes, two fingers pan. It switches at the first pen contact and shows a one-line notice with Undo.

1. **Presets replace the separate tool, colour and width buttons.**
   - Phones get 2 presets, larger screens 4. Each preset stores tool, colour, width and pen type.
   - Tap selects a preset. Tapping the active one opens its settings. A long press reorders.
   - Keys 1–4 select presets on desktop.
2. **One central list of actions (an action registry).**
   - Each action has: `id, label, icon, shortcut, scope (page, notebook or device), frequency (every minute, sometimes or rare), run, enabled`.
   - The bar, the sheets, the radial menu, the context menu, the command palette and the shortcut list are all built from this list.
   - The frequency decides where an action appears: every-minute actions are always visible, "sometimes" actions sit one level down, rare actions appear only in ⋯ and the palette.
   - The beauty round can check this automatically. It keeps "one control instead of three" true as features are added.
3. **Combine controls.**
   - Page up/down and "1/3" become one page indicator. It appears while scrolling and can be dragged to jump through pages.
   - The Preview/LaTeX/PDF tabs become one view switch. The LaTeX source moves into the TeX panel's ⋯; PDF becomes an export.
   - Search, the command palette and "go to page" become one field: typed text finds content, `>` lists actions, `:12` jumps to page 12.
   - Eraser modes move into the eraser's own settings sheet.
   - The margin chips go away. To correct a reading, tap a paragraph in the TeX view (its handwriting lights up), or circle it with the lasso and pick "Treat as".
4. **A toolbar that appears with a selection.**
   - It sits above the lasso box, moves below it near the top of the screen, and is mirrored for left-handers.
   - Contents: Colour, Treat as (text, formula, code, diagram, function graph, table, sketch), Copy, Delete, and ⋯ (cut, duplicate, move to page, copy as LaTeX, read again).
   - Handles on the box move and resize the selection.
5. **An insert sheet behind "+".**
   - Items: formula, code, function graph (with axes), flowchart, UML class (three-part box), tree or graph, automaton, table, PDF pages.
   - Each places a light template that the recognizer then reads the right way.
   - Drawing freely, with draw-and-hold snapping, stays the main way to make diagrams.
6. **Gestures, each with a visible button as well.**
   - Pinch to zoom.
   - One finger pans in pen mode; two fingers pan in finger mode.
   - Two-finger tap undoes; three-finger tap redoes.
   - Scribbling erases only when it covers existing ink, and shows an Undo notice.
   - Draw and hold snaps a stroke into a shape.
   - Holding the pen's barrel button erases.
   - A long finger press on the page offers paste and insert-here.
   - No edge swipes.
   - Later (P1), after testing each platform: clicking the barrel button while hovering opens a round menu at the pen tip. It has at most 8 items, the same ones as the bar, and they can be chosen with a flick.
7. **Status messages never block writing and never pop up dialogs.**
   - One status icon appears in the bar only when something needs attention: changes unsynced for more than 10 minutes, a sync error, or reading paused because the AI server is unreachable.
   - Recognition status shows per paragraph in the TeX view ("reading…", "couldn't read · Retry").
   - Deleting happens at once, with Undo instead of a confirmation dialog.
8. **First start and empty screens.**
   - No intro slideshow.
   - The empty home screen shows New notebook (main button), Import PDF and Open example.
   - A new page is just paper.
   - Teach a gesture once, at the moment it helps (after the third tap on Undo: "Tap with two fingers to undo").
   - Pairing a device works by QR code or typed code, in at most 4 steps.
9. **Navigation and search.**
   - Pages scroll continuously downward and new pages are added automatically.
   - Contents are built from the recognized headings.
   - Pinching out past full page width opens the page grid.
   - Search results show the matching piece of handwriting, the recognized text and the page. Tapping a result jumps there and briefly highlights the match.

### P1
- **Themes as named colour roles.** Use roles such as background, surface, text, secondary text, border, accent, focus, paper and ink 1–8. Each theme maps its colours to these roles so that it passes gate 7 below.
  - Ship: light, dark, Catppuccin (all 4 flavours), Gruvbox (light and dark), Nord, Solarized, Dracula, Rosé Pine.
  - Mark colours that were adjusted for contrast as adjusted.
  - The highlighter needs a different blend mode on dark paper.
- **A handedness setting** that mirrors the round menu, the selection toolbar, the sideways phone bar and the split view.
- **On tablets, a toolbar that docks** to the top, left or right edge. It never floats freely.

### Libraries, and what to avoid
- **`@floating-ui/dom`** (MIT, a few kB, https://github.com/floating-ui/floating-ui): positions the selection toolbar and popups so they flip and shift to stay on screen.
- **No library for the command palette** with about 200 actions. If fuzzy matching is wanted, use uFuzzy (MIT, one small file, https://github.com/leeoniya/uFuzzy).
- **Lucide icons** (ISC, one consistent family with 24 px icons and 2 px lines, https://github.com/lucide-icons/lucide). Use no second icon family.
- **For testing only:** Playwright (Apache-2.0, already used) and axe-core (MPL-2.0, with its `target-size` and `color-contrast` rules, https://github.com/dequelabs/axe-core). Neither ships in the app.
- **Avoid:**
  - Hammer.js (no longer maintained since 2016). Keep the current hand-written Pointer Events code.
  - Toolbars that float freely.
  - Anything that only shows on mouse hover.
  - One ⋯ menu that mixes page, notebook and device settings (the first review flagged this).
  - Confirmation dialogs where Undo would do.

## The beauty & practicality round

**What gets captured:**
- **Screens:**
  - home (empty and full)
  - writing (pen mode and finger mode)
  - preset sheet, insert sheet, selection toolbar, round menu
  - contents, search (empty, with results, no results), TeX view, settings
  - pairing, syncing, sync error, offline
  - trash, first start
- **Screen sizes:** 360×800, 412×915, 915×412, 800×1280, 1280×800, 1366×768 with touch, 1920×1080, and an unfolded foldable (nearly square, about 900 px †).
- **Themes:** light and dark on every screen; every other theme on home and writing.

**Automatic checks.** Extend `beauty-shots.mjs`. If any check fails, Practicality can score at most 7.
1. **Controls always visible over the page:** phone at most 8, tablet at most 12, desktop at most 12 (today the budgets are 8/14/18). Using the frequency tag from the action list:
   - no rare control may be permanently visible;
   - no action may have two visible routes on the same screen.
2. **Touch targets:**
   - at least 44×44 CSS px on touch screens (the icon inside may be 24 px), with at least 8 px between targets;
   - at least 32 px with a mouse;
   - axe's `target-size` check passes.
3. **Thumb reach on phones:**
   - every every-minute control sits in the bottom 40% of the screen, clear of the gesture area;
   - nothing draggable sits in the side back-swipe zones.
4. **Steps to common tasks,** measured with scripted Playwright runs (one tap, click or typed text counts as one step):

   | Task | Steps at most |
   |---|---|
   | Switch pen | 1 |
   | Change ink colour | 2 |
   | Undo | 1 |
   | Erase | 0–1 |
   | New notebook from app start | 2 |
   | Insert graph, diagram or code | 2 |
   | Go to page N | 2 |
   | Search all notebooks | 2, plus typing |
   | Correct a reading | 2, plus typing |
   | Export | 3 |
   | Pair a device | 4 |

5. **Share of the screen showing the page while writing:** phone at least 80%, tablet at least 88%, desktop at least 90% with TeX hidden.
6. **Consistency:**
   - at most 3 font sizes per screen and 2 per bar;
   - no text under 12 px;
   - at most 4 interface colours plus status colours;
   - at most 2 corner radii;
   - one icon family;
   - at most 2 left edges per panel.
7. **Contrast,** computed from each theme's colour roles:
   - text at least 4.5:1, including secondary text;
   - icons, borders and focus rings at least 3:1;
   - every ink preset at least 3:1 against the paper.
8. **Other checks:**
   - no sideways scrolling, no cut-off labels, no console errors;
   - every state of the screen is captured;
   - the system's reduced-motion setting is respected;
   - animations last 150–250 ms.

**Rating,** by an independent rater as today:
- **First question:** "Is there too much on the screen?", answered Yes or No. Yes means Minimalism scores at most 7.
- **For every visible control, the owner's questions:**
  - Is it used often enough to earn a permanent place?
  - Could it be merged with another control?
  - Is it in the right place?
  - Can a finger hit it?
  - Would a newcomer guess what it does?
  - Will it crowd the screen as features grow?
- **Three scores from 1 to 10:**
  - Minimalism.
  - Overall impression: within three seconds the eye lands on the page; things line up; the style is consistent. Each theme is judged on its own.
  - Practicality.
- **What the scores mean:**
  - 10: nothing more can be removed.
  - 9: all checks pass, at most one cosmetic finding.
  - 8: one check borderline, or 2–3 findings.
  - 7 or less: a check failed.
- **Pass:** every screen, at every size and in every theme, scores at least 9 on all three, and the answer is "No".
  - Rate twice and keep the lower score. If the two scores are more than 2 points apart, rate a third time.
  - Keep reference screenshots rated 9 and 5 so scores stay comparable between rounds.
- **Loop:**
  1. Fix the five changes that do the most for the least effort.
  2. Take new screenshots and rate again. The measured numbers may never get worse.
  3. After three loops, whatever is left goes to the owner.
  
  Use the installed skills inside the loop: `ui-ux-behaves:walkthrough` for each core task, `ui-ux-behaves:copy-check`, `ui-design-review:review`, `design:accessibility-review`, and `vectorlab-ux-skills` (`viewports`, `icon-buttons`, `empty-states`, `reduced-motion`).
- **Screenshots can't judge how the app feels.**
  - Before each release, run a hands-on checklist on real devices: ink latency, palm rejection, S Pen, Surface and Wacom buttons, finger mode, offline and sync.
  - At each milestone, have five students do the core tasks. Targets: an ease rating of at least 6 of 7 per task (SEQ), and a usability score of at least 80 (SUS; 68 is average, https://measuringu.com/sus/).

## Open questions and risks
- **Unverified claims.** Every † claim needs checking against the 2026 apps and specs. Allow www.w3.org and www.uxmatters.com in the network settings, or rerun with search budget.
- **Pen support depends on the web view.**
  - The README already runs Linux through Chromium.
  - WebKitGTK (Tauri on Linux) and WKWebView (macOS) may not report the pen, pressure or pen buttons.
  - So every pen-only feature needs a finger and mouse alternative. Test each platform before building the round menu.
- **Samsung S Pen.** Samsung's Air command may take the barrel-button click while the pen hovers. Holding the button to erase probably still works †.
- **Gestures firing by mistake.**
  - A two-finger tap can be confused with the start of a pinch, or with a resting palm.
  - Scribble-erase can be confused with shading in drawings and graphs.
  - Mitigations: count a tap only if it lasts under 250 ms and moves under 10 px; erase only over existing ink; show Undo; offer a switch to turn it off.
- **The AI rater may loop or drift** while chasing 9/10. The reference screenshots, keeping the lower of two scores, and the three-loop limit work against that.
- **Phone budget of 8.** It puts Insert inside ⋯, so inserting takes 2 taps. Test whether students miss a visible "+".
- **Themes.** Adjusting Catppuccin and Gruvbox colours for contrast may disappoint purists. Say so in the theme picker.
- **Not yet tested at all:** sideways phones, foldables and left-handed use.
