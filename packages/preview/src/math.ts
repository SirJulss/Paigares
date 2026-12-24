// LaTeX maths for the Reinschrift view, the review list and the reading chips (KaTeX 0.19.1).
//
// Readings come from a model and from other people, so nothing in them is trusted: `trust` stays
// off (no \href, \url, \includegraphics), macros never outlive one call, and sizes and macro
// expansion are capped. The one exception is the class this module itself puts around an
// uncertain token, `\htmlClass{pg-unsure}{…}`, for its dotted underline: KaTeX may set exactly
// that class and nothing else. A formula KaTeX cannot parse is reported, not drawn: the caller
// shows its ink with the solid "KaTeX error" underline (plan, Erkennen und Korrigieren).

import katex from 'katex';

/** The result of rendering one formula. */
export type MathRender =
  { ok: true; html: string } | { ok: false; error: string; position: number | undefined };

/** A range of a source text in UTF-16 code units, as `Span` of the API. */
export interface SourceSpan {
  start: number;
  end: number;
}

/** The class KaTeX puts on an uncertain token; the panel styles it with the dotted underline. */
export const UNSURE_CLASS = 'pg-unsure';

/** What every formula is set with. */
export const BASE = {
  output: 'htmlAndMathml',
  throwOnError: true,
  strict: 'ignore',
  maxSize: 20,
  maxExpand: 500,
} as const;

/** Trust only the one class this module adds, never a link, an image or another attribute. */
export const trusted = (context: { command: string; class?: string }): boolean =>
  context.command === '\\htmlClass' && context.class === UNSURE_CLASS;

/** Renders `tex` to HTML with MathML for screen readers. Display mode for block formulas. */
export function renderMath(tex: string, display = false): MathRender {
  try {
    const html = katex.renderToString(tex, { ...BASE, displayMode: display, trust: false });
    return { ok: true, html };
  } catch (e) {
    const { rawMessage, position } = failure(e);
    return { ok: false, error: rawMessage, position };
  }
}

/**
 * What a throw of KaTeX says. A source that KaTeX cannot take in another way than a parse error
 * (very deep nesting overflows its stack) is a source that cannot be typeset, never a crash of
 * the panel (review of 23 December 2026).
 */
function failure(e: unknown): { rawMessage: string; position: number | undefined } {
  if (e instanceof katex.ParseError) return { rawMessage: e.rawMessage, position: e.position };
  return { rawMessage: e instanceof Error ? e.message : String(e), position: undefined };
}

/** Whether KaTeX accepts `tex`; the plan's gate is 99 % of readings. */
export function parses(tex: string): boolean {
  return renderMath(tex).ok;
}

/** What rendering into an element did. */
export type MathInto =
  | {
      ok: true;
      /** The uncertain spans are marked token by token; false means the caller marks it all. */
      marked: boolean;
    }
  | { ok: false; error: MathError };

/**
 * Renders `tex` into `element` (KaTeX builds the nodes; no HTML string is parsed). Uncertain
 * `spans` of the source get the class {@link UNSURE_CLASS} where they cover whole tokens; when
 * they would cut a command or a group, the formula renders unmarked and `marked` is false, so
 * the caller underlines the whole formula. On a parse error the element is left empty.
 */
export function renderMathInto(
  element: HTMLElement,
  tex: string,
  display = false,
  spans: readonly SourceSpan[] = [],
): MathInto {
  const marked = spans.length > 0 ? markSpans(tex, spans) : undefined;
  if (marked !== undefined) {
    try {
      katex.render(marked, element, { ...BASE, displayMode: display, trust: trusted });
      return { ok: true, marked: true };
    } catch {
      // The marks cut through a command or a group: plain, and the caller marks all of it.
    }
  }
  try {
    katex.render(tex, element, { ...BASE, displayMode: display, trust: false });
    return { ok: true, marked: spans.length === 0 };
  } catch (e) {
    element.textContent = '';
    return { ok: false, error: classify(tex, failure(e)) };
  }
}

/**
 * Wraps each span of `tex` in `\htmlClass{pg-unsure}{…}`, or answers undefined when a span is
 * empty, overlaps another or lies outside the text.
 */
export function markSpans(tex: string, spans: readonly SourceSpan[]): string | undefined {
  const sorted = [...spans].sort((a, b) => a.start - b.start);
  let out = '';
  let at = 0;
  for (const { start, end } of sorted) {
    if (start < at || end <= start || end > tex.length) return undefined;
    if (!boundary(tex, start) || !boundary(tex, end)) return undefined;
    const mark = `\\htmlClass{${UNSURE_CLASS}}{${tex.slice(start, end)}}`;
    // A command with arguments may not be a bare superscript: `x^*` becomes `x^{…}`.
    const script = /(^|[^\\])(\\\\)*[\^_]\s*$/.test(tex.slice(0, start));
    out += tex.slice(at, start) + (script ? `{${mark}}` : mark);
    at = end;
  }
  return out + tex.slice(at);
}

/**
 * Whether a mark may begin or end at `at` without changing what the source means: not right
 * after a backslash that escapes the next character (`\\` followed by `\htmlClass` would be a
 * line break and text), and not inside the name of a command (`\al|pha`).
 */
