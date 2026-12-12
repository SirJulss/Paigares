// Re-exports the board geometry of Mathboard (MIT, github.com/mrcal17/mathboard), kept unmodified in
// vendor/mathboard-geom.js: writing size, the expression grouping rules, scratch-out and lasso tests.
// That file is a classic script that registers globalThis.mathboardBoard.geom; importing it for its
// side effect works the same in the browser and in node.
import './vendor/mathboard-geom.js';

export const geom = globalThis.mathboardBoard.geom;
