// The place in a block's LaTeX that a tap on its typeset reading points at: a word of the text, a
// sign of a formula. "LaTeX bearbeiten" opens with that place selected (docs/screens/
// latex-panel.md, "Correcting a reading"). A wrong place is worse than none, because typing
// replaces it: whatever does not match exactly selects nothing.

import type { Content } from '@paigares/api';
import { BLANK, locate, type SourceSpan } from '@paigares/preview';
import { contentPieces } from './typeset';

/** What was tapped, in terms of the reading as it was drawn. */
export interface Point {
  /** Which formula of the reading, counted from 0; undefined for the text around them. */
  formula: number | undefined;
  /** All glyphs of that formula without blanks, or of the text with them. */
  glyphs: readonly string[];
  /** The tapped one of them. */
  at: number;
}

interface Glyph {
  char: string;
  node: Text;
  at: number;
}

const WORD = /[\p{L}\p{M}\p{N}]/u;
/** How far beside a glyph a tap still means it, in CSS px. */
const NEAR_PX = 16;
/** A fraction bar is thin: this near to it a tap means the bar. */
const BAR_PX = 2;

/** The glyphs drawn in `root`, in order: without the MathML and what only a screen reader hears. */
function glyphsOf(root: Element): Glyph[] {
  const out: Glyph[] = [];
  const walk = (node: Node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      let at = 0;
      for (const char of (node as Text).data) {
        out.push({ char, node: node as Text, at });
        at += char.length;
      }
      return;
    }
    const { classList } = node as Element;
    if (classList.contains('katex-mathml') || classList.contains('visually-hidden')) return;
    for (const child of node.childNodes) walk(child);
  };
  walk(root);
  return out;
}

/**
 * Whether (x, y) is on something KaTeX draws without a glyph: a fraction bar or, outside every
 * glyph, a root, a tall brace and the like. Then the sign next to it is not meant.
 */
function onDrawing(root: Element, x: number, y: number, onGlyph: boolean): boolean {
  const inside = (el: Element, more: number) => {
    const r = el.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top - more && y <= r.bottom + more;
  };
  if ([...root.querySelectorAll('.frac-line')].some((bar) => inside(bar, BAR_PX))) return true;
  if (onGlyph) return false;
  // The picture itself is wider than what shows of it: the box around it cuts it off.
  return [...root.querySelectorAll('.katex-html svg')].some((svg) =>
    inside(svg.closest('.hide-tail, .stretchy, .delimsizing') ?? svg, 0),
  );
}

/** The glyph of `root`, a reading drawn by `renderPieces`, at (x, y); undefined beside all. */
export function pointAt(root: Element, x: number, y: number): Point | undefined {
  const range = document.createRange();
  let best: Glyph | undefined;
  let nearest = NEAR_PX;
  let onGlyph = false;
  const all = glyphsOf(root);
  for (const glyph of all) {
    if (BLANK.test(glyph.char)) continue;
    range.setStart(glyph.node, glyph.at);
    range.setEnd(glyph.node, glyph.at + glyph.char.length);
    for (const r of range.getClientRects()) {
      const away = Math.hypot(
        Math.max(r.left - x, 0, x - r.right),
        Math.max(r.top - y, 0, y - r.bottom),
      );
      // Boxes of KaTeX overlap: of those that hold the tap the one with the nearest middle.
      const middle = Math.hypot(x - (r.left + r.right) / 2, y - (r.top + r.bottom) / 2);
      const distance = away + middle / 1e3;
      if (distance < nearest) {
        nearest = distance;
        best = glyph;
        onGlyph = away === 0;
      }
    }
  }
  if (!best) return undefined;
  const formulaOf = (g: Glyph) => g.node.parentElement?.closest('.katex, .pg-bad') ?? undefined;
  const mine = formulaOf(best);
  if (mine && onDrawing(mine, x, y, onGlyph)) return undefined;
  const glyphs = all.filter((g) => formulaOf(g) === mine && !(mine && BLANK.test(g.char)));
  return {
    formula: mine ? [...root.querySelectorAll('.katex, .pg-bad')].indexOf(mine) : undefined,
    glyphs: glyphs.map((g) => g.char),
    at: glyphs.indexOf(best),
  };
}

/**
 * Where `point` lies in the source of `content` (`sourceOf`), in UTF-16 code units. `uncertain`
 * are the parts that were underlined when it was drawn (`Block.uncertain`).
 */
export function spotIn(
  content: Content,
  point: Point,
  uncertain: readonly SourceSpan[] = [],
  code = false,
): SourceSpan | undefined {
  let at = 0;
  let formula = 0;
  let glyph = 0;
  for (const piece of contentPieces(content, uncertain)) {
    const inline = piece.math && content.kind === 'text';
    // `$…$` in the source: the formula starts one code unit in.
    const start = at + (inline ? 1 : 0);
    at = start + piece.text.length + (inline ? 1 : 0);
    if (piece.math) {
      if (formula++ !== point.formula) continue;
      const display = content.kind === 'math' && content.display;
      const span = locate(piece.text, display, point.glyphs, point.at, piece.spans);
      return span && { start: start + span.start, end: start + span.end };
    }
    if (point.formula !== undefined) continue;
    for (const m of piece.text.matchAll(code ? /[^]/gu : /\\\$|[^]/gu)) {
      if (glyph++ !== point.at) continue;
      if ((m[0] === '\\$' ? '$' : m[0]) !== point.glyphs[point.at]) return undefined;
      const span = wordAt(piece.text, m.index, m[0]);
      return { start: start + span.start, end: start + span.end };
    }
  }
  return undefined;
}

/** The word around the character at `at`, or that character alone. */
function wordAt(text: string, at: number, char: string): SourceSpan {
  let start = at;
  let end = at + char.length;
  if (!WORD.test(char)) return { start, end };
  const before = [...text.slice(0, start)];
  for (let c = before.pop(); c !== undefined && WORD.test(c); c = before.pop()) start -= c.length;
  for (const c of text.slice(end)) {
    if (!WORD.test(c)) break;
    end += c.length;
  }
  return { start, end };
}
