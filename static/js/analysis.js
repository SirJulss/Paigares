// Paigares: from pen strokes to document units, by geometry alone (no model involved).
//
// A stroke is { id, pts: [[x, y, pressure], ...] } in page units (the page is PAGE_W wide). analyze()
// sorts every stroke into one unit:
//   text    lines of handwriting, grouped into paragraphs (headings, bullets, framed boxes marked)
//   table   ruled lines that cross or stack, with the writing between them cut into cells
//   graph   closed shapes (states, boxes) joined by edges (arrows, loops, initial arrows)
//   sketch  any other drawing: lines, arrows, circles, curves, with the small writing near them as labels
//   rule    a lone horizontal line across the page
// and lists the pieces a model has to read: each text line, table cell and drawing label.
// The numbers are in units of S, the writing size (median glyph height), so they follow the hand.
// docs/ANALYSIS.md describes the rules.
import { geom as G } from './geom.js';

export const PAGE_W = 1000;
const DEG = 180 / Math.PI;

// ------------------------------------------------------------------ small geometry
export const bbox = pts => {
  const b = [Infinity, Infinity, -Infinity, -Infinity];
  for (const p of pts) {
    if (p[0] < b[0]) b[0] = p[0];
    if (p[1] < b[1]) b[1] = p[1];
    if (p[0] > b[2]) b[2] = p[0];
    if (p[1] > b[3]) b[3] = p[1];
  }
  return b;
};
const grow = (b, dx, dy = dx) => [b[0] - dx, b[1] - dy, b[2] + dx, b[3] + dy];
const union = bs => G.unionBox(bs);
const ovX = (a, b) => Math.min(a[2], b[2]) - Math.max(a[0], b[0]);
const ovY = (a, b) => Math.min(a[3], b[3]) - Math.max(a[1], b[1]);
const hits = (a, b) => ovX(a, b) >= 0 && ovY(a, b) >= 0;
const cen = b => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
const inBox = (p, b) => p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3];
const W = b => b[2] - b[0];
const H = b => b[3] - b[1];
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

function distPtSeg(p, a, b) {
  const dx = b[0] - a[0], dy = b[1] - a[1], L = dx * dx + dy * dy;
  const t = L ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / L)) : 0;
  return Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy);
}
export function distPtPath(p, pts) {
  if (pts.length === 1) return dist(p, pts[0]);
  let d = Infinity;
  for (let i = 1; i < pts.length; i++) d = Math.min(d, distPtSeg(p, pts[i - 1], pts[i]));
  return d;
}
function pathLen(pts) {
  let L = 0;
  for (let i = 1; i < pts.length; i++) L += dist(pts[i - 1], pts[i]);
  return L;
}
// n points evenly spaced along the path
export function resample(pts, n) {
  if (pts.length < 2) return pts.map(p => [p[0], p[1]]);
  const L = pathLen(pts), step = L / (n - 1), out = [[pts[0][0], pts[0][1]]];
  let acc = 0, i = 1, prev = pts[0];
  while (out.length < n - 1 && i < pts.length) {
    const d = dist(prev, pts[i]);
    if (acc + d >= step && d > 0) {
      const t = (step - acc) / d;
      prev = [prev[0] + t * (pts[i][0] - prev[0]), prev[1] + t * (pts[i][1] - prev[1])];
      out.push(prev);
      acc = 0;
    } else {
      acc += d;
      prev = pts[i++];
    }
  }
  const last = pts[pts.length - 1];
  while (out.length < n) out.push([last[0], last[1]]);
  return out;
}
// Ramer-Douglas-Peucker; returns the kept points
export function rdp(pts, eps) {
  if (pts.length < 3) return pts.slice();
  const keep = new Uint8Array(pts.length);
  keep[0] = keep[pts.length - 1] = 1;
  const stack = [[0, pts.length - 1]];
  while (stack.length) {
    const [a, b] = stack.pop();
    let md = -1, mi = -1;
    for (let i = a + 1; i < b; i++) {
      const d = distPtSeg(pts[i], pts[a], pts[b]);
      if (d > md) { md = d; mi = i; }
    }
    if (md > eps) {
      keep[mi] = 1;
      stack.push([a, mi], [mi, b]);
    }
  }
  return pts.filter((_, i) => keep[i]);
}
// angle at b between b->a and b->c, in degrees (180 = straight on)
function angleAt(a, b, c) {
  const u = [a[0] - b[0], a[1] - b[1]], v = [c[0] - b[0], c[1] - b[1]];
  const nu = Math.hypot(...u), nv = Math.hypot(...v);
  if (!nu || !nv) return 180;
  return Math.acos(Math.max(-1, Math.min(1, (u[0] * v[0] + u[1] * v[1]) / (nu * nv)))) * DEG;
}
export function hashIds(ids) {
  let h = 0x811c9dc5;
  for (const id of ids) {
    let v = id >>> 0;
    for (let k = 0; k < 4; k++) {
      h ^= v & 255;
      h = Math.imul(h, 0x01000193) >>> 0;
      v >>>= 8;
    }
  }
  return h.toString(36) + ids.length.toString(36);
}
const sortedIds = list => [...list].sort((a, b) => a - b);
const keyOf = (prefix, ids) => prefix + ':' + hashIds(sortedIds(ids));

// ------------------------------------------------------------------ stroke features
function features(s) {
  const pts = s.pts;
  const b = bbox(pts), w = W(b), h = H(b);
  const len = pathLen(pts);
  const a = pts[0], z = pts[pts.length - 1];
  const chord = dist(a, z);
  let dev = 0;
  if (pts.length > 2) for (const p of pts) dev = Math.max(dev, distPtSeg(p, a, z));
  const size = Math.max(w, h), diag = Math.hypot(w, h);
  const ang = Math.atan2(z[1] - a[1], z[0] - a[0]) * DEG; // -180..180
  return { id: s.id, s, pts, box: b, w, h, len, chord, dev, size, diag, ang, endGap: chord };
}

// The writing size: Mathboard's median glyph height, taken again without strokes three times as big
// (table lines, circles and arrows would otherwise pull it up).
export function writingSize(strokes) {
  const sorted = [...strokes].sort((p, q) => p.id - q.id);
  const boxes = sorted.map(s => s.box || bbox(s.pts));
  const s0 = G.writingSize(boxes, 30, 4);
  const small = boxes.filter(b => Math.max(W(b), H(b)) <= 3 * s0);
  return G.writingSize(small, s0, 4);
}

