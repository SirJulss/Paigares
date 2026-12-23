// Paper patterns: Kariert 5 mm, Liniert 8 mm with a margin, Punkte 5 mm, Blanko, on A4 pages or
// an endless strip. Drawn into tiles with the rule tokens of the theme.

import type { Paper } from '@paigares/api';
import { MM_PER_UNIT, PAGE_WIDTH } from '../units';
import type { InkTheme } from './theme';

/** 5 mm in units: the grid and the dot distance (23.81). */
export const GRID_STEP = 5 / MM_PER_UNIT;
/** 8 mm in units: the distance of ruled lines (38.1). */
export const LINE_STEP = 8 / MM_PER_UNIT;
/** The margin line of ruled paper, 25 mm from the left edge. */
export const MARGIN_X = 25 / MM_PER_UNIT;
/** Ruled paper leaves this many line distances free at the top of an A4 page. */
const LINED_TOP = 3;
/** Dot radius in units (0.2 mm). */
const DOT_RADIUS = 0.2 / MM_PER_UNIT;

/** A page in the column: its top edge and height in units. */
export interface PageBox {
  /** The page's handle. */
  page: number;
  top: number;
  height: number;
  /**
   * Where the page's picture lies (a PDF slide), in page units. Such a page is drawn with the
   * light theme, under its picture and over it.
   */
  backdrop?: { x: number; y: number; w: number; h: number };
}

/** The 2D context of a canvas or an OffscreenCanvas. */
export type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** Where a page lies in a tile: units to device pixels, and the page's part of the tile. */
function placeOf(page: PageBox, x: number, y: number, scale: number, w: number, h: number) {
  // Rounded in the column's device pixels, so neighbouring tiles agree on every line.
  const ox = Math.round(x * scale);
  const oy = Math.round(y * scale);
  const px = (u: number) => Math.round(u * scale) - ox;
  const py = (u: number) => Math.round(u * scale) - oy;
  return {
    px,
    py,
    left: Math.max(0, px(0)),
    right: Math.min(w, px(PAGE_WIDTH)),
    top: Math.max(0, py(page.top)),
    bottom: Math.min(h, py(page.top + page.height)),
  };
}

/**
 * Draws the paper of one page into a tile, without its edge (`drawEdge`). The context is in
 * device pixels; the tile shows the column from (`x`, `y`) at `scale` device px per unit and is
 * `w` × `h` px.
 *
 * Lines are one device pixel wide and sit on whole pixels, at every zoom. On A4 the pattern
 * starts at the page's top edge; on endless paper it runs through the whole strip, so the
 * pages of a section join without a step.
 */
