// Kladde: write by hand, get LaTeX. Ties the sheet, the analysis, the reader and the preview together.
import { analyze } from './analysis.js';
import { buildDocument, esc } from './latex.js';
import { Sheet } from './sheet.js';
import { Reader } from './reader.js';
import { Preview, Editor } from './preview.js';

const $ = s => document.querySelector(s);
const $$ = s => [...document.querySelectorAll(s)];

async function api(method, path, body) {
  const r = await fetch(path, {
    method,
    headers: body !== undefined ? { 'Content-Type': 'application/json' } : {},
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw Object.assign(new Error(data.error || `Fehler ${r.status}`), { status: r.status, data });
  return data;
}

function toast(msg, ms = 3500) {
  const t = $('#toast');
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.hidden = true), ms);
}

// ------------------------------------------------------------------ preferences (this computer)
const PREFS_KEY = 'kladde.prefs';
const prefs = { fingerDraws: false, paper: 'kaestchen', showPreview: true, split: 0.56, tool: 'pen', ...JSON.parse(localStorage.getItem(PREFS_KEY) || '{}') };
const savePrefs = () => localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));

// ------------------------------------------------------------------ state
const S = {
  nb: null, slug: null, rev: 0, pageIx: 0,
  pageCache: new Map(), // page id -> { cache, ver, res }
  unitPage: new Map(), // unit key -> page
  doc: null, sel: null, selBox: null,
  dirty: false, saving: false, again: false, saveTimer: 0,
  pdfFor: null, tab: 'preview', frame: 0, statusFrame: 0,
  models: null,
};
const page = () => S.nb.pages[S.pageIx];

// ------------------------------------------------------------------ math in the preview (KaTeX)
const mcache = new Map();
function math(m, display) {
  const px = !!S.nb?.settings?.pixel;
  const k = (display ? 'D' : 'I') + (px ? 'P' : '') + m;
  let h = mcache.get(k);
  if (h == null) {
    try {
      h = window.katex.renderToString(m, { displayMode: display, throwOnError: false, strict: 'ignore', output: px ? 'mathml' : 'html', trust: false });
    } catch {
      h = `<code class="err">${esc(m)}</code>`;
    }
    if (mcache.size > 4000) mcache.clear();
    mcache.set(k, h);
  }
  return h;
}

// ------------------------------------------------------------------ analysis and building
function analysisOf(pg) {
  let pc = S.pageCache.get(pg.id);
  if (!pc) S.pageCache.set(pg.id, (pc = { cache: new Map(), ver: -1, res: null }));
  if (pc.ver !== (pg._ver || 0) || !pc.res) {
    if (pc.cache.size > 600) pc.cache.clear();
    pc.res = analyze(pg.strokes.filter(s => s.tool !== 'pencil'), { cache: pc.cache });
    pc.ver = pg._ver || 0;
  }
  return pc.res;
}
const area = b => Math.max(1, (b[2] - b[0]) * (b[3] - b[1]));
const overlap = (a, b) => Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1])) / Math.min(area(a), area(b));
// "this is code / a formula / a freehand drawing" sticks to the place it was said for, not to the exact strokes
function typesFor(pg, units) {
  const m = new Map();
  for (const u of units) {
    const e = (pg.unitTypes || []).find(t => overlap(t.area, u.box) >= 0.5);
    if (e) m.set(u.key, e.as);
  }
  return m;
}
const rkeyOf = (piece, as) => (as === 'code' ? 'code:' : '') + piece.key;

