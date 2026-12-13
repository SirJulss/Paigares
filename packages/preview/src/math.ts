// LaTeX maths for the Reinschrift view, the review list and the reading chips (KaTeX 0.19.1).
//
// Readings come from a model and from other people, so nothing in them is trusted: `trust` stays
// off (no \href, \url, \includegraphics, \htmlClass), macros never outlive one call, and sizes and
// macro expansion are capped. A formula KaTeX cannot parse is reported, not drawn: the caller
// shows its source with the solid "KaTeX error" underline (plan, Erkennen und Korrigieren).

import katex from 'katex';

/** The result of rendering one formula. */
export type MathRender =
  { ok: true; html: string } | { ok: false; error: string; position: number | undefined };

/** Renders `tex` to HTML with MathML for screen readers. Display mode for block formulas. */
export function renderMath(tex: string, display = false): MathRender {
  try {
    const html = katex.renderToString(tex, {
      displayMode: display,
      output: 'htmlAndMathml',
      throwOnError: true,
      trust: false,
      strict: 'ignore',
      maxSize: 20,
      maxExpand: 500,
    });
    return { ok: true, html };
  } catch (e) {
    if (e instanceof katex.ParseError) {
      return { ok: false, error: e.rawMessage, position: e.position };
    }
    throw e;
  }
}

/** Whether KaTeX accepts `tex`; the plan's gate is 99 % of readings. */
export function parses(tex: string): boolean {
  return renderMath(tex).ok;
}