export function drawPaper(
  ctx: Ctx2D,
  theme: InkTheme,
  paper: Paper,
  page: PageBox,
  x: number,
  y: number,
  scale: number,
  w: number,
  h: number,
): void {
  const { px, py, left, right, top, bottom } = placeOf(page, x, y, scale, w, h);
  if (right <= left || bottom <= top) return;

  ctx.fillStyle = theme.paper;
  ctx.fillRect(left, top, right - left, bottom - top);

  const endless = paper.format === 'endless';
  const originY = endless ? 0 : page.top;
  const line = Math.max(1, Math.round(scale * 0.12));
  // Index of the first and last rule of distance `step` (from `origin`) inside [from, to].
  const range = (origin: number, step: number, from: number, to: number): [number, number] => [
    Math.ceil((from - origin) / step - 1e-9),
    Math.floor((to - origin) / step + 1e-9),
  ];
  const visTop = y + top / scale;
  const visBottom = y + bottom / scale;
  const visLeft = x + left / scale;
  const visRight = x + right / scale;

  if (paper.pattern === 'grid') {
    ctx.fillStyle = theme.ruleMinor;
    const [r0, r1] = range(originY, GRID_STEP, visTop, visBottom);
    for (let i = Math.max(r0, endless ? r0 : 1); i <= r1; i++) {
      const at = py(originY + i * GRID_STEP);
      if (at >= top && at + line <= bottom) ctx.fillRect(left, at, right - left, line);
    }
    const [c0, c1] = range(0, GRID_STEP, visLeft, visRight);
    for (let i = Math.max(c0, 1); i <= c1; i++) {
      const at = px(i * GRID_STEP);
      if (at >= left && at + line <= right) ctx.fillRect(at, top, line, bottom - top);
    }
  } else if (paper.pattern === 'lined') {
    ctx.fillStyle = theme.ruleMajor;
    const [r0, r1] = range(originY, LINE_STEP, visTop, visBottom);
    for (let i = Math.max(r0, endless ? r0 : LINED_TOP); i <= r1; i++) {
      const at = py(originY + i * LINE_STEP);
      if (at >= top && at + line <= bottom) ctx.fillRect(left, at, right - left, line);
    }
    ctx.fillStyle = theme.ruleMargin;
    const at = px(MARGIN_X);
    if (at >= left && at + line <= right) ctx.fillRect(at, top, line, bottom - top);
  } else if (paper.pattern === 'dotted') {
    // Below about 2 px a dot is a square; above, a disc.
    const r = Math.max(0.75, DOT_RADIUS * scale);
    ctx.fillStyle = theme.ruleDot;
    const [r0, r1] = range(originY, GRID_STEP, visTop - DOT_RADIUS, visBottom + DOT_RADIUS);
    const [c0, c1] = range(0, GRID_STEP, visLeft - DOT_RADIUS, visRight + DOT_RADIUS);
    const pageTop = page.top;
    const pageBottom = page.top + page.height;
    if (r < 1.5) {
      const d = Math.max(1, Math.round(2 * r));
      for (let j = r0; j <= r1; j++) {
        const uy = originY + j * GRID_STEP;
        if (uy <= pageTop || uy >= pageBottom) continue;
        for (let i = Math.max(c0, 1); i <= c1; i++) {
          if (i * GRID_STEP >= PAGE_WIDTH) break;
          ctx.fillRect(px(i * GRID_STEP), py(uy), d, d);
        }
      }
    } else {
      ctx.beginPath();
      for (let j = r0; j <= r1; j++) {
        const uy = originY + j * GRID_STEP;
        if (uy <= pageTop || uy >= pageBottom) continue;
        for (let i = Math.max(c0, 1); i <= c1; i++) {
          if (i * GRID_STEP >= PAGE_WIDTH) break;
          const cx = (i * GRID_STEP - x) * scale;
          const cy = (uy - y) * scale;
          ctx.moveTo(cx + r, cy);
          ctx.arc(cx, cy, r, 0, Math.PI * 2);
        }
      }
      ctx.fill();
    }
  }
}

/**
 * Draws the page's edge into a tile: one pixel of `paper-edge`, the only thing that lifts paper
 * off the desk. It comes after the page's picture, so a slide has the same outline as paper.
 */
export function drawEdge(
  ctx: Ctx2D,
  theme: InkTheme,
  paper: Paper,
  page: PageBox,
  x: number,
  y: number,
  scale: number,
  w: number,
  h: number,
): void {
  const { px, py, left, right, top, bottom } = placeOf(page, x, y, scale, w, h);
  if (right <= left || bottom <= top) return;
  ctx.fillStyle = theme.paperEdge;
  const edgeLeft = px(0);
  const edgeRight = px(PAGE_WIDTH) - 1;
  if (edgeLeft >= 0 && edgeLeft < w) ctx.fillRect(edgeLeft, top, 1, bottom - top);
  if (edgeRight >= 0 && edgeRight < w) ctx.fillRect(edgeRight, top, 1, bottom - top);
  if (paper.format !== 'endless') {
    const edgeTop = py(page.top);
    const edgeBottom = py(page.top + page.height) - 1;
    if (edgeTop >= 0 && edgeTop < h) ctx.fillRect(left, edgeTop, right - left, 1);
    if (edgeBottom >= 0 && edgeBottom < h) ctx.fillRect(left, edgeBottom, right - left, 1);
  }
}
