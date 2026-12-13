# @paigares/preview

The Reinschrift preview: KaTeX 0.19.1 for maths now; diagram SVG, CodeMirror 6 and MathLive later,
all loaded only when the typeset view opens.

`renderMath(tex, display?)` renders a reading to HTML with MathML for screen readers. Readings are
untrusted: `trust` is off, so `\href`, `\url` and `\includegraphics` render as their names in the
error colour and never as links or images; macros never outlive one call; sizes and macro
expansion are capped. A formula KaTeX cannot parse comes back as `{ ok: false, error }`, and the
caller shows its source with the solid "KaTeX error" underline. `parses(tex)` is the check behind
the plan's gate of 99 % of readings.