// ------------------------------------------------------------------ shapes
// Fit a closed stroke to an ellipse, rectangle or diamond; null when it is none of them.
export function fitShape(f) {
  const r = resample(f.pts, 64), b = f.box;
  const [cx, cy] = cen(b), rx = Math.max(1, W(b) / 2), ry = Math.max(1, H(b) / 2);
  let eErr = 0, rErr = 0, dErr = 0;
  const side = [0, 0, 0, 0];
  for (const [x, y] of r) {
    const nx = (x - cx) / rx, ny = (y - cy) / ry;
    eErr += Math.abs(Math.hypot(nx, ny) - 1);
    dErr += Math.abs(Math.abs(nx) + Math.abs(ny) - 1);
    const ds = [x - b[0], b[2] - x, y - b[1], b[3] - y].map(Math.abs);
    const m = Math.min(...ds);
    rErr += m / f.size;
    side[ds.indexOf(m)]++;
  }
  eErr /= r.length; rErr /= r.length; dErr /= r.length;
  const cands = [];
  if (eErr <= 0.13) cands.push(['ellipse', eErr / 0.13]);
  if (rErr <= 0.05 && side.every(n => n >= 4)) cands.push(['rect', rErr / 0.05]);
  if (dErr <= 0.11) cands.push(['diamond', dErr / 0.11]);
  if (!cands.length) return null;
  cands.sort((p, q) => p[1] - q[1]);
  const kind = cands[0][0];
  const round = kind === 'ellipse' && rx / ry > 0.72 && rx / ry < 1.38;
  return { kind: round ? 'circle' : kind, cx, cy, rx, ry };
}

function isClosed(f, S) {
  return f.pts.length >= 8 && f.size >= 1.4 * S && f.endGap <= Math.max(0.3 * f.size, 0.35 * S) && f.len >= 2.2 * f.size;
}
function isStraight(f, S) {
  return f.dev <= Math.max(0.07 * f.chord, 0.12 * S) && f.len <= 1.12 * f.chord;
}
function ruleDir(f, S) {
  if (f.chord < 2.2 * S || !isStraight(f, S)) return null;
  const a = Math.abs(f.ang);
  if (a <= 12 || a >= 168) return 'H';
  if (Math.abs(a - 90) <= 12) return 'V';
  return null;
}

// ------------------------------------------------------------------ arrowheads
// A one-stroke arrow ends in a hook: the path reaches the tip, then turns back sharply for a short way
// (once or twice for the two sides of the head). Returns the path without the hook and whether there
// was one, for the end and for the start.
export function trimHooks(pts, S) {
  const eps = Math.max(1.5, 0.12 * S);
  let simp = rdp(pts, eps);
  const cut = (seq) => {
    let hook = false;
    // the last segment is short and doubles back from the one before it
    while (seq.length >= 3) {
      const n = seq.length, a = seq[n - 3], b = seq[n - 2], c = seq[n - 1];
      const seg = dist(b, c), turn = 180 - angleAt(a, b, c);
      if (seg <= 1.4 * S && turn >= 110 && dist(a, b) > seg * 0.8) {
        seq = seq.slice(0, n - 1);
        hook = true;
      } else break;
    }
    return [seq, hook];
  };
  let endHook, startHook;
  [simp, endHook] = cut(simp);
  simp.reverse();
  [simp, startHook] = cut(simp);
  simp.reverse();
  // map back to the original points: keep the raw points between the trimmed ends
  const first = simp[0], last = simp[simp.length - 1];
  const i0 = pts.findIndex(p => p === first), i1 = pts.lastIndexOf(last);
  const core = i0 >= 0 && i1 > i0 ? pts.slice(i0, i1 + 1) : simp;
  return { pts: core, endHook, startHook };
}
// A separate arrowhead: a small stroke shaped like a V. Returns its tip, or null.
export function arrowheadTip(f, S) {
  if (f.size > 1.5 * S || f.len > 3.2 * S || f.len < 0.4 * S) return null;
  const simp = rdp(f.pts, Math.max(1, 0.18 * f.size));
  if (simp.length !== 3) return null;
  const ang = angleAt(simp[0], simp[1], simp[2]);
  if (ang < 15 || ang > 115) return null;
  const l1 = dist(simp[0], simp[1]), l2 = dist(simp[1], simp[2]);
  if (Math.min(l1, l2) < 0.35 * Math.max(l1, l2)) return null;
  return simp[1];
}

// ------------------------------------------------------------------ tables
function findTables(rules, glyphs, others, S) {
  const n = rules.length, parent = rules.map((_, i) => i);
  const find = i => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  const join = (i, j) => { parent[find(i)] = find(j); };
  const tol = 0.8 * S;
  const crossing = (h, v) => v.x >= h.x0 - tol && v.x <= h.x1 + tol && h.y >= v.y0 - tol && h.y <= v.y1 + tol;
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) {
    const a = rules[i], b = rules[j];
    if (a.dir !== b.dir) {
      const [h, v] = a.dir === 'H' ? [a, b] : [b, a];
      if (crossing(h, v)) join(i, j);
    } else if (a.dir === 'H') {
      const o = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0);
      if (o >= 0.6 * Math.min(a.x1 - a.x0, b.x1 - b.x0) && Math.abs(a.y - b.y) <= 5 * S) join(i, j);
    } else {
      const o = Math.min(a.y1, b.y1) - Math.max(a.y0, b.y0);
      if (o >= 0.6 * Math.min(a.y1 - a.y0, b.y1 - b.y0) && Math.abs(a.x - b.x) <= 12 * S) join(i, j);
    }
  }
  const comps = new Map();
  rules.forEach((r, i) => {
    const k = find(i);
    if (!comps.has(k)) comps.set(k, []);
    comps.get(k).push(r);
  });
  const tables = [];
  for (const rs of comps.values()) {
    const hs = rs.filter(r => r.dir === 'H'), vs = rs.filter(r => r.dir === 'V');
    const crossed = hs.some(h => vs.some(v => crossing(h, v)));
    if (!((hs.length && vs.length && crossed) || hs.length >= 3)) continue;
    const region = union(rs.map(r => r.f.box));
    // axes, not a table: an arrowhead at a line's end, or a curve drawn inside
    const ends = rs.flatMap(r => [r.f.pts[0], r.f.pts[r.f.pts.length - 1]]);
    const axis = others.some(o => {
      const tip = arrowheadTip(o, S);
      return tip && ends.some(e => dist(e, tip) <= 0.9 * S);
    });
    const curve = others.some(o => o.size >= 2.5 * S && hits(region, o.box) && !isStraight(o, S));
    if (axis || curve) continue;
    const zone = grow(region, 1.0 * S);
    const content = glyphs.filter(g => inBox(cen(g.box), zone));
    if (content.length < 2) continue;
    tables.push(buildTable(hs, vs, content, region, S));
  }
  return tables;
}