function build() {
  const units = [], results = {}, overrides = {}, unitTypes = {}, strokes = new Map();
  const jobs = [];
  S.unitPage.clear();
  const cur = page();
  for (const pg of S.nb.pages) {
    const res = analysisOf(pg);
    const types = typesFor(pg, res.units);
    pg._types = types;
    const byId = new Map(pg.strokes.map(s => [s.id, s]));
    for (const u of res.units) { units.push(u); S.unitPage.set(u.key, pg); }
    for (const [k, v] of types) unitTypes[k] = v;
    Object.assign(overrides, pg.overrides || {});
    for (const st of pg.strokes) strokes.set(st.id, st);
    for (const p of res.pieces) {
      const as = types.get(p.unit);
      if (as === 'ink' || (pg.overrides || {})[p.unit] != null) continue;
      const rk = rkeyOf(p, as);
      const r = pg.results[rk];
      if (r) { results[p.key] = r; continue; }
      const st = p.ids.map(id => byId.get(id)).filter(Boolean);
      if (!st.length) continue;
      jobs.push({ rkey: rk, kind: as === 'code' ? 'code' : p.kind, strokes: st, S: p.S, newest: Math.max(...st.map(s => s.t || 0)), prio: pg === cur ? 1 : 0, page: pg.id, unit: p.unit });
    }
  }
  const set = S.nb.settings || {};
  S.doc = buildDocument(units, results, { ...set, title: S.nb.title, overrides, unitTypes, strokes, math });
  return jobs;
}

// ------------------------------------------------------------------ refresh: after every change
function schedule() {
  if (S.frame) return;
  S.frame = requestAnimationFrame(() => { S.frame = 0; refresh(); });
}
function refresh() {
  if (!S.nb) return;
  const jobs = build();
  const pg = page();
  const res = analysisOf(pg);
  // keep the selection on the same place when its strokes changed
  if (S.sel && !res.units.some(u => u.key === S.sel)) {
    const near = S.selBox && res.units.find(u => overlap(u.box, S.selBox) >= 0.5);
    select(near ? near.key : null, null);
  }
  const mine = S.doc.units.filter(u => S.unitPage.get(u.key) === pg);
  preview.render(mine, { empty: EMPTY_PAGE });
  reader.lang = S.nb.settings?.lang || 'de';
  reader.sync(jobs); // calls back into refreshStatus
  if (S.tab === 'tex') showTex();
  updatePageBar();
}
function unitStatus(pg) {
  const res = analysisOf(pg), m = new Map();
  for (const u of res.units) m.set(u.key, 'done');
  for (const p of res.pieces) {
    const st = reader.state(rkeyOf(p, pg._types?.get(p.unit)));
    const cur = m.get(p.unit);
    if (st === 'error') m.set(p.unit, 'error');
    else if ((st === 'reading' || st === 'queued') && cur !== 'error') m.set(p.unit, 'reading');
  }
  return m;
}
function refreshStatus() {
  if (S.statusFrame) return;
  S.statusFrame = requestAnimationFrame(() => {
    S.statusFrame = 0;
    if (!S.nb) return;
    const pg = page(), res = analysisOf(pg);
    sheet.setUnits(res.units, unitStatus(pg), pg._types);
    if (S.sel) {
      const ctx = editorCtx(S.sel);
      if (ctx) editor.update(ctx);
    }
    showModelStatus();
  });
}

// ------------------------------------------------------------------ selection and the editor
function select(key, from) {
  S.sel = key;
  const pg = page();
  const u = key && analysisOf(pg).units.find(u => u.key === key);
  S.selBox = u ? u.box : null;
  sheet.setSelectedUnit(key, from === 'preview');
  preview.setSelected(key, from === 'sheet');
  if (!key || !u) return editor.close();
  if (S.tab !== 'preview') setTab('preview');
  if (!prefs.showPreview) togglePreview(true);
  editor.open(editorCtx(key));
}
function editorCtx(key) {
  const pg = page(), res = analysisOf(pg);
  const u = res.units.find(u => u.key === key);
  if (!u) return null;
  const as = pg._types?.get(key) || null;
  const byId = new Map(pg.strokes.map(s => [s.id, s]));
  const pieces = as === 'ink' ? [] : res.pieces.filter(p => p.unit === key).map(p => {
    const rk = rkeyOf(p, as);
    const st = p.ids.map(id => byId.get(id)).filter(Boolean);
    return {
      job: { rkey: rk, kind: as === 'code' ? 'code' : p.kind, strokes: st, S: p.S, newest: 0, page: pg.id, unit: key },
      result: pg.results[rk], state: reader.state(rk), error: reader.errors.get(rk),
    };
  });
  const built = S.doc.units.find(x => x.key === key) || { latex: '', html: '' };
  return { unit: u, built, pieces, as, override: (pg.overrides || {})[key] ?? null };
}

