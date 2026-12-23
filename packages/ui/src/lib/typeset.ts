// What the Reinschrift panel (docs/screens/latex-panel.md) works out from the typeset document
// of `typeset.get` (docs/api/test3.md §2): which blocks are to check and in what order, the
// source text a correction edits, the blocks a lasso selection touches, and the block the page
// shows. Plain functions, no Svelte and no DOM, so the unit tests run them alone.

import type {
  Block,
  BlockStatus,
  BlockType,
  Content,
  DocId,
  PageBackground,
  PageRect,
  StrokeId,
} from '@paigares/api';
import type { SourceKind } from '@paigares/preview';

/**
 * Paints a rectangle of a page with its ink (the ink engine's `crop`); with a `slide`, over the
 * picture of that PDF page.
 */
export type Crop = (
  page: DocId,
  rect: PageRect,
  width: number,
  slide?: PageBackground,
) => Promise<ImageBitmap | HTMLCanvasElement>;

/** The statuses of the readings to check ("7 Lesarten prüfen"; `unchecked` of `export.info`). */
const TO_CHECK: ReadonlySet<BlockStatus> = new Set<BlockStatus>([
  'uncertain',
  'parse_error',
  'stale',
]);

/** Whether a block's reading is one to check. */
export function toCheck(block: Block): boolean {
  return TO_CHECK.has(block.status);
}

/** The lowest token confidence of a block's reading; 0 when it has none (a stale correction). */
export function confidence(block: Block): number {
  if (block.status === 'parse_error') return 0;
  return block.tok_conf.length > 0 ? Math.min(...block.tok_conf) : 0;
}

/**
 * The blocks to check, lowest confidence first (product spec §6.4); blocks of equal confidence
 * keep their order in the document.
 */
export function checkList(blocks: readonly Block[]): Block[] {
  return blocks
    .map((block, index) => ({ block, index }))
    .filter(({ block }) => toCheck(block))
    .sort((a, b) => confidence(a.block) - confidence(b.block) || a.index - b.index)
    .map(({ block }) => block);
}

/** Whether blocks of this type hold one formula: their source is LaTeX, not text with `$…$`. */
export function isMath(blockType: BlockType): boolean {
  return blockType === 'math' || blockType === 'derivation' || blockType === 'matrix';
}

/** Whether blocks of this type hold program code: no formulas, every line and space as written. */
export function isCode(blockType: BlockType): boolean {
  return blockType === 'code' || blockType === 'pseudocode';
}

/** How the source of a block of this type is written. */
export function sourceKind(blockType: BlockType): SourceKind {
  if (isMath(blockType)) return 'math';
  return isCode(blockType) ? 'code' : 'text';
}

/**
 * The source text of a block: the LaTeX of a formula, or for text the pieces in order with
 * inline formulas in `$…$` (`Content::source` in crates/model). Empty for ink and slides.
 */
export function sourceOf(content: Content): string {
  if (content.kind === 'math') return content.tex;
  if (content.kind !== 'text') return '';
  return content.inlines.map((p) => (p.kind === 'text' ? p.text : `$${p.tex}$`)).join('');
}

/** Whether the panel shows the block's handwriting instead of typeset text. */
export function showsInk(block: Block): boolean {
  return (
    block.status === 'unread' ||
    block.status === 'reading' ||
    block.status === 'parse_error' ||
    block.status === 'unreadable' ||
    block.content.kind === 'ink'
  );
}

/** The PDF page a slide block shows; undefined for every other block. */
export function slideOf(block: Block): PageBackground | undefined {
  return block.content.kind === 'slide' ? block.content.background : undefined;
}

/**
 * Whether `block` goes on with the paragraph of the block `above` it, as the exports decide
 * (`flows_on` in crates/export; docs/api/test3.md §2, `continues`): the line continues, both are
 * on one page, and both show text that exports as typeset. A line that is still ink, or that is
 * to check, keeps its own place between the text.
 */
