// Draws a block's source text as typeset text into an element, for the Reinschrift panel: a
// formula with KaTeX, text with its inline formulas in `$…$`, code as it is. The uncertain spans
// of a reading (`Block.uncertain`, UTF-16 offsets into the source) get the dotted underline, token
// by token where KaTeX allows it, else over the whole formula; screen readers hear "unsicher"
// after each. Nodes are built with the DOM (KaTeX builds its own), never from an HTML string.

import type { Alt, Block } from '@paigares/api';
import {
  checkSource,
  renderMathInto,
  splitInline,
  UNSURE_CLASS,
  type SourceKind,
  type SourceSpan,
} from '@paigares/preview';
import { sourceKind, type ContentPiece } from './typeset';

/**
 * The alternatives a block offers, best first, at most 3: only those that can be set. A tap
 * saves an alternative at once, and nothing is saved that KaTeX rejects (docs/api/test3.md §3);
 * a rejected reading comes as an alternative once its block is corrected.
 */
export function offeredAlts(block: Block): Alt[] {
  const kind = sourceKind(block.block_type);
  // A formula is checked as the block would draw it: `\tag` stands only in a display formula.
  return block.alts.filter((a) => checkSource(a.text, kind) === undefined).slice(0, 3);
}

export interface TexSource {
  source: string;
  /** One formula, text with inline formulas, or code. */
  kind: SourceKind;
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

/**
 * Plain text with its uncertain parts underlined. In text a dollar sign is written `\$`, in the
 * field and in a block's content alike, and shows as `$`; code shows every character.
 */
function appendText(
  node: HTMLElement,
  text: string,
  spans: readonly SourceSpan[],
  label: string,
  code: boolean,
) {
  const plain = (t: string) => (code ? t : t.replace(/\\\$/g, '$'));
  let at = 0;
  for (const { start, end } of [...spans].sort((a, b) => a.start - b.start)) {
    if (start < at) continue;
    if (start > at) node.append(plain(text.slice(at, start)));
    const unsure = document.createElement('span');
    unsure.className = UNSURE_CLASS;
    unsure.textContent = plain(text.slice(start, end));
    node.append(unsure, hidden(label));
    at = end;
  }
  if (at < text.length) node.append(plain(text.slice(at)));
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
  if (tex.kind === 'math') {
    return appendMath(node, tex.source, tex.display ?? true, spans, all, tex.unsureLabel);
  }
  if (tex.kind === 'code') {
    appendText(node, tex.source, spans, tex.unsureLabel, true);
    return true;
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
    } else appendText(holder, piece.text, local, tex.unsureLabel, false);
  }
  node.append(holder);
  if (all) node.append(hidden(tex.unsureLabel));
  return true;
}

/**
 * Replaces the content of `node` with a block's content, piece by piece (`contentPieces` of
 * lib/typeset.ts): an open `$` or a backslash stays text. A formula KaTeX rejects shows its source
 * with the solid error underline (class `pg-bad`) instead of nothing. Answers false when a formula
 * was rejected.
 */
export function renderPieces(
  node: HTMLElement,
  pieces: readonly ContentPiece[],
  options: { display: boolean; code: boolean; unsure: boolean; unsureLabel: string },
): boolean {
  node.textContent = '';
  let ok = true;
  const all = options.unsure && pieces.every((p) => p.spans.length === 0);
  const holder = document.createElement('span');
  if (all) holder.classList.add(UNSURE_CLASS);
  const own = pieces.filter((p) => !p.number);
  for (const piece of pieces) {
    if (piece.number) {
      const number = document.createElement('span');
      number.className = 'pg-number';
      appendText(number, piece.text, all ? [] : piece.spans, options.unsureLabel, false);
      holder.append(number);
      continue;
    }
    if (!piece.math) {
      appendText(holder, piece.text, all ? [] : piece.spans, options.unsureLabel, options.code);
      continue;
    }
    const display = options.display && own.length === 1;
    const spans = all ? [] : piece.spans;
    if (!appendMath(holder, piece.text, display, spans, false, options.unsureLabel)) {
      ok = false;
      const raw = document.createElement('span');
      raw.className = 'pg-bad';
      raw.textContent = own.length === 1 ? piece.text : `$${piece.text}$`;
      holder.append(raw);
    }
  }
  node.append(holder);
  if (all) node.append(hidden(options.unsureLabel));
  return ok;
}
