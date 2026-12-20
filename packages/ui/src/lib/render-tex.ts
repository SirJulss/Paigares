// Draws a block's source text as typeset text into an element, for the Reinschrift panel: a
// formula with KaTeX, text with its inline formulas in `$…$`. The uncertain spans of a reading
// (`Block.uncertain`, UTF-16 offsets into the source) get the dotted underline, token by token
// where KaTeX allows it, else over the whole formula; screen readers hear "unsicher" after each.
// Nodes are built with the DOM (KaTeX builds its own), never from an HTML string.

import { renderMathInto, splitInline, UNSURE_CLASS, type SourceSpan } from '@paigares/preview';

export interface TexSource {
  source: string;
  /** A formula block: the source is LaTeX. Else text with inline formulas. */
  math: boolean;
  /** Display style for a formula block (its own line). */
  display?: boolean;
  /** The uncertain spans; an empty list with `unsure` underlines everything. */
  spans?: readonly SourceSpan[];
  /** The reading is uncertain as a whole (no positions). */
  unsure?: boolean;
  /** What a screen reader hears after an uncertain part ("unsicher"). */
  unsureLabel: string;
}

/** The spans that fall into `[at, at + length)`, moved to start at 0 and cut to it. */
export function localSpans(spans: readonly SourceSpan[], at: number, length: number): SourceSpan[] {
  return spans
    .map((s) => ({ start: Math.max(s.start, at) - at, end: Math.min(s.end, at + length) - at }))
    .filter((s) => s.end > s.start);
}

function hidden(text: string): HTMLElement {
  const span = document.createElement('span');
  span.className = 'visually-hidden';
  span.textContent = ` ${text}`;
  return span;
}

/** Plain text with its uncertain parts underlined. */
function appendText(node: HTMLElement, text: string, spans: readonly SourceSpan[], label: string) {
  let at = 0;
  for (const { start, end } of [...spans].sort((a, b) => a.start - b.start)) {
    if (start < at) continue;
    if (start > at) node.append(text.slice(at, start).replace(/\\\$/g, '$'));
    const unsure = document.createElement('span');
    unsure.className = UNSURE_CLASS;
    unsure.textContent = text.slice(start, end).replace(/\\\$/g, '$');
    node.append(unsure, hidden(label));
    at = end;
  }
  if (at < text.length) node.append(text.slice(at).replace(/\\\$/g, '$'));
}

/** One formula; false when KaTeX rejects it. */
function appendMath(
  node: HTMLElement,
  tex: string,
  display: boolean,
  spans: readonly SourceSpan[],
  all: boolean,
  label: string,
): boolean {
  const el = document.createElement('span');
  const result = renderMathInto(el, tex, display, all ? [] : spans);
  if (!result.ok) return false;
  const unsure = all || spans.length > 0;
  if (all || (spans.length > 0 && !result.marked)) el.classList.add(UNSURE_CLASS);
  node.append(el);
  if (unsure) node.append(hidden(label));
  return true;
}

/**
 * Replaces the content of `node` with the typeset source. Answers false, and leaves `node`
 * empty, when a formula in it does not parse or a `$` is left open.
 */
export function renderSource(node: HTMLElement, tex: TexSource): boolean {
  node.textContent = '';
  const spans = tex.spans ?? [];
  const all = tex.unsure === true && spans.length === 0;
  if (tex.math) {
    return appendMath(node, tex.source, tex.display ?? true, spans, all, tex.unsureLabel);
  }
  const pieces = splitInline(tex.source);
  if (!pieces) return false;
  const holder = document.createElement('span');
  if (all) holder.classList.add(UNSURE_CLASS);
  for (const piece of pieces) {
    const local = all ? [] : localSpans(spans, piece.at, piece.text.length);
    if (piece.math) {
      if (!appendMath(holder, piece.text, false, local, false, tex.unsureLabel)) {
        node.textContent = '';
        return false;
      }
    } else appendText(holder, piece.text, local, tex.unsureLabel);
  }
  node.append(holder);
  if (all) node.append(hidden(tex.unsureLabel));
  return true;
}