// Merge 1-D intervals [a, b] that overlap (or nearly touch, within gap); returns sorted merged intervals.
function mergeIntervals(iv, gap = 0) {
  const s = iv.filter(x => x[1] >= x[0]).sort((p, q) => p[0] - q[0]), out = [];
  for (const x of s) {
    const last = out[out.length - 1];
    if (last && x[0] <= last[1] + gap) last[1] = Math.max(last[1], x[1]);
    else out.push([x[0], x[1]]);
  }
  return out;
}
function cluster1d(vals, tol) {
  const s = [...vals].sort((a, b) => a - b), out = [];
  for (const v of s) {
    const last = out[out.length - 1];
    if (last && v - last[last.length - 1] <= tol) last.push(v);
    else out.push([v]);
  }
  return out.map(c => c.reduce((a, b) => a + b, 0) / c.length);
}

function buildTable(hs, vs, content, region, S) {
  const cb = union(content.map(g => g.box));
  const box = union([region, cb]);
  // columns: the drawn vertical lines, or wide gaps in the writing when there are none
  const vx = cluster1d(vs.map(v => v.x), 1.0 * S).filter(x => x > cb[0] + 0.3 * S && x < cb[2] - 0.3 * S);
  // inside each stretch between drawn lines, a wide gap in the writing also separates columns
  const xs = [];
  const edges = [-Infinity, ...vx, Infinity];
  for (let k = 1; k < edges.length; k++) {
    const part = content.filter(g => cen(g.box)[0] > edges[k - 1] && cen(g.box)[0] <= edges[k]);
    const iv = mergeIntervals(part.map(g => [g.box[0], g.box[2]]), 0.4 * S);
    for (let i = 1; i < iv.length; i++) if (iv[i][0] - iv[i - 1][1] >= 1.2 * S) xs.push((iv[i][0] + iv[i - 1][1]) / 2);
    if (k < edges.length - 1) xs.push(edges[k]);
  }
  xs.sort((a, b) => a - b);
  const colB = [-Infinity, ...xs, Infinity];
  // rows: the horizontal lines cut the table into bands; inside a band each line of writing is a row
  const ys = cluster1d(hs.map(h => h.y), 0.6 * S);
  const bandB = [-Infinity, ...ys.filter(y => y > cb[1] && y < cb[3]), Infinity];
  const rows = [];
  for (let i = 1; i < bandB.length; i++) {
    const inBand = content.filter(g => {
      const cy = cen(g.box)[1];
      return cy > bandB[i - 1] && cy <= bandB[i];
    });
    const iv = [];
    for (const g of inBand) {
      // flat strokes (the bar of a 7, a minus) count as half a glyph tall around their middle
      const cy0 = cen(g.box)[1], half = Math.max(H(g.box), 0.5 * S) / 2;
      const y0 = Math.min(g.box[1], cy0 - half), y1 = Math.max(g.box[3], cy0 + half);
      const hit = iv.find(r => Math.min(r[1], y1) - Math.max(r[0], y0) >= 0.3 * Math.min(r[1] - r[0], y1 - y0) || (cen(g.box)[1] >= r[0] && cen(g.box)[1] <= r[1]));
      if (hit) { hit[0] = Math.min(hit[0], y0); hit[1] = Math.max(hit[1], y1); } else iv.push([y0, y1]);
    }
    rows.push(...mergeIntervals(iv, -0.1 * S).map(r => ({ y0: r[0], y1: r[1], band: i - 1 })));
  }
  rows.sort((a, b) => a.y0 - b.y0);
  const ncol = colB.length - 1, nrow = rows.length;
  const rowOf = g => {
    const cy = cen(g.box)[1];
    let best = 0, bd = Infinity;
    rows.forEach((r, i) => {
      const d = cy < r.y0 ? r.y0 - cy : cy > r.y1 ? cy - r.y1 : 0;
      if (d < bd) { bd = d; best = i; }
    });
    return best;
  };
  const colOf = g => {
    const cx = cen(g.box)[0];
    for (let j = 1; j < colB.length; j++) if (cx <= colB[j]) return j - 1;
    return ncol - 1;
  };
  const cellIds = Array.from({ length: nrow }, () => Array.from({ length: ncol }, () => []));
  for (const g of content) cellIds[rowOf(g)][colOf(g)].push(g.id);
  const cells = [];
  cellIds.forEach((r, i) => r.forEach((ids, j) => {
    if (!ids.length) return;
    const b = union(ids.map(id => content.find(g => g.id === id).box));
    cells.push({ r: i, c: j, ids: sortedIds(ids), box: b, key: keyOf('C', ids) });
  }));
  // which boundaries carry a drawn line: hlines[i] = line above row i (i = nrow: below the last row)
  const hlines = [...new Set(ys.map(y => rows.filter(r => (r.y0 + r.y1) / 2 < y).length))].sort((a, b) => a - b);
  const colMid = j => (j === 0 ? cb[0] : colB[j]) / 2 + (j === ncol - 1 ? cb[2] : colB[j + 1]) / 2;
  const vlines = [...new Set(cluster1d(vs.map(v => v.x), 1.0 * S).map(x => {
    let k = 0;
    for (let j = 0; j < ncol; j++) if (colMid(j) < x) k = j + 1;
    return k;
  }))].sort((a, b) => a - b);
  const ids = [...content.map(g => g.id), ...hs.map(h => h.f.id), ...vs.map(v => v.f.id)];
  return { type: 'table', box, nrow, ncol, cells, hlines, vlines, ids: sortedIds(ids), ruleIds: [...hs, ...vs].map(r => r.f.id) };
}

