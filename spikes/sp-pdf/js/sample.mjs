// Draws the seeded random sample of 200 KaTeX-accepted formulas for the contact sheet.
// Usage: node sample.mjs <sp-pdf dir> [n=200] [seed=20261213]
import fs from 'node:fs';
import path from 'node:path';
const root = process.argv[2];
const n = Number(process.argv[3] || 200);
let seed = Number(process.argv[4] || 20261213) >>> 0;
const rand = () => { // mulberry32
  seed = (seed + 0x6D2B79F5) >>> 0;
  let t = seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const recs = fs.readFileSync(path.join(root, 'corpus/corpus.jsonl'), 'utf8').trim().split('\n').map(JSON.parse).filter((r) => r.katex_ok);
const idx = recs.map((_, i) => i);
for (let i = idx.length - 1; i > 0; i--) { const j = Math.floor(rand() * (i + 1)); [idx[i], idx[j]] = [idx[j], idx[i]]; }
const sample = idx.slice(0, n).sort((a, b) => a - b).map((i) => recs[i].id);
fs.writeFileSync(path.join(root, 'out', 'sample_ids.json'), JSON.stringify(sample, null, 0));
const byPart = {};
for (const id of sample) { const p = id.split(':')[0]; byPart[p] = (byPart[p] || 0) + 1; }
console.log(`sample of ${sample.length} from ${recs.length} KaTeX-accepted formulas`, byPart);