// ------------------------------------------------------------------ saving
function changed(analysisToo = true) {
  if (analysisToo) page()._ver = (page()._ver || 0) + 1;
  S.dirty = true;
  setSaveState('…');
  clearTimeout(S.saveTimer);
  S.saveTimer = setTimeout(save, 1200);
  schedule();
}
function serialize() {
  // drop readings nothing refers to any more, beyond a few hundred kept for undo
  for (const pg of S.nb.pages) {
    const live = new Set(analysisOf(pg).pieces.flatMap(p => [p.key, 'code:' + p.key]));
    const dead = Object.entries(pg.results).filter(([k]) => !live.has(k)).sort((a, b) => (b[1].at || 0) - (a[1].at || 0));
    for (const [k] of dead.slice(300)) delete pg.results[k];
  }
  return JSON.parse(JSON.stringify(S.nb, (k, v) => (k === 'box' || k.startsWith('_') ? undefined : v)));
}
async function save() {
  if (!S.nb) return;
  if (S.saving) { S.again = true; return; }
  clearTimeout(S.saveTimer);
  S.saving = true;
  S.dirty = false;
  if (S.frame) { cancelAnimationFrame(S.frame); S.frame = 0; refresh(); }
  const slug = S.slug;
  try {
    const r = await api('PUT', `/api/notebooks/${slug}`, { notebook: serialize(), rev: S.rev, tex: S.doc.tex });
    if (slug === S.slug) S.rev = r.rev;
    setSaveState(S.dirty ? '…' : 'gespeichert');
  } catch (e) {
    if (e.status === 409) {
      setSaveState('Konflikt');
      if (confirm('Dieses Notizbuch wurde in einem anderen Fenster geändert. Die andere Fassung laden? (Abbrechen: diese hier behalten und überschreiben)')) {
        S.saving = false;
        return openNotebook(slug, S.pageIx);
      }
      S.rev = e.data.rev;
      S.dirty = true;
    } else {
      setSaveState('nicht gespeichert');
      toast('Speichern fehlgeschlagen: ' + e.message);
      S.dirty = true;
    }
    setTimeout(() => S.dirty && save(), 4000);
  } finally {
    S.saving = false;
    if (S.again) { S.again = false; save(); }
  }
}
function setSaveState(t) { $('#savestate').textContent = t; }
document.addEventListener('visibilitychange', () => { if (document.hidden && S.dirty) save(); });
window.addEventListener('beforeunload', e => { if (S.dirty || S.saving) { save(); e.preventDefault(); } });

// ------------------------------------------------------------------ the sheet, the reader, the preview
const sheet = new Sheet($('#sheet'), {
  change: () => changed(true),
  select: key => select(key, 'sheet'),
  pen: down => reader.setHold(down),
  nextId: () => (S.nb.nextId = (S.nb.nextId || 1) + 1) - 1,
});
const reader = new Reader({
  onResult(rkey, data, job) {
    const pg = S.nb?.pages.find(p => p.id === job.page);
    if (!pg) return;
    pg.results[rkey] = { latex: data.latex, model: data.model, at: Date.now() };
    changed(false);
  },
  onState: refreshStatus,
});
const preview = new Preview($('#preview'), { select: key => select(key, 'preview') });
const editor = new Editor($('#editor'), {
  edit(rkey, latex) {
    page().results[rkey] = { latex, model: 'hand', at: Date.now(), edited: true };
    changed(false);
  },
  reread(job, mode) { reader.retry({ ...job, strokes: job.strokes }, mode); },
  setType(u, as) {
    const pg = page();
    pg.unitTypes = (pg.unitTypes || []).filter(t => overlap(t.area, u.box) < 0.5);
    if (as) pg.unitTypes.push({ area: u.box.map(v => Math.round(v)), as });
    changed(false);
    refresh();
    editor.open(editorCtx(u.key));
  },
  setOverride(u, latex) {
    const pg = page();
    pg.overrides ||= {};
    if (latex == null || !latex.trim()) delete pg.overrides[u.key];
    else pg.overrides[u.key] = latex;
    changed(false);
    refresh();
    editor.open(editorCtx(u.key));
  },
  close: () => select(null, null),
});