// ------------------------------------------------------------------ graphs (automata, flowcharts, trees in circles)
function nodeDist(p, n) {
  // 0 on the outline, negative inside, positive outside, in page units (approximate for ellipses)
  if (n.shape === 'rect' || n.shape === 'diamond') {
    const dx = Math.abs(p[0] - n.cx) - n.rx, dy = Math.abs(p[1] - n.cy) - n.ry;
    if (n.shape === 'diamond') return (Math.abs(p[0] - n.cx) / n.rx + Math.abs(p[1] - n.cy) / n.ry - 1) * Math.min(n.rx, n.ry);
    return dx > 0 || dy > 0 ? Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) : Math.max(dx, dy);
  }
  return (Math.hypot((p[0] - n.cx) / n.rx, (p[1] - n.cy) / n.ry) - 1) * Math.min(n.rx, n.ry);
}
function nearestNode(p, nodes, reach) {
  let best = null, bd = Infinity;
  for (const n of nodes) {
    const d = nodeDist(p, n);
    if (d <= reach && d < bd) { bd = d; best = n; }
  }
  return best;
}

function findGraphs(shapes, pool, S) {
  // nodes; two concentric circles are one accepting state
  let nodes = shapes.map(f => ({ ...f.fit, shape: f.fit.kind === 'ellipse' ? 'circle' : f.fit.kind, f, ids: [f.id], accepting: false }));
  nodes.sort((a, b) => b.rx * b.ry - a.rx * a.ry);
  const merged = [];
  for (const n of nodes) {
    const outer = merged.find(m => m.shape === 'circle' && n.shape === 'circle' && dist([m.cx, m.cy], [n.cx, n.cy]) <= 0.35 * m.rx && n.rx / m.rx >= 0.55 && n.rx / m.rx <= 0.95 && !m.accepting);
    if (outer) { outer.accepting = true; outer.ids.push(n.f.id); } else merged.push(n);
  }
  nodes = merged.map((n, i) => ({ ...n, nid: i }));
  if (!nodes.length) return { graphs: [], used: new Set() };
  const reach = 0.9 * S, edges = [], used = new Set();
  const heads = pool.map(f => ({ f, tip: arrowheadTip(f, S) })).filter(h => h.tip);
  for (const f of pool) {
    if (f.len < 0.8 * S) continue;
    const t = trimHooks(f.pts, S);
    const a = t.pts[0], z = t.pts[t.pts.length - 1];
    const na = nearestNode(a, nodes, reach), nz = nearestNode(z, nodes, reach);
    const outside = t.pts.filter(p => nodes.every(n => nodeDist(p, n) > 0.15 * S)).length / t.pts.length;
    if (na && nz && na !== nz && outside >= 0.5) {
      edges.push({ f, pts: t.pts, from: na.nid, to: nz.nid, headEnd: t.endHook, headStart: t.startHook });
      used.add(f.id);
    } else if (na && na === nz) {
      const far = Math.max(...t.pts.map(p => nodeDist(p, na)));
      if (far >= 0.6 * S + 0.15 * Math.max(na.rx, na.ry) && f.len >= 1.6 * Math.min(na.rx, na.ry) && f.size >= Math.max(1.2 * S, 0.9 * Math.min(na.rx, na.ry)) && outside >= 0.6) {
        edges.push({ f, pts: t.pts, from: na.nid, to: na.nid, loop: true, headEnd: t.endHook, headStart: t.startHook });
        used.add(f.id);
      }
    } else if ((na || nz) && !(na && nz) && f.len >= 1.2 * S && outside >= 0.7 && f.dev <= 0.25 * f.chord) {
      const n = na || nz;
      // a free end far from every node: an arrow from nowhere (initial state) or to nowhere
      const free = na ? z : a;
      if (nodes.every(m => nodeDist(free, m) > 1.5 * S)) {
        edges.push({ f, pts: t.pts, from: na ? n.nid : -1, to: na ? -1 : n.nid, headEnd: t.endHook, headStart: t.startHook });
        used.add(f.id);
      }
    }
  }
  // separate arrowheads at edge ends
  for (const h of heads) {
    if (used.has(h.f.id)) continue;
    let best = null, bd = 0.9 * S;
    for (const e of edges) {
      const ends = [[e.pts[e.pts.length - 1], 'headEnd'], [e.pts[0], 'headStart']];
      for (const [p, k] of ends) {
        const d = dist(p, h.tip);
        if (d < bd) { bd = d; best = [e, k]; }
      }
    }
    if (best) { best[0][best[1]] = true; best[0].headIds = [...(best[0].headIds || []), h.f.id]; used.add(h.f.id); }
  }
  // components over edges
  const parent = nodes.map((_, i) => i);
  const find = i => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  for (const e of edges) if (e.from >= 0 && e.to >= 0) parent[find(e.from)] = find(e.to);
  const byComp = new Map();
  for (const n of nodes) {
    const k = find(n.nid);
    if (!byComp.has(k)) byComp.set(k, { nodes: [], edges: [] });
    byComp.get(k).nodes.push(n);
  }
  for (const e of edges) byComp.get(find(e.from >= 0 ? e.from : e.to)).edges.push(e);
  const graphs = [];
  for (const c of byComp.values()) {
    if (!c.edges.length) continue; // a lone shape is a frame or part of a sketch
    for (const n of c.nodes) n.ids.forEach(id => used.add(id));
    graphs.push(c);
  }
  return { graphs, used };
}

