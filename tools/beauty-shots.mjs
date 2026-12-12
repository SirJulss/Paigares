// Screens for the beauty review (.claude/agents/schoenheitsbewerter.md): home, notebook, notebook menu and
// pen popover, on a phone, a tablet upright and lying, and a desktop. Next to each PNG it measures what the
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
const book = books.find(b => b.slug === 'theoretical-computer-science') || books.find(b => b.pages > 1) || books[0];
if (!book) throw new Error('no notebook: create one first (tools/screenshots.mjs makes a few)');

const visible = el => {
  const r = el.getBoundingClientRect(), s = getComputedStyle(el);
  return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05 &&
    r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth && !el.closest('[hidden]');
};

const SCREENS = {
  home: async page => { await page.goto(BASE + '/#/'); await page.waitForSelector('.card, .book, [data-slug]'); },
  notebook: async page => { await page.goto(`${BASE}/#/n/${book.slug}`); await page.waitForFunction(() => document.querySelector('#title')?.textContent); },
  menu: async page => { await SCREENS.notebook(page); await page.click('#settingsBtn'); await page.waitForSelector('#settings:not([hidden])'); },
  pen: async page => {
    await SCREENS.notebook(page);
    const more = await page.$('.brushbar .more');
    if (more && await more.isVisible()) await more.click();
    else await page.click('[data-tool="pen"]');
    await page.waitForSelector('#brushpop:not([hidden])', { timeout: 3000 }).catch(() => {});
  },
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
      return {
        controls: controls.length,
        controlLabels: controls.map(label),
        smallTargets: small,
        overflowX: document.scrollingElement.scrollWidth > innerWidth + 1,
        textPieces: texts,
        textUnder12px: smallText,
      };
    }, `(${visible})`);
    report.push({ screen: sname, viewport: `${vname} ${vp.width}×${vp.height}`, file, ...m, errors });
    console.log(`${file}: ${m.controls} controls, ${m.smallTargets.length} under 44 px${m.overflowX ? ', scrolls sideways' : ''}${errors.length ? ', errors: ' + errors.join('; ') : ''}`);
    await page.close();
  }
  await ctx.close();
}
await browser.close();
fs.writeFileSync(path.join(OUT, 'metrics.json'), JSON.stringify(report, null, 1));
console.log(path.join(OUT, 'metrics.json'));