const EMPTY_PAGE = `<div class="hint">
  <p><b>Schreib einfach los.</b> Was du schreibst, erscheint hier als LaTeX, sobald du kurz absetzt.</p>
  <ul>
    <li><b>Überschrift:</b> unterstreichen oder größer schreiben, „2.1“ davor macht einen Unterabschnitt</li>
    <li><b>Aufzählung:</b> Punkt oder Strich am Zeilenanfang, „1.“ oder „a)“ für nummeriert</li>
    <li><b>Definition, Satz, Lemma, Beweis, Bsp.:</b> als erstes Wort der Zeile</li>
    <li><b>Tabelle:</b> Linien ziehen, mit oder ohne Rahmen</li>
    <li><b>Automat:</b> Kreise, Pfeile, Doppelkreis für Endzustand, Pfeil von außen für den Start</li>
    <li><b>Kasten</b> um einen Merksatz, <b>Durchkritzeln</b> löscht, <b>Bleistift</b> wird nicht übernommen</li>
  </ul></div>`;

// ------------------------------------------------------------------ the notebook view
async function openNotebook(slug, pageIx = 0) {
  if (S.dirty && S.slug && S.slug !== slug) await save();
  let nb;
  try {
    nb = await api('GET', `/api/notebooks/${slug}`);
  } catch (e) {
    toast('Notizbuch nicht gefunden');
    location.hash = '#/';
    return;
  }
  S.slug = slug;
  S.rev = nb.rev;
  delete nb.slug;
  nb.settings = { lang: 'de', tableStyle: 'booktabs', pixel: false, ...(nb.settings || {}) };
  for (const pg of nb.pages) {
    pg.results ||= {};
    pg.overrides ||= {};
    if (!Array.isArray(pg.unitTypes)) pg.unitTypes = [];
    if (!Array.isArray(pg.strokes)) pg.strokes = [];
  }
  if (!nb.nextId) nb.nextId = 1 + Math.max(0, ...nb.pages.flatMap(p => p.strokes.map(s => s.id)));
  S.nb = nb;
  S.pageCache.clear();
  S.pdfFor = null;
  S.sel = null;
  S.pageIx = Math.min(pageIx, nb.pages.length - 1);
  showView('book');
  $('#title').textContent = nb.title;
  document.title = `${nb.title} – Kladde`;
  applySettings();
  sheet.setPage(page());
  editor.close();
  setSaveState('');
  refresh();
}
function goPage(i) {
  if (!S.nb || i < 0 || i >= S.nb.pages.length) return;
  S.pageIx = i;
  select(null, null);
  sheet.setPage(page());
  refresh();
}
function addPage() {
  const id = 'p' + Date.now().toString(36);
  S.nb.pages.splice(S.pageIx + 1, 0, { id, title: '', strokes: [], results: {}, overrides: {}, unitTypes: [] });
  changed(false);
  goPage(S.pageIx + 1);
}
function deletePage() {
  if (S.nb.pages.length <= 1) return toast('Die letzte Seite bleibt.');
  if (page().strokes.length && !confirm('Diese Seite mit allem darauf löschen?')) return;
  S.nb.pages.splice(S.pageIx, 1);
  changed(false);
  goPage(Math.max(0, S.pageIx - 1));
}
function updatePageBar() {
  $('#pglabel').textContent = `Seite ${S.pageIx + 1} / ${S.nb.pages.length}`;
  $('#pgprev').disabled = S.pageIx === 0;
  $('#pgnext').disabled = S.pageIx === S.nb.pages.length - 1;
  $('#undo').disabled = !sheet.undoStack.length;
  $('#redo').disabled = !sheet.redoStack.length;
}

$('#title').addEventListener('input', () => {
  S.nb.title = $('#title').textContent.trim() || 'Notizen';
  document.title = `${S.nb.title} – Kladde`;
  changed(false);
});
$('#title').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); } });
$('#back').addEventListener('click', () => (location.hash = '#/'));
$('#pgprev').addEventListener('click', () => goPage(S.pageIx - 1));
$('#pgnext').addEventListener('click', () => goPage(S.pageIx + 1));
$('#pgadd').addEventListener('click', addPage);
$('#undo').addEventListener('click', () => sheet.undo());
$('#redo').addEventListener('click', () => sheet.redo());
for (const b of $$('[data-tool]')) b.addEventListener('click', () => setTool(b.dataset.tool));
function setTool(t) {
  prefs.tool = t;
  savePrefs();
  sheet.setTool(t);
  for (const b of $$('[data-tool]')) b.classList.toggle('on', b.dataset.tool === t);
}