// ------------------------------------------------------------------ text lines
// Mathboard's joining rules (reach, fraction bars, scripts), plus a baseline guard for notes: a stroke
// that lies below a line's baseline (its middle more than 0.6 S under it, its top not above it) is on
// the next line, even when a descender (g, y, z) of the line above reaches down to it.
const baselineOf = g => G.median(g.bottoms);
function groupLines(glyphs, S) {
  const groups = [];
  const addTo = (g, f) => {
    g.ids.push(f.id);
    g.box = union([g.box, f.box]);
    if (H(f.box) <= 1.3 * S && H(f.box) >= 0.25 * S) g.bottoms.push(f.box[3]);
    if (G.isBar(f.box, S)) g.bars.push(f.box);
  };
  for (const f of [...glyphs].sort((a, b) => a.id - b.id)) {
    const cy = cen(f.box)[1];
    let targets = G.joinTargets(groups, f.box, S, 1, {});
    targets = targets.filter(id => {
      const g = groups.find(x => x.id === id);
      if (g.bars.some(b => G.strokeInZone(G.barZone(b, S), f.box))) return true;
      if (!g.bottoms.length) return true;
      const base = baselineOf(g);
      return !(cy > base + 0.6 * S && f.box[1] > base - 0.1 * S);
    });
    if (!targets.length) {
      const g = { id: f.id, box: f.box.slice(), ids: [], bars: [], bottoms: [] };
      addTo(g, f);
      groups.push(g);
      continue;
    }
    const first = groups.find(x => x.id === targets[0]);
    for (const t of targets.slice(1)) {
      const o = groups.find(x => x.id === t);
      first.ids.push(...o.ids);
      first.bars.push(...o.bars);
      first.bottoms.push(...o.bottoms);
      first.box = union([first.box, o.box]);
      groups.splice(groups.indexOf(o), 1);
    }
    addTo(first, f);
  }
  // groups on one baseline and close together are one line
  const base = g => (g.bottoms.length ? baselineOf(g) : g.box[3]);
  let changed = true;
  while (changed) {
    changed = false;
    outer: for (let i = 0; i < groups.length; i++) for (let j = i + 1; j < groups.length; j++) {
      const a = groups[i], b = groups[j];
      const gap = -ovX(a.box, b.box);
      const sameBase = Math.abs(base(a) - base(b)) <= 0.45 * S;
      const smallInside = (H(b.box) <= 0.6 * S || H(a.box) <= 0.6 * S) && ovY(a.box, b.box) > 0 && Math.abs(cen(a.box)[1] - cen(b.box)[1]) <= 0.5 * S;
      if ((sameBase || smallInside) && ovY(a.box, b.box) > 0 && gap <= 3 * S) {
        a.ids.push(...b.ids);
        a.bottoms.push(...b.bottoms);
        a.bars.push(...b.bars);
        a.box = union([a.box, b.box]);
        groups.splice(j, 1);
        changed = true;
        break outer;
      }
    }
  }
  return groups.map(g => ({ ids: sortedIds(g.ids), box: g.box }));
}

// ------------------------------------------------------------------ main
// Strokes are cut into bands at blank vertical gaps; a unit never spans two bands, so only the bands
// that changed need analysing again (the cache argument keeps the others).
export function bands(strokes, S) {
  const iv = strokes.map(s => [s.box[1] - 0.75 * S, s.box[3] + 0.75 * S, s]).sort((a, b) => a[0] - b[0]);
  const out = [];
  for (const [y0, y1, s] of iv) {
    const last = out[out.length - 1];
    if (last && y0 <= last.y1) { last.y1 = Math.max(last.y1, y1); last.strokes.push(s); } else out.push({ y0, y1, strokes: [s] });
  }
  return out;
}

export function analyze(strokes, opt = {}) {
  const prepared = strokes.filter(s => s.pts && s.pts.length).map(s => (s.box ? s : { ...s, box: bbox(s.pts) }));
  const S = opt.S || Math.round(writingSize(prepared) / 2) * 2 || 30;
  const cache = opt.cache || new Map();
  const units = [];
  for (const band of bands(prepared, S)) {
    // ids alone are not enough: a lasso move keeps the ids but changes where the strokes are
    const sig = [...band.strokes].sort((a, b) => a.id - b.id).flatMap(s => [s.id, Math.round(s.box[0] * 4), Math.round(s.box[1] * 4)]);
    const k = S + '|' + hashIds(sig);
    let res = cache.get(k);
    if (!res) {
      res = analyzeBand(band.strokes, S);
      cache.set(k, res);
    }
    units.push(...res);
  }
  units.sort((a, b) => a.box[1] - b.box[1] || a.box[0] - b.box[0]);
  const pieces = [];
  for (const u of units) {
    if (u.type === 'text') for (const l of u.lines) pieces.push({ key: l.key, kind: 'line', ids: l.recIds, S: l.S, unit: u.key });
    if (u.type === 'table') for (const c of u.cells) pieces.push({ key: c.key, kind: 'cell', ids: c.ids, S, unit: u.key });
    if (u.type === 'graph') {
      for (const n of u.nodes) if (n.label) pieces.push({ key: n.label.key, kind: 'label', ids: n.label.ids, S, unit: u.key });
      for (const e of u.edges) if (e.label) pieces.push({ key: e.label.key, kind: 'label', ids: e.label.ids, S, unit: u.key });
      for (const l of u.labels) pieces.push({ key: l.key, kind: 'label', ids: l.ids, S, unit: u.key });
    }
    if (u.type === 'sketch') for (const l of u.labels) pieces.push({ key: l.key, kind: 'label', ids: l.ids, S, unit: u.key });
  }
  return { S, units, pieces };
}

