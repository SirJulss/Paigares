// Dump the pieces of a demo page with their strokes and image frames, for tools/render_pieces.py.
//   node tools/pieces.mjs [seed] > pieces.json
import { analyze } from '../static/js/analysis.js';
import { frame, inkBox, textSize } from '../static/js/raster.js';
import * as P from './demo_pages.mjs';

const seed = Number(process.argv[2] || 7);
const { strokes } = P.fullPage(seed);
const byId = new Map(strokes.map(s => [s.id, s]));
const { units, pieces } = analyze(strokes);
const out = pieces.map(p => {
  const st = p.ids.map(id => byId.get(id));
  const box = inkBox(st);
  return {
    key: p.key, kind: p.kind, unit: p.unit, S: p.S,
    strokes: st.map(s => s.pts.map(q => [Math.round(q[0] * 10) / 10, Math.round(q[1] * 10) / 10])),
    frames: { text: frame(box, textSize(box, p.S), 'text'), math: frame(box, p.S, 'math') },
  };
});
process.stdout.write(JSON.stringify({ seed, units: units.map(u => ({ key: u.key, type: u.type })), pieces: out }));
