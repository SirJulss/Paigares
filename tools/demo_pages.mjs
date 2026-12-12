// Sample pages of synthetic handwriting: what a lecture page in a CS course might hold.
// Used by the tests and to build the example notebook (node tools/make_example.mjs).
// The writing is German by default (the tests and tools/e2e.mjs read German notes); lang 'en' writes
// the same page in English, for the example notebook.
import { Pen, textWidth } from './synth.mjs';

const T = { font: 'scripts', scale: 2.2 };
const M = { font: 'futural', scale: 1.5 };

// The words of the text page (the Hershey fonts have no umlauts, so German is written with ae, ue).
const WORDS = {
  de: { heading: 'Endliche Automaten', lines: ['Ein DFA ist ein 5-Tupel aus', 'Zustaenden und Uebergaengen.'], items: ['endliche Menge Q', 'Alphabet', 'Startzustand'] },
  en: { heading: 'Finite automata', lines: ['Every DFA is a 5-tuple of', 'states, symbols and transitions.'], items: ['finite set Q', 'alphabet', 'start state q'] },
};

// Heading with an underline, a paragraph, a bullet list, a formula on its own line, a fraction.
export function textPage(pen = new Pen(1), y = 40, lang = 'de') {
  const w = WORDS[lang] || WORDS.de;
  const x = 60;
  const end = pen.text(w.heading, x, y, { ...T, scale: 3 });
  pen.line(x - 4, y + 70, end + 6, y + 71);
  y += 110;
  pen.text(w.lines[0], x, y, T);
  y += 58;
  pen.text(w.lines[1], x, y, T);
  y += 80;
  for (const item of w.items) {
    pen.dot(x + 12, y + 34);
    pen.text(item, x + 40, y, T);
    y += 58;
  }
  y += 40;
  pen.text('d(q,a) = p', x + 160, y, M);
  y += 90;
  // a fraction: numerator, bar, denominator, then "= 1/2"
  pen.text('n+1', x + 182, y, M);
  pen.line(x + 170, y + 44, x + 260, y + 44, { wobble: 0.4 });
  pen.text('2n', x + 192, y + 52, M);
  return { pen, y: y + 120 };
}

// A truth table drawn as a grid: header row, a line under it, two columns of inputs and one output
// set off by a vertical line, outer border.
export function tablePage(pen = new Pen(2), y = 40) {
  const x0 = 120, cw = 90, rh = 56, rows = [['a', 'b', 'y'], ['0', '0', '0'], ['0', '1', '1'], ['1', '0', '1'], ['1', '1', '0']];
  const x1 = x0 + 3 * cw, y1 = y + rows.length * rh;
  pen.line(x0, y, x1, y);
  pen.line(x0, y + rh, x1, y + rh);
  pen.line(x0, y1, x1, y1);
  pen.line(x0, y, x0, y1);
  pen.line(x0 + 2 * cw, y, x0 + 2 * cw, y1);
  pen.line(x1, y, x1, y1);
  rows.forEach((r, i) => r.forEach((c, j) => {
    const s = i === 0 ? T : M;
    pen.text(c, x0 + j * cw + cw / 2 - textWidth(c, s) / 2, y + i * rh + (i === 0 ? 4 : 10), s);
  }));
  return { pen, y: y1 + 60 };
}

// The "+" style: no border, one line under the header, one line between input and output.
export function crossTablePage(pen = new Pen(3), y = 40) {
  const x0 = 140, cw = 110, rh = 52, rows = [['n', 'T(n)'], ['1', '1'], ['2', '3'], ['4', '7']];
  rows.forEach((r, i) => r.forEach((c, j) => pen.text(c, x0 + j * cw + 20, y + i * rh + 6, M)));
  pen.line(x0, y + rh - 2, x0 + 2 * cw, y + rh - 2);
  pen.line(x0 + cw - 8, y, x0 + cw - 8, y + rows.length * rh);
  return { pen, y: y + rows.length * rh + 60 };
}

// A DFA: q0 (initial) --a--> q1 (accepting), q1 --b--> q0 (bent back), loop b on q0.
export function automatonPage(pen = new Pen(4), y = 40) {
  const r = 38, c0 = [220, y + 150], c1 = [480, y + 150];
  pen.circle(...c0, r);
  pen.circle(...c1, r);
  pen.circle(...c1, r - 8);
  pen.text('q0', c0[0] - 18, c0[1] - 14, M);
  pen.text('q1', c1[0] - 18, c1[1] - 14, M);
  pen.arrow(c0[0] + r + 2, c0[1] - 12, c1[0] - r - 2, c1[1] - 12, { bend: -30 });
  pen.text('a', 340, c0[1] - 78, T);
  pen.arrow(c1[0] - r + 4, c1[1] + 22, c0[0] + r - 4, c0[1] + 22, { bend: -30, head: 'separate' });
  pen.text('b', 340, c0[1] + 58, T);
  pen.loop(...c0, r, 'above');
  pen.text('b', c0[0] - 8, c0[1] - 150, T);
  pen.arrow(c0[0] - r - 90, c0[1], c0[0] - r - 2, c0[1]);
  return { pen, y: y + 280 };
}

// A plot: two axes with arrowheads, a parabola, axis labels.
export function sketchPage(pen = new Pen(5), y = 40) {
  const ox = 160, oy = y + 260;
  pen.arrow(ox, oy, ox + 320, oy, { head: 'separate' });
  pen.arrow(ox, oy, ox, oy - 240, { head: 'separate' });
  pen.curve(x => oy - ((x - ox) / 18) ** 2, ox + 4, ox + 260);
  pen.text('x', ox + 330, oy - 10, M);
  pen.text('y', ox - 30, oy - 250, M);
  return { pen, y: oy + 60 };
}

// All of it on one page, one below the other.
export function fullPage(seed = 7, lang = 'de') {
  const pen = new Pen(seed);
  let { y } = textPage(pen, 40, lang);
  ({ y } = tablePage(pen, y + 20));
  ({ y } = automatonPage(pen, y + 20));
  ({ y } = sketchPage(pen, y + 20));
  ({ y } = crossTablePage(pen, y + 20));
  return { strokes: pen.strokes, height: y };
}