export function boundary(tex: string, at: number): boolean {
  let slashes = 0;
  for (let i = at - 1; i >= 0 && tex[i] === '\\'; i--) slashes++;
  if (slashes % 2 === 1) return false;
  const letter = (c: string | undefined) => c !== undefined && /[a-zA-Z]/.test(c);
  if (!letter(tex[at - 1]) || !letter(tex[at])) return true;
  // Inside a run of letters: a command name if the run starts right after an escaping backslash.
  let i = at - 1;
  while (i >= 0 && letter(tex[i])) i--;
  let before = 0;
  for (let j = i; j >= 0 && tex[j] === '\\'; j--) before++;
  return before % 2 === 0;
}

/**
 * Why a source does not parse, in a form the UI can say in the student's language: the kind,
 * the line (from 1) and, for an unknown command or environment, its name. KaTeX's own message
 * is kept for the log, never shown.
 */
export interface MathError {
  kind:
    /** Nothing but white space: saved, the block would vanish from the typeset text. */
    | 'empty'
    | 'unclosed'
    | 'extra_brace'
    | 'unknown_command'
    | 'unknown_environment'
    | 'missing_right'
    | 'extra_right'
    | 'missing_end'
    | 'missing_group'
    | 'stray_ampersand'
    | 'unclosed_dollar'
    | 'other';
  line: number;
  /** Where in the source KaTeX stopped, in UTF-16 code units, when it says so. */
  position?: number;
  name?: string;
  raw: string;
}

/** The line of `position` in `source`, from 1. */
export function lineAt(source: string, position: number | undefined): number {
  if (position === undefined) return 1;
  let line = 1;
  for (let i = 0; i < Math.min(position, source.length); i++) if (source[i] === '\n') line++;
  return line;
}

function classify(tex: string, e: { rawMessage: string; position: number | undefined }): MathError {
  const raw = e.rawMessage;
  const at = {
    line: lineAt(tex, e.position),
    raw,
    ...(e.position === undefined ? {} : { position: e.position }),
  };
  const named = (kind: MathError['kind'], re: RegExp): MathError | undefined => {
    const m = re.exec(raw);
    return m ? { kind, ...at, ...(m[1] ? { name: m[1] } : {}) } : undefined;
  };
  return (
    named('unknown_command', /^Undefined control sequence: (\S+)/) ??
    named('unknown_environment', /^No such environment: (\S+)/) ??
    named('missing_right', /^Expected '\\right'/) ??
    named('extra_right', /got '\\right'/) ??
    named('missing_end', /expected '\\end'|got '\\end'/i) ??
    named('extra_brace', /^Expected 'EOF', got '\}'/) ??
    named('stray_ampersand', /got '&'/) ??
    named('missing_group', /^Expected group after/) ??
    named('unclosed', /expected '[}\]]'|Expected '\}', got 'EOF'/i) ?? {
      kind: 'other',
      ...at,
    }
  );
}

/** How a block's source is written: one formula, text with formulas in `$…$`, or program code. */
export type SourceKind = 'math' | 'text' | 'code';

/**
 * Checks a block's source text as the panel edits it: a formula for a math block, else text
 * with inline formulas in `$…$`; in code a `$` is a character like any other. Answers the first
 * error, with its line in the whole source. A source that would show nothing is an error too.
 */
export function checkSource(
  source: string,
  kind: SourceKind,
  display = kind === 'math',
): MathError | undefined {
  const empty: MathError = { kind: 'empty', line: 1, raw: 'empty source' };
  if (source.trim() === '') return empty;
  if (kind === 'code') return undefined;
  // A formula block is checked in the mode it is drawn in: `\tag` works only in display mode.
  if (kind === 'math') return checkTex(source, 0, source, display);
  const pieces = splitInline(source);
  if (pieces === undefined) {
    const last = source.lastIndexOf('$');
    return {
      kind: 'unclosed_dollar',
      line: lineAt(source, last),
      position: last,
      raw: 'unclosed $',
    };
  }
  if (pieces.every((piece) => piece.text.trim() === '')) return empty;
  for (const piece of pieces) {
    if (piece.math) {
      const error = checkTex(piece.text, piece.at, source, false);
      if (error) return error;
    }
  }
  return undefined;
}

function checkTex(
  tex: string,
  offset: number,
  whole: string,
  display: boolean,
): MathError | undefined {
  try {
    katex.renderToString(tex, { ...BASE, displayMode: display, trust: false });
    return undefined;
  } catch (e) {
    const error = classify(tex, failure(e));
    const position = offset + (error.position ?? 0);
    return { ...error, line: lineAt(whole, position), position };
  }
}

/** A piece of a text block's source: plain text or an inline formula, at its offset. */
export interface InlinePiece {
  math: boolean;
  text: string;
  /** Offset of `text` in the source. */
  at: number;
}

/**
 * Splits a text block's source at `$…$` into text and formulas, with their offsets; undefined
 * when a `$` is left open. `\$` is a dollar sign, not a delimiter.
 */
export function splitInline(source: string): InlinePiece[] | undefined {
  const out: InlinePiece[] = [];
  let math = false;
  let start = 0;
  for (let i = 0; i < source.length; i++) {
    if (source[i] === '\\') {
      i++;
      continue;
    }
    if (source[i] !== '$') continue;
    if (i > start) out.push({ math, text: source.slice(start, i), at: start });
    math = !math;
    start = i + 1;
  }
  if (math) return undefined;
  if (start < source.length) out.push({ math: false, text: source.slice(start), at: start });
  return out;
}
