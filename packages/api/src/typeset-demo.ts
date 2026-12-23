// Stand-ins for segmentation and recognition, for the MockBackend: `typeset.get` needs blocks
// and readings, and the mock has neither the segmentation kernel (crates/geom) nor a model.
//
// - `segment` cuts the strokes of a page into blocks by blank gaps between their boxes, top to
//   bottom. It is far simpler than the kernel, but it is deterministic and keeps the link the
//   UI builds on: every block names its strokes and its box.
// - `cannedReading` gives a block a plausible reading from a fixed list, by its position in
//   the lecture. The texts are lecture material of the demo courses, never real notes.
//
// Nothing here reaches the core.

import type { Alt, BlockType, Content, PageRect, StrokeId } from './model';

/** A stroke as the segmentation sees it. */
export interface SegmentStroke {
  id: StrokeId;
  /** Its box in page units, after its transform. */
  box: PageRect;
  /** Highlighter bands belong to no block. */
  highlighter: boolean;
}

/** A block the stand-in segmentation found. */
export interface Segment {
  /** The member strokes, sorted by id. */
  strokes: StrokeId[];
  /** Their box. */
  bbox: PageRect;
}

/** Strokes whose boxes are closer than this (page units, vertically) share a block. */
const GAP = 14;

/** Cuts strokes into blocks at blank horizontal bands, top to bottom. */
export function segment(strokes: readonly SegmentStroke[]): Segment[] {
  const ink = strokes
    .filter((s) => !s.highlighter)
    .sort((a, b) => a.box.y - b.box.y || (a.id < b.id ? -1 : 1));
  const out: Segment[] = [];
  let ids: StrokeId[] = [];
  let x1 = 0;
  let y1 = 0;
  let x2 = 0;
  let y2 = 0;
  const flush = () => {
    if (ids.length === 0) return;
    out.push({ strokes: ids.sort(), bbox: { x: x1, y: y1, w: x2 - x1, h: y2 - y1 } });
    ids = [];
  };
  for (const s of ink) {
    const { x, y, w, h } = s.box;
    if (ids.length > 0 && y > y2 + GAP) flush();
    if (ids.length === 0) {
      [x1, y1, x2, y2] = [x, y, x + w, y + h];
    } else {
      x1 = Math.min(x1, x);
      y1 = Math.min(y1, y);
      x2 = Math.max(x2, x + w);
      y2 = Math.max(y2, y + h);
    }
    ids.push(s.id);
  }
  flush();
  return out;
}

/** What a model "read" from a block. */
export interface CannedReading {
  block_type: BlockType;
  content: Content;
  /** Confidence per token; one below 75 makes the reading uncertain. */
  tok_conf: number[];
  alts: Alt[];
  /** The line goes on with the paragraph of the line before it (`Block.continues`). */
  continues?: boolean;
}

const math = (tex: string, alts: string[] = []): CannedReading => ({
  block_type: 'math',
  content: { kind: 'math', tex, display: true },
  tok_conf: [99, 98, 97, 99, 96],
  alts: alts.map((text, i) => ({ text, conf: 30 - 8 * i })),
});

const text = (
  block_type: BlockType,
  pieces: (string | { tex: string })[],
  alts: string[] = [],
): CannedReading => ({
  block_type,
  content: {
    kind: 'text',
    inlines: pieces.map((p) =>
      typeof p === 'string' ? { kind: 'text', text: p } : { kind: 'math', tex: p.tex },
    ),
  },
  tok_conf: [99, 97, 98, 99],
  alts: alts.map((t, i) => ({ text: t, conf: 28 - 8 * i })),
});

/** The next handwritten line of the paragraph before it. */
const more = (pieces: (string | { tex: string })[]): CannedReading => ({
  ...text('paragraph', pieces),
  continues: true,
});

type Language = 'de' | 'en';

