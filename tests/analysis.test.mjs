import test from 'node:test';
import assert from 'node:assert/strict';
import { analyze, fitShape, bbox, trimHooks, arrowheadTip } from '../static/js/analysis.js';
import * as P from '../tools/demo_pages.mjs';
import { Pen } from '../tools/synth.mjs';

const only = (units, type) => units.filter(u => u.type === type);

test('text: underlined heading, paragraph, bullets, formula, fraction', () => {
  const { pen } = P.textPage();
  const { units } = analyze(pen.strokes);
  const text = only(units, 'text');
  assert.equal(units.length, text.length, 'everything on this page is text');
  const lines = text.flatMap(u => u.lines);
  assert.ok(lines[0].heading && lines[0].underline === 1, 'the first line is an underlined heading');
  assert.equal(lines.filter(l => l.bullet).length, 3, 'three bullet points');
  const frac = lines[lines.length - 1];
  assert.equal(frac.ids.length >= 6, true, 'numerator, bar and denominator stay one line');
});

test('table: full grid becomes 5 x 3 with the drawn lines', () => {
  const { pen } = P.tablePage();
  const [t] = only(analyze(pen.strokes).units, 'table');
  assert.equal(t.nrow, 5);
  assert.equal(t.ncol, 3);
  assert.deepEqual(t.hlines, [0, 1, 5]);
  assert.deepEqual(t.vlines, [0, 2, 3]);
  assert.equal(t.cells.length, 15);
});

test('table: "+" style without border', () => {
  const { pen } = P.crossTablePage();
  const [t] = only(analyze(pen.strokes).units, 'table');
  assert.equal(t.nrow, 4);
  assert.equal(t.ncol, 2);
  assert.deepEqual(t.hlines, [1]);
  assert.deepEqual(t.vlines, [1]);
});

test('graph: DFA with initial and accepting state, labelled edges and a loop', () => {
  const { pen } = P.automatonPage();
  const { units } = analyze(pen.strokes);
  const [g] = only(units, 'graph');
  assert.ok(g, 'a graph is found');
  assert.equal(units.length, 1, 'labels belong to the graph, not to the text');
  assert.equal(g.nodes.length, 2);
  assert.equal(g.nodes.filter(n => n.accepting).length, 1);
  assert.equal(g.nodes.filter(n => n.initial).length, 1);
  const between = g.edges.filter(e => e.from >= 0 && e.to >= 0 && !e.loop);
  assert.equal(between.length, 2);
  assert.ok(between.every(e => e.dir === '->' && e.label && e.bend !== 0));
  const loop = g.edges.find(e => e.loop);
  assert.ok(loop && loop.label && loop.loopDir === 'above');
  assert.ok(g.nodes.every(n => n.label));
});

test('sketch: axes with arrowheads, a curve and labels', () => {
  const { pen } = P.sketchPage();
  const { units } = analyze(pen.strokes);
  assert.equal(units.length, 1);
  const [k] = units;
  assert.equal(k.type, 'sketch');
  assert.equal(k.prims.filter(p => p.kind === 'line' && p.arrowEnd).length, 2);
  assert.equal(k.prims.filter(p => p.kind === 'curve').length, 1);
  assert.equal(k.labels.length, 2);
});

test('nothing is lost and the band cache is reused', () => {
  for (const seed of [1, 2, 3, 4, 5]) {
    const { strokes } = P.fullPage(seed);
    const cache = new Map();
    const a = analyze(strokes, { cache });
    const seen = new Set(a.units.flatMap(u => u.ids));
    assert.equal(strokes.filter(s => !seen.has(s.id)).length, 0, `seed ${seed}`);
    const b = analyze(strokes, { cache });
    assert.equal(a.units[0], b.units[0], 'second run takes the cached units');
  }
});

test('a moved table is analysed again, its cells keep their keys', () => {
  const { pen } = P.tablePage();
  const cache = new Map();
  const [t] = only(analyze(pen.strokes, { cache }).units, 'table');
  const ids = new Set(t.ids);
  const moved = pen.strokes.map(s => (ids.has(s.id) ? { ...s, pts: s.pts.map(p => [p[0] + 200, p[1], p[2]]), box: undefined } : s));
  const [t2] = only(analyze(moved, { cache }).units, 'table');
  assert.equal(Math.round(t2.box[0] - t.box[0]), 200, 'the box follows the strokes');
  assert.deepEqual(t2.cells.map(c => c.key), t.cells.map(c => c.key), 'readings stay attached');
});

test('shapes: circle, rectangle, diamond', () => {
  const pen = new Pen(3);
  const c = pen.circle(100, 100, 40);
  const r = pen.rect(200, 60, 320, 140);
  const d = pen.add([[400, 60], [460, 100], [400, 140], [340, 100], [400, 61]].flatMap((p, i, a) => (i ? Array.from({ length: 10 }, (_, k) => [a[i - 1][0] + ((p[0] - a[i - 1][0]) * (k + 1)) / 10, a[i - 1][1] + ((p[1] - a[i - 1][1]) * (k + 1)) / 10]) : [p])));
  const fit = s => fitShape({ pts: s.pts, box: bbox(s.pts), size: Math.max(bbox(s.pts)[2] - bbox(s.pts)[0], bbox(s.pts)[3] - bbox(s.pts)[1]) });
  assert.equal(fit(c).kind, 'circle');
  assert.equal(fit(r).kind, 'rect');
  assert.equal(fit(d).kind, 'diamond');
});

test('arrows: a hook in the stroke and a separate head', () => {
  const pen = new Pen(9);
  const hooked = pen.arrow(0, 0, 200, 0, { head: 'hook' });
  const t = trimHooks(hooked.pts, 30);
  assert.ok(t.endHook && !t.startHook);
  assert.ok(Math.abs(t.pts[t.pts.length - 1][0] - 200) < 6, 'the path ends at the tip');
  pen.arrow(0, 100, 200, 100, { head: 'separate' });
  const head = pen.strokes[pen.strokes.length - 1];
  const b = bbox(head.pts);
  const tip = arrowheadTip({ pts: head.pts, box: b, size: Math.max(b[2] - b[0], b[3] - b[1]), len: 40 }, 30);
  assert.ok(tip && Math.abs(tip[0] - 200) < 3);
});
