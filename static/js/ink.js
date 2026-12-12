// What a stroke and a page look like. Shared by the sheet, the page thumbnails and the PDF export,
// so all three draw the same thing.
//
// A stroke: { id, pts: [[x, y, pressure], ...], t, tool?, color?, width? }
//   tool:  undefined = fountain pen ('pen'), 'ball' = ballpoint, 'pencil', 'marker' (highlighter)
//   color: '#rrggbb', undefined = the tool's own (ink adapts to light and dark paper)
//   width: base width in page units, undefined = the tool's default
// A page: { id, format: 'a4' | 'endless', paper, bg?: { file, page, w, h }, latex?: false, strokes, ... }
//   paper: 'grid' | 'lined' | 'dotted' | 'blank' (see paperId for older notebooks)
//   Page units: the page is 1000 wide; an A4 page is 1414.2 tall. A PDF page keeps its aspect ratio.

export const PAGE_W = 1000;
export const A4_H = 1414.2;
export const INK = '#1d2433';
export const INK_DARK = '#e8e6e1';

export const TOOLS = {
  pen: { label: 'Fountain pen', width: 2.3, base: 0.45, gain: 0.9 },
  ball: { label: 'Ballpoint', width: 2.0, base: 0.85, gain: 0.3 },
  pencil: { label: 'Pencil', width: 1.5, base: 0.45, gain: 0.9, color: '#9aa3ae', darkColor: '#8b939e' },
  marker: { label: 'Highlighter', width: 16, base: 1, gain: 0, color: '#f5d33f', alpha: 0.4, darkAlpha: 0.28 },
};
// width choices per tool (fine, medium, thick)
export const WIDTHS = { pen: [1.4, 2.3, 3.6], ball: [1.3, 2.0, 3.1], pencil: [1.0, 1.5, 2.4], marker: [10, 16, 26] };
export const COLORS = [
  { hex: null, name: 'Ink' },
  { hex: '#2453b8', name: 'Blue' },
  { hex: '#c22f2f', name: 'Red' },
  { hex: '#1f8a4c', name: 'Green' },
  { hex: '#d9731a', name: 'Orange' },
  { hex: '#7a3db0', name: 'Purple' },
  { hex: '#0f8a96', name: 'Teal' },
  { hex: '#7b8390', name: 'Gray' },
];
export const MARKER_COLORS = [
  { hex: '#f5d33f', name: 'Yellow' },
  { hex: '#86df7a', name: 'Green' },
  { hex: '#74c3f2', name: 'Blue' },
  { hex: '#f48fbf', name: 'Pink' },
  { hex: '#f7ae5e', name: 'Orange' },
];
export const PAPER = { grid: 31.25, lined: 50, dotted: 31.25, blank: 0 };
export const PAPER_NAMES = { grid: 'Grid', lined: 'Lined', dotted: 'Dotted', blank: 'Blank' };
// Paper ids were German before; notebooks saved then still have them. Everything that reads a page's or
// a notebook's paper goes through paperId(), so old notebooks keep their paper.
const OLD_PAPER = { kaestchen: 'grid', linien: 'lined', punkte: 'dotted', blanko: 'blank' };
export const paperId = (p, fallback = 'grid') => (Object.hasOwn(OLD_PAPER, p) ? OLD_PAPER[p] : Object.hasOwn(PAPER, p) ? p : fallback);

export const toolOf = st => (st.tool && TOOLS[st.tool] ? st.tool : 'pen');
// strokes the analysis and the models look at: no pencil (notes to self), no highlighter
export const isWriting = st => st.tool !== 'pencil' && st.tool !== 'marker';

export function widthAt(st, p) {
  const t = TOOLS[toolOf(st)];
  return (st.width ?? t.width) * (t.base + t.gain * (p ?? 0.5));
}
export function colorOf(st, dark = false) {
  if (st.color) return st.color;
  const t = TOOLS[toolOf(st)];
  if (t.color) return dark && t.darkColor ? t.darkColor : t.color;
  return dark ? INK_DARK : INK;
}
export function alphaOf(st, dark = false) {
  const t = TOOLS[toolOf(st)];
  return (dark ? t.darkAlpha : t.alpha) ?? 1;
}

export function boxOf(pts) {
  const b = [Infinity, Infinity, -Infinity, -Infinity];
  for (const p of pts) {
    if (p[0] < b[0]) b[0] = p[0];
    if (p[1] < b[1]) b[1] = p[1];
    if (p[0] > b[2]) b[2] = p[0];
    if (p[1] > b[3]) b[3] = p[1];
  }
  return b;
}
export function contentExtent(page) {
  let mx = 0, my = 0;
  for (const st of page.strokes || []) {
    const b = st.box || boxOf(st.pts);
    if (b[2] > mx) mx = b[2];
    if (b[3] > my) my = b[3];
  }
  return [mx, my];
}
// The page's size in page units. An endless page is always a bit bigger than what is on it,
// so there is room to go on, down and to the right.
export function pageSize(page, ext = null) {
  if (page.bg && page.bg.w > 0) return { w: PAGE_W, h: Math.round((PAGE_W * page.bg.h) / page.bg.w * 10) / 10 };
  if (page.format === 'a4') return { w: PAGE_W, h: A4_H };
  const [mx, my] = ext || contentExtent(page);
  return { w: Math.max(PAGE_W, Math.ceil((mx + 260) / 125) * 125), h: Math.max(A4_H, Math.ceil((my + 700) / 125) * 125) };
}