/** The readings of a lecture on automata and languages, in reading order; they repeat. */
const READINGS: Readonly<Record<Language, readonly CannedReading[]>> = {
  de: [
    text('heading', ['Endliche Automaten']),
    text(
      'definition',
      [
        'Ein DEA ist ein Tupel ',
        { tex: 'M = (Q, \\Sigma, \\delta, q_0, F)' },
        ' mit endlicher Zustandsmenge ',
        { tex: 'Q' },
        '.',
      ],
      [
        'Ein NEA ist ein Tupel $M = (Q, \\Sigma, \\delta, q_0, F)$ mit endlicher Zustandsmenge $Q$.',
      ],
    ),
    math('\\delta : Q \\times \\Sigma \\to Q', ['\\delta : Q \\times \\Sigma \\to 2^Q']),
    text('paragraph', [
      'Die Sprache von ',
      { tex: 'M' },
      ' ist die Menge aller akzeptierten Wörter.',
    ]),
    math('L(M) = \\{ w \\in \\Sigma^* \\mid \\hat{\\delta}(q_0, w) \\in F \\}', [
      'L(M) = \\{ w \\in \\Sigma^+ \\mid \\hat{\\delta}(q_0, w) \\in F \\}',
    ]),
    text('theorem', ['Jede reguläre Sprache wird von einem DEA erkannt.']),
    math('\\hat{\\delta}(q, wa) = \\delta(\\hat{\\delta}(q, w), a)'),
    text(
      'proof',
      ['Induktion über die Länge von ', { tex: 'w' }, '.'],
      ['Induktion über die Menge von $w$.'],
    ),
    math('|w| = n + 1 \\Rightarrow w = va,\\ |v| = n'),
    text('example', [
      'Für ',
      { tex: 'L = \\{ a^n b \\mid n \\ge 0 \\}' },
      ' genügen zwei Zustände.',
    ]),
    math('\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}', ['\\sum_{i=1}^{m} i = \\frac{n(n+1)}{2}']),
    text('paragraph', ['Die Potenzmengenkonstruktion macht aus jedem NEA']),
    more(['einen DEA, dessen Zustände Teilmengen von ', { tex: 'Q' }, ' sind.']),
    text('remark', ['NEA und DEA erkennen dieselben Sprachen.']),
  ],
  en: [
    text('heading', ['Finite automata']),
    text(
      'definition',
      [
        'A DFA is a tuple ',
        { tex: 'M = (Q, \\Sigma, \\delta, q_0, F)' },
        ' with a finite set of states ',
        { tex: 'Q' },
        '.',
      ],
      ['A NFA is a tuple $M = (Q, \\Sigma, \\delta, q_0, F)$ with a finite set of states $Q$.'],
    ),
    math('\\delta : Q \\times \\Sigma \\to Q', ['\\delta : Q \\times \\Sigma \\to 2^Q']),
    text('paragraph', ['The language of ', { tex: 'M' }, ' is the set of all accepted words.']),
    math('L(M) = \\{ w \\in \\Sigma^* \\mid \\hat{\\delta}(q_0, w) \\in F \\}', [
      'L(M) = \\{ w \\in \\Sigma^+ \\mid \\hat{\\delta}(q_0, w) \\in F \\}',
    ]),
    text('theorem', ['Every regular language is recognised by a DFA.']),
    math('\\hat{\\delta}(q, wa) = \\delta(\\hat{\\delta}(q, w), a)'),
    text(
      'proof',
      ['Induction on the length of ', { tex: 'w' }, '.'],
      ['Induction on the depth of $w$.'],
    ),
    math('|w| = n + 1 \\Rightarrow w = va,\\ |v| = n'),
    text('example', [
      'For ',
      { tex: 'L = \\{ a^n b \\mid n \\ge 0 \\}' },
      ' two states are enough.',
    ]),
    math('\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}', ['\\sum_{i=1}^{m} i = \\frac{n(n+1)}{2}']),
    text('paragraph', ['The powerset construction turns every NFA into']),
    more(['a DFA whose states are subsets of ', { tex: 'Q' }, '.']),
    text('remark', ['NFAs and DFAs recognise the same languages.']),
  ],
};

/**
 * The wrong reading several blocks of the demo share, so "Auch die gleichen Lesarten im Kurs
 * korrigieren" has something to offer: the model read an epsilon as a three.
 */
export const SAME_MISREADING: CannedReading = {
  block_type: 'math',
  content: { kind: 'math', tex: '\\delta(q_0, 3) = q_0', display: true },
  tok_conf: [99, 97, 41, 98],
  alts: [
    { text: '\\delta(q_0, \\varepsilon) = q_0', conf: 38 },
    { text: '\\delta(q_0, \\epsilon) = q_0', conf: 17 },
  ],
};

/** A reading KaTeX rejects (an unclosed brace): the block shows its ink with a solid line. */
export const BROKEN_READING: CannedReading = {
  block_type: 'math',
  content: { kind: 'math', tex: '\\frac{n(n+1)}{2', display: true },
  tok_conf: [96, 95, 90],
  alts: [{ text: '\\frac{n(n+1)}{2}', conf: 44 }],
};

/**
 * A drawing, as the segmentation finds one: nothing reads it, it stays handwriting. Its one
 * alternative is what a reader makes of it once the person says it is text or a formula.
 */
export const DRAWING: CannedReading = {
  block_type: 'sketch',
  content: { kind: 'ink' },
  tok_conf: [],
  alts: [{ text: 'q_0 \\to q_1 \\to q_2', conf: 80 }],
};

