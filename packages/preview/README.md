# @paigares/preview

The Reinschrift preview: KaTeX 0.19.1 for maths now; diagram SVG, CodeMirror 6 and MathLive later,
all loaded only when the typeset view opens.

`renderMath(tex, display?)` renders a reading to HTML with MathML for screen readers. Readings are
untrusted: `trust` is off, so `\href`, `\url` and `\includegraphics` render as their names in the
error colour and never as links or images; macros never outlive one call; sizes and macro
expansion are capped. A formula KaTeX cannot parse comes back as `{ ok: false, error }`, and the
caller shows its source with the solid "KaTeX error" underline. `parses(tex)` is the check behind
the plan's gate of 99 % of readings.

`renderMathInto(element, tex, display?, spans?)` renders into an element, with nodes KaTeX builds
itself (the UI parses no HTML strings; the behave audit forbids it). `spans` are the uncertain
ranges of a reading (`Block.uncertain`): each gets the class `pg-unsure` through
`\htmlClass{pg-unsure}{…}`, the one command the trust check (`trusted`) allows, and only with that
class. Where a range cuts through a command or a group, the formula renders unmarked and the
answer says `marked: false`, so the caller underlines the whole formula.

`checkSource(source, math)` checks a block's source as the panel edits it: a formula, or text with
inline formulas in `$…$` (`splitInline`). It answers the first error as a kind, a line and, for an
unknown command or environment, its name (`MathError`); the UI says it in the student's language
and never shows KaTeX's own message.

`@paigares/preview/style` brings KaTeX's stylesheet and fonts; import it from the module that shows
typeset text, so it loads with that module.
