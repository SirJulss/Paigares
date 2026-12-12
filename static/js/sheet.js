// The writing surface: one page, 1000 units wide, as tall as the writing needs.
//
// Pen writes, finger scrolls and zooms (palm rejection: touches are ignored while the pen is near).
// The pen's eraser end, its side button or the eraser tool remove whole strokes; scribbling over
// ink removes it too. The lasso selects strokes to move or delete. Two-finger tap: undo.
import { geom } from './geom.js';
import { PAGE_W, distPtPath } from './analysis.js';

const INK = '#1d2433', PENCIL = '#9aa3ae';
const PEN_W = 2.3, PENCIL_W = 1.5;
const GUTTER = 14; // css px around the page at zoom 1
export const TYPE_COLOR = { text: '#3b6fb6', table: '#c27c1a', graph: '#2f8a57', sketch: '#8a4fb3', rule: '#8b8f96' };
const PAPER = { kaestchen: 31.25, linien: 62.5, punkte: 31.25, blanko: 0 };

const now = () => performance.now();
const r1 = v => Math.round(v * 10) / 10;
const boxOf = pts => {
  const b = [Infinity, Infinity, -Infinity, -Infinity];
  for (const p of pts) {
    if (p[0] < b[0]) b[0] = p[0];
    if (p[1] < b[1]) b[1] = p[1];
    if (p[0] > b[2]) b[2] = p[0];
    if (p[1] > b[3]) b[3] = p[1];
  }
  return b;
};
const hit = (a, b, m = 0) => a[0] - m <= b[2] && b[0] - m <= a[2] && a[1] - m <= b[3] && b[1] - m <= a[3];