export function analyzeBand(strokes, S) {
  const feats = strokes.map(s => features(s));
  for (const f of feats) f.closedShape = isClosed(f, S) ? fitShape(f) : null;
  const byId = new Map(feats.map(f => [f.id, f]));
  const rules = [], shapes = [], long = [], glyphs = [];
  for (const f of feats) {
    const dir = ruleDir(f, S);
    if (dir) {
      const [a, z] = [f.pts[0], f.pts[f.pts.length - 1]];
      rules.push(dir === 'H'
        ? { f, dir, y: (a[1] + z[1]) / 2, x0: Math.min(a[0], z[0]), x1: Math.max(a[0], z[0]) }
        : { f, dir, x: (a[0] + z[0]) / 2, y0: Math.min(a[1], z[1]), y1: Math.max(a[1], z[1]) });
    } else if (f.closedShape) {
      f.fit = f.closedShape;
      shapes.push(f);
    } else if (f.size >= 2.5 * S && f.len <= 2.3 * f.diag) long.push(f);
    else glyphs.push(f);
  }
  const units = [];
  const taken = new Set();

  // 1. tables
  for (const t of findTables(rules, glyphs, [...long, ...glyphs], S)) {
    if (t.ids.some(id => taken.has(id))) continue;
    t.ids.forEach(id => taken.add(id));
    t.key = keyOf('T', t.ids);
    units.push(t);
  }
  const free = arr => arr.filter(f => !taken.has(f.id));

  // 2. graphs: shapes joined by edges
  const pool = free([...rules.map(r => r.f), ...long, ...glyphs]);
  const { graphs, used } = findGraphs(free(shapes), pool, S);
  used.forEach(id => taken.add(id));
  const graphUnits = graphs.map(g => {
    const ids = [...g.nodes.flatMap(n => n.ids), ...g.edges.flatMap(e => [e.f.id, ...(e.headIds || [])])];
    const box = union([...g.nodes.map(n => [n.cx - n.rx, n.cy - n.ry, n.cx + n.rx, n.cy + n.ry]), ...g.edges.map(e => bbox(e.pts))]);
    return { type: 'graph', g, ids, box };
  });
  // node labels: the writing inside a node
  for (const gu of graphUnits) for (const n of gu.g.nodes) {
    const inside = free(glyphs).filter(f => nodeDist(cen(f.box), n) < -0.05 * Math.min(n.rx, n.ry));
    inside.forEach(f => taken.add(f.id));
    n.labelIds = inside.map(f => f.id);
    gu.ids.push(...n.labelIds);
  }

  // 3. frames: a rectangle (no edges) around writing
  const frames = [];
  for (const f of free(shapes)) {
    if (f.fit.kind !== 'rect') continue;
    const inside = free(glyphs).filter(g => inBox(cen(g.box), f.box));
    if (inside.length >= 2) { frames.push(f); taken.add(f.id); }
  }

  // 4. lines that belong to the writing: fraction bars, underlines, determinant bars, big brackets,
  //    radicals and flat arrows inside a line of text. The rest seed the sketches.
  const glyphPool = free(glyphs);
  const near = (b, pred) => glyphPool.some(g => g !== b && pred(g));
  const underlines = [];
  const seeds = [];
  const hosts = free([...rules.map(r => r.f), ...long, ...shapes]);
  // arrowheads drawn as their own stroke go with the line they end
  const headsOf = new Map();
  for (const g of [...glyphPool]) {
    const tip = arrowheadTip(g, S);
    if (!tip) continue;
    const host = hosts.find(h => !h.closedShape && [h.pts[0], h.pts[h.pts.length - 1]].some(e => dist(e, tip) <= 0.9 * S));
    if (!host) continue;
    headsOf.set(host, [...(headsOf.get(host) || []), g]);
    glyphPool.splice(glyphPool.indexOf(g), 1);
  }
  const toGlyph = f => { glyphPool.push(f, ...(headsOf.get(f) || [])); };
  const toSeed = f => { seeds.push(f, ...(headsOf.get(f) || [])); };
  // short flat straight strokes among the writing may be underlines too
  const flatGlyphs = glyphPool.filter(f => f.w >= 1.2 * S && f.h <= 0.3 * S && isStraight(f, S));
  for (const f of [...hosts, ...flatGlyphs]) {
    const b = f.box;
    const isFlatGlyph = flatGlyphs.includes(f);
    const dir = isFlatGlyph ? 'H' : ruleDir(f, S);
    const above = g => g.box[3] <= b[1] + 0.3 * S && g.box[3] >= b[1] - 1.2 * S && ovX(g.box, b) > 0;
    const within = g => g.box[0] >= b[0] - 0.5 * S && g.box[2] <= b[2] + 0.5 * S;
    const band = (lo, hi) => glyphPool.filter(g => g !== f && g.box[2] >= b[0] - 2 * S && g.box[0] <= b[2] + 2 * S && lo(g) && hi(g));
    const sideL = g => g.box[2] <= b[0] + 0.3 * S && g.box[2] >= b[0] - 1.5 * S && ovY(g.box, b) >= 0.3 * Math.min(H(g.box), Math.max(H(b), S));
    const sideR = g => g.box[0] >= b[2] - 0.3 * S && g.box[0] <= b[2] + 1.5 * S && ovY(g.box, b) >= 0.3 * Math.min(H(g.box), Math.max(H(b), S));
    // writing on the same line on both sides, crossing the stroke's height: a dash, minus or arrow
    const midY = (b[1] + b[3]) / 2;
    const level = g => g.box[1] - 0.2 * S <= midY && g.box[3] + 0.2 * S >= midY;
    const midline = near(f, g => level(g) && g.box[2] <= b[0] + 0.3 * S && g.box[2] >= b[0] - 1.5 * S) && near(f, g => level(g) && g.box[0] >= b[2] - 0.3 * S && g.box[0] <= b[2] + 1.5 * S);
    const insideN = glyphPool.filter(g => inBox(cen(g.box), b)).length;
    if (dir === 'H') {
      // a fraction bar has writing just above and just below, none of it reaching past the bar's ends
      const up = band(g => g.box[3] <= b[1] + 0.3 * S, g => g.box[3] >= b[1] - 0.9 * S);
      const dn = band(g => g.box[1] >= b[3] - 0.3 * S, g => g.box[1] <= b[3] + 0.9 * S);
      if (up.length && dn.length && up.every(within) && dn.every(within)) {
        if (!isFlatGlyph) toGlyph(f);
        continue;
      }
      const line = glyphPool.filter(g => g !== f && above(g));
      if (line.length && !midline) {
        const lb = union(line.map(g => g.box));
        if (ovX(lb, b) >= 0.4 * Math.min(W(lb), W(b)) && W(lb) >= 0.8 * S) {
          underlines.push(f);
          taken.add(f.id);
          if (isFlatGlyph) glyphPool.splice(glyphPool.indexOf(f), 1);
          glyphPool.push(...(headsOf.get(f) || []));
          continue;
        }
      }
      if (isFlatGlyph) continue;
    } else if (isFlatGlyph) continue;
    if (f.closedShape) { toSeed(f); continue; }
    const vertical = H(b) >= 1.5 * W(b);
    const flat = H(b) <= 1.0 * S;
    // brackets and determinant bars: writing beside them over most of their height
    const flank = pred => {
      const side = glyphPool.filter(g => g !== f && pred(g));
      const cover = mergeIntervals(side.map(g => [Math.max(g.box[1], b[1]), Math.min(g.box[3], b[3])]));
      return cover.reduce((a, iv) => a + iv[1] - iv[0], 0) >= 0.5 * H(b);
    };
    if ((vertical && H(b) <= 5 * S && (flank(sideL) || flank(sideR))) || (flat && W(b) <= 7 * S && near(f, sideL) && near(f, sideR)) || (insideN >= 2 && H(b) <= 2.2 * S)) {
      toGlyph(f);
      continue;
    }
    toSeed(f);
  }

  // 5. lines of writing
  let lines = groupLines(glyphPool.filter(f => !taken.has(f.id)), S);

  // 6. edge labels: small lines near a graph's edges
  for (const gu of graphUnits) {
    const region = grow(gu.box, 2 * S);
    gu.labelLines = [];
    lines = lines.filter(l => {
      if (W(l.box) > 4.5 * S || !inBox(cen(l.box), region)) return true;
      const c = cen(l.box);
      let best = null, bd = 2.4 * S;
      for (const e of gu.g.edges) {
        const d = distPtPath(c, e.pts);
        if (d < bd) { bd = d; best = e; }
      }
      if (best && !best.labelIds) best.labelIds = l.ids;
      else gu.labelLines.push(l);
      gu.ids.push(...l.ids);
      return false;
    });
  }
  for (const gu of graphUnits) units.push(finishGraph(gu, byId, S));

  // 7. sketches: the remaining drawing strokes, clustered, with nearby small writing as labels
  const clusters = [];
  for (const f of seeds) {
    const zone = grow(f.box, 1.5 * S);
    const hit = clusters.filter(c => hits(zone, c.box));
    if (!hit.length) { clusters.push({ fs: [f], box: f.box.slice() }); continue; }
    const c0 = hit[0];
    c0.fs.push(f);
    for (const c of hit.slice(1)) { c0.fs.push(...c.fs); clusters.splice(clusters.indexOf(c), 1); }
    c0.box = union(c0.fs.map(x => x.box));
  }
  for (const c of clusters) {
    // a lone horizontal line with nothing around it: a separator
    if (c.fs.length === 1 && ruleDir(c.fs[0], S) === 'H' && W(c.box) >= 6 * S) {
      units.push({ type: 'rule', box: c.box, ids: [c.fs[0].id], key: keyOf('R', [c.fs[0].id]) });
      continue;
    }
    const region = grow(c.box, 1.2 * S);
    const labels = [];
    lines = lines.filter(l => {
      const inside = inBox(cen(l.box), c.box) || (W(l.box) <= 5 * S && inBox(cen(l.box), region));
      if (inside) labels.push(l);
      return !inside;
    });
    units.push(finishSketch(c.fs, labels, S));
  }

  // 8. text: lines into paragraphs
  units.push(...textUnits(lines, underlines, frames, byId, S));

  // whatever no unit took (an underline with no line above it, say) is kept as a drawing
  const seen = new Set(units.flatMap(u => u.ids));
  const lost = feats.filter(f => !seen.has(f.id));
  if (lost.length) units.push(finishSketch(lost, [], S));
  return units;
}