/** Which block of a lecture marked "to check" is the {@link DRAWING}: the automaton. */
export const DRAWING_AT = 1;

/**
 * Where in a lecture marked "to check" the uncertain readings sit, by their position among the
 * blocks that are read: seven of them (`docs/screens/latex-panel.md`, state "Uncertain blocks and the count row"), three of
 * which share {@link SAME_MISREADING}.
 */
export const UNCERTAIN_AT: readonly number[] = [1, 2, 4, 6, 7, 9, 10];
/** The positions among {@link UNCERTAIN_AT} that carry the shared misreading. */
export const SAME_AT: readonly number[] = [2, 6, 9];

/** The reading of the block at `index` of its lecture. */
export function cannedReading(language: Language, index: number): CannedReading {
  const list = READINGS[language];
  const r = list[index % list.length] ?? math('x');
  return structuredClone(r);
}

/** Makes one token of a reading uncertain, as a model that hesitated would report it. */
export function uncertain(reading: CannedReading): CannedReading {
  const r = structuredClone(reading);
  r.tok_conf = r.tok_conf.map((c, i) => (i === 1 ? 58 : c));
  return r;
}

/**
 * The token of `source` an alternative reads differently: the span between their common start
 * and their common end, widened to whole words, numbers and commands, as a model hesitates over
 * a token and never over half a word.
 */
export function differingSpan(
  source: string,
  other: string,
): { start: number; end: number } | undefined {
  if (source === other || source === '') return undefined;
  let start = 0;
  while (start < source.length - 1 && source[start] === other[start]) start++;
  let end = source.length;
  let o = other.length;
  while (end > start + 1 && o > start && source[end - 1] === other[o - 1]) {
    end--;
    o--;
  }
  const word = (at: number) => /[\p{L}\p{N}]/u.test(source[at] ?? '');
  while (start > 0 && word(start - 1) && word(start)) start--;
  while (end < source.length && word(end - 1) && word(end)) end++;
  if (word(start) && source[start - 1] === '\\') start--;
  return { start, end };
}

/** The source text of a block's content, as `Content::source` in crates/model. */
export function sourceOf(content: Content): string {
  if (content.kind === 'math') return content.tex;
  if (content.kind !== 'text') return '';
  return content.inlines.map((p) => (p.kind === 'text' ? p.text : `$${p.tex}$`)).join('');
}

/**
 * A corrected source as content, as `corrected_content` in crates/export: a formula stays one,
 * code is one text, and other text is split at `$…$`. `\$` is a dollar sign and stays as it is
 * written; text with an open `$` is one piece.
 */
export function contentOf(blockType: BlockType, source: string): Content {
  if (isMath(blockType)) return { kind: 'math', tex: source.trim(), display: true };
  const plain: Content = { kind: 'text', inlines: [{ kind: 'text', text: source }] };
  if (blockType === 'code' || blockType === 'pseudocode') return plain;
  const inlines: Extract<Content, { kind: 'text' }>['inlines'] = [];
  let math = false;
  let piece = '';
  for (let i = 0; i < source.length; i++) {
    const c = source[i] ?? '';
    if (c === '\\') {
      piece += c + (source[i + 1] ?? '');
      i++;
    } else if (c === '$') {
      if (math) inlines.push({ kind: 'math', tex: piece });
      else if (piece !== '') inlines.push({ kind: 'text', text: piece });
      piece = '';
      math = !math;
    } else piece += c;
  }
  if (math) return plain;
  if (piece !== '') inlines.push({ kind: 'text', text: piece });
  return { kind: 'text', inlines };
}

/** Types whose blocks stay ink: nothing reads them and they take no text (`region_kind`). */
const STAYS_INK: ReadonlySet<BlockType> = new Set<BlockType>([
  'automaton',
  'flowchart',
  'uml_class',
  'tree',
  'graph',
  'plot',
  'figure',
  'sketch',
  'rule',
  'unknown',
]);

/** Whether blocks of this type are read, so a correction can say what they read. */
export function isRead(blockType: BlockType): boolean {
  return !STAYS_INK.has(blockType);
}

/** Whether a source shows nothing: only white space, or only empty formulas (`blank`). */
export function isBlank(blockType: BlockType, source: string): boolean {
  const content = contentOf(blockType, source);
  if (content.kind !== 'text') return source.trim() === '';
  return content.inlines.every((p) => (p.kind === 'text' ? p.text : p.tex).trim() === '');
}

/** Whether blocks of this type hold one formula. */
export function isMath(blockType: BlockType): boolean {
  return blockType === 'math' || blockType === 'derivation' || blockType === 'matrix';
}