// ------------------------------------------------------------------ side panel: preview, LaTeX, PDF
for (const b of $$('.tabs [data-tab]')) b.addEventListener('click', () => setTab(b.dataset.tab));
function setTab(t) {
  S.tab = t;
  for (const b of $$('.tabs [data-tab]')) b.classList.toggle('on', b.dataset.tab === t);
  for (const d of $$('.tab')) d.hidden = d.dataset.tab !== t;
  if (t !== 'preview') editor.close();
  if (t === 'tex') showTex();
  if (t === 'pdf' && S.pdfFor !== S.doc?.tex) makePdf();
}
function showTex() {
  const tex = S.doc?.tex || '';
  $('#texsrc').innerHTML = esc(tex)
    .replace(/(^|[^\\])(%[^\n]*)/g, '$1<span class="c">$2</span>')
    .replace(/(\\[A-Za-z]+\*?)/g, '<span class="k">$1</span>')
    .replace(/(\$[^$\n]+\$)/g, '<span class="m">$1</span>');
}
$('#copyTex').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(S.doc.tex);
    toast('LaTeX in die Zwischenablage kopiert');
  } catch {
    toast('Kopieren ging nicht – im Reiter „LaTeX“ markieren und kopieren');
  }
});
$('#openDir').addEventListener('click', async () => {
  await save();
  const r = await api('POST', `/api/notebooks/${S.slug}/open`, {}).catch(e => toast(e.message));
  if (r) toast('Ordner: ' + r.path);
});
$('#makePdf').addEventListener('click', makePdf);
async function makePdf() {
  if (!S.nb) return;
  const tex = S.doc.tex;
  $('#pdfstate').textContent = S.nb.settings.pixel ? 'LuaLaTeX läuft (Pixel-Schrift) …' : 'LaTeX läuft …';
  $('#makePdf').disabled = true;
  $('#pdflog').hidden = true;
  try {
    await save();
    const r = await api('POST', `/api/notebooks/${S.slug}/pdf`, { tex });
    S.pdfFor = tex;
    $('#pdfstate').textContent = `fertig (${r.engine})`;
    $('#pdfframe').src = `/api/notebooks/${S.slug}/pdf?t=${Date.now()}`;
    $('#pdfframe').hidden = false;
  } catch (e) {
    $('#pdfstate').textContent = 'LaTeX-Fehler';
    $('#pdflog').hidden = false;
    $('#pdflog').textContent = e.data?.log || e.message;
    $('#pdfframe').hidden = true;
  } finally {
    $('#makePdf').disabled = false;
  }
}

// split view, preview on/off
function togglePreview(on = !prefs.showPreview) {
  prefs.showPreview = on;
  savePrefs();
  document.body.classList.toggle('nopreview', !on);
  $('#togglePreview').classList.toggle('on', on);
  sheet.resize();
}
$('#togglePreview').addEventListener('click', () => togglePreview());
{
  const dv = $('#divider');
  let drag = null;
  dv.addEventListener('pointerdown', e => { drag = e.pointerId; dv.setPointerCapture(e.pointerId); document.body.classList.add('dragging'); });
  dv.addEventListener('pointermove', e => {
    if (drag !== e.pointerId) return;
    const r = $('.split').getBoundingClientRect();
    const vertical = getComputedStyle($('.split')).flexDirection === 'column';
    prefs.split = Math.min(0.85, Math.max(0.25, vertical ? (e.clientY - r.top) / r.height : (e.clientX - r.left) / r.width));
    applySplit();
  });
  dv.addEventListener('pointerup', () => { drag = null; savePrefs(); document.body.classList.remove('dragging'); });
}
function applySplit() {
  $('.split').style.setProperty('--split', prefs.split);
  sheet.resize();
}