// ------------------------------------------------------------------ finishing units
function finishGraph(gu, byId, S) {
  const { nodes, edges } = gu.g;
  const lab = ids => (ids && ids.length ? { ids: sortedIds(ids), key: keyOf('N', ids), box: union(ids.map(id => byId.get(id).box)) } : null);
  const out = {
    type: 'graph',
    nodes: nodes.map(n => ({ nid: n.nid, shape: n.shape, cx: n.cx, cy: n.cy, rx: n.rx, ry: n.ry, accepting: n.accepting, label: lab(n.labelIds) })),
    edges: [],
    labels: (gu.labelLines || []).map(l => ({ ids: l.ids, key: keyOf('F', l.ids), box: l.box })),
  };
  for (const e of edges) {
    let { from, to, pts } = e;
    let headEnd = !!e.headEnd, headStart = !!e.headStart;
    if (headStart && !headEnd) { [from, to] = [to, from]; pts = [...pts].reverse(); [headEnd, headStart] = [true, false]; }
    const a = pts[0], z = pts[pts.length - 1];
    // bend: signed largest offset of the path from the chord, as the angle TikZ's bend left/right takes
    let bend = 0;
    if (!e.loop && from >= 0 && to >= 0) {
      const dx = z[0] - a[0], dy = z[1] - a[1], L = Math.hypot(dx, dy) || 1;
      let off = 0;
      for (const p of pts) {
        const o = ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / L; // > 0: left of the direction on screen (y down)
        if (Math.abs(o) > Math.abs(off)) off = o;
      }
      const deg = 2 * Math.atan2(2 * Math.abs(off), L) * DEG;
      bend = Math.abs(off) < 0.25 * S ? 0 : Math.sign(off) * Math.min(60, Math.max(15, Math.round(deg / 15) * 15));
    }
    let loopDir = null;
    if (e.loop) {
      const n = nodes.find(m => m.nid === from);
      const far = pts.reduce((m, p) => (dist(p, [n.cx, n.cy]) > dist(m, [n.cx, n.cy]) ? p : m), pts[0]);
      const dx = far[0] - n.cx, dy = far[1] - n.cy;
      loopDir = Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 'right' : 'left') : dy > 0 ? 'below' : 'above';
    }
    out.edges.push({
      from, to, loop: !!e.loop, loopDir, bend, pts: rdp(pts, 0.1 * S).map(p => [p[0], p[1]]),
      dir: headEnd && headStart ? '<->' : headEnd ? '->' : '-',
      label: e.labelIds ? { ...lab(e.labelIds), key: keyOf('E', e.labelIds) } : null,
    });
  }
  // an edge from nowhere into a node is the initial-state arrow
  for (const e of out.edges) if (e.from < 0 && e.to >= 0 && e.dir === '->') { out.nodes.find(n => n.nid === e.to).initial = true; e.initial = true; }
  const ids = sortedIds(gu.ids);
  out.ids = ids;
  out.box = union([gu.box, ...out.labels.map(l => l.box), ...out.edges.filter(e => e.label).map(e => e.label.box)]);
  out.key = keyOf('G', ids);
  return out;
}

