// Print a demo page and what analyze() makes of it, as JSON (for tools/render_debug.py).
import { analyze } from '../static/js/analysis.js';
import * as pages from './demo_pages.mjs';

const which = process.argv[2] || 'fullPage';
const made = pages[which]();
const strokes = made.strokes || made.pen.strokes;
const { S, units } = analyze(strokes);
const info = u => {
  if (u.type === 'text') return u.lines.map(l => (l.heading ? 'H' : '') + (l.bullet ? '*' : '') + l.recIds.length).join(',');
  if (u.type === 'table') return `${u.nrow}x${u.ncol} h${u.hlines} v${u.vlines}`;
  if (u.type === 'graph') return `${u.nodes.length}n ${u.edges.map(e => `${e.from}${e.dir}${e.to}${e.loop ? 'L' : ''}${e.label ? '*' : ''}`).join(' ')}`;
  if (u.type === 'sketch') return u.prims.map(p => p.kind + (p.arrowEnd ? '>' : '') + (p.arrowStart ? '<' : '')).join(',') + ` L${u.labels.length}`;
  return '';
};
process.stderr.write(`S=${S}\n` + units.map(u => `${u.type} ${info(u)}`).join('\n') + '\n');
console.log(JSON.stringify({ strokes, units: units.map(u => ({ type: u.type, box: u.box, info: info(u) })) }));
