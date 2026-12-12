import test from 'node:test';
import assert from 'node:assert/strict';
import { ID_STEP, canon, mergeNotebook, mergePage, nextStrokeId } from '../static/js/merge.js';

const st = (id, color = 'red') => ({ id, pts: [[1, 2, 0.5]], color });
const page = (id, strokes, more = {}) => ({ id, paper: 'grid', strokes, results: {}, overrides: {}, ...more });

test('stroke ids end in the device number and follow the highest sequence', () => {
  assert.equal(nextStrokeId([page('p1', [st(5), st(3 * ID_STEP + 2)])], 1), 4 * ID_STEP + 1);
  assert.equal(nextStrokeId([], 0), ID_STEP);
});

test('canon ignores key order', () => {
  assert.equal(canon({ b: 1, a: [{ y: 2, x: 1 }] }), canon({ a: [{ x: 1, y: 2 }], b: 1 }));
  assert.notEqual(canon({ a: 1 }), canon({ a: 2 }));
});

test('page merge keeps strokes from both sides', () => {
  const base = page('p1', [st(1), st(2), st(3)]);
  const mine = page('p1', [st(1), st(3, 'blue'), st(1025)]); // erased 2, recoloured 3, drew 1025
  const theirs = page('p1', [st(1, 'green'), st(2), st(3), st(1026)], { paper: 'dots', results: { k: { latex: 'x' } } });
  const out = mergePage(base, mine, theirs);
  assert.deepEqual(out.strokes.map(s => [s.id, s.color]), [[1, 'green'], [3, 'blue'], [1025, 'red'], [1026, 'red']]);
  assert.equal(out.paper, 'dots');
  assert.deepEqual(out.results, { k: { latex: 'x' } });
  assert.equal(mergePage(base, mine, null), mine, 'deleted there, changed here: it stays');
});

test('notebook merge: pages, order and settings', () => {
  const p1 = page('p1', [st(1)]), p2 = page('p2', [st(2)]), p3 = page('p3', [st(3)]);
  const base = { title: 'T', settings: { lang: 'en', format: 'a4' }, order: ['p1', 'p2', 'p3'], pages: new Map([[p1.id, p1], [p2.id, p2], [p3.id, p3]]) };
  // here: drew on p1, deleted p3, added p5, changed the language
  const mine = {
    title: 'T', settings: { lang: 'de', format: 'a4' }, order: ['p1', 'p2', 'p5'],
    pages: new Map([['p1', page('p1', [st(1), st(1025)])], ['p5', page('p5', [])]]),
  };
  // there: drew on p1, deleted p2, added p4, renamed, changed the format
  const theirs = {
    title: 'Theory', settings: { lang: 'en', format: 'a5' },
    pages: [page('p1', [st(1), st(1026)]), p3, page('p4', [])],
  };
  const m = mergeNotebook(base, mine, theirs);
  assert.deepEqual(m.pages.map(p => p.id), ['p1', 'p5', 'p4']);
  assert.deepEqual(m.pages[0].strokes.map(s => s.id), [1, 1025, 1026]);
  assert.equal(m.title, 'Theory');
  assert.deepEqual(m.settings, { lang: 'de', format: 'a5' });
  assert.deepEqual([...m.changed].sort(), ['p1', 'p5']);
  assert.ok(m.metaChanged);
  // nothing changed here: theirs as it is
  const none = mergeNotebook(base, { ...base, pages: new Map() }, theirs);
  assert.deepEqual(none.pages, theirs.pages);
  assert.equal(none.changed.size, 0);
  assert.ok(!none.metaChanged);
});