function finishSketch(fs, labelLines, S) {
  const prims = [], heads = [];
  for (const f of fs) {
    const tip = arrowheadTip(f, S);
    if (tip) { heads.push({ f, tip }); continue; }
  }
  for (const f of fs) {
    if (heads.some(h => h.f === f)) continue;
    if (f.closedShape) {
      const s = f.closedShape;
      prims.push({ kind: s.kind === 'circle' ? 'ellipse' : s.kind, cx: s.cx, cy: s.cy, rx: s.rx, ry: s.ry, id: f.id });
      continue;
    }
    const t = trimHooks(f.pts, S);
    const tf = { ...f, pts: t.pts, ...(() => { const a = t.pts[0], z = t.pts[t.pts.length - 1]; let dev = 0; for (const p of t.pts) dev = Math.max(dev, distPtSeg(p, a, z)); return { chord: dist(a, z), dev, len: pathLen(t.pts) }; })() };
    const straight = tf.chord > 0.8 * S && tf.dev <= Math.max(0.07 * tf.chord, 0.15 * S) && tf.len <= 1.12 * tf.chord;
    const base = { arrowEnd: t.endHook, arrowStart: t.startHook, id: f.id };
    if (straight) prims.push({ kind: 'line', pts: [t.pts[0], t.pts[t.pts.length - 1]].map(p => [p[0], p[1]]), ...base });
    else {
      const simp = rdp(t.pts, Math.max(1.2, 0.12 * S));
      // a polyline with sharp corners stays a polyline; a flowing curve is smoothed
      const sharp = simp.slice(1, -1).some((p, i) => angleAt(simp[i], p, simp[i + 2]) < 120);
      prims.push({ kind: sharp ? 'polyline' : 'curve', pts: (sharp ? simp : rdp(t.pts, Math.max(1, 0.06 * S))).map(p => [p[0], p[1]]), ...base });
    }
  }
  for (const h of heads) {
    let best = null, bd = 1.0 * S;
    for (const p of prims) {
      if (!p.pts) continue;
      for (const [q, k] of [[p.pts[p.pts.length - 1], 'arrowEnd'], [p.pts[0], 'arrowStart']]) {
        const d = dist(q, h.tip);
        if (d < bd) { bd = d; best = [p, k]; }
      }
    }
    if (best) best[0][best[1]] = true;
    else prims.push({ kind: 'polyline', pts: h.f.pts.map(p => [p[0], p[1]]), id: h.f.id });
  }
  const labels = labelLines.map(l => ({ ids: l.ids, key: keyOf('F', l.ids), box: l.box }));
  const ids = sortedIds([...fs.map(f => f.id), ...labels.flatMap(l => l.ids)]);
  const box = union([...fs.map(f => f.box), ...labels.map(l => l.box)]);
  return { type: 'sketch', prims, labels, ids, box, key: keyOf('K', ids) };
}

function textUnits(lines, underlines, frames, byId, S) {
  if (!lines.length) return [];
  const out = [];
  const L = lines.map(l => {
    const fs = l.ids.map(id => byId.get(id));
    // writing size of the line and its bullet (a dot or short dash before a gap)
    const size = writingSize(fs.map(f => ({ id: f.id, box: f.box })));
    const sorted = [...fs].sort((a, b) => a.box[0] - b.box[0]);
    let bullet = false;
    if (sorted.length >= 2) {
      const b0 = sorted[0].box, next = sorted[1].box;
      const dot = Math.max(W(b0), H(b0)) <= 0.35 * S;
      const dash = W(b0) <= 1.2 * S && W(b0) >= 0.3 * S && H(b0) <= 0.3 * S;
      const midY = (l.box[1] + l.box[3]) / 2;
      const centred = Math.abs(cen(b0)[1] - midY) <= 0.45 * Math.max(H(l.box), S);
      const gap = next[0] - b0[2];
      if ((dot || dash) && centred && gap >= 0.35 * S) bullet = true;
    }
    const recIds = bullet ? l.ids.filter(id => id !== sorted[0].id) : l.ids;
    const ul = underlines.filter(u => u.box[1] >= l.box[3] - 0.6 * S && u.box[1] <= l.box[3] + 1.2 * S && ovX(u.box, l.box) >= 0.4 * W(l.box));
    const frame = frames.find(fr => inBox(cen(l.box), fr.box));
    return {
      ids: l.ids, recIds, box: bullet ? union(recIds.map(id => byId.get(id).box)) : l.box, fullBox: l.box,
      S: size, bullet, underline: ul.length, ulIds: ul.map(u => u.id), big: size >= 1.45 * S,
      frame: frame ? frame.id : null, key: keyOf('L', recIds),
    };
  }).sort((a, b) => a.fullBox[1] - b.fullBox[1]);
  // "big" is relative to the other lines: a heading is written clearly larger than the text around it
  const typical = G.median(L.map(l => l.S));
  for (const l of L) l.big = L.length > 1 && l.S >= 1.4 * typical && l.S >= 1.3 * S;
  // paragraphs: a blank line's worth of space, a heading, or a change of frame starts a new one
  let cur = null;
  for (const l of L) {
    const heading = l.underline > 0 || l.big;
    const prev = cur && cur.lines[cur.lines.length - 1];
    const gap = prev ? l.fullBox[1] - prev.fullBox[3] : Infinity;
    const brk = !prev || gap > 0.8 * S || heading || prev.heading || l.frame !== prev.frame || ovX(l.fullBox, cur.box) < -2 * S;
    l.heading = heading;
    if (brk) {
      cur = { type: 'text', lines: [], box: l.fullBox.slice() };
      out.push(cur);
    }
    cur.lines.push(l);
    cur.box = union([cur.box, l.fullBox]);
  }
  const minX = Math.min(...L.map(l => l.fullBox[0]));
  for (const u of out) {
    const left = Math.min(...u.lines.map(l => l.fullBox[0]));
    u.lines.forEach(l => { l.indent = Math.max(0, Math.round((l.fullBox[0] - left) / (1.5 * S))); l.margin = Math.round((l.fullBox[0] - minX) / (1.5 * S)); });
    u.ids = sortedIds(u.lines.flatMap(l => [...l.ids, ...l.ulIds]));
    u.frame = u.lines[0].frame;
    if (u.frame != null) { u.ids = sortedIds([...u.ids, u.frame]); u.box = union([u.box, byId.get(u.frame).box]); }
    u.key = keyOf('P', u.ids);
  }
  return out;
}