// Draws one stroke into a 2D canvas context. X and Y map page units to the canvas, k is the scale.
export function drawStroke(c, st, X, Y, k, dark = false, colorOverride = null) {
  const pts = st.pts;
  if (!pts.length) return;
  const tool = toolOf(st);
  const col = colorOverride || colorOf(st, dark);
  const alpha = alphaOf(st, dark);
  const wOf = p => Math.max(0.5, widthAt(st, p[2]) * k);
  c.save();
  c.globalAlpha = alpha;
  if (tool === 'marker') c.globalCompositeOperation = dark ? 'screen' : 'multiply';
  c.strokeStyle = c.fillStyle = col;
  c.lineCap = c.lineJoin = 'round';
  const b = st.box || boxOf(pts);
  if (pts.length === 1 || (b[2] - b[0] < 0.8 && b[3] - b[1] < 0.8)) {
    c.beginPath();
    c.arc(X(pts[0]), Y(pts[0]), wOf(pts[0]) * 0.6, 0, 2 * Math.PI);
    c.fill();
    c.restore();
    return;
  }
  let pmin = 1, pmax = 0;
  for (const p of pts) { const v = p[2] ?? 0.5; if (v < pmin) pmin = v; if (v > pmax) pmax = v; }
  const t = TOOLS[tool];
  if (t.gain === 0 || pmax - pmin < 0.12 || alpha < 1) { // one path: even width, and no overlaps for see-through ink
    c.lineWidth = wOf([0, 0, (pmin + pmax) / 2]);
    c.beginPath();
    c.moveTo(X(pts[0]), Y(pts[0]));
    for (let i = 1; i < pts.length - 1; i++) c.quadraticCurveTo(X(pts[i]), Y(pts[i]), (X(pts[i]) + X(pts[i + 1])) / 2, (Y(pts[i]) + Y(pts[i + 1])) / 2);
    c.lineTo(X(pts[pts.length - 1]), Y(pts[pts.length - 1]));
    c.stroke();
    c.restore();
    return;
  }
  let mx = X(pts[0]), my = Y(pts[0]);
  for (let i = 1; i < pts.length; i++) {
    const last = i === pts.length - 1;
    const nx = last ? X(pts[i]) : (X(pts[i]) + X(pts[i + 1])) / 2, ny = last ? Y(pts[i]) : (Y(pts[i]) + Y(pts[i + 1])) / 2;
    c.lineWidth = wOf(pts[i]);
    c.beginPath();
    c.moveTo(mx, my);
    c.quadraticCurveTo(X(pts[i]), Y(pts[i]), nx, ny);
    c.stroke();
    mx = nx; my = ny;
  }
  c.restore();
}

// The paper pattern of a page, drawn for page units [y0, y1) into a context.
export function drawPaper(c, style, w, y0, y1, X, Y, k, dark = false) {
  style = paperId(style, null);
  const step = PAPER[style];
  if (!step) return;
  c.save();
  if (style === 'dotted') {
    c.fillStyle = dark ? '#4a4f58' : '#c3cad4';
    const r = Math.max(0.9, 1.6 * k);
    for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) {
      for (let x = step; x < w; x += step) c.fillRect(X(x) - r / 2, Y(y) - r / 2, r, r);
    }
  } else {
    c.strokeStyle = dark ? (style === 'lined' ? '#3d434d' : '#343a43') : style === 'lined' ? '#d2d9e4' : '#e0e5ec';
    c.lineWidth = Math.max(0.6, Math.min(1.2, 0.9 * k));
    c.beginPath();
    for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) {
      c.moveTo(X(0), Y(y));
      c.lineTo(X(w), Y(y));
    }
    if (style === 'grid') {
      for (let x = step; x < w; x += step) {
        c.moveTo(X(x), Y(Math.max(0, y0)));
        c.lineTo(X(x), Y(y1));
      }
    }
    c.stroke();
    if (style === 'lined') { // a margin line, like a college pad
      c.strokeStyle = dark ? '#5a3a3d' : '#efc1bf';
      c.beginPath();
      c.moveTo(X(100), Y(Math.max(0, y0)));
      c.lineTo(X(100), Y(y1));
      c.stroke();
    }
  }
  c.restore();
}