export class Sheet {
  constructor(root, cb) {
    this.root = root;
    this.cb = cb; // { change(), select(unitKey|null), pen(down:boolean), nextId() }
    root.classList.add('sheet');
    root.innerHTML = '';
    this.paper = document.createElement('canvas');
    this.live = document.createElement('canvas');
    this.marks = document.createElement('div');
    this.bar = document.createElement('div');
    this.selMenu = document.createElement('div');
    this.paper.className = 'paper';
    this.live.className = 'live';
    this.marks.className = 'marks';
    this.bar.className = 'vbar';
    this.selMenu.className = 'selmenu';
    this.selMenu.hidden = true;
    this.selMenu.innerHTML = '<button data-a="delete" title="Löschen (Entf)">Löschen</button><button data-a="pencil" title="Als Bleistift: wird nicht übernommen">Bleistift ↔ Stift</button><button data-a="done">Fertig</button>';
    root.append(this.paper, this.live, this.marks, this.bar, this.selMenu);
    this.pctx = this.paper.getContext('2d');
    this.lctx = this.live.getContext('2d', { desynchronized: true }) || this.live.getContext('2d');
    this.view = { x: 0, y: -20, z: 1 };
    this.tool = 'pen';
    this.paperStyle = 'kaestchen';
    this.fingerDraws = false;
    this.page = null;
    this.units = [];
    this.status = new Map();
    this.unitTypes = new Map();
    this.selUnit = null;
    this.sel = null; // Set of stroke ids picked with the lasso
    this.undoStack = [];
    this.redoStack = [];
    this.act = null; // what the active pointer does
    this.touches = new Map();
    this.gesture = null;
    this.penSeen = 0;
    this.penNear = 0;
    this.dirtyFrame = 0;
    new ResizeObserver(() => this.resize()).observe(root);
    for (const t of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerleave']) root.addEventListener(t, e => this.onPointer(e), { passive: false });
    root.addEventListener('wheel', e => this.onWheel(e), { passive: false });
    root.addEventListener('contextmenu', e => e.preventDefault());
    this.marks.addEventListener('click', e => {
      const m = e.target.closest('[data-key]');
      if (m) this.cb.select(m.dataset.key === this.selUnit ? null : m.dataset.key);
    });
    this.selMenu.addEventListener('click', e => {
      const a = e.target.closest('[data-a]')?.dataset.a;
      if (a === 'delete') this.deleteSelection();
      if (a === 'pencil') this.toggleSelectionPencil();
      if (a === 'done') this.clearSelection();
    });
    this.resize();
  }

  // ------------------------------------------------------------------ coordinates
  get base() { return (this.w - 2 * GUTTER) / PAGE_W; }
  get s() { return this.base * this.view.z; }
  toPage(cx, cy) {
    const r = this.root.getBoundingClientRect();
    return [(cx - r.left - GUTTER) / this.s + this.view.x, (cy - r.top) / this.s + this.view.y];
  }
  sx(x) { return GUTTER + (x - this.view.x) * this.s; }
  sy(y) { return (y - this.view.y) * this.s; }
  pageHeight() {
    let m = 0;
    for (const st of this.page?.strokes || []) m = Math.max(m, (st.box ||= boxOf(st.pts))[3]);
    return Math.max(PAGE_W * 1.414, m + 700);
  }
  clampView() {
    if (!this.w) return;
    const vh = this.h / this.s, H = this.pageHeight();
    this.view.y = Math.min(Math.max(this.view.y, -40 / this.s), Math.max(-40 / this.s, H - vh + 60 / this.s));
    const vw = (this.w - 2 * GUTTER) / this.s;
    this.view.x = this.view.z <= 1 ? 0 : Math.min(Math.max(this.view.x, 0), PAGE_W - vw);
  }

  resize() {
    const r = this.root.getBoundingClientRect();
    if (!r.width || !r.height) return;
    const keepTop = this.page && this.w ? this.view.y : null;
    this.w = r.width;
    this.h = r.height;
    this.dpr = window.devicePixelRatio || 1;
    for (const c of [this.paper, this.live]) {
      c.width = Math.round(r.width * this.dpr);
      c.height = Math.round(r.height * this.dpr);
      c.style.width = r.width + 'px';
      c.style.height = r.height + 'px';
    }
    if (keepTop != null && Number.isFinite(keepTop)) this.view.y = keepTop;
    if (!Number.isFinite(this.view.y)) this.view.y = -16;
    this.clampView();
    this.redraw();
  }

  // ------------------------------------------------------------------ page and units from the app
  setPage(page, keepView = false) {
    this.page = page;
    for (const st of page.strokes) st.box ||= boxOf(st.pts);
    this.undoStack = [];
    this.redoStack = [];
    this.sel = null;
    this.selUnit = null;
    if (!keepView) this.view = { x: 0, y: -16, z: 1 };
    this.clampView();
    this.redraw();
  }
  setUnits(units, status, unitTypes) {
    this.units = units;
    this.status = status || new Map();
    this.unitTypes = unitTypes || new Map();
    this.placeMarks();
    if (this.selUnit && !units.some(u => u.key === this.selUnit)) this.selUnit = null;
    this.redraw();
  }
  setSelectedUnit(key, scroll = false) {
    this.selUnit = key;
    const u = this.units.find(u => u.key === key);
    if (u && scroll) {
      const vh = this.h / this.s;
      if (u.box[1] < this.view.y || u.box[3] > this.view.y + vh) {
        this.view.y = u.box[1] - Math.min(120, vh * 0.25);
        this.clampView();
      }
    }
    this.placeMarks();
    this.redraw();
  }
  setTool(t) {
    this.tool = t;
    this.root.dataset.tool = t;
    if (t !== 'lasso') this.clearSelection();
  }
  setPaper(style) { this.paperStyle = style in PAPER ? style : 'kaestchen'; this.redraw(); }

  // ------------------------------------------------------------------ drawing
  redraw() {
    if (this.dirtyFrame) return;
    this.dirtyFrame = requestAnimationFrame(() => {
      this.dirtyFrame = 0;
      this.drawPaper();
      this.placeMarks();
    });
  }
  drawPaper() {
    const c = this.pctx, s = this.s;
    c.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    c.fillStyle = getComputedStyle(this.root).getPropertyValue('--desk') || '#e9e6df';
    c.fillRect(0, 0, this.w, this.h);
    if (!this.page) return;
    const H = this.pageHeight();
    const x0 = this.sx(0), y0 = this.sy(0), pw = PAGE_W * s, ph = H * s;
    c.save();
    c.shadowColor = 'rgba(40,30,10,.12)';
    c.shadowBlur = 10;
    c.shadowOffsetY = 2;
    c.fillStyle = '#fffdf8';
    c.fillRect(x0, y0, pw, ph);
    c.restore();
    // the paper's pattern
    const step = PAPER[this.paperStyle];
    const top = Math.max(0, this.view.y), bottom = Math.min(H, this.view.y + this.h / s);
    if (step) {
      c.save();
      c.beginPath();
      c.rect(x0, y0, pw, ph);
      c.clip();
      if (this.paperStyle === 'punkte') {
        c.fillStyle = '#c9cfd8';
        const rr = Math.max(0.8, 0.9 * s);
        for (let y = Math.ceil(top / step) * step; y <= bottom; y += step) {
          for (let x = step; x < PAGE_W; x += step) c.fillRect(this.sx(x) - rr / 2, this.sy(y) - rr / 2, rr, rr);
        }
      } else {
        c.strokeStyle = this.paperStyle === 'linien' ? '#d6dde8' : '#e2e7ee';
        c.lineWidth = 1;
        c.beginPath();
        for (let y = Math.ceil(top / step) * step; y <= bottom; y += step) {
          const yy = Math.round(this.sy(y)) + 0.5;
          c.moveTo(x0, yy);
          c.lineTo(x0 + pw, yy);
        }
        if (this.paperStyle === 'kaestchen') {
          for (let x = step; x < PAGE_W; x += step) {
            const xx = Math.round(this.sx(x)) + 0.5;
            c.moveTo(xx, Math.max(y0, 0));
            c.lineTo(xx, Math.min(y0 + ph, this.h));
          }
        }
        c.stroke();
      }
      c.restore();
    }
    // the selected unit, tinted behind the ink, with what was recognized in it
    const u = this.selUnit && this.units.find(u => u.key === this.selUnit);
    if (u) this.drawUnitHint(c, u);
    // ink
    const vb = [this.view.x - 20, this.view.y - 20, this.view.x + this.w / s + 20, this.view.y + this.h / s + 20];
    for (const st of this.page.strokes) if (hit(st.box, vb)) this.drawStroke(c, st);
    // lasso selection
    if (this.sel?.size) {
      const b = this.selBox();
      c.save();
      c.setLineDash([5, 4]);
      c.strokeStyle = '#2f6f6a';
      c.lineWidth = 1.2;
      c.strokeRect(this.sx(b[0]) - 6, this.sy(b[1]) - 6, (b[2] - b[0]) * s + 12, (b[3] - b[1]) * s + 12);
      c.restore();
      this.selMenu.hidden = false;
      this.selMenu.style.left = Math.max(4, Math.min(this.w - 260, this.sx(b[0]))) + 'px';
      this.selMenu.style.top = Math.max(4, Math.min(this.h - 40, this.sy(b[3]) + 12)) + 'px';
    } else this.selMenu.hidden = true;
  }
  drawUnitHint(c, u) {
    const s = this.s, col = TYPE_COLOR[u.type] || '#888';
    const g = 8;
    c.save();
    c.fillStyle = col + '14';
    c.strokeStyle = col + '66';
    c.lineWidth = 1;
    const rx = this.sx(u.box[0] - g), ry = this.sy(u.box[1] - g), rw = (u.box[2] - u.box[0] + 2 * g) * s, rh = (u.box[3] - u.box[1] + 2 * g) * s;
    c.beginPath();
    c.roundRect(rx, ry, rw, rh, 6);
    c.fill();
    c.stroke();
    c.setLineDash([3, 3]);
    c.strokeStyle = col + 'aa';
    if (u.type === 'table') {
      for (const cell of u.cells) c.strokeRect(this.sx(cell.box[0]), this.sy(cell.box[1]), (cell.box[2] - cell.box[0]) * s, (cell.box[3] - cell.box[1]) * s);
    } else if (u.type === 'text') {
      for (const l of u.lines) c.strokeRect(this.sx(l.box[0]) - 2, this.sy(l.box[1]) - 2, (l.box[2] - l.box[0]) * s + 4, (l.box[3] - l.box[1]) * s + 4);
    } else if (u.type === 'graph') {
      c.setLineDash([]);
      c.lineWidth = 2;
      for (const n of u.nodes) {
        c.beginPath();
        c.ellipse(this.sx(n.cx), this.sy(n.cy), n.rx * s + 4, n.ry * s + 4, 0, 0, 2 * Math.PI);
        c.stroke();
      }
    }
    c.restore();
  }
  strokeStyle(st) {
    return st.tool === 'pencil' ? [PENCIL, PENCIL_W] : [INK, PEN_W];
  }
  drawStroke(c, st, dx = 0, dy = 0) {
    const s = this.s, [col, w0] = this.strokeStyle(st), pts = st.pts;
    const X = p => this.sx(p[0] + dx), Y = p => this.sy(p[1] + dy);
    const wOf = p => Math.max(0.6, w0 * s * (0.45 + 0.9 * (p[2] ?? 0.5)));
    c.strokeStyle = c.fillStyle = (this.sel?.has(st.id)) ? '#2f6f6a' : col;
    c.lineCap = c.lineJoin = 'round';
    if (pts.length === 1 || (st.box[2] - st.box[0] < 0.8 && st.box[3] - st.box[1] < 0.8)) {
      c.beginPath();
      c.arc(X(pts[0]), Y(pts[0]), wOf(pts[0]) * 0.75, 0, 2 * Math.PI);
      c.fill();
      return;
    }
    let pmin = 1, pmax = 0;
    for (const p of pts) { const v = p[2] ?? 0.5; if (v < pmin) pmin = v; if (v > pmax) pmax = v; }
    if (pmax - pmin < 0.12) { // even pressure: one path
      c.lineWidth = wOf([0, 0, (pmin + pmax) / 2]);
      c.beginPath();
      c.moveTo(X(pts[0]), Y(pts[0]));
      for (let i = 1; i < pts.length - 1; i++) c.quadraticCurveTo(X(pts[i]), Y(pts[i]), (X(pts[i]) + X(pts[i + 1])) / 2, (Y(pts[i]) + Y(pts[i + 1])) / 2);
      c.lineTo(X(pts[pts.length - 1]), Y(pts[pts.length - 1]));
      c.stroke();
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
  }
  clearLive() {
    this.lctx.setTransform(1, 0, 0, 1, 0, 0);
    this.lctx.clearRect(0, 0, this.live.width, this.live.height);
    this.lctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
  }

  // unit chips in the left margin: what kind of thing was found, and whether it has been read
  placeMarks() {
    if (!this.page) { this.marks.innerHTML = ''; return; }
    const ICON = { text: '¶', table: '▦', graph: '◎', sketch: '✎', rule: '—' };
    const AS = { code: '</>', math: '∑', ink: '✍' };
    const html = [];
    for (const u of this.units) {
      const top = this.sy(u.box[1]), bot = this.sy(u.box[3]);
      if (bot < -20 || top > this.h + 20) continue;
      const st = this.status.get(u.key) || 'done';
      const as = this.unitTypes.get(u.key);
      const left = Math.max(2, this.sx(u.box[0]) - 30);
      html.push(`<button class="mark t-${u.type}${u.key === this.selUnit ? ' on' : ''} s-${st}" data-key="${u.key}" style="left:${left}px;top:${top}px;height:${Math.max(22, bot - top)}px" title="${st === 'reading' ? 'wird gelesen …' : st === 'error' ? 'Fehler beim Lesen' : 'antippen zum Bearbeiten'}"><span>${as ? AS[as] : ICON[u.type] || '?'}</span></button>`);
    }
    this.marks.innerHTML = html.join('');
    const H = this.pageHeight(), vh = this.h / this.s;
    const frac = Math.min(1, vh / H);
    this.bar.style.height = Math.max(30, frac * this.h) + 'px';
    this.bar.style.top = Math.max(0, (this.view.y / H) * this.h) + 'px';
    this.bar.hidden = frac >= 1;
  }

  // ------------------------------------------------------------------ input
  onWheel(e) {
    e.preventDefault();
    const k = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? this.h : 1;
    if (e.ctrlKey || e.metaKey) {
      this.zoomAt(e.clientX, e.clientY, Math.exp(-e.deltaY * k * 0.0025));
    } else {
      this.view.y += (e.shiftKey ? 0 : e.deltaY * k) / this.s;
      this.view.x += (e.shiftKey ? e.deltaY * k : e.deltaX * k) / this.s;
    }
    this.clampView();
    this.redraw();
  }
  zoomAt(cx, cy, f) {
    const [px, py] = this.toPage(cx, cy);
    this.view.z = Math.min(4, Math.max(1, this.view.z * f));
    const r = this.root.getBoundingClientRect();
    this.view.x = px - (cx - r.left - GUTTER) / this.s;
    this.view.y = py - (cy - r.top) / this.s;
  }

  onPointer(e) {
    if (e.target.closest('.mark, .selmenu')) return;
    const type = e.type;
    if (e.pointerType === 'pen') this.penNear = now();
    if (type === 'pointerleave' && e.pointerType === 'pen' && !this.act) return;
    if (type === 'pointerdown') return this.down(e);
    if (type === 'pointermove') return this.move(e);
    if (type === 'pointerup' || type === 'pointercancel') return this.up(e, type === 'pointercancel');
  }

  down(e) {
    e.preventDefault();
    const pt = e.pointerType;
    if (pt === 'touch') {
      // palm rejection: no touches while the pen writes or hovers near the screen
      if ((this.act && this.act.pointerType === 'pen') || now() - this.penNear < 500) return;
      if (this.fingerDraws && !this.penSeen && !this.touches.size && !this.act) return this.begin(e, this.toolAction(e));
      this.touches.set(e.pointerId, { x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY, t0: now() });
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
    if (pt === 'mouse' && e.button === 1) return this.begin(e, 'pan');
    this.begin(e, this.toolAction(e));
  }
  toolAction(e) {
    const eraserEnd = e.button === 5 || (e.buttons & 32);
    const side = e.pointerType !== 'touch' && (e.button === 2 || (e.buttons & 2));
    if (eraserEnd || side || this.tool === 'eraser') return 'erase';
    if (this.sel?.size) {
      const [x, y] = this.toPage(e.clientX, e.clientY), b = this.selBox();
      if (x >= b[0] - 12 && x <= b[2] + 12 && y >= b[1] - 12 && y <= b[3] + 12) return 'moveSel';
      if (this.tool !== 'lasso') this.clearSelection();
    }
    if (this.tool === 'lasso') {
      this.clearSelection();
      return 'lasso';
    }
    return 'draw';
  }
  begin(e, kind) {
    try { this.root.setPointerCapture(e.pointerId); } catch { /* not capturable */ }
    const [x, y] = this.toPage(e.clientX, e.clientY);
    this.act = { kind, id: e.pointerId, pointerType: e.pointerType, pts: [[r1(x), r1(y), this.pressure(e)]], cx: e.clientX, cy: e.clientY, removed: [], dx: 0, dy: 0, t0: now() };
    if (kind === 'draw' || kind === 'erase' || kind === 'lasso' || kind === 'moveSel') this.cb.pen(true);
    if (kind === 'draw') this.drawLiveDot();
    if (kind === 'erase') this.eraseAt(x, y, x, y);
  }
  pressure(e) {
    if (e.pointerType === 'mouse' || !e.pressure) return 0.5;
    return Math.round(Math.min(1, Math.max(0.05, e.pressure)) * 100) / 100;
  }
  move(e) {
    if (e.pointerType === 'touch' && this.touches.has(e.pointerId)) {
      const t = this.touches.get(e.pointerId);
      t.x = e.clientX;
      t.y = e.clientY;
      return this.moveGesture();
    }
    const a = this.act;
    if (!a || a.id !== e.pointerId) return;
    e.preventDefault();
    const evs = e.getCoalescedEvents ? e.getCoalescedEvents() : [e];
    for (const ev of evs.length ? evs : [e]) {
      const [x, y] = this.toPage(ev.clientX, ev.clientY);
      const last = a.pts[a.pts.length - 1];
      if (a.kind === 'pan') {
        this.view.x -= (ev.clientX - a.cx) / this.s;
        this.view.y -= (ev.clientY - a.cy) / this.s;
        a.cx = ev.clientX;
        a.cy = ev.clientY;
        this.clampView();
        this.redraw();
        continue;
      }
      if (Math.hypot(x - last[0], y - last[1]) < 0.45) continue;
      a.pts.push([r1(x), r1(y), this.pressure(ev)]);
      if (a.kind === 'draw') this.drawLiveSegment();
      else if (a.kind === 'erase') this.eraseAt(last[0], last[1], x, y);
      else if (a.kind === 'lasso') this.drawLasso();
      else if (a.kind === 'moveSel') {
        a.dx = x - a.pts[0][0];
        a.dy = y - a.pts[0][1];
        this.drawMoving();
      }
    }
  }
  up(e, cancelled) {
    if (e.pointerType === 'touch' && this.touches.has(e.pointerId)) return this.endTouch(e);
    const a = this.act;
    if (!a || a.id !== e.pointerId) return;
    this.act = null;
    this.clearLive();
    if (a.kind === 'draw' && !cancelled) this.finishStroke(a);
    else if (a.kind === 'erase') this.finishErase(a);
    else if (a.kind === 'lasso') this.finishLasso(a);
    else if (a.kind === 'moveSel') this.finishMove(a);
    if (a.kind !== 'pan') this.cb.pen(false);
  }
  abortAct() {
    if (!this.act) return;
    if (this.act.kind === 'erase') this.finishErase(this.act);
    this.act = null;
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
    if (ts.length >= 2 && g.d) {
      const d = Math.hypot(ts[0].x - ts[1].x, ts[0].y - ts[1].y);
      this.view = { ...g.view };
      this.zoomAt(g.c[0], g.c[1], d / g.d);
    } else this.view = { ...g.view };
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
  drawLiveDot() {
    const a = this.act, p = a.pts[0], [col, w0] = this.strokeStyle({ tool: this.tool === 'pencil' ? 'pencil' : 'pen' });
    const c = this.lctx;
    c.fillStyle = col;
    c.beginPath();
    c.arc(this.sx(p[0]), this.sy(p[1]), Math.max(0.6, w0 * this.s * (0.45 + 0.9 * p[2])) / 2, 0, 2 * Math.PI);
    c.fill();
  }
  drawLiveSegment() {
    const a = this.act, pts = a.pts, n = pts.length;
    if (n < 2) return;
    const [col, w0] = this.strokeStyle({ tool: this.tool === 'pencil' ? 'pencil' : 'pen' });
    const c = this.lctx;
    const P = p => [this.sx(p[0]), this.sy(p[1])];
    const p1 = P(pts[n - 2]), p2 = P(pts[n - 1]);
    const m1 = n >= 3 ? (() => { const p0 = P(pts[n - 3]); return [(p0[0] + p1[0]) / 2, (p0[1] + p1[1]) / 2]; })() : p1;
    const m2 = [(p1[0] + p2[0]) / 2, (p1[1] + p2[1]) / 2];
    c.strokeStyle = col;
    c.lineCap = c.lineJoin = 'round';
    c.lineWidth = Math.max(0.6, w0 * this.s * (0.45 + 0.9 * pts[n - 2][2]));
    c.beginPath();
    c.moveTo(m1[0], m1[1]);
    c.quadraticCurveTo(p1[0], p1[1], m2[0], m2[1]);
    c.lineTo(p2[0], p2[1]);
    c.stroke();
  }
  finishStroke(a) {
    const pts = a.pts;
    const st = { id: this.cb.nextId(), pts, t: Date.now() };
    if (this.tool === 'pencil') st.tool = 'pencil';
    st.box = boxOf(pts);
    // scribbling over ink removes it (Mathboard's zig-zag test, and it has to cross what it erases)
    const minRev = a.pointerType === 'mouse' ? 3 : 4;
    if (pts.length >= 6 && geom.looksLikeScratch(pts, minRev)) {
      const zone = [st.box[0] - 4, st.box[1] - 4, st.box[2] + 4, st.box[3] + 4], poly = geom.rectPoly(zone);
      const gone = this.page.strokes.filter(t => {
        if (!hit(t.box, st.box)) return false;
        const n = geom.crossings(pts, t.pts), inside = geom.fracInside(t.pts, poly);
        return n >= 2 || (n >= 1 && inside >= 0.5) || (t.pts.length <= 3 && inside === 1);
      });
      if (gone.length) {
        this.apply({ type: 'remove', strokes: gone }, true);
        return;
      }
    }
    this.apply({ type: 'add', strokes: [st] }, true);
  }
  eraseAt(x0, y0, x1, y1) {
    const r = Math.max(5, 9 / this.s);
    const seg = [Math.min(x0, x1), Math.min(y0, y1), Math.max(x0, x1), Math.max(y0, y1)];
    const n = Math.max(1, Math.ceil(Math.hypot(x1 - x0, y1 - y0) / (r / 2)));
    const gone = [];
    for (const st of this.page.strokes) {
      if (!hit(st.box, seg, r)) continue;
      for (let i = 0; i <= n; i++) {
        const p = [x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * i) / n];
        if (distPtPath(p, st.pts) <= r + (st.tool === 'pencil' ? PENCIL_W : PEN_W)) { gone.push(st); break; }
      }
    }
    if (!gone.length) return;
    const ids = new Set(gone.map(s => s.id));
    this.page.strokes = this.page.strokes.filter(s => !ids.has(s.id));
    this.act.removed.push(...gone);
    this.redraw();
  }
  finishErase(a) {
    if (!a.removed.length) return;
    this.pushUndo({ type: 'remove', strokes: a.removed });
    this.cb.change();
  }
  drawLasso() {
    const a = this.act, c = this.lctx;
    this.clearLive();
    c.save();
    c.setLineDash([6, 5]);
    c.strokeStyle = '#2f6f6a';
    c.fillStyle = 'rgba(47,111,106,.06)';
    c.lineWidth = 1.5;
    c.beginPath();
    a.pts.forEach((p, i) => (i ? c.lineTo(this.sx(p[0]), this.sy(p[1])) : c.moveTo(this.sx(p[0]), this.sy(p[1]))));
    c.closePath();
    c.fill();
    c.stroke();
    c.restore();
  }
  finishLasso(a) {
    if (a.pts.length < 4) return this.clearSelection();
    const poly = a.pts.map(p => [p[0], p[1]]);
    const pb = boxOf(poly);
    const ids = this.page.strokes.filter(st => hit(st.box, pb) && geom.fracInside(st.pts, poly) >= 0.6).map(st => st.id);
    this.sel = ids.length ? new Set(ids) : null;
    this.redraw();
  }
  selBox() {
    return boxOf(this.page.strokes.filter(st => this.sel.has(st.id)).flatMap(st => [[st.box[0], st.box[1]], [st.box[2], st.box[3]]]));
  }
  drawMoving() {
    const a = this.act, c = this.lctx;
    this.clearLive();
    for (const st of this.page.strokes) if (this.sel.has(st.id)) this.drawStroke(c, st, a.dx, a.dy);
  }
  finishMove(a) {
    if (Math.hypot(a.dx, a.dy) < 1) return;
    this.apply({ type: 'move', ids: [...this.sel], dx: r1(a.dx), dy: r1(a.dy) }, true);
  }
  clearSelection() {
    if (!this.sel) return;
    this.sel = null;
    this.redraw();
  }
  deleteSelection() {
    if (!this.sel?.size) return;
    const gone = this.page.strokes.filter(st => this.sel.has(st.id));
    this.sel = null;
    this.apply({ type: 'remove', strokes: gone }, true);
  }
  toggleSelectionPencil() {
    if (!this.sel?.size) return;
    this.apply({ type: 'tool', ids: [...this.sel] }, true);
  }

  // ------------------------------------------------------------------ edits and undo
  apply(op, record) {
    const P = this.page;
    if (op.type === 'add') {
      P.strokes.push(...op.strokes);
      P.strokes.sort((a, b) => a.id - b.id);
    } else if (op.type === 'remove') {
      const ids = new Set(op.strokes.map(s => s.id));
      P.strokes = P.strokes.filter(s => !ids.has(s.id));
      if (this.sel) for (const id of ids) this.sel.delete(id);
    } else if (op.type === 'move') {
      const ids = new Set(op.ids);
      for (const st of P.strokes) {
        if (!ids.has(st.id)) continue;
        st.pts = st.pts.map(p => [r1(p[0] + op.dx), r1(p[1] + op.dy), p[2]]);
        st.box = boxOf(st.pts);
      }
    } else if (op.type === 'tool') {
      const ids = new Set(op.ids);
      for (const st of P.strokes) if (ids.has(st.id)) { if (st.tool === 'pencil') delete st.tool; else st.tool = 'pencil'; }
    }
    if (record) this.pushUndo(op);
    this.redraw();
    this.cb.change();
  }
  inverse(op) {
    if (op.type === 'add') return { type: 'remove', strokes: op.strokes };
    if (op.type === 'remove') return { type: 'add', strokes: op.strokes };
    if (op.type === 'move') return { type: 'move', ids: op.ids, dx: -op.dx, dy: -op.dy };
    return op; // tool toggles itself back
  }
  pushUndo(op) {
    this.undoStack.push(op);
    if (this.undoStack.length > 300) this.undoStack.shift();
    this.redoStack = [];
  }
  undo() {
    const op = this.undoStack.pop();
    if (!op) return;
    this.apply(this.inverse(op), false);
    this.redoStack.push(op);
  }
  redo() {
    const op = this.redoStack.pop();
    if (!op) return;
    this.apply(op, false);
    this.undoStack.push(op);
  }
}
