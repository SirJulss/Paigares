// Synthetic "handwriting" for tests and demos: Hershey single-stroke fonts (via hersheytext, MIT) plus
// hand-wobbled lines, circles and arrows. Deterministic: the same seed gives the same strokes.
import fs from 'node:fs';

const F = JSON.parse(fs.readFileSync(new URL('../tests/fixtures/hershey.json', import.meta.url), 'utf8'));

export function makeRng(seed = 1) {
  let s = seed >>> 0 || 1;
  return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
}

function densify(pts, step = 3) {
  const out = [pts[0]];
  for (let i = 1; i < pts.length; i++) {
    const [a, b] = [pts[i - 1], pts[i]];
    const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / step));
    for (let k = 1; k <= n; k++) out.push([a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]);
  }
  return out;
}

export class Pen {
  constructor(seed = 1, firstId = 1) {
    this.id = firstId;
    this.strokes = [];
    this.rnd = makeRng(seed);
  }
  jit(a) {
    return (this.rnd() * 2 - 1) * a;
  }
  add(pts) {
    const s = { id: this.id++, pts: pts.map(p => [Math.round(p[0] * 10) / 10, Math.round(p[1] * 10) / 10, 0.5]) };
    this.strokes.push(s);
    return s;
  }
  // Text with its top-left at (x, y). Lowercase is about 9 * scale tall, capitals about 21 * scale.
  // Returns the x where the text ends.
  text(str, x, y, { font = 'scripts', scale = 2.2, jitter = 0.4 } = {}) {
    const chars = F[font].chars;
    for (const ch of str) {
      const c = ch === ' ' ? null : chars[ch.charCodeAt(0) - 33];
      if (!c) {
        x += 8 * scale;
        continue;
      }
      for (const part of c.d.match(/M[^M]*/g)) {
        const n = part.match(/-?\d+(?:\.\d+)?/g).map(Number);
        const pts = [];
        for (let i = 0; i + 1 < n.length; i += 2) pts.push([x + n[i] * scale + this.jit(jitter), y + n[i + 1] * scale + this.jit(jitter)]);
        if (pts.length === 1) pts.push([pts[0][0] + 0.6, pts[0][1] + 0.6]);
        this.add(densify(pts, 3));
      }
      x += c.o * scale;
    }
    return x;
  }
  dot(x, y, r = 2) {
    return this.add([[x - r, y], [x, y - r], [x + r, y], [x, y + r], [x - r * 0.8, y]]);
  }
  // A hand-drawn straight line: a slow sideways wobble and small jitter.
  line(x0, y0, x1, y1, { wobble = 1.2 } = {}) {
    const L = Math.hypot(x1 - x0, y1 - y0), n = Math.max(2, Math.ceil(L / 4));
    const nx = -(y1 - y0) / L, ny = (x1 - x0) / L, ph = this.rnd() * 6;
    const pts = [];
    for (let k = 0; k <= n; k++) {
      const t = k / n, w = Math.sin(t * 3.1 + ph) * wobble + this.jit(0.3);
      pts.push([x0 + (x1 - x0) * t + nx * w, y0 + (y1 - y0) * t + ny * w]);
    }
    return this.add(pts);
  }
  // A circle drawn in one go, starting at the top-left and running a little past its start.
  circle(cx, cy, r, { over = 0.08, squash = 1 } = {}) {
    const a0 = -2.2 + this.jit(0.3), n = Math.ceil((2 * Math.PI * r) / 4);
    const pts = [];
    for (let k = 0; k <= n * (1 + over); k++) {
      const a = a0 + (2 * Math.PI * k) / n, rr = r * (1 + this.jit(0.02));
      pts.push([cx + rr * Math.cos(a), cy + rr * squash * Math.sin(a)]);
    }
    return this.add(pts);
  }
  rect(x0, y0, x1, y1) {
    const c = [[x0, y0], [x1, y0 + this.jit(1)], [x1 + this.jit(1), y1], [x0, y1 + this.jit(1)], [x0 + this.jit(1), y0 + 2]];
    return this.add(densify(c, 4).map(p => [p[0] + this.jit(0.4), p[1] + this.jit(0.4)]));
  }
  // An arrow along a straight line or a bent arc (bend: sideways offset of the middle, in units).
  // head: 'hook' draws the head in the same stroke, 'separate' as its own V stroke, 'none' leaves it off.
  arrow(x0, y0, x1, y1, { bend = 0, head = 'hook', size = 14 } = {}) {
    const L = Math.hypot(x1 - x0, y1 - y0), nx = -(y1 - y0) / L, ny = (x1 - x0) / L;
    const mx = (x0 + x1) / 2 + nx * bend, my = (y0 + y1) / 2 + ny * bend;
    const n = Math.max(4, Math.ceil(L / 4)), pts = [];
    for (let k = 0; k <= n; k++) {
      const t = k / n, u = 1 - t;
      pts.push([u * u * x0 + 2 * u * t * mx + t * t * x1 + this.jit(0.4), u * u * y0 + 2 * u * t * my + t * t * y1 + this.jit(0.4)]);
    }
    const [ex, ey] = pts[pts.length - 1], [px, py] = pts[pts.length - 3];
    const d = Math.hypot(ex - px, ey - py), ux = (ex - px) / d, uy = (ey - py) / d;
    const side = s => [ex - size * (ux * 0.87 - s * uy * 0.5), ey - size * (uy * 0.87 + s * ux * 0.5)];
    if (head === 'hook') {
      const stroke = this.add(densify([...pts, side(1)], 3));
      return stroke;
    }
    const s = this.add(pts);
    if (head === 'separate') this.add(densify([side(1), [ex, ey], side(-1)], 3));
    return s;
  }
  // A self-loop on a circle (cx, cy, r) on the given side, with a hooked head.
  loop(cx, cy, r, side = 'above', size = 12) {
    const dir = { above: -Math.PI / 2, below: Math.PI / 2, left: Math.PI, right: 0 }[side];
    const a0 = dir - 0.5, a1 = dir + 0.5;
    const p0 = [cx + r * Math.cos(a0), cy + r * Math.sin(a0)], p1 = [cx + r * Math.cos(a1), cy + r * Math.sin(a1)];
    const far = [cx + 2.4 * r * Math.cos(dir), cy + 2.4 * r * Math.sin(dir)];
    const c0 = [far[0] + r * Math.cos(dir - Math.PI / 2) * 0.9, far[1] + r * Math.sin(dir - Math.PI / 2) * 0.9];
    const c1 = [far[0] + r * Math.cos(dir + Math.PI / 2) * 0.9, far[1] + r * Math.sin(dir + Math.PI / 2) * 0.9];
    const pts = [];
    for (let k = 0; k <= 30; k++) {
      const t = k / 30, u = 1 - t;
      pts.push([u ** 3 * p0[0] + 3 * u * u * t * c0[0] + 3 * u * t * t * c1[0] + t ** 3 * p1[0], u ** 3 * p0[1] + 3 * u * u * t * c0[1] + 3 * u * t * t * c1[1] + t ** 3 * p1[1]]);
    }
    const [ex, ey] = pts[30], [px, py] = pts[27], d = Math.hypot(ex - px, ey - py), ux = (ex - px) / d, uy = (ey - py) / d;
    pts.push([ex - size * (ux * 0.87 - uy * 0.5), ey - size * (uy * 0.87 + ux * 0.5)]);
    return this.add(densify(pts, 3));
  }
  curve(fn, x0, x1, step = 4) {
    const pts = [];
    for (let x = x0; x <= x1; x += step) pts.push([x, fn(x)]);
    return this.add(pts);
  }
}

// Text width without drawing it.
export function textWidth(str, { font = 'scripts', scale = 2.2 } = {}) {
  const chars = F[font].chars;
  let x = 0;
  for (const ch of str) {
    const c = ch === ' ' ? null : chars[ch.charCodeAt(0) - 33];
    x += (c ? c.o : 8) * scale;
  }
  return x;
}