// ------------------------------------------------------------------ settings
$('#settingsBtn').addEventListener('click', e => {
  e.stopPropagation();
  const p = $('#settings');
  p.hidden = !p.hidden;
  if (!p.hidden) fillSettings();
});
document.addEventListener('click', e => { if (!e.target.closest('#settings, #settingsBtn')) $('#settings').hidden = true; });
function fillSettings() {
  const st = S.nb.settings;
  $('#set-lang').value = st.lang;
  $('#set-table').value = st.tableStyle;
  $('#set-pixel').checked = !!st.pixel;
  $('#set-author').value = st.author || '';
  $('#set-paper').value = prefs.paper;
  $('#set-finger').checked = !!prefs.fingerDraws;
}
$('#settings').addEventListener('change', e => {
  const st = S.nb.settings;
  const id = e.target.id;
  if (id === 'set-lang') st.lang = e.target.value;
  if (id === 'set-table') st.tableStyle = e.target.value;
  if (id === 'set-pixel') st.pixel = e.target.checked;
  if (id === 'set-paper') { prefs.paper = e.target.value; savePrefs(); }
  if (id === 'set-finger') { prefs.fingerDraws = e.target.checked; savePrefs(); }
  applySettings();
  if (id.startsWith('set-') && !['set-paper', 'set-finger'].includes(id)) changed(false);
  refresh();
});
$('#set-author').addEventListener('input', e => { S.nb.settings.author = e.target.value; changed(false); });
$('#set-delpage').addEventListener('click', () => { $('#settings').hidden = true; deletePage(); });
function applySettings() {
  sheet.setPaper(prefs.paper);
  sheet.fingerDraws = !!prefs.fingerDraws;
  $('#preview').classList.toggle('pixel', !!S.nb?.settings?.pixel);
  mcache.clear();
}

// ------------------------------------------------------------------ model status
async function pollStatus() {
  try {
    S.models = await api('GET', '/api/status');
  } catch {
    S.models = null;
  }
  showModelStatus();
  const ready = S.models && Object.values(S.models.models).every(m => m.state === 'ready');
  setTimeout(pollStatus, ready ? 15000 : 2000);
}
function showModelStatus() {
  const m = S.models;
  let cls = 'warn', text = 'Server nicht erreichbar', title = '';
  if (m) {
    const ms = Object.entries(m.models);
    const bad = ms.find(([, x]) => x.state === 'missing' || x.state === 'error');
    const starting = ms.some(([, x]) => x.state === 'starting' || x.state === 'stopped');
    title = ms.map(([k, x]) => `${k === 'text' ? 'Textmodell' : 'Formelmodell'}: ${x.state}${x.detail ? ' – ' + x.detail : ''}`).join('\n');
    if (bad) { cls = 'bad'; text = bad[1].state === 'missing' ? 'Modelle fehlen' : 'Erkennung: Fehler'; }
    else if (starting) { cls = 'warn pulse'; text = 'Modelle starten …'; }
    else { cls = 'ok'; text = 'Erkennung bereit'; }
    const busy = reader.busy;
    if (busy && cls.startsWith('ok')) { cls = 'ok pulse'; text = `liest ${busy} …`; }
  }
  for (const el of $$('.status')) {
    el.className = 'status ' + cls;
    el.textContent = text;
    el.title = title;
  }
}