export function flowsOn(above: Block, block: Block): boolean {
  const typeset = (b: Block) =>
    (b.status === 'read' || b.status === 'confirmed') && b.content.kind === 'text';
  return block.continues === true && above.page === block.page && typeset(above) && typeset(block);
}

/** The blocks in order, each line that goes on with a paragraph beside the lines before it. */
export function paragraphsOf(blocks: readonly Block[]): Block[][] {
  const out: Block[][] = [];
  for (const block of blocks) {
    const lines = out.at(-1);
    const above = lines?.at(-1);
    if (lines && above && flowsOn(above, block)) lines.push(block);
    else out.push([block]);
  }
  return out;
}

/** Whether the person may say what a block is ("Lesen als…"): it is handwriting, no slide. */
export function typable(block: Block): boolean {
  return block.strokes.length > 0 && block.content.kind !== 'slide';
}

/**
 * The types that stay handwriting: nothing reads them, so they have no text to correct
 * (`region_kind` in crates/geom answers `None` for them).
 */
const DRAWN: ReadonlySet<BlockType> = new Set<BlockType>([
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

/** Whether a block's text can be corrected: handwriting of a type that is read. */
export function correctable(block: Block): boolean {
  return typable(block) && !DRAWN.has(block.block_type);
}

/** Whether the panel asks if the block's reading is right ("Stimmt so"): one is shown. */
export function confirmable(block: Block): boolean {
  return (
    (block.status === 'uncertain' || block.status === 'stale') && sourceOf(block.content) !== ''
  );
}

/**
 * The name of a block across reloads: its page and its smallest stroke, which stay through
 * "Lesen als…"; a slide has only its key.
 */
export function idOf(block: Block): string {
  return block.strokes[0] ? `${block.page}/${block.strokes[0]}` : block.key;
}

/**
 * The block that holds the handwriting `strokes` of `page` now: the block of the first of them
 * that still exists. Lines that grew together or lost a stroke are found this way.
 */
export function blockOf(
  blocks: readonly Block[],
  page: DocId,
  strokes: readonly StrokeId[],
): Block | undefined {
  const there = blocks.filter((b) => b.page === page);
  for (const id of strokes) {
    const found = there.find((b) => b.strokes.includes(id));
    if (found) return found;
  }
  return undefined;
}

/** What a reading is, for telling whether two are the same one: type, text and what is open. */
const sameness = (b: Block) => `${b.block_type}\n${toCheck(b)}\n${sourceOf(b.content)}`;

/** Whether a reading can share an entry: it shows typeset text, and its ink is as it was read. */
const shares = (b: Block) => !showsInk(b) && b.status !== 'stale' && sourceOf(b.content) !== '';

/**
 * The readings to check as the check list shows them: identical ones are one entry, at the place
 * of the first.
 */
export function checkEntries(list: readonly Block[]): Block[][] {
  const entries = new Map<string, Block[]>();
  for (const block of list) {
    const key = shares(block) ? sameness(block) : block.key;
    const entry = entries.get(key);
    if (entry) entry.push(block);
    else entries.set(key, [block]);
  }
  return [...entries.values()];
}

/**
 * The entries of a check list that is open, held by the names of their blocks, so a decided entry
 * keeps its place. An entry whose readings went different ways falls apart; readings that became
 * uncertain since come last.
 */
export function heldEntries(
  held: readonly (readonly string[])[],
  blocks: readonly Block[],
): Block[][] {
  const byId = new Map(blocks.map((b) => [idOf(b), b]));
  const known = new Set(held.flat());
  const kept = held.flatMap((ids) =>
    checkEntries(ids.map((id) => byId.get(id)).filter((b): b is Block => b !== undefined)),
  );
  return [...kept, ...checkEntries(checkList(blocks).filter((b) => !known.has(idOf(b))))];
}

/** A reading to choose: its text, and whether the block shows it now. */
export interface Choice {
  text: string;
  chosen: boolean;
}

/**
 * The readings an open block offers. Before a choice these are its alternatives. After one the
 * list keeps its order (`order`, the texts as they stood when the finger chose): the chosen one
 * stays where it was tapped and is marked, and the reading it replaced joins at the end, so no
 * second tap can bring it back (review of 23 December 2026).
 */
export function choicesOf(
  alts: readonly string[],
  shown: string,
  order: readonly string[] | undefined,
): Choice[] {
  if (!order) return alts.map((text) => ({ text, chosen: false }));
  const now = shown.trim();
  const kept = order
    .filter((text) => text.trim() === now || alts.includes(text))
    .map((text) => ({ text, chosen: text.trim() === now }));
  const added = alts.filter((text) => !order.includes(text));
  return [...kept, ...added.map((text) => ({ text, chosen: false }))];
}

/** The stroke a `reading.*` command names the block by: its smallest member stroke. */
export function anchorOf(block: Block): StrokeId | undefined {
  return block.strokes[0];
}

/** The keys of the blocks that hold any of the selected strokes of `page`. */
export function blocksOfStrokes(
  blocks: readonly Block[],
  page: DocId,
  ids: readonly StrokeId[],
): Set<string> {
  const chosen = new Set(ids);
  return new Set(
    blocks
      .filter((b) => b.page === page && b.strokes.some((id) => chosen.has(id)))
      .map((b) => b.key),
  );
}

/**
 * The block of the page part in view: on the page at the top of the view, the first block
 * whose bottom lies below the top of the view (`y` page units into that page). The panel scrolls
 * to it after the pen lifts (latex-panel.md, "Linking the two panes").
 */
export function blockInView(
  blocks: readonly Block[],
  page: DocId | undefined,
  y: number,
): Block | undefined {
  if (page === undefined) return undefined;
  const onPage = blocks.filter((b) => b.page === page);
  return onPage.find((b) => b.bbox.y + b.bbox.h > y) ?? onPage.at(-1);
}

/**
 * The text for the field of "LaTeX bearbeiten": the block's source, or for a block the panel
 * shows as ink, its rejected reading (parse error) or its best alternative.
 */
export function editableSource(block: Block): string {
  const shown = sourceOf(block.content);
  if (shown !== '') return shown;
  return block.alts[0]?.text ?? '';
}

/** The block types "Lesen als…" offers, in the order of the menu. */
export const READ_AS: readonly BlockType[] = [
  'paragraph',
  'math',
  'heading',
  'definition',
  'theorem',
  'proof',
  'example',
  'remark',
  'code',
];

/** A piece of a block's content for drawing: text or a formula, with its uncertain spans. */
export interface ContentPiece {
  math: boolean;
  /** The text, or the LaTeX of the formula. */
  text: string;
  /** The uncertain spans inside this piece, from its start. */
  spans: { start: number; end: number }[];
}

/**
 * The pieces of a block's content in reading order, with the uncertain spans of its source
 * (`Block.uncertain`, UTF-16 offsets into {@link sourceOf}) moved into each piece. Built from the
 * content itself, never by parsing the source again: a `$` or a backslash in plain text stays
 * text (review of #63).
 */
export function contentPieces(
  content: Content,
  spans: readonly { start: number; end: number }[],
): ContentPiece[] {
  const within = (at: number, length: number) =>
    spans
      .map((s) => ({ start: Math.max(s.start, at) - at, end: Math.min(s.end, at + length) - at }))
      .filter((s) => s.end > s.start);
  if (content.kind === 'math') {
    return [{ math: true, text: content.tex, spans: within(0, content.tex.length) }];
  }
  if (content.kind !== 'text') return [];
  const out: ContentPiece[] = [];
  let at = 0;
  for (const inline of content.inlines) {
    if (inline.kind === 'text') {
      out.push({ math: false, text: inline.text, spans: within(at, inline.text.length) });
      at += inline.text.length;
    } else {
      // `$…$` in the source: the formula starts one code unit in.
      out.push({ math: true, text: inline.tex, spans: within(at + 1, inline.tex.length) });
      at += inline.tex.length + 2;
    }
  }
  return out;
}
