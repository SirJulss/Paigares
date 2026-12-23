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

/** Whether a block can be corrected: it has handwriting behind it, and it is no slide. */
export function correctable(block: Block): boolean {
  return block.strokes.length > 0 && block.content.kind !== 'slide';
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

/** The keys of `after` whose block is new or changed against `before`, for one announcement. */
export function changedKeys(before: readonly Block[], after: readonly Block[]): string[] {
  const old = new Map(before.map((b) => [b.key, JSON.stringify(b)]));
  return after.filter((b) => old.get(b.key) !== JSON.stringify(b)).map((b) => b.key);
}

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
