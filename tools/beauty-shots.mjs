// Screens for the beauty review (.claude/agents/schoenheitsbewerter.md): home, notebook, notebook menu,
// pen popover, settings and help, light and dark, on a phone, a tablet upright and lying, and a desktop. Next to each PNG it measures what the
// reviewer should not have to guess: how many controls are visible, which touch targets are smaller than
// 44 × 44 px, whether the page scrolls sideways, how much text is smaller than 12 px.
// Run against a Paigares that has a few notebooks (e.g. after tools/screenshots.mjs):
//   node tools/beauty-shots.mjs http://127.0.0.1:8790 /tmp/beauty [screen ...]
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const [BASE = 'http://127.0.0.1:8765', OUT = 'beauty', ...only] = process.argv.slice(2);
fs.mkdirSync(OUT, { recursive: true });

const VIEWPORTS = {
  phone: { width: 412, height: 915, isMobile: true, hasTouch: true },
  'tablet-upright': { width: 800, height: 1280, isMobile: true, hasTouch: true },
  'tablet-lying': { width: 1280, height: 800, isMobile: true, hasTouch: true },
  desktop: { width: 1920, height: 1080 },
};

const { notebooks: books } = await (await fetch(BASE + '/api/notebooks')).json();
// the trash screen needs something in the trash: one notebook made and deleted for it
if (!(await (await fetch(BASE + '/api/trash')).json()).trash.length) {
  const nb = await (await fetch(BASE + '/api/notebooks', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'Old lecture notes' }) })).json();
  await fetch(`${BASE}/api/notebooks/${nb.slug}`, { method: 'DELETE' });
}
const book = books.find(b => b.slug === 'theoretical-computer-science') || books.find(b => b.pages > 1) || books[0];
if (!book) throw new Error('no notebook: create one first (tools/screenshots.mjs makes a few)');

const visible = el => {
  const r = el.getBoundingClientRect(), s = getComputedStyle(el);
  return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05 &&
    r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth && !el.closest('[hidden]');
};

const dark = open => async page => {
  await page.goto(BASE + '/#/');
  await page.evaluate(() => localStorage.setItem('paigares.prefs', JSON.stringify({ ...JSON.parse(localStorage.getItem('paigares.prefs') || '{}'), theme: 'dark' })));
  await open(page);
  await page.evaluate(() => localStorage.setItem('paigares.prefs', JSON.stringify({ ...JSON.parse(localStorage.getItem('paigares.prefs') || '{}'), theme: 'light' })));
};
const SCREENS = {
  home: async page => { await page.goto(BASE + '/#/'); await page.reload(); await page.waitForSelector('.book, .nobooks'); },
  notebook: async page => { await page.goto(`${BASE}/#/n/${book.slug}`); await page.reload(); await page.waitForFunction(() => document.querySelector('#title')?.textContent); },
  menu: async page => { await SCREENS.notebook(page); await page.click('#settingsBtn'); await page.waitForSelector('#settings:not([hidden])'); },
  pen: async page => {
    await SCREENS.notebook(page);
    if (!(await page.$eval('[data-tool="pen"]', b => b.classList.contains('on')))) await page.click('[data-tool="pen"]');
    await page.click('.brushbar .state');
    await page.waitForSelector('#brushpop:not([hidden])', { timeout: 3000 }).catch(() => {});
  },
  'notebook-settings': async page => { await SCREENS.menu(page); await page.click('#nbBtn'); await page.waitForSelector('#nbsettings:not([hidden])'); },
  pencil: async page => {
    await SCREENS.notebook(page);
    await page.evaluate(() => window.paigares && document.querySelector('[data-tool-menu="pencil"]').click());
    await page.waitForSelector('.brushbar .state.width');
  },
  trash: async page => { await SCREENS.home(page); await page.waitForSelector('#trashBtn:not([hidden])'); await page.click('#trashBtn'); await page.waitForSelector('#trashpop:not([hidden])'); },
  settings: async page => { await SCREENS.home(page); await page.click('.homehead .deviceBtn'); await page.waitForSelector('#device:not([hidden])'); await page.waitForTimeout(300); },
  help: async page => { await SCREENS.home(page); await page.click('#helpBtn'); await page.waitForSelector('#help:not([hidden])'); },
  'home-dark': dark(page => SCREENS.home(page)),
  'notebook-dark': dark(page => SCREENS.notebook(page)),
};

const browser = await chromium.launch();
const report = [];
for (const [vname, vp] of Object.entries(VIEWPORTS)) {
  const ctx = await browser.newContext({ viewport: { width: vp.width, height: vp.height }, deviceScaleFactor: 1, isMobile: !!vp.isMobile, hasTouch: !!vp.hasTouch });
  for (const [sname, open] of Object.entries(SCREENS)) {
    if (only.length && !only.includes(sname)) continue;
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    try {
      await open(page);
    } catch (e) {
      errors.push(`could not open: ${e.message}`);
    }
    await page.waitForTimeout(700);
    const file = path.join(OUT, `${sname}-${vname}.png`);
    await page.screenshot({ path: file });
    const m = await page.evaluate(visibleSrc => {
      const visible = eval(visibleSrc);
      const label = el => (el.getAttribute('aria-label') || el.title || el.textContent || el.placeholder || el.id || el.tagName).trim().replace(/\s+/g, ' ').slice(0, 40);
      const controls = [...document.querySelectorAll('button, a[href], input, select, textarea, [role=button], [contenteditable]:not([contenteditable=false])')].filter(visible);
      const small = controls.map(el => { const r = el.getBoundingClientRect(); return { label: label(el), w: Math.round(r.width), h: Math.round(r.height) }; })
        .filter(c => c.w < 44 || c.h < 44);
      let smallText = 0, texts = 0;
      const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n; (n = walk.nextNode());) {
        if (!n.textContent.trim() || !n.parentElement || !visible(n.parentElement)) continue;
        texts++;
        if (parseFloat(getComputedStyle(n.parentElement).fontSize) < 12) smallText++;
      }
      const bar = [...document.querySelectorAll('.topbar, .homehead')].find(visible);
      return {
        barOverflow: bar ? bar.scrollWidth > bar.clientWidth + 1 : false,
        controls: controls.length,
        controlLabels: controls.map(label),
        smallTargets: small,
        overflowX: document.scrollingElement.scrollWidth > innerWidth + 1,
        textPieces: texts,
        textUnder12px: smallText,
      };
    }, `(${visible})`);
    report.push({ screen: sname, viewport: `${vname} ${vp.width}×${vp.height}`, file, ...m, errors });
    console.log(`${file}: ${m.controls} controls, ${m.smallTargets.length} under 44 px${m.overflowX ? ', scrolls sideways' : ''}${m.barOverflow ? ', the bar overflows' : ''}${errors.length ? ', errors: ' + errors.join('; ') : ''}`);
    await page.close();
  }
  await ctx.close();
}
await browser.close();
fs.writeFileSync(path.join(OUT, 'metrics.json'), JSON.stringify(report, null, 1));
console.log(path.join(OUT, 'metrics.json'));
