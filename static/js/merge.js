// Bringing this window's unsaved changes onto a newer version of the notebook (saved by another
// window or arriving from another device), the way the sync server merges: the changes made here
// since the last load or save win, everything else comes from the newer version. Strokes, results
// and overrides merge one by one, by id or key.

// Stroke ids are sequence × ID_STEP + device number, so devices never pick the same id.
export const ID_STEP = 1024;

/** The id the next stroke gets on device `dev`: the sequence after the highest in `pages`. */
export function nextStrokeId(pages, dev = 0) {
  let top = 0;
  for (const pg of pages) for (const st of pg.strokes || []) if (Number.isFinite(st.id)) top = Math.max(top, Math.floor(st.id / ID_STEP));
  return (top + 1) * ID_STEP + dev;
}

/** JSON with keys sorted, to compare values whatever order their keys came in. */
export function canon(v) {
  if (Array.isArray(v)) return '[' + v.map(canon).join(',') + ']';
  if (v && typeof v === 'object') return '{' + Object.keys(v).filter(k => v[k] !== undefined).sort().map(k => JSON.stringify(k) + ':' + canon(v[k])).join(',') + '}';
  return JSON.stringify(v ?? null);
}
const same = (a, b) => canon(a) === canon(b);

function mergeMap(base = {}, mine = {}, theirs = {}) {
  const out = { ...theirs };
  for (const k of new Set([...Object.keys(base), ...Object.keys(mine)])) {
    if (same(base[k], mine[k])) continue;
    if (k in mine) out[k] = mine[k]; else delete out[k];
  }
  return out;
}

const DERIVED = new Set(['index']); // recomputed on the next save

/** Page `mine` was `base` when loaded; `theirs` is the newer saved version (null if deleted there). */
export function mergePage(base, mine, theirs) {
  if (!theirs) return mine; // deleted elsewhere but changed here: it comes back
  base ||= {};
  const out = { ...theirs };
  for (const k of new Set([...Object.keys(base), ...Object.keys(mine)])) {
    if (k === 'strokes' || k === 'results' || k === 'overrides' || DERIVED.has(k) || same(base[k], mine[k])) continue;
    if (k in mine) out[k] = mine[k]; else delete out[k];
  }
  out.results = mergeMap(base.results, mine.results, theirs.results);
  out.overrides = mergeMap(base.overrides, mine.overrides, theirs.overrides);
  const byId = list => new Map((list || []).map(st => [st.id, st]));
  const b = byId(base.strokes), m = byId(mine.strokes), strokes = byId(theirs.strokes);
  for (const id of new Set([...b.keys(), ...m.keys()])) {
    if (same(b.get(id), m.get(id))) continue;
    if (m.has(id)) strokes.set(id, m.get(id)); else strokes.delete(id);
  }
  out.strokes = [...strokes.values()].sort((x, y) => x.id - y.id);
  return out;
}

/**
 * base: {title, settings, order, pages: Map id -> page} as last loaded or saved;
 * mine: {title, settings, order, pages: Map id -> page} with the pages changed here since;
 * theirs: the notebook as the server has it now ({title, settings, pages: [...]}).
 * -> {title, settings, pages: [...], changed: Set of page ids that differ from theirs, metaChanged}
 */
export function mergeNotebook(base, mine, theirs) {
  const theirPages = new Map(theirs.pages.map(p => [p.id, p]));
  const title = mine.title !== base.title ? mine.title : theirs.title;
  const settings = mergeMap(base.settings, mine.settings, theirs.settings);
  const inBase = new Set(base.order), inMine = new Set(mine.order);
  const live = id => inMine.has(id) && (mine.pages.has(id) || !inBase.has(id) || theirPages.has(id))
    || (!inMine.has(id) && !inBase.has(id) && theirPages.has(id));
  const order = [];
  const add = id => { if (live(id) && !order.includes(id)) order.push(id); };
  const theirOrder = theirs.pages.map(p => p.id);
  if (same(mine.order, base.order)) { theirOrder.forEach(add); mine.order.forEach(add); } else { mine.order.forEach(add); theirOrder.forEach(add); }
  const changed = new Set();
  const pages = order.map(id => {
    const t = theirPages.get(id) || null;
    if (!mine.pages.has(id)) return t || base.pages.get(id);
    const p = mergePage(base.pages.get(id), mine.pages.get(id), t);
    if (!t || !same(p, t)) changed.add(id);
    return p;
  });
  const metaChanged = title !== theirs.title || !same(settings, theirs.settings) || !same(order, theirOrder);
  return { title, settings, pages, changed, metaChanged };
}
