// The writing surface: all pages of a notebook, one below the other, like a stack of paper.
//
// The pen writes, fingers scroll and zoom (touches are ignored while the pen is near: palm rejection).
// The pen's eraser end, its side button or the eraser tool erase; scribbling over ink erases it too.
// The lasso selects strokes to move, scale, recolour, copy or delete. Two-finger tap: undo, three: redo.
//
// Strokes are stored in page units (a page is 1000 wide), relative to their page. What is on screen
// comes from tiles: pieces of a page rendered once at the current scale and then only copied, so
// scrolling stays smooth on full pages. A new stroke is drawn into the tiles it touches; anything else
// that changes a page throws away the tiles it touched.
import { geom } from './geom.js';
import * as ink from './ink.js';

const { PAGE_W, boxOf } = ink;
const GUTTER = 16; // css px left and right of the pages at zoom 1
const GAP = 44; // page units between two pages
const TD = 512; // tile size in device pixels
const MAX_TILES = 110;
const ACCENT = '#2f6f6a';
const ZMIN = 0.25, ZMAX = 6;
export const TYPE_COLOR = { text: '#3b6fb6', table: '#c27c1a', graph: '#2f8a57', sketch: '#8a4fb3', rule: '#8b8f96' };

const now = () => performance.now();
const r1 = v => Math.round(v * 10) / 10;
const hit = (a, b, m = 0) => a[0] - m <= b[2] && b[0] - m <= a[2] && a[1] - m <= b[3] && b[1] - m <= a[3];
const union = (a, b) => (!a ? b : !b ? a : [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])]);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const boxOfStrokes = sts => sts.reduce((b, st) => union(b, st.box || (st.box = boxOf(st.pts))), null);
const halfW = st => ink.widthAt(st, 1) / 2 + 0.5;
function distSeg(p, a, b) {
  const dx = b[0] - a[0], dy = b[1] - a[1], l2 = dx * dx + dy * dy;
  const t = l2 ? clamp(((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2, 0, 1) : 0;
  return Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy);
}
const withBox = st => { st.box = boxOf(st.pts); return st; };
const orient = (a, b, c) => Math.sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
function segDist(a, b, c, d) {
  if (orient(a, b, c) * orient(a, b, d) < 0 && orient(c, d, a) * orient(c, d, b) < 0) return 0;
  return Math.min(distSeg(a, c, d), distSeg(b, c, d), distSeg(c, a, b), distSeg(d, a, b));
}
// does the eraser segment a-b come within m of the stroke?
function touches(st, a, b, m) {
  const p = st.pts;
  if (p.length === 1) return distSeg(p[0], a, b) <= m;
  for (let i = 1; i < p.length; i++) if (segDist(p[i - 1], p[i], a, b) <= m) return true;
  return false;
}

export class Sheet {
  constructor(root, cb) {
    // cb: change(page), current(page), select(key, page), pen(down), nextId(), units(page) -> {units, status, types} | null,
    //     background(page, pxWidth) -> Promise<canvas>, history(), addPage(), selection(info|null)
    this.root = root;
    this.cb = cb;
    root.classList.add('sheet');
    root.innerHTML = '';
    const mk = (tag, cls) => Object.assign(document.createElement(tag), { className: cls });
    this.main = mk('canvas', 'paper');
    this.live = mk('canvas', 'live');
    this.marks = mk('div', 'marks');
    this.bar = mk('div', 'vbar');
    this.selMenu = mk('div', 'selmenu');
    this.selMenu.hidden = true;
    const sw = ink.COLORS.slice(0, 6).map(c => `<button class="sw" data-c="${c.hex || ''}" title="${c.name}" style="--c:${c.hex || 'var(--ink)'}"></button>`).join('');
    this.selMenu.innerHTML = `<span class="sws">${sw}</span><span class="sep"></span>
      <button data-a="copy" title="Copy (Ctrl+C)">Copy</button><button data-a="dup" title="Duplicate (Ctrl+D)">Duplicate</button>
      <button data-a="writing" title="Pencil stays out of the LaTeX">Pencil ↔ pen</button>
      <button data-a="delete" class="del" title="Delete (Del)">Delete</button>`;
    root.append(this.main, this.live, this.marks, this.bar, this.selMenu);
    this.mctx = this.main.getContext('2d', { alpha: false });
    this.lctx = this.live.getContext('2d', { desynchronized: true }) || this.live.getContext('2d');

    this.pages = [];
    this.layout = [];
    this.byId = new Map();
    this.ext = new Map();
    this.docW = PAGE_W;
    this.docH = 0;
    this.view = { x: 0, y: 0, z: 1 };
    this.tool = 'pen';
    this.brush = { pen: { type: 'pen', color: null, width: null }, pencil: { color: null, width: null }, marker: { color: null, width: null } };
    this.eraserMode = 'stroke';
    this.eraserSize = 14; // css px, for the precise eraser
    this.dark = false;
    this.fingerDraws = false;
    this.readOnly = false; // a home server's pages: look, scroll and zoom, but do not change
    this.tiles = new Map();
    this.pool = [];
    this.rs = 0;
    this.zooming = false;
    this.bgs = new Map(); // page id -> { canvas, px, want }
    this.hidden = new Set();
    this.sel = null; // { pid, ids: Set }
    this.selUnit = null; // { key, pid }
    this.undoStack = [];
    this.redoStack = [];
    this.act = null;
    this.touches = new Map();
    this.gesture = null;
    this.penNear = 0;
    this.penSeen = 0;
    this.frame = 0;
    this.flashes = [];
    this.clip = null;
    this.currentId = null;
    this.hover = null;
    this.colors = { desk: '#e9e6df', paper: '#fffdf8', paperDark: '#23262c' };

    new ResizeObserver(() => this.resize()).observe(root);
    for (const t of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerleave']) root.addEventListener(t, e => this.onPointer(e), { passive: false });
    root.addEventListener('wheel', e => this.onWheel(e), { passive: false });
    root.addEventListener('contextmenu', e => e.preventDefault());
    this.marks.addEventListener('click', e => {
      if (e.target.closest('.addpage')) return this.cb.addPage?.();
      const m = e.target.closest('[data-key]');
      if (!m) return;
      const L = this.byId.get(m.dataset.page);
      const same = this.selUnit && this.selUnit.key === m.dataset.key;
      this.cb.select(same ? null : m.dataset.key, L?.page || null);
    });
    this.selMenu.addEventListener('pointerdown', e => e.stopPropagation());
    this.selMenu.addEventListener('click', e => {
      const swb = e.target.closest('[data-c]');
      if (swb) return this.recolorSelection(swb.dataset.c || null);
      const a = e.target.closest('[data-a]')?.dataset.a;
      if (a === 'delete') this.deleteSelection();
      if (a === 'copy') this.copySelection();
      if (a === 'dup') this.duplicateSelection();
      if (a === 'writing') this.toggleSelectionWriting();
    });
    this.readColors();
    this.resize();
  }

  // ------------------------------------------------------------------ layout and coordinates
  get base() { return (this.w - 2 * GUTTER) / PAGE_W; }
  get s() { return this.base * this.view.z; }
  sx(x) { return GUTTER + (x - this.view.x) * this.s; }
  sy(y) { return (y - this.view.y) * this.s; }
  toDoc(cx, cy) {
    const r = this.rect;
    return [(cx - r.left - GUTTER) / this.s + this.view.x, (cy - r.top) / this.s + this.view.y];
  }
  extOf(p) {
    let e = this.ext.get(p.id);
    if (!e) {
      for (const st of p.strokes) st.box ||= boxOf(st.pts);
      e = ink.contentExtent(p);
      this.ext.set(p.id, e);
    }
    return e;
  }
  relayout() {
    let y = 0, w = PAGE_W;
    const old = this.byId;
    this.layout = [];
    this.byId = new Map();
    for (const p of this.pages) {
      const sz = ink.pageSize(p, this.extOf(p));
      const L = { page: p, top: y, w: sz.w, h: sz.h, ix: this.layout.length };
      const o = old.get(p.id);
      if (o && (o.w !== L.w || o.h !== L.h || o.page.format !== p.format)) this.invalidate(p.id); // edge tiles change
      this.layout.push(L);
      this.byId.set(p.id, L);
      y += sz.h + GAP;
      w = Math.max(w, sz.w);
    }
    this.docH = Math.max(0, y - GAP);
    this.docW = w;
  }
  pageAtDoc(x, y, tol = 0) {
    for (const L of this.layout) if (y >= L.top - tol && y <= L.top + L.h + tol && x >= -tol && x <= L.w + tol) return L;
    return null;
  }
  nearestPage(y) {
    let best = null, d = Infinity;
    for (const L of this.layout) {
      const dd = y < L.top ? L.top - y : y > L.top + L.h ? y - L.top - L.h : 0;
      if (dd < d) { d = dd; best = L; }
    }
    return best;
  }
  clampView() {
    if (!this.w) return;
    const s = this.s, vw = (this.w - 2 * GUTTER) / s, vh = this.h / s;
    if (this.docW <= vw) this.view.x = -(vw - this.docW) / 2;
    else this.view.x = clamp(this.view.x, -30 / s, this.docW - vw + 30 / s);
    const minY = -40 / s, maxY = Math.max(minY, this.docH - vh + 140 / s);
    this.view.y = clamp(this.view.y, minY, maxY);
  }
  readColors() {
    const cs = getComputedStyle(this.root);
    const v = (n, d) => cs.getPropertyValue(n).trim() || d;
    this.colors = { desk: v('--desk', '#e9e6df'), paper: v('--paper', '#fffdf8'), paperDark: v('--paper-dark', '#23262c'), muted: v('--muted', '#6b7079') };
  }
  resize() {
    const r = this.root.getBoundingClientRect();
    if (!r.width || !r.height) return;
    const anchor = this.w ? this.view.y : null;
    const oldS = this.w ? this.s : 0;
    this.rect = r;
    this.w = r.width;
    this.h = r.height;
    this.dpr = window.devicePixelRatio || 1;
    for (const c of [this.main, this.live]) {
      c.width = Math.round(r.width * this.dpr);
      c.height = Math.round(r.height * this.dpr);
      c.style.width = r.width + 'px';
      c.style.height = r.height + 'px';
    }
    if (anchor != null && Number.isFinite(anchor)) this.view.y = anchor;
    if (!Number.isFinite(this.view.y) || !Number.isFinite(this.view.x)) this.view = { x: 0, y: 0, z: 1 };
    if (oldS && oldS !== this.s) this.tiles.clear();
    this.clampView();
    this.redraw();
  }

  // ------------------------------------------------------------------ what the app sets
  setPages(pages, keepView = true) {
    const ids = new Set(pages.map(p => p.id));
    for (const k of [...this.ext.keys()]) if (!ids.has(k)) this.ext.delete(k);
    for (const [k, t] of this.tiles) if (!ids.has(t.pid)) { this.pool.push(t.canvas); this.tiles.delete(k); }
    if (!keepView) {
      this.ext.clear();
      this.dropTiles();
      this.bgs.clear();
      this.undoStack = [];
      this.redoStack = [];
      this.currentId = null;
    }
    if (this.sel && !ids.has(this.sel.pid)) this.sel = null;
    this.pages = pages;
    this.relayout();
    if (!keepView) this.view = { x: 0, y: -24 / (this.s || 1), z: 1 };
    this.clampView();
    this.redraw();
    this.cb.history?.();
  }
  pageChanged(page) { // its paper, format or background changed
    this.ext.delete(page.id);
    this.bgs.delete(page.id);
    this.invalidate(page.id);
    this.relayout();
    this.clampView();
    this.redraw();
  }
  setTool(t) {
    this.tool = t;
    this.root.dataset.tool = t;
    if (t !== 'lasso') this.clearSelection();
    this.hover = null;
    this.clearLive();
  }
  setBrush(tool, b) { this.brush[tool] = { ...this.brush[tool], ...b }; }
  setDark(d) {
    this.dark = !!d;
    this.readColors();
    this.dropTiles();
    this.redraw();
  }
  dropTiles() {
    for (const t of this.tiles.values()) this.pool.push(t.canvas);
    this.tiles.clear();
  }
  invalidate(pid, box = null) {
    for (const [k, t] of this.tiles) {
      if (t.pid !== pid || (box && !hit(t.box, box, 4))) continue;
      this.pool.push(t.canvas);
      this.tiles.delete(k);
    }
  }
  get current() { return this.byId.get(this.currentId)?.page || this.pages[0] || null; }
  scrollToPage(ix) {
    const L = this.layout[ix];
    if (!L) return;
    this.view.y = L.top - 24 / this.s;
    this.clampView();
    this.setCurrent(L);
    this.redraw();
  }
  scrollToBox(pid, bb, flash = false) {
    const L = this.byId.get(pid);
    if (!L) return;
    if (bb) {
      const vh = this.h / this.s;
      const top = L.top + bb[1], bot = L.top + bb[3];
      if (top < this.view.y + 20 / this.s || bot > this.view.y + vh - 20 / this.s) this.view.y = (top + bot) / 2 - vh * 0.4;
      if (flash) this.flash(pid, bb);
    } else this.view.y = L.top - 24 / this.s;
    this.clampView();
    this.setCurrent(L);
    this.redraw();
  }
  flash(pid, bb) {
    this.flashes.push({ pid, bb, t0: now() });
    this.redraw();
  }
  setSelectedUnit(key, page, scroll = false) {
    this.selUnit = key && page ? { key, pid: page.id } : null;
    if (key && page && scroll) {
      const u = this.cb.units(page)?.units.find(u => u.key === key);
      if (u) this.scrollToBox(page.id, u.box);
    }
    this.redraw();
  }
  zoomBy(f) {
    this.zoomAt(this.rect.left + this.w / 2, this.rect.top + this.h / 2, f);
    this.clampView();
    this.redraw();
  }
  fitWidth() {
    const [, y] = this.toDoc(this.rect.left + this.w / 2, this.rect.top + this.h / 2);
    this.view.z = 1;
    this.view.y = y - this.h / this.s / 2;
    this.clampView();
    this.redraw();
  }
  setCurrent(L) {
    if (!L || L.page.id === this.currentId) return;
    this.currentId = L.page.id;
    queueMicrotask(() => this.cb.current?.(L.page));
  }

  // ------------------------------------------------------------------ tiles
  bgFor(L) {
    const p = L.page;
    if (!p.bg || !this.cb.background) return null;
    const want = Math.min(2560, Math.ceil((this.rs * L.w) / 512) * 512);
    let b = this.bgs.get(p.id);
    if (!b || (b.want < want && b.px < 2560 && !b.loading)) {
      b = { canvas: b?.canvas || null, px: b?.px || 0, want, loading: true };
      this.bgs.set(p.id, b);
      this.cb.background(p, want).then(cv => {
        if (this.bgs.get(p.id) !== b) return;
        b.canvas = cv;
        b.px = want;
        b.loading = false;
        this.invalidate(p.id);
        this.redraw();
        if (this.bgs.size > 10) this.bgs.delete(this.bgs.keys().next().value);
      }, () => { b.loading = false; b.want = Infinity; });
    }
    return b.canvas;
  }
  renderTile(L, tx, ty) {
    const rs = this.rs, u = TD / rs, x0 = tx * u, y0 = ty * u, p = L.page;
    const canvas = this.pool.pop() || Object.assign(document.createElement('canvas'), { width: TD, height: TD });
    const c = canvas.getContext('2d');
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.clearRect(0, 0, TD, TD);
    c.save();
    c.beginPath();
    c.rect(-x0 * rs, -y0 * rs, L.w * rs, L.h * rs);
    c.clip();
    const dark = this.dark && !p.bg;
    c.fillStyle = dark ? this.colors.paperDark : p.bg ? '#ffffff' : this.colors.paper;
    c.fillRect(0, 0, TD, TD);
    const XS = x => (x - x0) * rs, YS = y => (y - y0) * rs;
    if (p.bg) {
      const bg = this.bgFor(L);
      if (bg) c.drawImage(bg, XS(0), YS(0), L.w * rs, L.h * rs);
    } else ink.drawPaper(c, p.paper || 'grid', L.w, y0 - 2, y0 + u + 2, XS, YS, rs, dark);
    const box = [x0, y0, x0 + u, y0 + u];
    const X = q => (q[0] - x0) * rs, Y = q => (q[1] - y0) * rs;
    const draw = marker => {
      for (const st of p.strokes) {
        if ((st.tool === 'marker') !== marker || this.hidden.has(st.id)) continue;
        if (hit(st.box ||= boxOf(st.pts), box, halfW(st))) ink.drawStroke(c, st, X, Y, rs, dark);
      }
    };
    draw(true);
    draw(false);
    c.restore();
    const t = { canvas, pid: p.id, box, tx, ty };
    this.tiles.set(`${p.id}:${tx}:${ty}`, t);
    return t;
  }
  tile(L, tx, ty) {
    const k = `${L.page.id}:${tx}:${ty}`;
    let t = this.tiles.get(k);
    if (t) {
      this.tiles.delete(k);
      this.tiles.set(k, t);
    } else t = this.renderTile(L, tx, ty);
    return t;
  }
  // a new stroke on top: draw it into the tiles it touches instead of rendering them again
  addToTiles(L, st) {
    const rs = this.rs, u = TD / rs, b = st.box, m = halfW(st), dark = this.dark && !L.page.bg;
    for (const t of this.tiles.values()) {
      if (t.pid !== L.page.id || !hit(t.box, b, m)) continue;
      const c = t.canvas.getContext('2d');
      const x0 = t.tx * u, y0 = t.ty * u;
      c.save();
      c.beginPath();
      c.rect(-x0 * rs, -y0 * rs, L.w * rs, L.h * rs);
      c.clip();
      ink.drawStroke(c, st, q => (q[0] - x0) * rs, q => (q[1] - y0) * rs, rs, dark);
      c.restore();
    }
  }

  // ------------------------------------------------------------------ painting
  redraw() {
    if (this.frame) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      this.paint();
    });
  }
  paint() {
    if (!this.w) return;
    const c = this.mctx, dpr = this.dpr, s = this.s;
    if (!this.zooming && this.rs !== s * dpr) {
      this.rs = s * dpr;
      this.dropTiles();
    }
    const f = (s * dpr) / this.rs;
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.fillStyle = this.colors.desk;
    c.fillRect(0, 0, this.main.width, this.main.height);
    const vx0 = this.view.x - GUTTER / s, vx1 = vx0 + this.w / s, vy0 = this.view.y, vy1 = vy0 + this.h / s;
    const u = TD / this.rs;
    let used = 0;
    for (const L of this.layout) {
      if (L.top > vy1 || L.top + L.h < vy0) continue;
      const px = this.sx(0) * dpr, py = this.sy(L.top) * dpr, pw = L.w * s * dpr, ph = L.h * s * dpr;
      c.save();
      c.shadowColor = this.dark ? 'rgba(0,0,0,.5)' : 'rgba(40,30,10,.16)';
      c.shadowBlur = 12 * dpr;
      c.shadowOffsetY = 2 * dpr;
      c.fillStyle = this.dark && !L.page.bg ? this.colors.paperDark : '#fff';
      c.fillRect(px, py, pw, ph);
      c.restore();
      const lx0 = Math.max(0, vx0), lx1 = Math.min(L.w, vx1), ly0 = Math.max(0, vy0 - L.top), ly1 = Math.min(L.h, vy1 - L.top);
      const ox = f === 1 ? Math.round(px) : px, oy = f === 1 ? Math.round(py) : py, step = TD * f;
      for (let ty = Math.floor(ly0 / u); ty * u < ly1; ty++) {
        for (let tx = Math.floor(lx0 / u); tx * u < lx1; tx++) {
          const t = this.tile(L, tx, ty);
          used++;
          c.drawImage(t.canvas, ox + tx * step, oy + ty * step, f === 1 ? TD : step + 0.5, f === 1 ? TD : step + 0.5);
        }
      }
    }
    while (this.tiles.size > Math.max(MAX_TILES, used + 8)) {
      const k = this.tiles.keys().next().value;
      this.pool.push(this.tiles.get(k).canvas);
      this.tiles.delete(k);
    }
    if (this.pool.length > 24) this.pool.length = 24;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.paintOverlays(c, vy0, vy1);
    this.placeMarks();
    // which page is the one being looked at
    const Lc = this.pageAtDoc(Math.min(this.docW / 2, this.view.x + this.w / s / 2), this.view.y + (this.h / s) * 0.35, GAP) || this.nearestPage(this.view.y + (this.h / s) * 0.35);
    if (Lc && !(this.act && this.act.L)) this.setCurrent(Lc);
    if (this.flashes.length) this.redraw();
  }
  paintOverlays(c, vy0, vy1) {
    const s = this.s;
    // page numbers, just under the page they belong to
    if (GAP * s > 14 && this.layout.length > 1) {
      c.font = '11.5px system-ui, sans-serif';
      c.fillStyle = this.colors.muted;
      c.textAlign = 'center';
      c.textBaseline = 'top';
      for (const L of this.layout) {
        const y = L.top + L.h + 4 / s;
        if (y < vy0 || y > vy1 || L.ix === this.layout.length - 1) continue;
        c.fillText(`${L.ix + 1}`, this.sx(L.w / 2), this.sy(y));
      }
    }
    // the unit picked in the margin or the preview, tinted, with what was found in it
    if (this.selUnit) {
      const L = this.byId.get(this.selUnit.pid);
      const u = L && this.cb.units(L.page)?.units.find(u => u.key === this.selUnit.key);
      if (u) this.drawUnitHint(c, L, u);
    }
    // the lasso selection
    if (this.sel?.ids.size && !(this.act && (this.act.kind === 'moveSel' || this.act.kind === 'scaleSel'))) {
      const L = this.byId.get(this.sel.pid);
      const sts = L ? L.page.strokes.filter(st => this.sel.ids.has(st.id)) : [];
      if (!sts.length) { this.sel = null; this.selMenu.hidden = true; this.cb.selection?.(null); return; }
      for (const st of sts) ink.drawStroke(c, st, q => this.sx(q[0]), q => this.sy(L.top + q[1]), s, false, this.dark ? '#7fd1c8' : ACCENT);
      const r = this.selRect();
      c.save();
      c.setLineDash([5, 4]);
      c.strokeStyle = ACCENT;
      c.lineWidth = 1.2;
      c.strokeRect(r[0], r[1], r[2] - r[0], r[3] - r[1]);
      c.setLineDash([]);
      c.fillStyle = '#fff';
      for (const [hx, hy] of [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]]) {
        c.beginPath();
        c.arc(hx, hy, 6, 0, 2 * Math.PI);
        c.fill();
        c.stroke();
      }
      c.restore();
      this.selMenu.hidden = false;
      const mw = this.selMenu.offsetWidth || 420;
      this.selMenu.style.left = clamp(r[0], 4, Math.max(4, this.w - mw - 4)) + 'px';
      this.selMenu.style.top = (r[3] + 52 < this.h ? r[3] + 12 : Math.max(4, r[1] - 46)) + 'px';
    } else if (!this.act || (this.act.kind !== 'moveSel' && this.act.kind !== 'scaleSel')) this.selMenu.hidden = true;
    // found by the search: a short glow
    const t = now();
    this.flashes = this.flashes.filter(fl => t - fl.t0 < 1800);
    for (const fl of this.flashes) {
      const L = this.byId.get(fl.pid);
      if (!L) continue;
      const a = 1 - (t - fl.t0) / 1800, b = fl.bb, g = 10;
      c.save();
      c.globalAlpha = a;
      c.fillStyle = 'rgba(245, 200, 40, .28)';
      c.strokeStyle = 'rgba(214, 160, 0, .9)';
      c.lineWidth = 2;
      c.beginPath();
      c.roundRect(this.sx(b[0] - g), this.sy(L.top + b[1] - g), (b[2] - b[0] + 2 * g) * s, (b[3] - b[1] + 2 * g) * s, 8);
      c.fill();
      c.stroke();
      c.restore();
    }
  }
  drawUnitHint(c, L, u) {
    const s = this.s, col = TYPE_COLOR[u.type] || '#888', g = 8, T = L.top;
    const R = (b, m = 0) => [this.sx(b[0]) - m, this.sy(T + b[1]) - m, (b[2] - b[0]) * s + 2 * m, (b[3] - b[1]) * s + 2 * m];
    c.save();
    c.fillStyle = col + '14';
    c.strokeStyle = col + '66';
    c.lineWidth = 1;
    c.beginPath();
    c.roundRect(...R(u.box, g * s), 6);
    c.fill();
    c.stroke();
    c.setLineDash([3, 3]);
    c.strokeStyle = col + 'aa';
    if (u.type === 'table') for (const cell of u.cells) c.strokeRect(...R(cell.box));
    else if (u.type === 'text') for (const l of u.lines) c.strokeRect(...R(l.box, 2));
    else if (u.type === 'graph') {
      c.setLineDash([]);
      c.lineWidth = 2;
      for (const n of u.nodes) {
        c.beginPath();
        c.ellipse(this.sx(n.cx), this.sy(T + n.cy), n.rx * s + 4, n.ry * s + 4, 0, 0, 2 * Math.PI);
        c.stroke();
      }
    }
    c.restore();
  }
  // chips in the left margin for what was found on the page, and "+ Page" after the last page
  placeMarks() {
    const ICON = { text: '¶', table: '▦', graph: '◎', sketch: '✎', rule: '—' };
    const AS = { code: '</>', math: '∑', ink: '✍' };
    const html = [];
    const vy0 = this.view.y - 20 / this.s, vy1 = this.view.y + (this.h + 20) / this.s;
    for (const L of this.layout) {
      if (L.top > vy1 || L.top + L.h < vy0) continue;
      const info = this.cb.units?.(L.page);
      if (!info) continue;
      for (const u of info.units) {
        const top = this.sy(L.top + u.box[1]), bot = this.sy(L.top + u.box[3]);
        if (bot < -20 || top > this.h + 20) continue;
        const st = info.status?.get(u.key) || 'done';
        const as = info.types?.get(u.key);
        const on = this.selUnit && this.selUnit.key === u.key;
        const left = Math.max(2, this.sx(u.box[0]) - 30);
        html.push(`<button class="mark t-${u.type}${on ? ' on' : ''} s-${st}" data-key="${u.key}" data-page="${L.page.id}" style="left:${left}px;top:${top}px;height:${Math.max(22, bot - top)}px" title="${st === 'reading' ? 'Reading…' : st === 'error' ? 'Could not be read' : 'Tap to edit'}"><span>${as ? AS[as] : ICON[u.type] || '?'}</span></button>`);
      }
    }
    const last = this.layout[this.layout.length - 1];
    if (last) {
      const y = this.sy(last.top + last.h) + 14;
      if (y < this.h && y > -40) html.push(`<button class="addpage" style="left:${this.sx(last.w / 2)}px;top:${y}px" title="New page at the end">+ Page</button>`);
    }
    const out = html.join('');
    if (out !== this.marksHtml) {
      this.marks.innerHTML = out;
      this.marksHtml = out;
    }
    const H = Math.max(this.docH, 1), vh = this.h / this.s, frac = Math.min(1, vh / H);
    this.bar.style.height = Math.max(30, frac * this.h) + 'px';
    this.bar.style.top = clamp((this.view.y / H) * this.h, 0, this.h - 30) + 'px';
    this.bar.hidden = frac >= 1;
  }
  clearLive() {
    this.lctx.setTransform(1, 0, 0, 1, 0, 0);
    this.lctx.clearRect(0, 0, this.live.width, this.live.height);
    this.lctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
  }
  drawLive() {
    this.clearLive();
    const a = this.act, c = this.lctx, s = this.s;
    if (a && a.kind === 'draw') {
      const L = a.L, pts = a.pred?.length ? a.pts.concat(a.pred) : a.pts;
      ink.drawStroke(c, { ...a.style, pts, box: null }, q => this.sx(q[0]), q => this.sy(L.top + q[1]), s, this.dark && !L.page.bg);
    } else if (a && a.kind === 'lasso') {
      c.save();
      c.setLineDash([6, 5]);
      c.strokeStyle = ACCENT;
      c.fillStyle = 'rgba(47,111,106,.07)';
      c.lineWidth = 1.5;
      c.beginPath();
      a.pts.forEach((q, i) => (i ? c.lineTo : c.moveTo).call(c, this.sx(q[0]), this.sy(a.L.top + q[1])));
      c.closePath();
      c.fill();
      c.stroke();
      c.restore();
    } else if (a && (a.kind === 'moveSel' || a.kind === 'scaleSel')) {
      const L = a.L, T = this.xform(a);
      for (const st of a.strokes) ink.drawStroke(c, st, q => this.sx(T(q)[0]), q => this.sy(L.top + T(q)[1]), s * (a.k || 1), this.dark && !L.page.bg);
      const b = boxOfStrokes(a.strokes), p0 = T([b[0], b[1]]), p1 = T([b[2], b[3]]);
      c.save();
      c.setLineDash([5, 4]);
      c.strokeStyle = ACCENT;
      c.strokeRect(this.sx(p0[0]) - 6, this.sy(L.top + p0[1]) - 6, (p1[0] - p0[0]) * s + 12, (p1[1] - p0[1]) * s + 12);
      c.restore();
    }
    if (this.hover && (this.tool === 'eraser' || this.hover.erase)) {
      const r = this.eraserMode === 'precise' ? this.eraserSize / 2 : 5;
      c.save();
      c.strokeStyle = this.dark ? 'rgba(255,255,255,.55)' : 'rgba(0,0,0,.45)';
      c.lineWidth = 1;
      c.beginPath();
      c.arc(this.hover.x, this.hover.y, r, 0, 2 * Math.PI);
      c.stroke();
      c.restore();
    }
  }

  // ------------------------------------------------------------------ input
  onWheel(e) {
    e.preventDefault();
    const k = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? this.h : 1;
    if (e.ctrlKey || e.metaKey) this.zoomAt(e.clientX, e.clientY, Math.exp(-e.deltaY * k * 0.0025));
    else {
      this.view.y += (e.shiftKey ? 0 : e.deltaY * k) / this.s;
      this.view.x += (e.shiftKey ? e.deltaY * k : e.deltaX * k) / this.s;
    }
    this.clampView();
    this.redraw();
  }
  zoomAt(cx, cy, f) {
    const [px, py] = this.toDoc(cx, cy);
    this.view.z = clamp(this.view.z * f, ZMIN, ZMAX);
    this.view.x = px - (cx - this.rect.left - GUTTER) / this.s;
    this.view.y = py - (cy - this.rect.top) / this.s;
    this.zooming = true;
    clearTimeout(this.zoomTimer);
    this.zoomTimer = setTimeout(() => { this.zooming = false; this.redraw(); }, 160);
  }
  onPointer(e) {
    if (e.target.closest('.mark, .selmenu, .addpage')) return;
    if (e.pointerType === 'pen') this.penNear = now();
    const type = e.type;
    if (type === 'pointerleave') {
      if (this.hover) { this.hover = null; this.drawLive(); }
      return;
    }
    if (type === 'pointerdown') return this.down(e);
    if (type === 'pointermove') return this.move(e);
    if (type === 'pointerup' || type === 'pointercancel') return this.up(e, type === 'pointercancel');
  }
  down(e) {
    e.preventDefault();
    this.rect = this.root.getBoundingClientRect();
    const pt = e.pointerType;
    if (pt === 'touch') {
      if ((this.act && this.act.pointerType === 'pen') || now() - this.penNear < 500) return; // palm
      if (this.fingerDraws && !this.readOnly && !this.penSeen && !this.touches.size && !this.act) return this.begin(e, this.toolAction(e));
      this.touches.set(e.pointerId, { x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY });
      if (this.act && this.act.pointerType === 'touch') this.abortAct();
      this.startGesture();
      return;
    }
    if (pt === 'pen') {
      this.penSeen = now();
      this.touches.clear();
      this.gesture = null;
    }
    if (this.act) return;
    if ((pt === 'mouse' && e.button === 1) || this.readOnly) return this.begin(e, 'pan');
    this.begin(e, this.toolAction(e));
  }
  toolAction(e) {
    const eraserEnd = e.button === 5 || (e.buttons & 32);
    const side = e.pointerType !== 'touch' && (e.button === 2 || (e.buttons & 2));
    if (eraserEnd || side) return 'erase';
    if (this.sel) {
      const r = this.selRect(), x = e.clientX - this.rect.left, y = e.clientY - this.rect.top;
      const corners = [[r[0], r[1], 3], [r[2], r[1], 2], [r[0], r[3], 1], [r[2], r[3], 0]];
      for (const [hx, hy, opp] of corners) if (Math.hypot(x - hx, y - hy) < 16) return { kind: 'scaleSel', opp };
      if (x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]) return 'moveSel';
      this.clearSelection();
    }
    if (this.tool === 'lasso') return 'lasso';
    if (this.tool === 'eraser') return 'erase';
    return 'draw';
  }
  begin(e, how) {
    const kind = typeof how === 'string' ? how : how.kind;
    try { this.root.setPointerCapture(e.pointerId); } catch { /* not capturable */ }
    const [x, y] = this.toDoc(e.clientX, e.clientY);
    const a = { kind, id: e.pointerId, pointerType: e.pointerType, cx: e.clientX, cy: e.clientY, x0: x, y0: y, t0: now() };
    if (kind === 'draw') {
      a.L = this.pageAtDoc(x, y, 4);
      if (!a.L) a.kind = 'pan'; // the pen on the desk scrolls
      else {
        a.style = this.strokeStyleNow();
        a.pts = [[r1(x), r1(y - a.L.top), this.pressure(e)]];
        this.setCurrent(a.L);
      }
    } else if (kind === 'lasso') {
      a.L = this.pageAtDoc(x, y, GAP / 2) || this.nearestPage(y);
      if (!a.L) return;
      a.pts = [[r1(x), r1(y - a.L.top)]];
    } else if (kind === 'erase') {
      a.ed = new Map();
      a.last = [x, y];
      this.eraseAlong(x, y, x, y, a);
    } else if (kind === 'moveSel' || kind === 'scaleSel') {
      a.L = this.byId.get(this.sel.pid);
      a.strokes = a.L.page.strokes.filter(st => this.sel.ids.has(st.id));
      a.box = boxOfStrokes(a.strokes);
      a.dx = a.dy = 0;
      a.k = 1;
      if (kind === 'scaleSel') {
        const b = a.box, cs = [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]];
        a.anchor = cs[how.opp];
        a.grab = cs[3 - how.opp];
      }
      for (const st of a.strokes) this.hidden.add(st.id);
      this.invalidate(a.L.page.id, a.box);
      this.redraw();
    }
    this.act = a;
    if (a.kind !== 'pan') this.cb.pen(true);
    this.drawLive();
  }
  strokeStyleNow() {
    const t = this.tool === 'pencil' || this.tool === 'marker' ? this.tool : 'pen';
    const b = this.brush[t] || {};
    const st = {};
    if (t === 'pen') { if (b.type === 'ball') st.tool = 'ball'; } else st.tool = t;
    if (b.color) st.color = b.color;
    if (b.width != null) st.width = b.width;
    return st;
  }
  pressure(e) {
    if (e.pointerType !== 'pen' || !e.pressure) return 0.5;
    return Math.round(clamp(e.pressure, 0.05, 1) * 100) / 100;
  }
  move(e) {
    if (e.pointerType === 'touch' && this.touches.has(e.pointerId)) {
      const t = this.touches.get(e.pointerId);
      t.x = e.clientX;
      t.y = e.clientY;
      return this.moveGesture();
    }
    const a = this.act;
    if (!a) {
      if (e.pointerType !== 'touch' && (this.tool === 'eraser' || (e.buttons & 32))) {
        this.hover = { x: e.clientX - this.rect.left, y: e.clientY - this.rect.top };
        this.drawLive();
      } else if (this.hover) { this.hover = null; this.drawLive(); }
      return;
    }
    if (a.id !== e.pointerId) return;
    e.preventDefault();
    const evs = e.getCoalescedEvents ? e.getCoalescedEvents() : [];
    const minD = 0.6 / this.s;
    for (const ev of evs.length ? evs : [e]) {
      if (a.kind === 'pan') {
        this.view.x -= (ev.clientX - a.cx) / this.s;
        this.view.y -= (ev.clientY - a.cy) / this.s;
        a.cx = ev.clientX;
        a.cy = ev.clientY;
        continue;
      }
      const [x, y] = this.toDoc(ev.clientX, ev.clientY);
      if (a.kind === 'erase') {
        this.eraseAlong(a.last[0], a.last[1], x, y, a);
        a.last = [x, y];
        this.hover = { x: ev.clientX - this.rect.left, y: ev.clientY - this.rect.top, erase: true };
        continue;
      }
      if (a.kind === 'moveSel') { a.dx = x - a.x0; a.dy = y - a.y0; continue; }
      if (a.kind === 'scaleSel') {
        const ax = a.anchor[0], ay = a.L.top + a.anchor[1], gx = a.grab[0] - ax, gy = a.L.top + a.grab[1] - ay;
        a.k = clamp(((x - ax) * gx + (y - ay) * gy) / (gx * gx + gy * gy || 1), 0.1, 10);
        continue;
      }
      const ly = y - a.L.top, last = a.pts[a.pts.length - 1];
      if (Math.hypot(x - last[0], ly - last[1]) < minD) continue;
      a.pts.push(a.kind === 'lasso' ? [r1(x), r1(ly)] : [r1(x), r1(ly), this.pressure(ev)]);
    }
    if (a.kind === 'pan') { this.clampView(); this.redraw(); return; }
    if (a.kind === 'draw' && e.getPredictedEvents) {
      a.pred = e.getPredictedEvents().slice(0, 3).map(ev => { const [x, y] = this.toDoc(ev.clientX, ev.clientY); return [x, y - a.L.top, this.pressure(ev)]; });
    }
    this.drawLive();
  }
  up(e, cancelled) {
    if (e.pointerType === 'touch' && this.touches.has(e.pointerId)) return this.endTouch(e);
    const a = this.act;
    if (!a || a.id !== e.pointerId) return;
    this.act = null;
    if (a.kind === 'draw' && !cancelled) this.finishStroke(a);
    else if (a.kind === 'erase') this.finishErase(a);
    else if (a.kind === 'lasso') this.finishLasso(a);
    else if (a.kind === 'moveSel' || a.kind === 'scaleSel') this.finishXform(a);
    if (a.kind === 'erase') this.hover = e.pointerType !== 'touch' && this.tool === 'eraser' ? this.hover : null;
    this.drawLive();
    if (a.kind !== 'pan') this.cb.pen(false);
  }
  abortAct() {
    const a = this.act;
    if (!a) return;
    this.act = null;
    if (a.kind === 'erase') this.finishErase(a);
    if (a.kind === 'moveSel' || a.kind === 'scaleSel') { this.hidden.clear(); this.invalidate(a.L.page.id, a.box); this.redraw(); }
    this.clearLive();
    this.cb.pen(false);
  }

  // finger gestures: one finger scrolls, two pinch-zoom, a quick two-finger tap undoes, three redoes
  startGesture() {
    const ts = [...this.touches.values()];
    this.gesture = {
      n: Math.max(this.gesture?.n || 0, ts.length), t0: this.gesture?.t0 ?? now(), moved: this.gesture?.moved || false,
      view: { ...this.view }, c: this.centroid(ts), d: ts.length > 1 ? Math.hypot(ts[0].x - ts[1].x, ts[0].y - ts[1].y) : 0,
    };
  }
  centroid(ts) { return [ts.reduce((a, t) => a + t.x, 0) / ts.length, ts.reduce((a, t) => a + t.y, 0) / ts.length]; }
  moveGesture() {
    const g = this.gesture, ts = [...this.touches.values()];
    if (!g || !ts.length) return;
    if (ts.some(t => Math.hypot(t.x - t.x0, t.y - t.y0) > 10)) g.moved = true;
    const c = this.centroid(ts);
    this.view = { ...g.view };
    if (ts.length >= 2 && g.d) this.zoomAt(g.c[0], g.c[1], Math.hypot(ts[0].x - ts[1].x, ts[0].y - ts[1].y) / g.d);
    this.view.x -= (c[0] - g.c[0]) / this.s;
    this.view.y -= (c[1] - g.c[1]) / this.s;
    this.clampView();
    this.redraw();
  }
  endTouch(e) {
    this.touches.delete(e.pointerId);
    const g = this.gesture;
    if (this.touches.size) return this.startGesture();
    this.gesture = null;
    if (g && !g.moved && now() - g.t0 < 350) {
      if (g.n === 2) this.undo();
      if (g.n === 3) this.redo();
    }
  }

  // ------------------------------------------------------------------ pen actions
  finishStroke(a) {
    const L = a.L, pts = a.pts;
    const st = withBox({ id: this.cb.nextId(), pts, t: Date.now(), ...a.style });
    // scribbling over ink removes it (Mathboard's zig-zag test, and it has to cross what it erases)
    if (st.tool !== 'marker' && pts.length >= 6 && geom.looksLikeScratch(pts, a.pointerType === 'mouse' ? 3 : 4)) {
      const zone = [st.box[0] - 4, st.box[1] - 4, st.box[2] + 4, st.box[3] + 4], poly = geom.rectPoly(zone);
      const gone = L.page.strokes.filter(t => {
        if (!hit(t.box, st.box)) return false;
        const n = geom.crossings(pts, t.pts), inside = geom.fracInside(t.pts, poly);
        return n >= 2 || (n >= 1 && inside >= 0.5) || (t.pts.length <= 3 && inside === 1);
      });
      if (gone.length) return this.run({ type: 'replace', page: L.page.id, removed: gone, added: [] });
    }
    this.run({ type: 'replace', page: L.page.id, removed: [], added: [st] });
  }
  // erase whole strokes, or (precise) only what the eraser touches, splitting strokes
  eraseAlong(x0, y0, x1, y1, a) {
    const precise = this.eraserMode === 'precise' && this.tool === 'eraser';
    const r = precise ? this.eraserSize / 2 / this.s : Math.max(4, 6 / this.s);
    const seg = [Math.min(x0, x1), Math.min(y0, y1), Math.max(x0, x1), Math.max(y0, y1)];
    for (const L of this.layout) {
      if (seg[3] + r < L.top || seg[1] - r > L.top + L.h) continue;
      const A = [x0, y0 - L.top], B = [x1, y1 - L.top], sb = [seg[0], seg[1] - L.top, seg[2], seg[3] - L.top];
      let ed = a.ed.get(L.page.id);
      const out = [], add = [];
      for (const st of L.page.strokes) {
        const m = r + halfW(st);
        if (!hit(st.box, sb, m)) { out.push(st); continue; }
        if (!precise) {
          if (touches(st, A, B, m)) { add.push([st, []]); continue; }
          out.push(st);
          continue;
        }
        const keep = st.pts.map(p => distSeg(p, A, B) > m);
        if (keep.every(Boolean)) { out.push(st); continue; }
        const parts = [];
        let run = [];
        st.pts.forEach((p, i) => { if (keep[i]) run.push(p); else { if (run.length > 1) parts.push(run); run = []; } });
        if (run.length > 1) parts.push(run);
        const { id, pts, box, ...rest } = st;
        const frags = parts.map(pp => withBox({ ...rest, id: this.cb.nextId(), pts: pp }));
        add.push([st, frags]);
        out.push(...frags);
      }
      if (!add.length) continue;
      if (!ed) a.ed.set(L.page.id, (ed = { removed: [], added: [] }));
      let box = null;
      for (const [st, frags] of add) {
        const ix = ed.added.indexOf(st);
        if (ix >= 0) ed.added.splice(ix, 1); else ed.removed.push(st);
        ed.added.push(...frags);
        box = union(box, st.box);
      }
      out.sort((p, q) => p.id - q.id);
      L.page.strokes = out;
      this.invalidate(L.page.id, box);
      this.redraw();
    }
  }
  finishErase(a) {
    const ops = [...a.ed].filter(([, ed]) => ed.removed.length || ed.added.length).map(([pid, ed]) => ({ type: 'replace', page: pid, removed: ed.removed, added: ed.added }));
    if (!ops.length) return;
    const op = ops.length === 1 ? ops[0] : { type: 'multi', ops };
    this.pushUndo(op);
    for (const o of ops) this.touched(o.page, true);
  }
  finishLasso(a) {
    if (a.pts.length < 4) return this.clearSelection();
    const poly = a.pts, pb = boxOf(poly);
    const ids = a.L.page.strokes.filter(st => hit(st.box, pb) && geom.fracInside(st.pts, poly) >= 0.5).map(st => st.id);
    this.setSelection(ids.length ? { pid: a.L.page.id, ids: new Set(ids) } : null);
  }
  setSelection(sel) {
    this.sel = sel;
    this.cb.selection?.(sel);
    this.redraw();
  }
  selRect() { // screen rectangle around the selection
    const L = this.byId.get(this.sel.pid);
    const b = boxOfStrokes(L.page.strokes.filter(st => this.sel.ids.has(st.id))) || [0, 0, 0, 0];
    return [this.sx(b[0]) - 8, this.sy(L.top + b[1]) - 8, this.sx(b[2]) + 8, this.sy(L.top + b[3]) + 8];
  }
  xform(a) {
    if (a.kind === 'scaleSel') {
      const [ax, ay] = a.anchor, k = a.k;
      return q => [ax + (q[0] - ax) * k, ay + (q[1] - ay) * k];
    }
    return q => [q[0] + a.dx, q[1] + a.dy];
  }
  finishXform(a) {
    this.hidden.clear();
    this.invalidate(a.L.page.id, a.box);
    const moved = a.kind === 'moveSel' ? Math.hypot(a.dx, a.dy) * this.s >= 2 : Math.abs(a.k - 1) > 0.01;
    if (!moved) { this.redraw(); return; }
    const T = this.xform(a);
    // dropped onto another page: the strokes go there
    const b = a.box, c = T([(b[0] + b[2]) / 2, (b[1] + b[3]) / 2]);
    const L2 = this.pageAtDoc(clamp(c[0], 0, PAGE_W), a.L.top + c[1], GAP / 2) || a.L;
    const shift = a.L.top - L2.top;
    const out = a.strokes.map(st => {
      const n = { ...st, pts: st.pts.map(q => { const p = T(q); return [r1(p[0]), r1(p[1] + shift), q[2]]; }) };
      if (a.kind === 'scaleSel') n.width = r1((st.width ?? ink.TOOLS[ink.toolOf(st)].width) * a.k * 100) / 100;
      return withBox(n);
    });
    if (L2 === a.L) this.run({ type: 'replace', page: a.L.page.id, removed: a.strokes, added: out });
    else this.run({ type: 'multi', ops: [{ type: 'replace', page: a.L.page.id, removed: a.strokes, added: [] }, { type: 'replace', page: L2.page.id, removed: [], added: out }] });
    this.setSelection({ pid: L2.page.id, ids: new Set(out.map(s => s.id)) });
  }
  selected() {
    const L = this.sel && this.byId.get(this.sel.pid);
    return L ? L.page.strokes.filter(st => this.sel.ids.has(st.id)) : [];
  }
  clearSelection() {
    if (!this.sel) return;
    this.setSelection(null);
  }
  deleteSelection() {
    const sts = this.selected();
    if (!sts.length) return;
    const pid = this.sel.pid;
    this.setSelection(null);
    this.run({ type: 'replace', page: pid, removed: sts, added: [] });
  }
  recolorSelection(hex) {
    const sts = this.selected();
    if (!sts.length) return;
    const out = sts.map(st => { const n = { ...st }; if (hex) n.color = hex; else delete n.color; return n; });
    this.run({ type: 'replace', page: this.sel.pid, removed: sts, added: out });
  }
  toggleSelectionWriting() {
    const sts = this.selected().filter(st => st.tool !== 'marker');
    if (!sts.length) return;
    const toPencil = sts.some(st => st.tool !== 'pencil');
    const out = sts.map(st => { const n = { ...st }; if (toPencil) n.tool = 'pencil'; else delete n.tool; return n; });
    this.run({ type: 'replace', page: this.sel.pid, removed: sts, added: out });
  }
  copySelection() {
    const sts = this.selected();
    if (!sts.length) return false;
    this.clip = { strokes: JSON.parse(JSON.stringify(sts, (k, v) => (k === 'box' ? undefined : v))), pid: this.sel.pid, box: boxOfStrokes(sts), n: 0 };
    return true;
  }
  cutSelection() { if (this.copySelection()) this.deleteSelection(); }
  duplicateSelection() { if (this.copySelection()) this.paste(true); }
  // paste: next to the original if it is on screen, else in the middle of the view
  paste(nextToOriginal = false) {
    const cl = this.clip;
    if (!cl) return false;
    let L = this.byId.get(cl.pid);
    const b = cl.box;
    let dx, dy;
    cl.n++;
    const vh = this.h / this.s;
    const onScreen = L && L.top + b[1] < this.view.y + vh && L.top + b[3] > this.view.y;
    if (nextToOriginal || (onScreen && L)) { dx = 24 * cl.n; dy = 24 * cl.n; }
    else {
      L = this.byId.get(this.currentId) || this.layout[0];
      if (!L) return false;
      const cx = this.view.x + (this.w / this.s) / 2, cy = this.view.y + vh / 2 - L.top;
      dx = cx - (b[0] + b[2]) / 2;
      dy = cy - (b[1] + b[3]) / 2;
    }
    const out = cl.strokes.map(st => withBox({ ...st, id: this.cb.nextId(), t: Date.now(), pts: st.pts.map(q => [r1(q[0] + dx), r1(q[1] + dy), q[2]]) }));
    this.run({ type: 'replace', page: L.page.id, removed: [], added: out });
    if (this.tool !== 'lasso') this.cb.wantTool?.('lasso');
    this.setSelection({ pid: L.page.id, ids: new Set(out.map(s => s.id)) });
    return true;
  }

  // ------------------------------------------------------------------ edits and undo
  run(op) {
    this.apply(op);
    this.pushUndo(op);
  }
  apply(op) {
    if (op.type === 'multi') { for (const o of op.ops) this.apply(o); return; }
    const L = this.byId.get(op.page);
    if (!L) return;
    const P = L.page;
    const gone = new Set(op.removed.map(s => s.id));
    if (gone.size) P.strokes = P.strokes.filter(s => !gone.has(s.id));
    const prevTop = P.strokes.length ? P.strokes[P.strokes.length - 1].id : -Infinity;
    // only new strokes above everything else: they can be drawn into the tiles as they are
    const onTop = !gone.size && op.added.length && op.added.every(st => st.tool !== 'marker' && st.id > prevTop);
    if (op.added.length) {
      for (const st of op.added) st.box ||= boxOf(st.pts);
      P.strokes.push(...op.added);
      if (!onTop || op.added.length > 1) P.strokes.sort((a, b) => a.id - b.id);
    }
    if (this.sel && this.sel.pid === op.page && gone.size) {
      const back = new Set(op.added.map(s => s.id));
      for (const id of gone) if (!back.has(id)) this.sel.ids.delete(id);
    }
    if (onTop) for (const st of op.added) this.addToTiles(L, st);
    else {
      const box = union(boxOfStrokes(op.removed), boxOfStrokes(op.added));
      if (box) this.invalidate(P.id, box);
    }
    this.touched(P.id, gone.size > 0);
  }
  // after a page's strokes changed: its size (endless pages grow), the app, a repaint
  touched(pid, shrunk) {
    const L = this.byId.get(pid);
    if (!L) return;
    const P = L.page;
    if (shrunk) this.ext.delete(pid);
    else {
      const e = this.extOf(P);
      for (const st of P.strokes) { if (st.box[2] > e[0]) e[0] = st.box[2]; if (st.box[3] > e[1]) e[1] = st.box[3]; }
    }
    const sz = ink.pageSize(P, this.extOf(P));
    if (sz.w !== L.w || sz.h !== L.h) { this.relayout(); this.clampView(); }
    this.redraw();
    this.cb.change(P);
  }
  inverse(op) {
    if (op.type === 'multi') return { type: 'multi', ops: op.ops.map(o => this.inverse(o)).reverse() };
    return { type: 'replace', page: op.page, removed: op.added, added: op.removed };
  }
  pushUndo(op) {
    this.undoStack.push(op);
    if (this.undoStack.length > 400) this.undoStack.shift();
    this.redoStack = [];
    this.cb.history?.();
  }
  showOp(op) { // undo on a page that is not on screen: go there
    const o = op.type === 'multi' ? op.ops[0] : op;
    const L = this.byId.get(o.page);
    if (!L) return;
    const b = union(boxOfStrokes(o.removed), boxOfStrokes(o.added));
    const vh = this.h / this.s;
    if (b && (L.top + b[3] < this.view.y || L.top + b[1] > this.view.y + vh)) this.scrollToBox(L.page.id, b);
  }
  undo() {
    const op = this.undoStack.pop();
    if (!op) return;
    this.clearSelection();
    const inv = this.inverse(op);
    this.apply(inv);
    this.showOp(inv);
    this.redoStack.push(op);
    this.cb.history?.();
  }
  redo() {
    const op = this.redoStack.pop();
    if (!op) return;
    this.clearSelection();
    this.apply(op);
    this.showOp(op);
    this.undoStack.push(op);
    this.cb.history?.();
  }
}
