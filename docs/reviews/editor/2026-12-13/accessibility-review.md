# accessibility-review: editor (loop 3), WCAG 2.2 AA
axe (wcag2a, 2aa, 21, 22aa, best-practice), 12 states x light/dark at 412x915 and 1280x800: 0 violations (loop 2: 12). The e2e axe checks pass. One main landmark, h1 "Vorlesung 8" (error state: "Vorlesung"); back button name starts with the visible text; menus and popovers sit inside main; touch targets 48 px; focus returns after Esc; meaning does not depend on colour alone.
Findings
1. Minor: in the error state the stage is named "Seiten von Vorlesung 0" ("Lecture 0 pages"), announcing a lecture that does not exist.
2. Pen colour and type changes fail (walkthrough Flow B), so a screen reader user hears a failure toast after choosing a colour.