// ------------------------------------------------------------------ home: the notebooks
async function showHome() {
  if (S.dirty) await save();
  S.nb = null;
  S.slug = null;
  document.title = 'Kladde';
  showView('home');
  let list = [];
  try {
    list = (await api('GET', '/api/notebooks')).notebooks;
  } catch (e) {
    toast(e.message);
  }
  const el = $('#booklist');
  if (!list.length) {
    el.innerHTML = `<div class="nobooks"><p>Noch kein Notizbuch. Leg eins an – eins pro Vorlesung bewährt sich – oder sieh dir das Beispiel an.</p></div>`;
    return;
  }
  const fmt = d => { try { return new Date(d.replace(/([+-]\d\d)(\d\d)$/, '$1:$2')).toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }); } catch { return d; } };
  el.innerHTML = list.map(n => `
    <article class="book" data-slug="${esc(n.slug)}">
      <div class="spine"></div>
      <h3>${esc(n.title)}</h3>
      <p class="muted">${n.pages} ${n.pages === 1 ? 'Seite' : 'Seiten'} · ${esc(fmt(n.modified))}</p>
      <div class="acts">
        ${n.hasPdf ? `<a class="ghost small" href="/api/notebooks/${esc(n.slug)}/pdf" target="_blank">PDF</a>` : ''}
        <button class="ghost small" data-del="${esc(n.slug)}" title="In den Papierkorb (~/Kladde/.papierkorb)">Löschen</button>
      </div>
    </article>`).join('');
}
$('#booklist').addEventListener('click', async e => {
  const del = e.target.closest('[data-del]');
  if (del) {
    e.stopPropagation();
    if (!confirm('Notizbuch in den Papierkorb legen? (Es bleibt in ~/Kladde/.papierkorb.)')) return;
    await api('DELETE', `/api/notebooks/${del.dataset.del}`).catch(err => toast(err.message));
    return showHome();
  }
  if (e.target.closest('a')) return;
  const b = e.target.closest('.book');
  if (b) location.hash = `#/n/${b.dataset.slug}`;
});
$('#new').addEventListener('click', () => { $('#newform').hidden = false; $('#newtitle').focus(); });
$('#newcancel').addEventListener('click', () => ($('#newform').hidden = true));
$('#newform').addEventListener('submit', async e => {
  e.preventDefault();
  const title = $('#newtitle').value.trim();
  if (!title) return;
  const nb = await api('POST', '/api/notebooks', { title }).catch(err => toast(err.message));
  $('#newform').hidden = true;
  $('#newtitle').value = '';
  if (nb) location.hash = `#/n/${nb.slug}`;
});
$('#example').addEventListener('click', async () => {
  const ex = await fetch('example.json').then(r => r.json());
  const nb = await api('POST', '/api/notebooks', { title: ex.title, notebook: ex }).catch(err => toast(err.message));
  if (nb) location.hash = `#/n/${nb.slug}`;
});

// ------------------------------------------------------------------ routing, keys
function showView(v) {
  $('#home').hidden = v !== 'home';
  $('#book').hidden = v !== 'book';
  if (v === 'book') requestAnimationFrame(() => sheet.resize());
}
function route() {
  const m = /^#\/n\/([a-z0-9-]+)/.exec(location.hash);
  if (m) {
    if (m[1] !== S.slug) openNotebook(m[1]);
  } else showHome();
}
window.addEventListener('hashchange', route);

document.addEventListener('keydown', e => {
  if (!S.nb || $('#book').hidden) return;
  const typing = e.target.closest('input, textarea, select, [contenteditable]');
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === 'z' && !typing) { e.preventDefault(); e.shiftKey ? sheet.redo() : sheet.undo(); }
  else if (mod && e.key.toLowerCase() === 'y' && !typing) { e.preventDefault(); sheet.redo(); }
  else if (mod && e.key.toLowerCase() === 's') { e.preventDefault(); save(); }
  else if (e.key === 'Escape') { if (!$('#settings').hidden) $('#settings').hidden = true; else if (sheet.sel) sheet.clearSelection(); else select(null, null); }
  else if (typing || mod || e.altKey) return;
  else if ((e.key === 'Delete' || e.key === 'Backspace') && sheet.sel) { e.preventDefault(); sheet.deleteSelection(); }
  else if (e.key === 'p') setTool('pen');
  else if (e.key === 'b') setTool('pencil');
  else if (e.key === 'e') setTool('eraser');
  else if (e.key === 'l') setTool('lasso');
  else if (e.key === 'PageDown' || e.key === 'PageUp') { sheet.view.y += (e.key === 'PageDown' ? 0.85 : -0.85) * sheet.h / sheet.s; sheet.clampView(); sheet.redraw(); }
});

// ------------------------------------------------------------------ start
setTool(prefs.tool === 'eraser' || prefs.tool === 'lasso' ? 'pen' : prefs.tool);
document.body.classList.toggle('nopreview', !prefs.showPreview);
$('#togglePreview').classList.toggle('on', prefs.showPreview);
applySplit();
pollStatus();
route();
window.kladde = { S, sheet, reader, refresh, save }; // for debugging and tests
